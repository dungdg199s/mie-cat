//! Kho việc cần làm: giữ trong bộ nhớ, lưu ra `tasks.json` trong thư mục dữ liệu app,
//! và một luồng nền bắn nhắc nhở khi tới hạn.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::TimeZone;

use crate::tr;

pub fn reminder_title() -> String {
    tr!(en: "🐾 Mie reminds you", vi: "🐾 Mie nhắc bạn", zh: "🐾 Mie 提醒你", ja: "🐾 Mie からのお知らせ")
}
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: u64,
    pub text: String,
    /// Hạn nhắc, epoch milliseconds. `None` = việc không hẹn giờ.
    #[serde(default)]
    pub due: Option<i64>,
    #[serde(default)]
    pub done: bool,
    /// Đã nhắc cho hạn hiện tại chưa (hoãn lại sẽ đặt về false).
    #[serde(default)]
    pub notified: bool,
    pub created_at: i64,
    #[serde(default)]
    pub done_at: Option<i64>,
}

pub struct TodoStore {
    tasks: Mutex<Vec<Task>>,
    path: PathBuf,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl TodoStore {
    pub fn load(path: PathBuf) -> Self {
        let tasks = match fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
                // File hỏng: cất bản sao lưu thay vì ghi đè mất dữ liệu.
                let bak = path.with_extension(format!("json.bad-{}", now_ms()));
                eprintln!(
                    "[mie] tasks.json hỏng ({e}), sao lưu sang {}",
                    bak.display()
                );
                let _ = fs::copy(&path, &bak);
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        Self {
            tasks: Mutex::new(tasks),
            path,
        }
    }

    fn save(&self, tasks: &[Task]) {
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let json = match serde_json::to_string_pretty(tasks) {
            Ok(j) => j,
            Err(e) => return eprintln!("[mie] không serialize được tasks: {e}"),
        };
        // Ghi ra file tạm rồi đổi tên, để tắt app giữa chừng không làm hỏng file.
        let tmp = self.path.with_extension("json.tmp");
        if let Err(e) = fs::write(&tmp, json).and_then(|_| fs::rename(&tmp, &self.path)) {
            eprintln!("[mie] không lưu được {}: {e}", self.path.display());
        }
    }
}

/// Sửa danh sách, rồi lưu file và báo cho mọi cửa sổ.
fn mutate<R>(app: &AppHandle, f: impl FnOnce(&mut Vec<Task>) -> R) -> R {
    let store = app.state::<TodoStore>();
    let (result, snapshot) = {
        let mut tasks = store.tasks.lock().unwrap();
        let r = f(&mut tasks);
        (r, tasks.clone())
    };
    store.save(&snapshot);
    let _ = app.emit("tasks-changed", &snapshot);
    result
}

#[tauri::command]
pub fn list_tasks(store: State<TodoStore>) -> Vec<Task> {
    store.tasks.lock().unwrap().clone()
}

#[tauri::command]
pub fn add_task(app: AppHandle, text: String, due: Option<i64>) -> Result<Task, String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(
            tr!(en: "Task text is empty", vi: "Nội dung việc đang trống", zh: "任务内容为空", ja: "タスクの内容が空です"),
        );
    }
    Ok(mutate(&app, |tasks| {
        let task = Task {
            id: tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1,
            text,
            due,
            done: false,
            notified: false,
            created_at: now_ms(),
            done_at: None,
        };
        tasks.push(task.clone());
        task
    }))
    .inspect(|t| crate::cat_event(&app, "taskAdded", serde_json::json!({ "text": t.text })))
}

#[tauri::command]
pub fn set_task_done(app: AppHandle, id: u64, done: bool) {
    let finished = mutate(&app, |tasks| {
        tasks.iter_mut().find(|t| t.id == id).and_then(|t| {
            let newly = done && !t.done;
            t.done = done;
            t.done_at = done.then(now_ms);
            newly.then(|| t.text.clone())
        })
    });
    if let Some(text) = finished {
        crate::cat_event(&app, "taskDone", serde_json::json!({ "text": text }));
    }
}

#[tauri::command]
pub fn delete_task(app: AppHandle, id: u64) {
    mutate(&app, |tasks| tasks.retain(|t| t.id != id));
}

#[tauri::command]
pub fn snooze_task(app: AppHandle, id: u64, minutes: i64) {
    mutate(&app, |tasks| {
        if let Some(t) = tasks.iter_mut().find(|t| t.id == id) {
            t.due = Some(now_ms() + minutes * 60_000);
            t.notified = false;
            t.done = false;
            t.done_at = None;
        }
    });
}

#[tauri::command]
pub fn clear_done(app: AppHandle) {
    mutate(&app, |tasks| tasks.retain(|t| !t.done));
}

/// Mỗi 5 giây tìm việc tới hạn chưa nhắc: báo cho mèo (event `reminder`) và hiện thông báo Windows.
pub fn spawn_reminder_loop(app: AppHandle) {
    thread::spawn(move || {
        // Chờ giao diện mèo tải xong để không lỡ event của các việc đã quá hạn lúc mở máy.
        thread::sleep(Duration::from_secs(3));
        loop {
            let now = now_ms();
            let fired: Vec<Task> = {
                let store = app.state::<TodoStore>();
                let mut tasks = store.tasks.lock().unwrap();
                let mut fired = Vec::new();
                for t in tasks.iter_mut() {
                    if !t.done && !t.notified && t.due.is_some_and(|d| d <= now) {
                        t.notified = true;
                        fired.push(t.clone());
                    }
                }
                if !fired.is_empty() {
                    let snapshot = tasks.clone();
                    drop(tasks);
                    store.save(&snapshot);
                    let _ = app.emit("tasks-changed", &snapshot);
                }
                fired
            };
            for t in fired {
                let _ = app.emit_to(
                    "main",
                    "reminder",
                    serde_json::json!({ "kind": "task", "id": t.id, "text": t.text }),
                );
                let _ = app
                    .notification()
                    .builder()
                    .title(reminder_title())
                    .body(&t.text)
                    .show();
            }
            for e in crate::events::take_due(&app, now) {
                let t = &e.title;
                let text = if e.all_day {
                    tr!(en: "{t} today", vi: "{t} hôm nay", zh: "{t} 今天", ja: "{t} 今日")
                } else {
                    let hm = chrono::Local
                        .timestamp_millis_opt(e.start)
                        .single()
                        .map(|d| d.format("%H:%M").to_string())
                        .unwrap_or_default();
                    tr!(en: "{t} at {hm}", vi: "{t} lúc {hm}", zh: "{t} {hm}", ja: "{t} {hm}")
                };
                let _ = app.emit_to(
                    "main",
                    "reminder",
                    serde_json::json!({ "kind": "event", "id": e.id, "text": text }),
                );
                let _ = app.notification().builder().title(tr!(en: "📅 Coming up", vi: "📅 Sắp tới", zh: "📅 即将开始", ja: "📅 まもなく")).body(&text).show();
            }
            thread::sleep(Duration::from_secs(5));
        }
    });
}
