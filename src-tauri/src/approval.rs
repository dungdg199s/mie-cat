//! Thẻ duyệt: Claude muốn chạy lệnh trên máy (ngay hoặc theo lịch) thì lời gọi công cụ
//! đứng chờ ở đây cho tới khi người dùng bấm Cho phép / Không trong launcher.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

use crate::tr;

/// Không ai trả lời trong chừng này thì coi như từ chối.
const TIMEOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
pub struct Approvals {
    next: AtomicU64,
    pending: Mutex<HashMap<u64, Sender<bool>>>,
}

/// Hỏi người dùng; chặn luồng hiện tại tới khi có câu trả lời. `true` = cho phép.
pub fn ask(app: &AppHandle, tool: &str, title: &str, command: &str, detail: &str) -> bool {
    ask_from(app, tool, title, command, detail, None)
}

/// Như `ask`, kèm tên app bên ngoài đang xin (MCP công khai) để hiện trên thẻ.
pub fn ask_from(
    app: &AppHandle,
    tool: &str,
    title: &str,
    command: &str,
    detail: &str,
    client: Option<&str>,
) -> bool {
    let state = app.state::<Approvals>();
    let id = state.next.fetch_add(1, Ordering::SeqCst) + 1;
    let (tx, rx) = channel();
    state.pending.lock().unwrap().insert(id, tx);

    let _ = app.emit_to(
        "launcher",
        "approval",
        json!({ "id": id, "tool": tool, "title": title, "command": command, "detail": detail, "client": client }),
    );
    // Launcher đang ẩn thì báo thêm qua thông báo Windows.
    let launcher_visible = app
        .get_webview_window("launcher")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    if !launcher_visible {
        let _ = app
            .notification()
            .builder()
            .title(tr!(en: "🐾 Mie needs your approval", vi: "🐾 Mie cần bạn duyệt", zh: "🐾 Mie 需要你批准", ja: "🐾 Mie が承認を求めています"))
            .body(tr!(en: "{title}\nOpen Mie (Ctrl+Shift+Space) to review.", vi: "{title}\nMở Mie (Ctrl+Shift+Space) để duyệt.", zh: "{title}\n打开 Mie(Ctrl+Shift+Space)进行审核。", ja: "{title}\nMie を開いて(Ctrl+Shift+Space)確認してください。"))
            .show();
    }

    let allowed = rx.recv_timeout(TIMEOUT).unwrap_or(false);
    state.pending.lock().unwrap().remove(&id);
    let _ = app.emit_to(
        "launcher",
        "approval-done",
        json!({ "id": id, "allowed": allowed }),
    );
    allowed
}

fn expired() -> String {
    tr!(en: "This request has expired", vi: "Yêu cầu đã hết hạn", zh: "该请求已过期", ja: "このリクエストは期限切れです")
}

#[tauri::command]
pub fn resolve_approval(state: State<Approvals>, id: u64, allow: bool) -> Result<(), String> {
    match state.pending.lock().unwrap().get(&id) {
        Some(tx) => tx.send(allow).map_err(|_| expired()),
        None => Err(expired()),
    }
}
