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
    let lang_changed = store.get().language != s.language;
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
    let _ = app.emit("settings-changed", &s);
    Ok(s)
}

/// Đồng bộ trạng thái tự khởi động thật của Windows vào cài đặt lúc mở app.
pub fn sync_autostart(app: &AppHandle) {
    let enabled = app.autolaunch().is_enabled().unwrap_or(false);
    let store = app.state::<SettingsStore>();
    store.data.lock().unwrap().autostart = enabled;
}
