//! Trí nhớ của Mie: knowledge (sự thật) và skill (cách làm), nằm trong thư mục làm việc.
//!
//! ```text
//! claude\knowledge\index.md        mục lục ngắn, luôn nạp vào system prompt
//! claude\knowledge\*.md            từng chủ đề, Mie đọc khi cần
//! claude\skills\<tên>\SKILL.md     cách làm một việc (frontmatter `description`), kèm script / mẫu
//! ```
//!
//! Mie tự ghi bằng Write / Edit (thư mục làm việc là của Mie). App nạp `index.md` và danh sách skill vào
//! system prompt mỗi lượt, báo chip "Đã thêm skill" khi Mie ghi vào `skills\`, và có trang Kiến thức để
//! người dùng xem / sửa / xoá.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, State};

use crate::claude::ChatState;
use crate::tr;

pub const KNOWLEDGE: &str = "knowledge";
pub const SKILLS: &str = "skills";

/// Trần nội dung nạp vào system prompt.
const INDEX_MAX_CHARS: usize = 8_000;
const MAX_SKILLS: usize = 80;
const DESC_MAX_CHARS: usize = 300;
/// File sửa trong trang Kiến thức.
const FILE_MAX_BYTES: usize = 256 * 1024;

/// Đọc `name` / `description` trong frontmatter của SKILL.md.
fn frontmatter(text: &str) -> (Option<String>, Option<String>) {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return (None, None);
    }
    let (mut name, mut desc) = (None, None);
    for line in lines {
        let line = line.trim();
        if line == "---" {
            break;
        }
        let clean = |v: &str| v.trim().trim_matches(['"', '\'']).trim().to_string();
        if let Some(v) = line.strip_prefix("name:") {
            name = Some(clean(v)).filter(|s| !s.is_empty());
        } else if let Some(v) = line.strip_prefix("description:") {
            desc = Some(clean(v)).filter(|s| !s.is_empty());
        }
    }
    (name, desc)
}

fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push('…');
        out
    }
}

struct Skill {
    dir: String,
    name: String,
    description: String,
    files: Vec<String>,
    modified: u64,
}

fn modified_ms(p: &Path) -> u64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// File (đường dẫn tương đối với `root`, dùng `/`) trong một thư mục, đệ quy, sắp xếp.
fn files_under(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            files_under(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn skills(work: &Path) -> Vec<Skill> {
    let root = work.join(SKILLS);
    let mut out: Vec<Skill> = fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let dir = e.file_name().to_string_lossy().to_string();
            let path = e.path();
            let text = fs::read_to_string(path.join("SKILL.md")).unwrap_or_default();
            let (name, desc) = frontmatter(&text);
            let mut files = Vec::new();
            files_under(&path, &path, &mut files);
            files.sort();
            Skill {
                name: name.unwrap_or_else(|| dir.clone()),
                description: desc.unwrap_or_default(),
                modified: modified_ms(&path.join("SKILL.md")).max(modified_ms(&path)),
                dir,
                files,
            }
        })
        .collect();
    out.sort_by(|a, b| a.dir.to_lowercase().cmp(&b.dir.to_lowercase()));
    out
}

/// Phần "trí nhớ hiện có" nối vào cuối system prompt mỗi lượt.
pub fn prompt_block(work: &Path) -> String {
    let mut s = String::from("\n\n");
    s += &tr!(en: "## Current memory", vi: "## Trí nhớ hiện có", zh: "## 当前记忆", ja: "## 現在の記憶");
    s += "\n\n### knowledge\\index.md\n\n";
    let index = fs::read_to_string(work.join(KNOWLEDGE).join("index.md")).unwrap_or_default();
    if index.trim().is_empty() {
        s += &tr!(en: "(empty)", vi: "(trống)", zh: "(空)", ja: "(空)");
    } else {
        s += &cut(index.trim(), INDEX_MAX_CHARS);
    }
    s += "\n\n### Skills\n\n";
    let list = skills(work);
    if list.is_empty() {
        s += &tr!(en: "(none yet)", vi: "(chưa có)", zh: "(还没有)", ja: "(まだありません)");
    }
    for sk in list.iter().take(MAX_SKILLS) {
        let desc = cut(&sk.description.replace('\n', " "), DESC_MAX_CHARS);
        s += &format!(
            "- `skills\\{}\\SKILL.md` — **{}**: {}\n",
            sk.dir, sk.name, desc
        );
    }
    if list.len() > MAX_SKILLS {
        let n = list.len() - MAX_SKILLS;
        s += &tr!(en: "- …and {n} more (see `skills\\`)", vi: "- …và {n} skill khác (xem `skills\\`)", zh: "- …另外还有 {n} 个(见 `skills\\`)", ja: "- …ほか {n} 件(`skills\\` を参照)");
        s += "\n";
    }
    s
}

/// Mie vừa ghi vào đâu trong trí nhớ (đường dẫn tuyệt đối hoặc tương đối với thư mục làm việc).
#[derive(Debug, PartialEq)]
pub enum Touched {
    Knowledge,
    /// Tên thư mục skill.
    Skill(String),
}

pub fn touched(work: &Path, file_path: &str) -> Option<Touched> {
    let p = Path::new(file_path.trim().trim_start_matches(r"\\?\"));
    let full = if p.is_absolute() {
        p.to_path_buf()
    } else {
        work.join(p)
    };
    let lower = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    let full = lower(&full);
    let base = lower(work);
    let rest = full.strip_prefix(&base)?.strip_prefix('\\')?;
    if rest.contains("..") {
        return None;
    }
    let mut parts = rest.split('\\').filter(|s| !s.is_empty());
    match parts.next()? {
        KNOWLEDGE => Some(Touched::Knowledge),
        SKILLS => {
            let dir = parts.next()?;
            parts.next()?; // phải là file bên trong thư mục skill
            // Lấy lại đúng chữ hoa / thường từ đĩa nếu có.
            let real = fs::read_dir(work.join(SKILLS))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .find(|n| n.to_lowercase() == dir)
                .unwrap_or_else(|| dir.to_string());
            Some(Touched::Skill(real))
        }
        _ => None,
    }
}

/// Tên hiển thị của skill (theo frontmatter, không có thì tên thư mục).
pub fn skill_name(work: &Path, dir: &str) -> String {
    let text = fs::read_to_string(work.join(SKILLS).join(dir).join("SKILL.md")).unwrap_or_default();
    frontmatter(&text).0.unwrap_or_else(|| dir.to_string())
}

/// Đường dẫn tương đối người dùng chọn trong trang Kiến thức → đường dẫn thật, chỉ trong
/// `knowledge\` hoặc `skills\`.
fn resolve(work: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel = rel.trim().replace('\\', "/");
    let path = Path::new(&rel);
    let mut parts = Vec::new();
    for c in path.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_string_lossy().to_string()),
            _ => return Err("invalid path".into()),
        }
    }
    match parts.first().map(String::as_str) {
        Some(KNOWLEDGE) | Some(SKILLS) if parts.len() >= 2 => {}
        _ => return Err("path must be inside knowledge/ or skills/".into()),
    }
    Ok(parts.iter().fold(work.to_path_buf(), |p, s| p.join(s)))
}

fn changed(app: &AppHandle) {
    let _ = app.emit("memory-changed", ());
}

pub fn notify_changed(app: &AppHandle) {
    changed(app);
}

#[tauri::command]
pub fn memory_list(state: State<ChatState>) -> Value {
    let work = state.work_dir();
    let root = work.join(KNOWLEDGE);
    let mut files = Vec::new();
    files_under(&root, &root, &mut files);
    files.sort_by(|a, b| (a != "index.md").cmp(&(b != "index.md")).then(a.cmp(b)));
    let knowledge: Vec<Value> = files
        .iter()
        .map(|f| {
            let p = root.join(f);
            json!({
                "path": format!("{KNOWLEDGE}/{f}"),
                "name": f,
                "size": fs::metadata(&p).map(|m| m.len()).unwrap_or(0),
                "modified": modified_ms(&p),
            })
        })
        .collect();
    let skills: Vec<Value> = skills(work)
        .into_iter()
        .map(|s| {
            json!({
                "dir": s.dir,
                "name": s.name,
                "description": s.description,
                "files": s.files.iter().map(|f| format!("{SKILLS}/{}/{f}", s.dir)).collect::<Vec<_>>(),
                "modified": s.modified,
            })
        })
        .collect();
    json!({ "dir": work.to_string_lossy(), "knowledge": knowledge, "skills": skills })
}

#[tauri::command]
pub fn memory_read(state: State<ChatState>, path: String) -> Result<String, String> {
    let p = resolve(state.work_dir(), &path)?;
    let len = fs::metadata(&p).map_err(|e| e.to_string())?.len() as usize;
    if len > FILE_MAX_BYTES {
        return Err(
            tr!(en: "This file is too large to show here", vi: "File này lớn quá, không hiện ở đây được", zh: "文件太大,无法在这里显示", ja: "ファイルが大きすぎて表示できません"),
        );
    }
    let bytes = fs::read(&p).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|_| {
        tr!(en: "This file is not text", vi: "File này không phải dạng chữ", zh: "这不是文本文件", ja: "テキストファイルではありません")
    })
}

#[tauri::command]
pub fn memory_write(
    app: AppHandle,
    state: State<ChatState>,
    path: String,
    content: String,
) -> Result<(), String> {
    if content.len() > FILE_MAX_BYTES {
        return Err("content too large".into());
    }
    let p = resolve(state.work_dir(), &path)?;
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&p, content).map_err(|e| e.to_string())?;
    changed(&app);
    Ok(())
}

/// Xoá một file kiến thức, một file trong skill, hoặc cả thư mục skill (`skills/<tên>`).
#[tauri::command]
pub fn memory_delete(app: AppHandle, state: State<ChatState>, path: String) -> Result<(), String> {
    let p = resolve(state.work_dir(), &path)?;
    if p.is_dir() {
        let parts = path.replace('\\', "/");
        // Chỉ xoá nguyên thư mục ở đúng cấp `skills/<tên>`.
        if !(parts.starts_with("skills/") && parts.trim_end_matches('/').matches('/').count() == 1)
        {
            return Err("cannot delete this folder".into());
        }
        fs::remove_dir_all(&p).map_err(|e| e.to_string())?;
    } else {
        fs::remove_file(&p).map_err(|e| e.to_string())?;
    }
    changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_frontmatter() {
        let t = "---\nname: Báo cáo tháng\ndescription: \"Làm báo cáo từ doc.xlsx\"\n---\n# Body\n";
        assert_eq!(
            frontmatter(t),
            (
                Some("Báo cáo tháng".into()),
                Some("Làm báo cáo từ doc.xlsx".into())
            )
        );
        assert_eq!(frontmatter("# no frontmatter"), (None, None));
    }

    #[test]
    fn detects_memory_writes() {
        let work = Path::new(r"C:\Users\a\AppData\Roaming\com.miecat.app\claude");
        assert_eq!(
            touched(
                work,
                r"C:\Users\a\AppData\Roaming\com.miecat.app\claude\knowledge\me.md"
            ),
            Some(Touched::Knowledge)
        );
        assert_eq!(
            touched(
                work,
                r"c:/users/a/appdata/roaming/com.miecat.app/claude/skills/bao-cao/SKILL.md"
            ),
            Some(Touched::Skill("bao-cao".into()))
        );
        assert_eq!(
            touched(work, "skills/bao-cao/run.ps1"),
            Some(Touched::Skill("bao-cao".into()))
        );
        assert_eq!(touched(work, r"skills\bao-cao"), None);
        assert_eq!(touched(work, r"outputs\x.md"), None);
        assert_eq!(
            touched(
                work,
                r"C:\Users\a\AppData\Roaming\com.miecat.app\claude-evil\knowledge\x.md"
            ),
            None
        );
    }

    #[test]
    fn resolve_stays_inside_memory() {
        let work = Path::new(r"C:\w");
        assert!(resolve(work, "knowledge/me.md").is_ok());
        assert!(resolve(work, r"skills\a\SKILL.md").is_ok());
        assert!(resolve(work, "knowledge").is_err());
        assert!(resolve(work, "outputs/a.md").is_err());
        assert!(resolve(work, "knowledge/../CLAUDE.md").is_err());
        assert!(resolve(work, r"C:\x\knowledge\a.md").is_err());
    }
}
