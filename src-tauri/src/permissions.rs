//! Quyền của Mie khi chat (Claude Code chạy với `--permission-prompt-tool mcp__mie__approve`).
//!
//! Trong thư mục làm việc (`claude\`) Mie đọc / ghi tự do (`acceptEdits`), nên chỉ những việc Claude Code
//! muốn xin phép mới tới đây:
//! - Đọc trong thư mục app (tasks.json, addon...): cho luôn, chỉ đọc.
//! - Đọc chỗ khác trên máy: thẻ duyệt. Đã duyệt thì cả thư mục / file đó được đọc tiếp tới hết phiên.
//! - Ghi ra ngoài thư mục làm việc: từ chối. Dữ liệu của app phải sửa qua tool `mie`. Riêng file addon tạo
//!   trong Mie: chế độ dev + thẻ duyệt mỗi lần ghi (`addon_dev::write_decision`).
//! - PowerShell (luật `ask` trong `--settings` nên lệnh nào cũng tới đây): thẻ duyệt, ghi rõ lệnh.
//! - Tool khác: thẻ duyệt.
//!
//! Trả về đúng dạng Claude Code chờ: `{"behavior":"allow","updatedInput":{...}}` hoặc
//! `{"behavior":"deny","message":"..."}`.

use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::{approval, tr};

pub const TOOL: &str = "approve";

/// Đường dẫn đã được người dùng cho đọc trong phiên chat này (đã chuẩn hoá).
static READ_GRANTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Phiên mới: quên các quyền đọc đã cho.
pub fn reset() {
    READ_GRANTS.lock().unwrap().clear();
}

pub fn definition() -> Value {
    json!({
        "name": TOOL,
        "description": "Internal: Claude Code asks Mie's user for permission. Never call this yourself.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "tool_name": { "type": "string" },
                "input": { "type": "object" },
                "tool_use_id": { "type": "string" }
            },
            "required": ["tool_name", "input"]
        }
    })
}

/// Chuẩn hoá đường dẫn để so sánh: tuyệt đối, bỏ `.` / `..`, `\`, chữ thường, bỏ tiền tố `\\?\`.
fn norm(base: &Path, p: &str) -> String {
    let p = p.trim().trim_start_matches(r"\\?\");
    let path = Path::new(p);
    let full: PathBuf = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    let mut out = PathBuf::new();
    for c in full.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// `path` nằm trong (hoặc chính là) `root`. Cả hai đã chuẩn hoá.
fn inside(path: &str, root: &str) -> bool {
    path == root || path.starts_with(&format!("{root}\\"))
}

fn allow(input: &Value) -> Value {
    json!({ "behavior": "allow", "updatedInput": input })
}

fn deny(message: String) -> Value {
    json!({ "behavior": "deny", "message": message })
}

fn refused() -> Value {
    deny(
        tr!(en: "The user did not allow this. Do not try another way around it; ask what they want instead.", vi: "Người dùng không cho phép. Đừng tìm cách khác để lách; hỏi họ muốn làm gì.", zh: "用户不允许。不要换别的办法绕过;问问他们想怎么做。", ja: "ユーザーが許可しませんでした。別の方法で回避せず、どうしたいか尋ねてください。"),
    )
}

/// Mie được đọc `raw` không (tuyệt đối, hoặc tương đối với thư mục làm việc): trong thư mục app
/// hay chỗ đã duyệt thì được luôn; chỗ khác thì hiện thẻ duyệt, đồng ý thì nhớ tới hết phiên.
pub fn may_read(app: &AppHandle, tool: &str, raw: &str) -> bool {
    let Ok(app_dir) = app.path().app_data_dir() else {
        return false;
    };
    let work = app_dir.join("claude");
    let app_root = norm(&app_dir, "");
    let path = norm(&work, if raw.is_empty() { "." } else { raw });
    if inside(&path, &app_root) || READ_GRANTS.lock().unwrap().iter().any(|g| inside(&path, g)) {
        return true;
    }
    let shown = if raw.is_empty() {
        path.clone()
    } else {
        raw.to_string()
    };
    let title = tr!(en: "Mie wants to read files outside its folder", vi: "Mie muốn đọc file ngoài thư mục của Mie", zh: "Mie 想读取其文件夹以外的文件", ja: "Mie がフォルダー外のファイルを読みたがっています");
    let detail = tr!(en: "Mie can only read here; it cannot change these files.", vi: "Mie chỉ đọc, không sửa được file ở đây.", zh: "Mie 只能读取,不能修改这里的文件。", ja: "読むだけで、ここのファイルは変更できません。");
    if approval::ask(app, tool, &title, &shown, &detail) {
        READ_GRANTS.lock().unwrap().push(path);
        true
    } else {
        false
    }
}

/// Lời từ chối gửi lại cho Mie khi người dùng không cho.
pub fn refused_message() -> String {
    refused()["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// Quyết định cho một lời xin phép của Claude Code.
pub fn decide(app: &AppHandle, args: &Value) -> Value {
    let tool = args
        .get("tool_name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let input = args.get("input").cloned().unwrap_or(json!({}));
    let Ok(app_dir) = app.path().app_data_dir() else {
        return deny("Mie cannot find its data folder".into());
    };
    let work = app_dir.join("claude");
    let str_of = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or_default();

    match tool {
        "Read" | "Glob" | "Grep" | "LS" => {
            let raw = match tool {
                "Read" => str_of("file_path"),
                _ => str_of("path"),
            };
            if may_read(app, tool, raw) {
                allow(&input)
            } else {
                refused()
            }
        }
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => {
            if let Some(r) =
                crate::addon_dev::write_decision(app, tool, str_of("file_path"), &input)
            {
                return match r {
                    Ok(()) => allow(&input),
                    Err(m) => deny(m),
                };
            }
            let dir = work.to_string_lossy();
            deny(
                tr!(en: "Mie can only write inside its own folder ({dir}). Save results to outputs\\ there. Change tasks, events, schedules and add-ons with the mie tools, never by editing their files.", vi: "Mie chỉ được ghi trong thư mục của mình ({dir}). Lưu kết quả vào outputs\\ trong đó. Việc, sự kiện, lịch chạy và addon thì sửa bằng tool mie, không sửa file của chúng.", zh: "Mie 只能在自己的文件夹({dir})里写入。结果请保存到其中的 outputs\\。任务、事件、计划和扩展要用 mie 工具修改,不要直接改它们的文件。", ja: "Mie は自分のフォルダー({dir})の中にしか書き込めません。結果はその中の outputs\\ に保存してください。タスク・予定・スケジュール・アドオンは mie のツールで変更し、ファイルを直接編集しないでください。"),
            )
        }
        "PowerShell" | "Bash" => {
            let command = str_of("command");
            let reason = str_of("description");
            let title = if tool == "Bash" {
                tr!(en: "Mie wants to run a command", vi: "Mie muốn chạy lệnh", zh: "Mie 想运行命令", ja: "Mie がコマンドを実行したがっています")
            } else {
                tr!(en: "Mie wants to run PowerShell", vi: "Mie muốn chạy PowerShell", zh: "Mie 想运行 PowerShell", ja: "Mie が PowerShell を実行したがっています")
            };
            if approval::ask(app, tool, &title, command, reason) {
                allow(&input)
            } else {
                refused()
            }
        }
        _ if tool.starts_with("mcp__mie__") || tool == "WebFetch" || tool == "WebSearch" => {
            allow(&input)
        }
        _ => {
            let title = tr!(en: "Mie wants to use {tool}", vi: "Mie muốn dùng {tool}", zh: "Mie 想使用 {tool}", ja: "Mie が {tool} を使いたがっています");
            let shown: String = input.to_string().chars().take(600).collect();
            if approval::ask(app, tool, &title, &shown, "") {
                allow(&input)
            } else {
                refused()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_normalised() {
        let base = Path::new(r"C:\Users\me\AppData\Roaming\com.miecat.app\claude");
        let root = norm(base, "..");
        assert_eq!(root, r"c:\users\me\appdata\roaming\com.miecat.app");
        assert!(inside(&norm(base, r"..\tasks.json"), &root));
        assert!(inside(&norm(base, "temp/a.ps1"), &root));
        assert!(inside(
            &norm(base, r"\\?\C:\Users\me\AppData\Roaming\com.miecat.app"),
            &root
        ));
        // `..` không lách ra ngoài được.
        assert!(!inside(
            &norm(base, r"..\..\..\..\..\Windows\win.ini"),
            &root
        ));
        assert!(!inside(
            &norm(base, r"C:\Users\me\AppData\Roaming\com.miecat.app-evil\x"),
            &root
        ));
        assert!(!inside(&norm(base, r"D:\data\doc.xlsx"), &root));
    }
}
