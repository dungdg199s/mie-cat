//! Dữ liệu của addon, tách khỏi thư mục cài đặt để cập nhật / cài lại không mất:
//!
//! - `addon-data\<id>\storage.json`  dữ liệu addon tự ghi (`this.storage`)
//! - `addon-data\<id>\settings.json` cài đặt người dùng chỉnh (theo `settings` trong manifest)
//! - `addons.json`                   trạng thái: addon bị tắt, quyền đã cấp

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::manifest::SettingDef;

/// Dung lượng tối đa của `storage.json` một addon.
pub const MAX_STORAGE_BYTES: usize = 5 * 1024 * 1024;
/// Một giá trị tối đa (JSON).
pub const MAX_VALUE_BYTES: usize = 1024 * 1024;
const MAX_KEY_LEN: usize = 200;

/// Thay đổi cần báo các cửa sổ: (khoá, giá trị mới); khoá `None` = đã xoá hết.
pub type Change = (Option<String>, Value);

/// Một khoá chung cho mọi lần đọc / ghi file dữ liệu addon (ít ghi, không cần khoá từng addon).
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    /// Addon bị người dùng tắt.
    pub disabled: BTreeSet<String>,
    /// Quyền đã được người dùng đồng ý, theo id.
    pub granted: BTreeMap<String, BTreeSet<String>>,
    /// Các bản gadget đang mở (khôi phục khi mở lại app), theo thứ tự tạo.
    pub gadgets: Vec<GadgetRef>,
    /// Addon tạo trong Mie (nút "Tạo addon mới" hoặc Mie tạo): Mie được sửa (chế độ dev + thẻ duyệt).
    /// Addon cài từ zip / addon mẫu không có ở đây.
    pub own: BTreeSet<String>,
}

/// Một bản gadget: addon `id`, số thứ tự `n` (dữ liệu ở `addon-data\<id>\instances\<n>\`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GadgetRef {
    pub id: String,
    pub n: u32,
}

/// Ghi file an toàn: ghi ra file tạm rồi đổi tên.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

pub fn load_state(path: &Path) -> State {
    let _g = LOCK.lock().unwrap();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Đọc - sửa - ghi `addons.json`.
pub fn update_state(path: &Path, f: impl FnOnce(&mut State)) -> Result<State, String> {
    let _g = LOCK.lock().unwrap();
    let mut s: State = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    f(&mut s);
    let text = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    write_atomic(path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(s)
}

fn read_map(path: &Path) -> Map<String, Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_map(path: &Path, m: &Map<String, Value>) -> Result<(), String> {
    let text = serde_json::to_string(m).map_err(|e| e.to_string())?;
    write_atomic(path, text.as_bytes()).map_err(|e| e.to_string())
}

fn check_key(key: &str) -> Result<(), String> {
    if key.is_empty() || key.len() > MAX_KEY_LEN {
        return Err(format!("storage key must be 1-{MAX_KEY_LEN} characters"));
    }
    Ok(())
}

/// Thao tác storage. Trả về kết quả và (khoá, giá trị mới) nếu dữ liệu đổi, để báo các cửa sổ khác.
pub fn storage_op(
    dir: &Path,
    op: &str,
    key: Option<&str>,
    value: Option<Value>,
) -> Result<(Value, Option<Change>), String> {
    let path = dir.join("storage.json");
    let _g = LOCK.lock().unwrap();
    let mut m = read_map(&path);
    match op {
        "get" => {
            let key = key.ok_or("missing key")?;
            Ok((m.get(key).cloned().unwrap_or(Value::Null), None))
        }
        "keys" => Ok((
            Value::Array(m.keys().cloned().map(Value::String).collect()),
            None,
        )),
        "set" => {
            let key = key.ok_or("missing key")?;
            check_key(key)?;
            let value = value.unwrap_or(Value::Null);
            let size = serde_json::to_vec(&value).map_err(|e| e.to_string())?.len();
            if size > MAX_VALUE_BYTES {
                return Err(format!(
                    "value too large ({size} bytes, max {MAX_VALUE_BYTES})"
                ));
            }
            m.insert(key.to_string(), value.clone());
            let total = serde_json::to_vec(&m).map_err(|e| e.to_string())?.len();
            if total > MAX_STORAGE_BYTES {
                return Err(format!("storage full (max {} MB)", MAX_STORAGE_BYTES >> 20));
            }
            write_map(&path, &m)?;
            Ok((Value::Null, Some((Some(key.to_string()), value))))
        }
        "remove" => {
            let key = key.ok_or("missing key")?;
            if m.remove(key).is_some() {
                write_map(&path, &m)?;
                return Ok((Value::Null, Some((Some(key.to_string()), Value::Null))));
            }
            Ok((Value::Null, None))
        }
        "clear" => {
            if m.is_empty() {
                return Ok((Value::Null, None));
            }
            m.clear();
            write_map(&path, &m)?;
            Ok((Value::Null, Some((None, Value::Null))))
        }
        _ => Err(format!("unknown storage operation \"{op}\"")),
    }
}

/// Cài đặt hiện tại = mặc định trong manifest + giá trị người dùng đã lưu (còn hợp lệ).
pub fn settings_get(dir: &Path, defs: &[SettingDef]) -> Map<String, Value> {
    let saved = {
        let _g = LOCK.lock().unwrap();
        read_map(&dir.join("settings.json"))
    };
    defs.iter()
        .map(|d| {
            let v = saved
                .get(&d.key)
                .and_then(|v| d.coerce(v))
                .unwrap_or_else(|| d.default_value());
            (d.key.clone(), v)
        })
        .collect()
}

/// Lưu cài đặt: chỉ giữ khoá có trong manifest, giá trị sai kiểu thì về mặc định.
pub fn settings_set(
    dir: &Path,
    defs: &[SettingDef],
    values: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let clean: Map<String, Value> = defs
        .iter()
        .map(|d| {
            let v = values
                .get(&d.key)
                .and_then(|v| d.coerce(v))
                .unwrap_or_else(|| d.default_value());
            (d.key.clone(), v)
        })
        .collect();
    let _g = LOCK.lock().unwrap();
    write_map(&dir.join("settings.json"), &clean)?;
    Ok(clean)
}

/// Tổng dung lượng thư mục dữ liệu (byte).
pub fn dir_size(dir: &Path) -> u64 {
    fn walk(p: &Path) -> u64 {
        fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| match e.metadata() {
                Ok(m) if m.is_dir() => walk(&e.path()),
                Ok(m) => m.len(),
                Err(_) => 0,
            })
            .sum()
    }
    walk(dir)
}

pub fn data_dir(root: &Path, id: &str) -> PathBuf {
    root.join(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mie-addon-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn storage_roundtrip_and_limits() {
        let d = tmp("storage");
        let (_, ch) = storage_op(&d, "set", Some("best"), Some(serde_json::json!(2048))).unwrap();
        assert_eq!(ch, Some((Some("best".into()), serde_json::json!(2048))));
        let (v, _) = storage_op(&d, "get", Some("best"), None).unwrap();
        assert_eq!(v, serde_json::json!(2048));
        let (k, _) = storage_op(&d, "keys", None, None).unwrap();
        assert_eq!(k, serde_json::json!(["best"]));
        assert!(storage_op(&d, "set", Some(""), Some(Value::Null)).is_err());
        let big = Value::String("x".repeat(MAX_VALUE_BYTES + 1));
        assert!(storage_op(&d, "set", Some("big"), Some(big)).is_err());
        storage_op(&d, "clear", None, None).unwrap();
        let (v, _) = storage_op(&d, "get", Some("best"), None).unwrap();
        assert_eq!(v, Value::Null);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn settings_keep_only_valid_values() {
        let d = tmp("settings");
        let defs: Vec<SettingDef> = serde_json::from_str(
            r#"[{"key":"h24","type":"boolean","default":true},{"key":"n","type":"number","max":3}]"#,
        )
        .unwrap();
        let mut input = Map::new();
        input.insert("h24".into(), Value::String("yes".into()));
        input.insert("n".into(), serde_json::json!(10));
        input.insert("evil".into(), Value::Bool(true));
        let saved = settings_set(&d, &defs, &input).unwrap();
        assert_eq!(saved.get("h24"), Some(&Value::Bool(true)));
        assert_eq!(saved.get("n"), Some(&serde_json::json!(3.0)));
        assert!(!saved.contains_key("evil"));
        assert_eq!(settings_get(&d, &defs), saved);
        let _ = fs::remove_dir_all(&d);
    }
}
