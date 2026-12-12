//! Kho JSON dùng chung: giữ danh sách trong bộ nhớ, ghi ra file kiểu "ghi tạm rồi đổi tên"
//! để tắt app giữa chừng không làm hỏng file. File hỏng thì cất bản sao lưu chứ không ghi đè.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::todo::now_ms;

pub struct JsonStore<T> {
    items: Mutex<Vec<T>>,
    path: PathBuf,
}

impl<T: Serialize + DeserializeOwned + Clone> JsonStore<T> {
    pub fn load(path: PathBuf) -> Self {
        let items = match fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
                let bak = path.with_extension(format!("json.bad-{}", now_ms()));
                eprintln!(
                    "[mie] {} hỏng ({e}), sao lưu sang {}",
                    path.display(),
                    bak.display()
                );
                let _ = fs::copy(&path, &bak);
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        Self {
            items: Mutex::new(items),
            path,
        }
    }

    pub fn snapshot(&self) -> Vec<T> {
        self.items.lock().unwrap().clone()
    }

    /// Sửa danh sách rồi lưu file. Trả về kết quả của `f` và bản chụp sau khi sửa.
    pub fn mutate<R>(&self, f: impl FnOnce(&mut Vec<T>) -> R) -> (R, Vec<T>) {
        let (r, snapshot) = {
            let mut items = self.items.lock().unwrap();
            let r = f(&mut items);
            (r, items.clone())
        };
        self.save(&snapshot);
        (r, snapshot)
    }

    fn save(&self, items: &[T]) {
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let Ok(json) = serde_json::to_string_pretty(items) else {
            return;
        };
        let tmp = self.path.with_extension("json.tmp");
        if let Err(e) = fs::write(&tmp, json).and_then(|_| fs::rename(&tmp, &self.path)) {
            eprintln!("[mie] không lưu được {}: {e}", self.path.display());
        }
    }
}

/// id kế tiếp = lớn nhất + 1
pub fn next_id<T>(items: &[T], id: impl Fn(&T) -> u64) -> u64 {
    items.iter().map(id).max().unwrap_or(0) + 1
}
