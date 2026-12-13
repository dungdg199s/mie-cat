//! Chế độ dev: theo dõi thư mục `addons\`, file đổi thì báo các cửa sổ (`addons-changed`, `dev: true`)
//! để addon đang chạy tự nạp lại.

use std::sync::Mutex;
use std::time::Duration;

use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{Debouncer, new_debouncer};
use tauri::{AppHandle, Manager};

use super::manifest::valid_id;

#[derive(Default)]
pub struct Watcher(Mutex<Option<Debouncer<RecommendedWatcher>>>);

/// Bật / tắt theo dõi.
pub fn set(app: &AppHandle, on: bool) {
    let state = app.state::<Watcher>();
    let mut slot = state.0.lock().unwrap();
    *slot = None;
    if !on {
        return;
    }
    let Some(dir) = super::addons_dir(app) else {
        return;
    };
    let handle = app.clone();
    let root = dir.clone();
    let deb = new_debouncer(
        Duration::from_millis(400),
        move |res: notify_debouncer_mini::DebounceEventResult| {
            let events = match res {
                Ok(notify_debouncer_mini::DebouncedEventBatch::Events(ev)) => ev,
                // Mất sự kiện: coi như mọi addon đều có thể đã đổi.
                Ok(_) => {
                    super::notify_changed(&handle, vec![], true);
                    return;
                }
                Err(_) => return,
            };
            let mut ids: Vec<String> = Vec::new();
            for e in events {
                let Ok(rel) = e.path.strip_prefix(&root) else {
                    continue;
                };
                let Some(first) = rel.components().next() else {
                    continue;
                };
                let id = first.as_os_str().to_string_lossy().to_string();
                // Chỉ file bên trong thư mục addon (bỏ README, thư mục tạm khi cài).
                if valid_id(&id) && rel.components().count() > 1 && !ids.contains(&id) {
                    ids.push(id);
                }
            }
            if !ids.is_empty() {
                super::notify_changed(&handle, ids, true);
            }
        },
    );
    match deb {
        Ok(mut d) => {
            if let Err(e) = d.watcher().watch(&dir, RecursiveMode::Recursive) {
                eprintln!("[mie] addon watcher: {e}");
                return;
            }
            *slot = Some(d);
        }
        Err(e) => eprintln!("[mie] addon watcher: {e}"),
    }
}
