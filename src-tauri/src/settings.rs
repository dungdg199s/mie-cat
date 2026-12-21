//! Cài đặt của Mie (`settings.json`).

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::tr;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Phát âm thanh khi nhắc, khi xong việc, khi vuốt ve mèo.
    pub sound: bool,
    /// 0.0 – 1.0
    pub volume: f64,
    /// Nhắc đứng dậy vươn vai sau mỗi chừng này phút; 0 = tắt.
    pub break_min: u32,
    /// Mở Mie cùng Windows.
    pub autostart: bool,
    /// Ngôn ngữ giao diện + system prompt: "en" (mặc định), "vi", "zh", "ja".
    pub language: String,
    /// Kiểu mèo: "mie" (vẽ tay, mặc định) hoặc "classic" (Lottie).
    pub cat_skin: String,
    /// Hệ số phóng to / thu nhỏ con mèo (mọi skin): 1.0 = cỡ gốc 220x210.
    pub cat_scale: f32,
    /// id của addon theme đang dùng; rỗng = màu mặc định.
    pub theme: String,
    /// Chế độ dev cho người làm addon: sửa file trong thư mục addons thì addon tự nạp lại.
    pub addon_dev_mode: bool,
    /// Mie tạo trang tương tác (tool trang + đoạn prompt). Tắt → bỏ cả hai.
    pub pages_enabled: bool,
    /// Trang của Mie được dùng internet (fetch, ảnh, script https) và nhúng iframe tới web ngoài.
    pub pages_web: bool,
    /// Model viết trang từ `brief`: "haiku" (mặc định, nhanh, rẻ) hoặc "same" (model chat mặc định).
    pub page_model: String,
}

pub const CAT_SCALE_MIN: f32 = 0.6;
pub const CAT_SCALE_MAX: f32 = 1.6;

/// Giữ hệ số trong khoảng cho phép; giá trị hỏng (NaN, vô cực) thì về 1.0.
pub fn clamp_cat_scale(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(CAT_SCALE_MIN, CAT_SCALE_MAX)
    } else {
        1.0
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sound: true,
            volume: 0.7,
            break_min: 45,
            autostart: false,
            language: "en".into(),
            cat_skin: "mie".into(),
            cat_scale: 1.0,
            theme: String::new(),
            addon_dev_mode: false,
            pages_enabled: true,
            pages_web: true,
            page_model: "haiku".into(),
        }
    }
}

pub struct SettingsStore {
    data: Mutex<Settings>,
    path: PathBuf,
}

impl SettingsStore {
    pub fn load(path: PathBuf) -> Self {
        let mut data: Settings = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        data.language = crate::i18n::normalize(&data.language).into();
        crate::i18n::set(&data.language);
        data.cat_scale = clamp_cat_scale(data.cat_scale);
        Self {
            data: Mutex::new(data),
            path,
        }
    }

    pub fn get(&self) -> Settings {
        self.data.lock().unwrap().clone()
    }
}

#[tauri::command]
pub fn get_settings(store: State<SettingsStore>) -> Settings {
    store.get()
}

#[tauri::command]
pub fn set_settings(
    app: AppHandle,
    store: State<SettingsStore>,
    settings: Settings,
) -> Result<Settings, String> {
    let mut s = settings;
    s.volume = s.volume.clamp(0.0, 1.0);
    s.language = crate::i18n::normalize(&s.language).into();
    // "mie", "classic" hoặc id của một skin plugin (chữ thường, số, - _).
    let id_ok = !s.cat_skin.is_empty()
        && s.cat_skin.len() <= 40
        && s.cat_skin
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !id_ok {
        s.cat_skin = "mie".into();
    }
    s.cat_scale = clamp_cat_scale(s.cat_scale);
    if !s.theme.is_empty() && !crate::addons::manifest::valid_id(&s.theme) {
        s.theme.clear();
    }
    let old = store.get();
    let dev_changed = old.addon_dev_mode != s.addon_dev_mode;
    let lang_changed = old.language != s.language;
    let scale_changed = old.cat_scale != s.cat_scale;
    // Tự khởi động: đăng ký / gỡ với Windows.
    let launcher = app.autolaunch();
    let result = if s.autostart {
        launcher.enable()
    } else {
        launcher.disable()
    };
    if let Err(e) = result {
        // Gỡ khi chưa từng đăng ký có thể báo lỗi: bỏ qua trường hợp đó.
        if s.autostart {
            return Err(
                tr!(en: "Could not enable start with Windows: {e}", vi: "Không bật được tự khởi động: {e}", zh: "无法开启开机启动:{e}", ja: "Windows 起動時の自動起動を有効にできません:{e}"),
            );
        }
    }
    *store.data.lock().unwrap() = s.clone();
    if let Some(dir) = store.path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    fs::write(&store.path, serde_json::to_string_pretty(&s).unwrap_or_default())
        .map_err(|e| tr!(en: "Could not save settings: {e}", vi: "Không lưu được cài đặt: {e}", zh: "无法保存设置:{e}", ja: "設定を保存できません:{e}"))?;
    if lang_changed {
        crate::i18n::set(&s.language);
        crate::rebuild_tray_menu(&app);
    }
    if scale_changed {
        crate::apply_cat_scale(&app, s.cat_scale);
    }
    if dev_changed {
        crate::addons::watch::set(&app, s.addon_dev_mode);
    }
    let _ = app.emit("settings-changed", &s);
    Ok(s)
}

/// Đồng bộ trạng thái tự khởi động thật của Windows vào cài đặt lúc mở app.
pub fn sync_autostart(app: &AppHandle) {
    let enabled = app.autolaunch().is_enabled().unwrap_or(false);
    let store = app.state::<SettingsStore>();
    store.data.lock().unwrap().autostart = enabled;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cat_scale_is_clamped() {
        assert_eq!(clamp_cat_scale(1.0), 1.0);
        assert_eq!(clamp_cat_scale(0.1), CAT_SCALE_MIN);
        assert_eq!(clamp_cat_scale(9.0), CAT_SCALE_MAX);
        assert_eq!(clamp_cat_scale(f32::NAN), 1.0);
        assert_eq!(clamp_cat_scale(f32::INFINITY), 1.0);
    }

    #[test]
    fn old_settings_file_gets_default_scale() {
        let s: Settings = serde_json::from_str(r#"{"sound":false,"catSkin":"classic"}"#).unwrap();
        assert_eq!(s.cat_scale, 1.0);
        assert_eq!(s.cat_skin, "classic");
    }
}
