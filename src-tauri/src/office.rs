//! Đọc / xuất file văn phòng cho Mie, không cần Office hay Python trên máy.
//!
//! - `read_office`: Excel (xlsx, xlsm, xlsb, xls, ods) bằng calamine, trả từng sheet dạng CSV có phân trang;
//!   Word (docx) bằng cách giải nén `word/document.xml` thành markdown (heading, đoạn, gạch đầu dòng, bảng).
//!   File ngoài thư mục app thì phải được người dùng duyệt như tool `Read`.
//! - `write_xlsx` / `write_docx`: ghi vào `outputs\` trong thư mục làm việc của Mie.

use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use calamine::{Data, Reader, open_workbook_auto};
use quick_xml::Reader as XmlReader;
use quick_xml::events::Event;
use rust_xlsxwriter::{Format, Formula, Workbook};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::claude::ChatState;
use crate::{history, tr};

const DEFAULT_ROWS: usize = 200;
const MAX_ROWS: usize = 2_000;
const DEFAULT_CHARS: usize = 20_000;
const MAX_CHARS: usize = 100_000;

pub fn definitions() -> Vec<Value> {
    vec![
        json!({
          "name": "read_office",
          "description": "Read an Excel (xlsx, xlsm, xlsb, xls, ods) or Word (docx) file. Excel: returns the sheet list and rows of one sheet as CSV (first column = Excel row number; formula cells show their formula), paged with offset/limit. Word: returns the text as markdown (headings, lists, tables), paged by characters. Relative paths are inside your working folder (e.g. inbox\\2026-12-13\\doc.xlsx). Files outside Mie's folders need the user's approval.",
          "inputSchema": {
            "type": "object",
            "properties": {
              "path": { "type": "string", "description": "File path" },
              "sheet": { "type": "string", "description": "Excel: sheet name (default: first sheet)" },
              "offset": { "type": "integer", "description": "Excel: rows to skip; Word: characters to skip. Default 0" },
              "limit": { "type": "integer", "description": "Excel: max rows (default 200, max 2000); Word: max characters (default 20000)" }
            },
            "required": ["path"]
          }
        }),
        json!({
          "name": "write_xlsx",
          "description": "Create an Excel file in outputs\\ of your working folder. Each sheet is a grid of rows; a cell is a string, number, boolean or null, and a string starting with \"=\" is a formula (e.g. \"=SUM(B2:B10)\"). The first row is bold and frozen as a header unless header=false; columns are sized to fit.",
          "inputSchema": {
            "type": "object",
            "properties": {
              "path": { "type": "string", "description": "File name inside outputs\\, e.g. \"report-2026-12.xlsx\"" },
              "sheets": {
                "type": "array",
                "items": {
                  "type": "object",
                  "properties": {
                    "name": { "type": "string" },
                    "rows": { "type": "array", "items": { "type": "array" } },
                    "header": { "type": "boolean", "description": "Default true" }
                  },
                  "required": ["rows"]
                }
              }
            },
            "required": ["path", "sheets"]
          }
        }),
        json!({
          "name": "write_docx",
          "description": "Create a Word file in outputs\\ of your working folder from simple markdown: # / ## / ### headings, paragraphs, - bullets, 1. numbered lines, | tables |, **bold**, *italic* and `code`.",
          "inputSchema": {
            "type": "object",
            "properties": {
              "path": { "type": "string", "description": "File name inside outputs\\, e.g. \"report.docx\"" },
              "markdown": { "type": "string" }
            },
            "required": ["path", "markdown"]
          }
        }),
    ]
}

/// Chạy tool nếu là tool của module này.
pub fn run(app: &AppHandle, name: &str, args: &Value, by: &str) -> Option<Result<Value, String>> {
    match name {
        "read_office" => Some(read_office(app, args)),
        "write_xlsx" => Some(write_xlsx(app, args, by)),
        "write_docx" => Some(write_docx(app, args, by)),
        _ => None,
    }
}

fn work_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.try_state::<ChatState>()
        .map(|s| s.work_dir().to_path_buf())
        .ok_or_else(|| "Mie's working folder is not ready".to_string())
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            tr!(en: "Missing parameter `{key}`", vi: "Thiếu tham số `{key}`", zh: "缺少参数 `{key}`", ja: "パラメーター `{key}` がありません")
        })
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

// ---------- Đọc ----------

fn read_office(app: &AppHandle, args: &Value) -> Result<Value, String> {
    let raw = str_arg(args, "path")?;
    let work = work_dir(app)?;
    let p = Path::new(raw.trim_start_matches(r"\\?\"));
    let path = if p.is_absolute() {
        p.to_path_buf()
    } else {
        work.join(p)
    };
    if !crate::permissions::may_read(app, "read_office", &path.to_string_lossy()) {
        return Err(crate::permissions::refused_message());
    }
    if !path.is_file() {
        return Err(
            tr!(en: "File not found: {raw}", vi: "Không tìm thấy file {raw}", zh: "找不到文件:{raw}", ja: "ファイルが見つかりません:{raw}"),
        );
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map(|n| n as usize);
    match ext.as_str() {
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => read_sheet(
            &path,
            args.get("sheet").and_then(Value::as_str),
            offset,
            limit.unwrap_or(DEFAULT_ROWS).clamp(1, MAX_ROWS),
        ),
        "docx" => read_docx(
            &path,
            offset,
            limit.unwrap_or(DEFAULT_CHARS).clamp(1, MAX_CHARS),
        ),
        _ => Err(
            tr!(en: "read_office reads Excel and Word (docx) files; use Read for other files", vi: "read_office chỉ đọc file Excel và Word (docx); file khác thì dùng Read", zh: "read_office 只读取 Excel 和 Word(docx)文件;其他文件请用 Read", ja: "read_office は Excel と Word(docx)専用です。ほかのファイルは Read を使ってください"),
        ),
    }
}

fn cell_text(c: &Data) -> String {
    match c {
        Data::Empty => String::new(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
        Data::DateTime(d) => match d.as_datetime() {
            Some(dt) if dt.time() == chrono::NaiveTime::MIN => dt.format("%Y-%m-%d").to_string(),
            Some(dt) => dt.format("%Y-%m-%d %H:%M:%S").to_string(),
            None => d.as_f64().to_string(),
        },
        other => other.to_string(),
    }
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn read_sheet(
    path: &Path,
    sheet: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<Value, String> {
    let mut wb = open_workbook_auto(path).map_err(|e| format!("Cannot open the workbook: {e}"))?;
    let names = wb.sheet_names().to_vec();
    let mut sheets = Vec::new();
    let mut chosen = None;
    for n in &names {
        let range = wb
            .worksheet_range(n)
            .map_err(|e| format!("Cannot read sheet {n}: {e}"))?;
        let (rows, cols) = range.get_size();
        sheets.push(json!({ "name": n, "rows": rows, "cols": cols }));
        let wanted = match sheet {
            Some(s) => n.eq_ignore_ascii_case(s.trim()),
            None => chosen.is_none(),
        };
        if wanted && chosen.is_none() {
            chosen = Some((n.clone(), range));
        }
    }
    let Some((name, range)) = chosen else {
        let list = names.join(", ");
        return Err(
            tr!(en: "No sheet with that name. Sheets: {list}", vi: "Không có sheet tên đó. Các sheet: {list}", zh: "没有这个名称的工作表。工作表:{list}", ja: "その名前のシートはありません。シート:{list}"),
        );
    };
    let (first_row, first_col) = range.start().unwrap_or((0, 0));
    let total = range.height();
    // Ô có công thức thì hiện công thức: file tạo bằng thư viện (chưa mở trong Excel) không có sẵn kết quả.
    let formulas = wb.worksheet_formula(&name).ok();
    let mut csv = String::new();
    for (i, row) in range.rows().enumerate().skip(offset).take(limit) {
        let r = first_row + i as u32;
        // Bỏ đuôi ô trống để CSV gọn.
        let mut cells: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(j, c)| {
                let f = formulas
                    .as_ref()
                    .and_then(|fr| fr.get_value((r, first_col + j as u32)))
                    .filter(|f| !f.is_empty());
                let text = match f {
                    Some(f) => format!("={}", f.trim_start_matches('=')),
                    None => cell_text(c),
                };
                csv_field(&text)
            })
            .collect();
        while cells.last().is_some_and(String::is_empty) {
            cells.pop();
        }
        csv += &format!("{},{}\n", r + 1, cells.join(","));
    }
    let shown = total.saturating_sub(offset).min(limit);
    let file = file_name(path);
    let summary = tr!(en: "Read {file} · sheet {name} ({shown}/{total} rows)", vi: "Đã đọc {file} · sheet {name} ({shown}/{total} dòng)", zh: "已读取 {file} · 工作表 {name}({shown}/{total} 行)", ja: "{file} を読み込み · シート {name}({shown}/{total} 行)");
    let mut out = json!({
        "summary": summary,
        "sheets": sheets,
        "sheet": name,
        "totalRows": total,
        "offset": offset,
        "csv": csv,
    });
    if offset + shown < total {
        out["nextOffset"] = json!(offset + shown);
    }
    Ok(out)
}

/// Lấy `word/document.xml` trong file docx.
fn docx_xml(path: &Path) -> Result<String, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "Not a valid docx file".to_string())?;
    let mut entry = zip
        .by_name("word/document.xml")
        .map_err(|_| "Not a valid docx file".to_string())?;
    let mut xml = String::new();
    entry.read_to_string(&mut xml).map_err(|e| e.to_string())?;
    Ok(xml)
}

fn entity(name: &str) -> String {
    match name {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        n if n.starts_with("#x") => u32::from_str_radix(&n[2..], 16)
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default(),
        n if n.starts_with('#') => n[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// document.xml → markdown đơn giản.
pub fn docx_to_markdown(xml: &str) -> String {
    let mut reader = XmlReader::from_str(xml);
    let mut out = String::new();
    let mut para = String::new();
    let mut style = String::new();
    let mut list = false;
    let mut in_text = false;
    // Bảng: các dòng, mỗi dòng các ô; độ sâu để bỏ qua bảng lồng nhau.
    let mut table_depth = 0usize;
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut table_rows: Vec<Vec<String>> = Vec::new();

    let flush_para = |out: &mut String, para: &mut String, style: &str, list: bool| {
        let mut text = para.trim().to_string();
        para.clear();
        if text.is_empty() {
            return;
        }
        // Gạch đầu dòng gõ tay ("• ...") cũng coi là danh sách.
        let mut list = list;
        if let Some(rest) = text.strip_prefix('•') {
            text = rest.trim_start_matches(['\u{00a0}', ' ', '\t']).to_string();
            list = true;
        }
        let s = style.to_lowercase();
        let prefix = if s == "title" {
            "# "
        } else if let Some(n) = s.strip_prefix("heading") {
            match n.trim().parse::<usize>().unwrap_or(1) {
                1 => "# ",
                2 => "## ",
                _ => "### ",
            }
        } else if list || s.contains("list") {
            "- "
        } else {
            ""
        };
        out.push_str(prefix);
        out.push_str(&text);
        out.push_str("\n\n");
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.local_name().into_inner() {
                "p" if table_depth == 0 => {
                    style.clear();
                    list = false;
                }
                "t" => in_text = true,
                "tbl" => {
                    table_depth += 1;
                    if table_depth == 1 {
                        table_rows.clear();
                    }
                }
                "tr" if table_depth == 1 => row.clear(),
                "tc" if table_depth == 1 => cell.clear(),
                _ => {}
            },
            Ok(Event::Empty(e)) => match e.local_name().into_inner() {
                "pStyle" => {
                    if let Some(v) = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.local_name().into_inner() == "val")
                    {
                        style = v.value.to_string();
                    }
                }
                "numPr" => list = true,
                "tab" => {
                    if table_depth > 0 {
                        cell.push(' ')
                    } else {
                        para.push('\t')
                    }
                }
                "br" | "cr" => {
                    if table_depth > 0 {
                        cell.push(' ')
                    } else {
                        para.push('\n')
                    }
                }
                _ => {}
            },
            Ok(Event::Text(t)) if in_text => {
                let s = t.to_string();
                if table_depth > 0 {
                    cell.push_str(&s)
                } else {
                    para.push_str(&s)
                }
            }
            Ok(Event::GeneralRef(r)) if in_text => {
                let s = entity(&r);
                if table_depth > 0 {
                    cell.push_str(&s)
                } else {
                    para.push_str(&s)
                }
            }
            Ok(Event::End(e)) => match e.local_name().into_inner() {
                "t" => in_text = false,
                "p" if table_depth == 0 => flush_para(&mut out, &mut para, &style, list),
                "p" if table_depth == 1 && !cell.is_empty() && !cell.ends_with(' ') => {
                    cell.push(' ')
                }
                "tc" if table_depth == 1 => row.push(cell.trim().replace('|', "\\|")),
                "tr" if table_depth == 1 => table_rows.push(std::mem::take(&mut row)),
                "tbl" => {
                    if table_depth == 1 {
                        let cols = table_rows.iter().map(Vec::len).max().unwrap_or(0);
                        for (i, r) in table_rows.iter().enumerate() {
                            let mut cells = r.clone();
                            cells.resize(cols, String::new());
                            out.push_str(&format!("| {} |\n", cells.join(" | ")));
                            if i == 0 {
                                out.push_str(&format!("|{}\n", " --- |".repeat(cols)));
                            }
                        }
                        out.push('\n');
                    }
                    table_depth = table_depth.saturating_sub(1);
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    flush_para(&mut out, &mut para, &style, list);
    out.trim_end().to_string()
}

fn read_docx(path: &Path, offset: usize, limit: usize) -> Result<Value, String> {
    let md = docx_to_markdown(&docx_xml(path)?);
    let total = md.chars().count();
    let text: String = md.chars().skip(offset).take(limit).collect();
    let shown = text.chars().count();
    let file = file_name(path);
    let summary = tr!(en: "Read {file} ({total} characters)", vi: "Đã đọc {file} ({total} ký tự)", zh: "已读取 {file}({total} 个字符)", ja: "{file} を読み込み({total} 文字)");
    let mut out =
        json!({ "summary": summary, "totalChars": total, "offset": offset, "markdown": text });
    if offset + shown < total {
        out["nextOffset"] = json!(offset + shown);
    }
    Ok(out)
}

// ---------- Xuất ----------

/// Tên file người dùng / Mie đưa → đường dẫn trong `outputs\` (không cho thoát ra ngoài).
pub fn output_path(work: &Path, raw: &str, ext: &str) -> Result<PathBuf, String> {
    let raw = raw.trim().replace('/', "\\");
    let p = Path::new(&raw);
    let bad = || tr!(en: "`path` must be a file name inside outputs\\ (no drive, no ..)", vi: "`path` phải là tên file trong outputs\\ (không có ổ đĩa, không có ..)", zh: "`path` 必须是 outputs\\ 里的文件名(不能带盘符或 ..)", ja: "`path` は outputs\\ 内のファイル名にしてください(ドライブや .. は不可)");
    let mut parts: Vec<String> = Vec::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_string_lossy().to_string()),
            Component::CurDir => {}
            _ => return Err(bad()),
        }
    }
    if parts
        .first()
        .is_some_and(|f| f.eq_ignore_ascii_case("outputs"))
    {
        parts.remove(0);
    }
    if parts.is_empty() {
        return Err(bad());
    }
    let mut path = parts
        .iter()
        .fold(work.join("outputs"), |acc, s| acc.join(s));
    let has_ext = path
        .extension()
        .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case(ext));
    if !has_ext {
        let name = format!("{}.{ext}", file_name(&path));
        path.set_file_name(name);
    }
    Ok(path)
}

fn saved(app: &AppHandle, work: &Path, path: &Path, tool: &str, by: &str) -> Value {
    let rel = path
        .strip_prefix(work)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| path.to_string_lossy().to_string());
    let summary =
        tr!(en: "Saved {rel}", vi: "Đã lưu {rel}", zh: "已保存 {rel}", ja: "{rel} を保存しました");
    history::record(
        app,
        tool,
        summary.clone(),
        Some(path.to_string_lossy().to_string()),
        by,
    );
    json!({ "summary": summary, "path": path.to_string_lossy(), "file": rel })
}

fn write_xlsx(app: &AppHandle, args: &Value, by: &str) -> Result<Value, String> {
    let work = work_dir(app)?;
    let path = output_path(&work, str_arg(args, "path")?, "xlsx")?;
    let sheets = args
        .get("sheets")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "`sheets` must be a non-empty array".to_string())?;
    let mut wb = Workbook::new();
    let bold = Format::new().set_bold();
    for (i, sheet) in sheets.iter().enumerate() {
        let ws = wb.add_worksheet();
        let name = sheet
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("Sheet{}", i + 1));
        ws.set_name(&name)
            .map_err(|e| format!("Sheet name “{name}”: {e}"))?;
        let header = sheet.get("header").and_then(Value::as_bool).unwrap_or(true);
        let rows = sheet
            .get("rows")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (r, row) in rows.iter().enumerate() {
            let r32 = u32::try_from(r).map_err(|_| "too many rows")?;
            for (c, v) in row.as_array().into_iter().flatten().enumerate() {
                let c16 = u16::try_from(c).map_err(|_| "too many columns")?;
                let res = match v {
                    Value::Null => continue,
                    Value::Bool(b) => ws.write_boolean(r32, c16, *b),
                    Value::Number(n) => ws.write_number(r32, c16, n.as_f64().unwrap_or(0.0)),
                    Value::String(s) if s.starts_with('=') && s.len() > 1 => {
                        ws.write_formula(r32, c16, Formula::new(s.as_str()))
                    }
                    Value::String(s) if header && r == 0 => {
                        ws.write_string_with_format(r32, c16, s, &bold)
                    }
                    Value::String(s) => ws.write_string(r32, c16, s),
                    other => ws.write_string(r32, c16, other.to_string()),
                };
                res.map_err(|e| format!("Cell {}{}: {e}", col_name(c), r + 1))?;
            }
        }
        if header && !rows.is_empty() {
            let _ = ws.set_freeze_panes(1, 0);
        }
        ws.autofit();
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    wb.save(&path).map_err(|e| {
        tr!(en: "Could not save the file (is it open in Excel?): {e}", vi: "Không lưu được file (file có đang mở trong Excel không?): {e}", zh: "无法保存文件(是否在 Excel 中打开?):{e}", ja: "ファイルを保存できません(Excel で開いていませんか?):{e}")
    })?;
    Ok(saved(app, &work, &path, "write_xlsx", by))
}

fn col_name(mut c: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (c % 26) as u8) as char);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    s
}

// ----- docx -----

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `**đậm**`, `*nghiêng*`, `` `code` `` → các run của Word.
fn runs(text: &str) -> String {
    let mut out = String::new();
    let (mut bold, mut italic, mut code) = (false, false, false);
    let mut buf = String::new();
    let flush = |out: &mut String, buf: &mut String, bold: bool, italic: bool, code: bool| {
        if buf.is_empty() {
            return;
        }
        let mut pr = String::new();
        if bold {
            pr += "<w:b/>";
        }
        if italic {
            pr += "<w:i/>";
        }
        if code {
            pr += r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/>"#;
        }
        let pr = if pr.is_empty() {
            String::new()
        } else {
            format!("<w:rPr>{pr}</w:rPr>")
        };
        out.push_str(&format!(
            r#"<w:r>{pr}<w:t xml:space="preserve">{}</w:t></w:r>"#,
            xml_esc(buf)
        ));
        buf.clear();
    };
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            flush(&mut out, &mut buf, bold, italic, code);
            code = !code;
        } else if !code && c == '*' && chars.get(i + 1) == Some(&'*') {
            flush(&mut out, &mut buf, bold, italic, code);
            bold = !bold;
            i += 1;
        } else if !code && c == '*' {
            flush(&mut out, &mut buf, bold, italic, code);
            italic = !italic;
        } else {
            buf.push(c);
        }
        i += 1;
    }
    flush(&mut out, &mut buf, bold, italic, code);
    out
}

fn para(style: Option<&str>, indent: bool, text: &str) -> String {
    let mut pr = String::new();
    if let Some(s) = style {
        pr += &format!(r#"<w:pStyle w:val="{s}"/>"#);
    }
    if indent {
        pr += r#"<w:ind w:left="720" w:hanging="360"/>"#;
    }
    let pr = if pr.is_empty() {
        String::new()
    } else {
        format!("<w:pPr>{pr}</w:pPr>")
    };
    format!("<w:p>{pr}{}</w:p>", runs(text))
}

fn table(rows: &[Vec<String>]) -> String {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let border = r#"w:val="single" w:sz="4" w:space="0" w:color="999999""#;
    let mut x = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblBorders><w:top {border}/><w:left {border}/><w:bottom {border}/><w:right {border}/><w:insideH {border}/><w:insideV {border}/></w:tblBorders></w:tblPr><w:tblGrid>{}</w:tblGrid>"#,
        r#"<w:gridCol/>"#.repeat(cols)
    );
    for (i, r) in rows.iter().enumerate() {
        x += "<w:tr>";
        for c in 0..cols {
            let text = r.get(c).map(String::as_str).unwrap_or("");
            let text = if i == 0 && !text.is_empty() {
                format!("**{}**", text.trim_matches('*'))
            } else {
                text.to_string()
            };
            x += &format!("<w:tc>{}</w:tc>", para(None, false, &text));
        }
        x += "</w:tr>";
    }
    x + "</w:tbl>"
}

/// Markdown đơn giản → nội dung `<w:body>`.
pub fn markdown_to_body(md: &str) -> String {
    let mut body = String::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut paragraph: Vec<String> = Vec::new();
    let flush_para = |body: &mut String, p: &mut Vec<String>| {
        if !p.is_empty() {
            body.push_str(&para(None, false, &p.join(" ")));
            p.clear();
        }
    };
    for line in md.lines() {
        let t = line.trim();
        if t.starts_with('|') {
            flush_para(&mut body, &mut paragraph);
            let cells: Vec<String> = t
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect();
            let separator = cells
                .iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')));
            if !separator {
                rows.push(cells);
            }
            continue;
        }
        if !rows.is_empty() {
            body.push_str(&table(&rows));
            rows.clear();
        }
        if t.is_empty() {
            flush_para(&mut body, &mut paragraph);
            continue;
        }
        let heading = [
            ("### ", "Heading3"),
            ("## ", "Heading2"),
            ("# ", "Heading1"),
        ]
        .iter()
        .find_map(|(p, s)| t.strip_prefix(p).map(|rest| (*s, rest)));
        if let Some((style, rest)) = heading {
            flush_para(&mut body, &mut paragraph);
            body.push_str(&para(Some(style), false, rest.trim()));
        } else if let Some(rest) = t
            .strip_prefix("- ")
            .or_else(|| t.strip_prefix("* "))
            .or_else(|| t.strip_prefix("• "))
        {
            flush_para(&mut body, &mut paragraph);
            body.push_str(&para(
                None,
                true,
                &format!("•\u{00a0}\u{00a0}{}", rest.trim()),
            ));
        } else if t
            .split_once(". ")
            .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        {
            flush_para(&mut body, &mut paragraph);
            body.push_str(&para(None, true, t));
        } else {
            paragraph.push(t.to_string());
        }
    }
    flush_para(&mut body, &mut paragraph);
    if !rows.is_empty() {
        body.push_str(&table(&rows));
    }
    body
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

const DOC_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="360" w:after="120"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="32"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="28"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="200" w:after="60"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/><w:sz w:val="24"/></w:rPr></w:style></w:styles>"#;

fn write_docx(app: &AppHandle, args: &Value, by: &str) -> Result<Value, String> {
    let work = work_dir(app)?;
    let path = output_path(&work, str_arg(args, "path")?, "docx")?;
    let md = args
        .get("markdown")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134" w:header="709" w:footer="709" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        markdown_to_body(md)
    );
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file = fs::File::create(&path).map_err(|e| {
        tr!(en: "Could not save the file (is it open in Word?): {e}", vi: "Không lưu được file (file có đang mở trong Word không?): {e}", zh: "无法保存文件(是否在 Word 中打开?):{e}", ja: "ファイルを保存できません(Word で開いていませんか?):{e}")
    })?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", RELS),
        ("word/_rels/document.xml.rels", DOC_RELS),
        ("word/styles.xml", STYLES),
        ("word/document.xml", document.as_str()),
    ] {
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(saved(app, &work, &path, "write_docx", by))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_paths_stay_in_outputs() {
        let w = Path::new(r"C:\w");
        assert_eq!(
            output_path(w, "a.xlsx", "xlsx").unwrap(),
            Path::new(r"C:\w\outputs\a.xlsx")
        );
        assert_eq!(
            output_path(w, "outputs/b", "docx").unwrap(),
            Path::new(r"C:\w\outputs\b.docx")
        );
        assert_eq!(
            output_path(w, r"thang\c.XLSX", "xlsx").unwrap(),
            Path::new(r"C:\w\outputs\thang\c.XLSX")
        );
        assert!(output_path(w, r"..\x.xlsx", "xlsx").is_err());
        assert!(output_path(w, r"C:\x.xlsx", "xlsx").is_err());
        assert!(output_path(w, "outputs", "xlsx").is_err());
    }

    #[test]
    fn column_names() {
        assert_eq!(col_name(0), "A");
        assert_eq!(col_name(25), "Z");
        assert_eq!(col_name(26), "AA");
        assert_eq!(col_name(701), "ZZ");
    }

    #[test]
    fn markdown_round_trips_through_docx_xml() {
        let md = "# Báo cáo\n\nDoanh thu **tăng** & ổn.\n\n- Mục một\n- Mục hai\n\n| Tháng | Tiền |\n|---|---|\n| 11 | 5 |\n";
        let xml = format!(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{}</w:body></w:document>"#,
            markdown_to_body(md)
        );
        let back = docx_to_markdown(&xml);
        assert!(back.contains("# Báo cáo"), "{back}");
        assert!(back.contains("Doanh thu tăng & ổn."), "{back}");
        assert!(back.contains("- Mục một\n\n- Mục hai"), "{back}");
        assert!(back.contains("| Tháng | Tiền |"), "{back}");
        assert!(back.contains("| 11 | 5 |"), "{back}");
    }
}
