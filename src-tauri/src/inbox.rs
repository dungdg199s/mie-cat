//! File người dùng gửi cho Mie (📎, dán, kéo thả): chép vào `inbox\<ngày>\` trong thư mục làm việc.
//! Tin nhắn gửi Claude có thêm dòng "[Đính kèm: inbox\...]" để Mie đọc bằng Read / read_office.

use std::fs;
use std::path::{Component, Path, PathBuf};

use base64::Engine;
use chrono::Local;
use serde_json::{Value, json};
use tauri::{AppHandle, State};

use crate::claude::ChatState;
use crate::tr;

/// Cỡ tối đa một file đính kèm.
const MAX_BYTES: u64 = 25 * 1024 * 1024;
/// Ảnh nhỏ hơn chừng này thì gửi kèm bản xem trước (data URL) cho bong bóng chat.
const PREVIEW_MAX: u64 = 4 * 1024 * 1024;

fn too_big() -> String {
    tr!(en: "Files over 25 MB can't be attached", vi: "Không đính kèm được file lớn hơn 25 MB", zh: "不能附加超过 25 MB 的文件", ja: "25 MB を超えるファイルは添付できません")
}

fn image_mime(name: &str) -> Option<&'static str> {
    let ext = Path::new(name)
        .extension()?
        .to_string_lossy()
        .to_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => return None,
    })
}

/// Tên file an toàn: bỏ ký tự Windows cấm, bỏ thư mục.
fn safe_name(name: &str) -> String {
    let base = Path::new(name.trim())
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim_matches([' ', '.']).to_string();
    if clean.is_empty() {
        "file".into()
    } else {
        clean
    }
}

/// `inbox\<ngày>\<tên>`, thêm " (2)", " (3)"... nếu trùng.
fn target(work: &Path, name: &str) -> Result<PathBuf, String> {
    let dir = work
        .join("inbox")
        .join(Local::now().format("%Y-%m-%d").to_string());
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = safe_name(name);
    let p = Path::new(&name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.clone());
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut path = dir.join(&name);
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    Ok(path)
}

fn info(work: &Path, path: &Path, bytes: Option<&[u8]>) -> Value {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let rel = path
        .strip_prefix(work)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let preview = image_mime(&name)
        .filter(|_| size <= PREVIEW_MAX)
        .and_then(|mime| {
            let data = match bytes {
                Some(b) => b.to_vec(),
                None => fs::read(path).ok()?,
            };
            Some(format!(
                "data:{mime};base64,{}",
                base64::engine::general_purpose::STANDARD.encode(data)
            ))
        });
    json!({ "path": rel, "name": name, "size": size, "image": image_mime(&name).is_some(), "preview": preview })
}

/// Kéo thả file vào chat: chép file đó vào inbox.
#[tauri::command]
pub fn chat_attach_path(state: State<ChatState>, path: String) -> Result<Value, String> {
    let src = PathBuf::from(&path);
    let meta = fs::metadata(&src).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err(
            tr!(en: "Only files can be attached, not folders", vi: "Chỉ đính kèm được file, không phải thư mục", zh: "只能附加文件,不能附加文件夹", ja: "添付できるのはファイルだけで、フォルダーはできません"),
        );
    }
    if meta.len() > MAX_BYTES {
        return Err(too_big());
    }
    let work = state.work_dir();
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let dest = target(work, &name)?;
    fs::copy(&src, &dest).map_err(|e| e.to_string())?;
    Ok(info(work, &dest, None))
}

/// 📎 hoặc dán từ clipboard: nội dung file gửi thẳng (body thô), tên trong header `x-name`.
#[tauri::command]
pub fn chat_attach_bytes(
    state: State<ChatState>,
    request: tauri::ipc::Request<'_>,
) -> Result<Value, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected raw bytes".into());
    };
    if bytes.len() as u64 > MAX_BYTES {
        return Err(too_big());
    }
    let name = request
        .headers()
        .get("x-name")
        .and_then(|v| v.to_str().ok())
        .map(|s| {
            // Tên được mã hoá URL ở phía giao diện (header chỉ nhận ASCII).
            percent_decode(s)
        })
        .unwrap_or_else(|| "file".into());
    let work = state.work_dir();
    let dest = target(work, &name)?;
    fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    Ok(info(work, &dest, Some(bytes)))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Đường dẫn đính kèm hợp lệ (tương đối, nằm trong `inbox\`) → dòng gắn vào đầu tin nhắn.
pub fn attachment_lines(work: &Path, paths: &[String]) -> String {
    let mut lines = String::new();
    for p in paths {
        let rel = p.replace('/', "\\");
        let ok = Path::new(&rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
            && rel.to_lowercase().starts_with("inbox\\")
            && work.join(&rel).is_file();
        if ok {
            lines += &tr!(en: "[Attached: {rel}]", vi: "[Đính kèm: {rel}]", zh: "[附件:{rel}]", ja: "[添付:{rel}]");
            lines.push('\n');
        }
    }
    lines
}

/// Mở file kết quả (hoặc hiện nó trong Explorer). Chỉ file trong thư mục làm việc của Mie.
/// async: mở file / Explorer trên luồng chính làm treo app.
#[tauri::command]
pub async fn chat_open_file(
    app: AppHandle,
    state: State<'_, ChatState>,
    path: String,
    reveal: bool,
) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let work = state.work_dir();
    let p = Path::new(path.trim().trim_start_matches(r"\\?\"));
    let full = if p.is_absolute() {
        p.to_path_buf()
    } else {
        work.join(p)
    };
    let lower = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    let inside = lower(&full).starts_with(&(lower(work) + "\\"))
        && !full.components().any(|c| matches!(c, Component::ParentDir));
    if !inside || !full.exists() {
        return Err(
            tr!(en: "File not found", vi: "Không tìm thấy file", zh: "找不到文件", ja: "ファイルが見つかりません"),
        );
    }
    if reveal {
        crate::shell::reveal(&full)
    } else if full.is_dir() {
        crate::shell::open_folder(&full)
    } else {
        app.opener()
            .open_path(full.to_string_lossy(), None::<&str>)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_sanitised() {
        assert_eq!(safe_name(r"C:\x\báo cáo.xlsx"), "báo cáo.xlsx");
        assert_eq!(safe_name("a<b?.png"), "a_b_.png");
        assert_eq!(safe_name(" .. "), "file");
        assert_eq!(percent_decode("b%C3%A1o%20c%C3%A1o.png"), "báo cáo.png");
    }
}
