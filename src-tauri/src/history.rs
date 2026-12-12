//! Nhật ký những gì Mie đã làm (tạo việc, mở web, mở VS Code, hỏi Claude...).
//! Lưu ở `history.json` để launcher tìm lại được.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::todo::now_ms;

/// Giữ tối đa chừng này dòng, cũ nhất bị bỏ.
const MAX_ENTRIES: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub id: u64,
    pub at: i64,
    /// Tên công cụ: create_task, open_url, open_in_vscode, chat, ...
    pub tool: String,
    /// Câu mô tả ngắn để hiện và tìm kiếm.
    pub title: String,
    /// Tham số để "Làm lại" (url, đường dẫn...).
    #[serde(default)]
    pub target: Option<String>,
    /// Ai làm: "user" (bấm trong launcher) hay "claude" (qua công cụ MCP).
    #[serde(default)]
    pub by: String,
}

pub struct HistoryStore {
    items: Mutex<Vec<Action>>,
    path: PathBuf,
}

impl HistoryStore {
    pub fn load(path: PathBuf) -> Self {
        let items = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            items: Mutex::new(items),
            path,
        }
    }

    fn save(&self, items: &[Action]) {
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(items) {
            let tmp = self.path.with_extension("json.tmp");
            if fs::write(&tmp, json)
                .and_then(|_| fs::rename(&tmp, &self.path))
                .is_err()
            {
                eprintln!("[mie] không lưu được {}", self.path.display());
            }
        }
    }
}

/// Ghi một dòng vào nhật ký và báo cho các cửa sổ.
pub fn record(app: &AppHandle, tool: &str, title: String, target: Option<String>, by: &str) {
    let store = app.state::<HistoryStore>();
    let snapshot = {
        let mut items = store.items.lock().unwrap();
        let id = items.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        items.push(Action {
            id,
            at: now_ms(),
            tool: tool.into(),
            title,
            target,
            by: by.into(),
        });
        let overflow = items.len().saturating_sub(MAX_ENTRIES);
        items.drain(..overflow);
        items.clone()
    };
    store.save(&snapshot);
    let _ = app.emit("history-changed", &snapshot);
}

#[tauri::command]
pub fn list_history(store: State<HistoryStore>) -> Vec<Action> {
    store.items.lock().unwrap().clone()
}
