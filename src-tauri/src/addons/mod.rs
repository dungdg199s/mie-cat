//! Addon (manifest v2): skin, gadget, app, theme.
//!
//! Mỗi addon là một thư mục `%APPDATA%\com.miecat.app\addons\<id>\` gồm `manifest.json` và các file
//! tuỳ ý (module JS, CSS, JSON, ảnh, âm thanh, font). Addon chạy code (skin / gadget / app) export một
//! class kế thừa từ SDK (`addon-sdk/mie-sdk.js`) và chạy trong iframe sandbox (xem `protocol.rs`).
//! Theme chỉ là một file CSS khai báo biến màu (xem `theme.rs`).
//!
//! Dữ liệu và trạng thái của addon nằm ngoài thư mục cài đặt (xem `data.rs`). Thư mục cũ
//! `cats\` (skin v1) được chép sang `addons\` một lần và vẫn được đọc nếu thiếu.
//!
//! Manifest v1 (không có `manifestVersion`) vẫn là skin như trước; trang Addons đề nghị
//! chuyển sang v2 (`addon_migrate`), có sao lưu và hoàn tác.

pub mod data;
pub mod gadget;
pub mod install;
pub mod manifest;
pub mod protocol;
pub mod sysapi;
pub mod theme;
pub mod watch;
pub mod window;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, Manager, State};

use manifest::{AddonType, Manifest, SettingDef, needs_grant, valid_id};

pub use protocol::{SCHEME, handle as handle_protocol};

const SKINS_README: &str = include_str!("../../../docs/addons.md");
const SDK_DTS: &str = include_str!("../../addon-sdk/mie-sdk.d.ts");

/// File mẫu ghi vào thư mục addons (đường dẫn tương đối, nội dung).
const EXAMPLES: [(&str, &[u8]); 24] = [
    ("README.md", SKINS_README.as_bytes()),
    ("mie-sdk.d.ts", SDK_DTS.as_bytes()),
    (
        "ginger/manifest.json",
        include_bytes!("../../addon-sdk/examples/ginger/manifest.json"),
    ),
    (
        "ginger/cat.js",
        include_bytes!("../../addon-sdk/examples/ginger/cat.js"),
    ),
    (
        "mochi/manifest.json",
        include_bytes!("../../addon-sdk/examples/mochi/manifest.json"),
    ),
    (
        "mochi/cat.js",
        include_bytes!("../../addon-sdk/examples/mochi/cat.js"),
    ),
    (
        "mochi/sounds/sparkle.wav",
        include_bytes!("../../addon-sdk/examples/mochi/sounds/sparkle.wav"),
    ),
    (
        "mochi/sounds/pop.wav",
        include_bytes!("../../addon-sdk/examples/mochi/sounds/pop.wav"),
    ),
    (
        "mochi/sounds/boing.wav",
        include_bytes!("../../addon-sdk/examples/mochi/sounds/boing.wav"),
    ),
    (
        "mochi/sounds/purr.wav",
        include_bytes!("../../addon-sdk/examples/mochi/sounds/purr.wav"),
    ),
    (
        "game-2048/manifest.json",
        include_bytes!("../../addon-sdk/examples/game-2048/manifest.json"),
    ),
    (
        "game-2048/index.js",
        include_bytes!("../../addon-sdk/examples/game-2048/index.js"),
    ),
    (
        "game-2048/game.css",
        include_bytes!("../../addon-sdk/examples/game-2048/game.css"),
    ),
    (
        "game-2048/icon.svg",
        include_bytes!("../../addon-sdk/examples/game-2048/icon.svg"),
    ),
    (
        "theme-forest/manifest.json",
        include_bytes!("../../addon-sdk/examples/theme-forest/manifest.json"),
    ),
    (
        "theme-forest/theme.css",
        include_bytes!("../../addon-sdk/examples/theme-forest/theme.css"),
    ),
    (
        "theme-night/manifest.json",
        include_bytes!("../../addon-sdk/examples/theme-night/manifest.json"),
    ),
    (
        "theme-night/theme.css",
        include_bytes!("../../addon-sdk/examples/theme-night/theme.css"),
    ),
    (
        "clock/manifest.json",
        include_bytes!("../../addon-sdk/examples/clock/manifest.json"),
    ),
    (
        "clock/icon.svg",
        include_bytes!("../../addon-sdk/examples/clock/icon.svg"),
    ),
    (
        "clock/index.js",
        include_bytes!("../../addon-sdk/examples/clock/index.js"),
    ),
    (
        "system-monitor/manifest.json",
        include_bytes!("../../addon-sdk/examples/system-monitor/manifest.json"),
    ),
    (
        "system-monitor/icon.svg",
        include_bytes!("../../addon-sdk/examples/system-monitor/icon.svg"),
    ),
    (
        "system-monitor/index.js",
        include_bytes!("../../addon-sdk/examples/system-monitor/index.js"),
    ),
];
const EXAMPLES_EXTRA: [(&str, &[u8]); 1] = [(
    "mochi/sounds/whoosh.wav",
    include_bytes!("../../addon-sdk/examples/mochi/sounds/whoosh.wav"),
)];

/// Mẫu cho nút "Tạo addon mới": (type, [(file, nội dung)]); `__ID__` / `__NAME__` được thay.
const TEMPLATES: [(&str, &[(&str, &str)]); 4] = [
    (
        "skin",
        &[
            (
                "manifest.json",
                include_str!("../../addon-sdk/templates/skin/manifest.json"),
            ),
            (
                "cat.js",
                include_str!("../../addon-sdk/templates/skin/cat.js"),
            ),
            (
                "cat.css",
                include_str!("../../addon-sdk/templates/skin/cat.css"),
            ),
        ],
    ),
    (
        "app",
        &[
            (
                "manifest.json",
                include_str!("../../addon-sdk/templates/app/manifest.json"),
            ),
            (
                "index.js",
                include_str!("../../addon-sdk/templates/app/index.js"),
            ),
            (
                "app.css",
                include_str!("../../addon-sdk/templates/app/app.css"),
            ),
        ],
    ),
    (
        "gadget",
        &[
            (
                "manifest.json",
                include_str!("../../addon-sdk/templates/gadget/manifest.json"),
            ),
            (
                "index.js",
                include_str!("../../addon-sdk/templates/gadget/index.js"),
            ),
        ],
    ),
    (
        "theme",
        &[
            (
                "manifest.json",
                include_str!("../../addon-sdk/templates/theme/manifest.json"),
            ),
            (
                "theme.css",
                include_str!("../../addon-sdk/templates/theme/theme.css"),
            ),
        ],
    ),
];

/// Một lần cài từ zip đang chờ người dùng xác nhận.
struct Pending {
    bytes: Vec<u8>,
    info: install::Inspected,
}

#[derive(Default)]
pub struct AddonsState {
    pending: Mutex<HashMap<String, Pending>>,
    last_notify: Mutex<HashMap<String, Instant>>,
}

// ---------- Đường dẫn ----------

pub fn addons_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("addons"))
}

fn legacy_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("cats"))
}

fn data_root(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("addon-data"))
}

fn state_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|d| d.join("addons.json"))
}

pub(crate) fn data_dir_of(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    if !valid_id(id) {
        return Err("bad addon id".into());
    }
    data_root(app)
        .map(|r| data::data_dir(&r, id))
        .ok_or_else(|| "no app data dir".into())
}

/// Thư mục của addon `id`: trong `addons\`, hoặc `cats\` cũ nếu chưa chép được.
pub fn addon_path(app: &AppHandle, id: &str) -> Option<PathBuf> {
    if !valid_id(id) {
        return None;
    }
    [addons_dir(app), legacy_dir(app)]
        .into_iter()
        .flatten()
        .map(|d| d.join(id))
        .find(|p| p.join("manifest.json").is_file())
}

fn read_manifest(dir: &Path, id: &str) -> Result<Manifest, String> {
    let text = fs::read_to_string(dir.join("manifest.json"))
        .map_err(|_| "manifest.json not found".to_string())?;
    let m = manifest::parse(&text, id)?;
    if !dir.join(&m.entry).is_file() {
        return Err(format!("entry file \"{}\" not found", m.entry));
    }
    Ok(m)
}

fn load_state(app: &AppHandle) -> data::State {
    state_path(app)
        .map(|p| data::load_state(&p))
        .unwrap_or_default()
}

fn update_state(app: &AppHandle, f: impl FnOnce(&mut data::State)) -> Result<data::State, String> {
    let p = state_path(app).ok_or("no app data dir")?;
    data::update_state(&p, f)
}

/// Addon chạy code, manifest hợp lệ và đang bật: (thư mục, manifest).
pub fn runnable(app: &AppHandle, id: &str) -> Option<(PathBuf, Manifest)> {
    let dir = addon_path(app, id)?;
    let m = read_manifest(&dir, id).ok()?;
    if !m.kind.runs_code() || load_state(app).disabled.contains(id) {
        return None;
    }
    Some((dir, m))
}

/// Addon có khai báo `perm` và người dùng đã đồng ý.
fn has_permission(app: &AppHandle, id: &str, perm: &str) -> bool {
    let Some((_, m)) = runnable(app, id) else {
        return false;
    };
    if !needs_grant(perm) {
        return true;
    }
    m.permissions.iter().any(|p| p == perm)
        && load_state(app)
            .granted
            .get(id)
            .is_some_and(|g| g.contains(perm))
}

/// Báo mọi cửa sổ danh sách / file addon đã đổi. `dev`: do chế độ dev phát hiện file sửa.
pub fn notify_changed(app: &AppHandle, ids: Vec<String>, dev: bool) {
    crate::rebuild_tray_menu(app);
    let _ = app.emit(
        "addons-changed",
        serde_json::json!({ "ids": ids, "dev": dev }),
    );
}

/// App đang bật, cho menu khay: (id, tên hiển thị), xếp theo tên.
pub fn enabled_apps(app: &AppHandle) -> Vec<(String, String)> {
    enabled_of(app, AddonType::App)
}

/// Gadget đang bật, cho menu khay: (id, tên hiển thị), xếp theo tên.
pub fn enabled_gadgets(app: &AppHandle) -> Vec<(String, String)> {
    enabled_of(app, AddonType::Gadget)
}

/// Addon còn quyền chưa được cấp (mở từ khay thì phải hỏi trong launcher trước).
pub fn has_missing_grants(app: &AppHandle, id: &str) -> bool {
    scan(app)
        .into_iter()
        .any(|a| a.id == id && !a.missing_grants.is_empty())
}

fn enabled_of(app: &AppHandle, kind: AddonType) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = scan(app)
        .into_iter()
        .filter(|a| a.kind == kind && a.enabled && a.error.is_none())
        .map(|a| {
            let name = display_name(&a.name);
            let name = if name.is_empty() { a.id.clone() } else { name };
            (a.id, name)
        })
        .collect();
    v.sort_by_key(|(_, n)| n.to_lowercase());
    v
}

// ---------- Chuẩn bị thư mục ----------

/// FNV-1a 64-bit: dấu vân tay ổn định giữa các lần chạy để biết file mẫu có bị sửa không.
fn fingerprint(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let ft = e.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let dest = to.join(e.file_name());
        if ft.is_dir() {
            copy_dir(&e.path(), &dest)?;
        } else {
            fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}

/// Lần đầu chạy bản có addon: chép skin trong `cats\` sang `addons\` (không xoá `cats\`).
fn migrate_legacy_dir(app: &AppHandle) {
    let (Some(old), Some(new)) = (legacy_dir(app), addons_dir(app)) else {
        return;
    };
    let marker = old.join(".moved-to-addons");
    if !old.is_dir() || marker.exists() {
        return;
    }
    let _ = fs::create_dir_all(&new);
    let mut ok = true;
    for e in fs::read_dir(&old).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let target = new.join(&name);
        let is_dir = e.path().is_dir();
        if (is_dir && !valid_id(&name)) || target.exists() {
            continue;
        }
        // Dấu file mẫu đi theo để bản mới vẫn biết file nào người dùng đã sửa.
        let res = if is_dir {
            copy_dir(&e.path(), &target)
        } else if name == ".mie-examples.json" {
            fs::copy(e.path(), &target).map(|_| ())
        } else {
            Ok(())
        };
        if let Err(err) = res {
            eprintln!("[mie] could not copy {name} to addons: {err}");
            ok = false;
        }
    }
    if ok {
        let _ = fs::write(
            &marker,
            "Skins were copied to ..\\addons\\. This folder is no longer used and can be deleted.\n",
        );
    }
}

/// Tạo thư mục addons, README, `mie-sdk.d.ts` và skin mẫu "ginger", "mochi". File mẫu do app ghi
/// được lưu dấu trong `.mie-examples.json`: bản mới của app chỉ cập nhật những file người dùng chưa sửa.
pub fn install_examples(app: &AppHandle) {
    migrate_legacy_dir(app);
    let Some(dir) = addons_dir(app) else { return };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let marker_path = dir.join(".mie-examples.json");
    let marker_file = fs::read_to_string(&marker_path).ok();
    // Chưa có dấu (bản app cũ): coi các file mẫu đang có là chưa sửa.
    let first_run = marker_file.is_none();
    let mut marks: Map<String, Value> = marker_file
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    for (rel, content) in EXAMPLES.iter().chain(EXAMPLES_EXTRA.iter()) {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let write = match fs::read(&path) {
            // Đã từng ghi mà giờ mất: người dùng gỡ mẫu này, đừng ghi lại.
            Err(_) => !marks.contains_key(*rel),
            Ok(current) => {
                let untouched = first_run
                    || marks.get(*rel).and_then(Value::as_str)
                        == Some(fingerprint(&current).as_str());
                untouched && current != *content
            }
        };
        if write && fs::write(&path, content).is_err() {
            continue;
        }
        if write || first_run {
            marks.insert((*rel).into(), Value::String(fingerprint(content)));
        }
    }
    let _ = fs::write(
        &marker_path,
        serde_json::to_string_pretty(&marks).unwrap_or_default(),
    );
}

/// Gọi lúc mở app: chuẩn bị thư mục, bật theo dõi nếu đang ở chế độ dev.
pub fn setup(app: &AppHandle, dev_mode: bool) {
    install_examples(app);
    if dev_mode {
        watch::set(app, true);
    }
}

// ---------- Danh sách ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonInfo {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: AddonType,
    pub manifest_version: u32,
    pub name: Value,
    pub author: String,
    pub version: String,
    pub description: Value,
    /// URL tương đối của icon trên giao thức `miecat://` (`/addons/<id>/icon.svg`).
    pub icon: Option<String>,
    pub width: u32,
    pub height: u32,
    pub permissions: Vec<String>,
    /// Quyền đã khai báo nhưng người dùng chưa đồng ý.
    pub missing_grants: Vec<String>,
    pub settings: Vec<SettingDef>,
    pub enabled: bool,
    /// Manifest lỗi: addon không chạy, trang Addons hiện lý do.
    pub error: Option<String>,
    /// Còn nằm trong thư mục `cats\` cũ.
    pub legacy: bool,
    /// Có thể chuyển manifest lên bản mới, ví dụ "v1-to-v2".
    pub migration: Option<String>,
    pub can_undo_migration: bool,
    pub data_bytes: u64,
}

fn guess_type(dir: &Path) -> AddonType {
    fs::read_to_string(dir.join("manifest.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| match v.get("type").and_then(Value::as_str) {
            Some("gadget") => Some(AddonType::Gadget),
            Some("app") => Some(AddonType::App),
            Some("theme") => Some(AddonType::Theme),
            _ => None,
        })
        .unwrap_or(AddonType::Skin)
}

fn scan(app: &AppHandle) -> Vec<AddonInfo> {
    let state = load_state(app);
    let root = data_root(app);
    let mut out: Vec<AddonInfo> = Vec::new();
    for (legacy, base) in [(false, addons_dir(app)), (true, legacy_dir(app))] {
        let Some(base) = base else { continue };
        for entry in fs::read_dir(&base).into_iter().flatten().flatten() {
            let id = entry.file_name().to_string_lossy().to_string();
            let dir = entry.path();
            if !valid_id(&id)
                || !dir.is_dir()
                || !dir.join("manifest.json").is_file()
                || out.iter().any(|a| a.id == id)
            {
                continue;
            }
            let data_bytes = root
                .as_ref()
                .map(|r| data::dir_size(&data::data_dir(r, &id)))
                .unwrap_or(0);
            let can_undo_migration = dir.join("manifest.v1.json").is_file();
            let info = match read_manifest(&dir, &id) {
                Ok(m) => {
                    let granted = state.granted.get(&id);
                    let missing_grants = m
                        .permissions
                        .iter()
                        .filter(|p| needs_grant(p) && !granted.is_some_and(|g| g.contains(*p)))
                        .cloned()
                        .collect();
                    AddonInfo {
                        icon: m.icon.as_ref().map(|i| format!("/addons/{id}/{i}")),
                        kind: m.kind,
                        manifest_version: m.manifest_version,
                        migration: (m.manifest_version < manifest::LATEST)
                            .then(|| format!("v{}-to-v{}", m.manifest_version, manifest::LATEST)),
                        name: m.name,
                        author: m.author,
                        version: m.version,
                        description: m.description,
                        width: m.width,
                        height: m.height,
                        permissions: m.permissions,
                        missing_grants,
                        settings: m.settings,
                        enabled: !state.disabled.contains(&id),
                        error: None,
                        legacy,
                        can_undo_migration,
                        data_bytes,
                        id,
                    }
                }
                Err(e) => AddonInfo {
                    kind: guess_type(&dir),
                    manifest_version: 0,
                    name: Value::String(id.clone()),
                    author: String::new(),
                    version: String::new(),
                    description: Value::Null,
                    icon: None,
                    width: 0,
                    height: 0,
                    permissions: vec![],
                    missing_grants: vec![],
                    settings: vec![],
                    enabled: !state.disabled.contains(&id),
                    error: Some(e),
                    legacy,
                    migration: None,
                    can_undo_migration,
                    data_bytes,
                    id,
                },
            };
            out.push(info);
        }
    }
    out.sort_by_key(|a| a.id.clone());
    out
}

#[tauri::command]
pub fn list_addons(app: AppHandle) -> Vec<AddonInfo> {
    scan(&app)
}

/// Thông tin skin cho cửa sổ mèo (giữ dạng cũ).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinInfo {
    pub id: String,
    pub name: Value,
    pub author: String,
    pub version: String,
    pub description: Value,
    pub width: u32,
    pub height: u32,
}

/// Skin dùng được: manifest hợp lệ và đang bật.
#[tauri::command]
pub fn list_cat_skins(app: AppHandle) -> Vec<SkinInfo> {
    scan(&app)
        .into_iter()
        .filter(|a| a.kind == AddonType::Skin && a.enabled && a.error.is_none())
        .map(|a| SkinInfo {
            id: a.id,
            name: a.name,
            author: a.author,
            version: a.version,
            description: a.description,
            width: a.width,
            height: a.height,
        })
        .collect()
}

// ---------- Quản lý ----------

#[tauri::command]
// async: mở Explorer trên luồng chính (lệnh đồng bộ) làm treo cả app trên Windows.
pub async fn open_addons_dir(app: AppHandle, id: Option<String>) -> Result<(), String> {
    let dir = match id {
        Some(id) => addon_path(&app, &id).ok_or("addon not found")?,
        None => {
            // Chưa cài addon nào thì thư mục chưa có: tạo trước, không thì Explorer không mở được.
            let d = addons_dir(&app).ok_or("no app data dir")?;
            fs::create_dir_all(&d).map_err(|e| format!("Cannot create {}: {e}", d.display()))?;
            d
        }
    };
    crate::shell::open_folder(&dir)
}

// async: bật lại gadget là tạo cửa sổ; làm trong lệnh đồng bộ (luồng chính) thì treo trên Windows.
#[tauri::command]
pub async fn set_addon_enabled(app: AppHandle, id: String, enabled: bool) -> Result<(), String> {
    set_enabled(&app, &id, enabled)
}

/// Bật / tắt addon (trang Addon và tool của Mie). Không gọi trên luồng chính: bật gadget là tạo cửa sổ.
pub fn set_enabled(app: &AppHandle, id: &str, enabled: bool) -> Result<(), String> {
    let (app, id) = (app.clone(), id.to_string());
    if !valid_id(&id) {
        return Err("bad addon id".into());
    }
    update_state(&app, |s| {
        if enabled {
            s.disabled.remove(&id);
        } else {
            s.disabled.insert(id.clone());
        }
    })?;
    if enabled {
        gadget::restore(&app, Some(&id));
    } else {
        window::close(&app, &id);
        gadget::close_all(&app, &id, false);
    }
    notify_changed(&app, vec![id], false);
    Ok(())
}

/// Người dùng đồng ý (`grant = true`) hoặc thu hồi các quyền của addon.
#[tauri::command]
pub fn set_addon_permissions(
    app: AppHandle,
    id: String,
    permissions: Vec<String>,
    grant: bool,
) -> Result<(), String> {
    let dir = addon_path(&app, &id).ok_or("addon not found")?;
    let m = read_manifest(&dir, &id)?;
    update_state(&app, |s| {
        let set = s.granted.entry(id.clone()).or_default();
        for p in &permissions {
            if grant && m.permissions.contains(p) && needs_grant(p) {
                set.insert(p.clone());
            } else if !grant {
                set.remove(p);
            }
        }
        if set.is_empty() {
            s.granted.remove(&id);
        }
    })?;
    notify_changed(&app, vec![id], false);
    Ok(())
}

/// Gỡ addon. `keep_data`: giữ `addon-data\<id>` để cài lại sau.
#[tauri::command]
pub fn uninstall_addon(app: AppHandle, id: String, keep_data: bool) -> Result<(), String> {
    let dir = addon_path(&app, &id).ok_or("addon not found")?;
    window::close(&app, &id);
    gadget::close_all(&app, &id, true);
    fs::remove_dir_all(&dir).map_err(|e| format!("could not delete {}: {e}", dir.display()))?;
    // Còn bản trong `cats\` cũ thì xoá luôn để addon không "sống lại".
    if let Some(old) = legacy_dir(&app).map(|d| d.join(&id))
        && old.is_dir()
    {
        let _ = fs::remove_dir_all(old);
    }
    if !keep_data {
        let _ = fs::remove_dir_all(data_dir_of(&app, &id)?);
    }
    update_state(&app, |s| {
        s.disabled.remove(&id);
        s.granted.remove(&id);
        s.own.remove(&id);
    })?;
    notify_changed(&app, vec![id], false);
    Ok(())
}

#[tauri::command]
pub fn addon_clear_data(app: AppHandle, id: String) -> Result<(), String> {
    let dir = data_dir_of(&app, &id)?;
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    let _ = app.emit(
        "addon-storage",
        serde_json::json!({ "id": id, "key": null, "value": null }),
    );
    notify_changed(&app, vec![id], false);
    Ok(())
}

// ---------- API cho addon (host gọi thay addon; id do host gắn, không do addon tự khai) ----------

#[tauri::command]
pub fn addon_storage(
    app: AppHandle,
    id: String,
    op: String,
    key: Option<String>,
    value: Option<Value>,
) -> Result<Value, String> {
    if runnable(&app, &id).is_none() {
        return Err("addon not found or disabled".into());
    }
    let dir = data_dir_of(&app, &id)?;
    let (result, changed) = data::storage_op(&dir, &op, key.as_deref(), value)?;
    if let Some((key, value)) = changed {
        let _ = app.emit(
            "addon-storage",
            serde_json::json!({ "id": id, "key": key, "value": value }),
        );
    }
    Ok(result)
}

fn settings_defs(app: &AppHandle, id: &str) -> Result<Vec<SettingDef>, String> {
    let dir = addon_path(app, id).ok_or("addon not found")?;
    Ok(read_manifest(&dir, id)?.settings)
}

#[tauri::command]
pub fn addon_settings_get(app: AppHandle, id: String) -> Result<Map<String, Value>, String> {
    let defs = settings_defs(&app, &id)?;
    Ok(data::settings_get(&data_dir_of(&app, &id)?, &defs))
}

/// Chỉ trang Addons gọi (người dùng chỉnh); addon chỉ được đọc.
#[tauri::command]
pub fn addon_settings_set(
    app: AppHandle,
    id: String,
    values: Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let defs = settings_defs(&app, &id)?;
    let saved = data::settings_set(&data_dir_of(&app, &id)?, &defs, &values)?;
    let _ = app.emit(
        "addon-settings",
        serde_json::json!({ "id": id, "values": saved }),
    );
    Ok(saved)
}

pub(crate) fn display_name(name: &Value) -> String {
    match name {
        Value::String(s) => s.clone(),
        Value::Object(o) => {
            let lang = match crate::i18n::lang() {
                crate::i18n::Lang::Vi => "vi",
                crate::i18n::Lang::Zh => "zh",
                crate::i18n::Lang::Ja => "ja",
                crate::i18n::Lang::En => "en",
            };
            o.get(lang)
                .or_else(|| o.get("en"))
                .or_else(|| o.values().next())
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        }
        _ => String::new(),
    }
}

/// Thông báo của hệ điều hành, tiêu đề là tên addon. Tối đa một lần mỗi 5 giây cho mỗi addon.
#[tauri::command]
pub fn addon_notify(
    app: AppHandle,
    state: State<AddonsState>,
    id: String,
    text: String,
) -> Result<(), String> {
    use tauri_plugin_notification::NotificationExt;
    let (_, m) = runnable(&app, &id).ok_or("addon not found or disabled")?;
    {
        let mut last = state.last_notify.lock().unwrap();
        let now = Instant::now();
        if last
            .get(&id)
            .is_some_and(|t| now.duration_since(*t) < Duration::from_secs(5))
        {
            return Err("too many notifications (one every 5 seconds)".into());
        }
        last.insert(id.clone(), now);
    }
    let body: String = text.chars().take(200).collect();
    app.notification()
        .builder()
        .title(display_name(&m.name))
        .body(body)
        .show()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn addon_clipboard_write(app: AppHandle, id: String, text: String) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    if !has_permission(&app, &id, "clipboard") {
        return Err("PermissionDenied: clipboard".into());
    }
    if text.len() > 100 * 1024 {
        return Err("text too long (max 100 KB)".into());
    }
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

/// Biến màu của theme đang chọn, dạng `:root { ... }` (rỗng = màu mặc định).
#[tauri::command]
pub fn get_theme_css(app: AppHandle) -> String {
    let id = app.state::<crate::settings::SettingsStore>().get().theme;
    if id.is_empty() || load_state(&app).disabled.contains(&id) {
        return String::new();
    }
    let Some(dir) = addon_path(&app, &id) else {
        return String::new();
    };
    match read_manifest(&dir, &id) {
        Ok(m) if m.kind == AddonType::Theme => fs::read_to_string(dir.join(&m.entry))
            .map(|css| theme::to_css(&theme::sanitize(&css)))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

// ---------- Cài từ zip ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPreview {
    pub token: String,
    pub id: String,
    pub manifest: Manifest,
    pub files: usize,
    pub unpacked: u64,
    /// Đã có addon cùng id: phiên bản đang cài ("" nếu không ghi).
    pub existing_version: Option<String>,
    /// Quyền phải hỏi người dùng.
    pub permissions: Vec<String>,
}

fn random_token() -> String {
    let mut buf = [0u8; 16];
    let _ = getrandom::fill(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn preview(
    app: &AppHandle,
    state: &AddonsState,
    bytes: Vec<u8>,
    stem: &str,
) -> Result<InstallPreview, String> {
    let info = install::inspect(&bytes, stem)?;
    let existing_version = addon_path(app, &info.id).map(|d| {
        read_manifest(&d, &info.id)
            .map(|m| m.version)
            .unwrap_or_default()
    });
    let token = random_token();
    let out = InstallPreview {
        token: token.clone(),
        id: info.id.clone(),
        manifest: info.manifest.clone(),
        files: info.files,
        unpacked: info.unpacked,
        existing_version,
        permissions: info
            .manifest
            .permissions
            .iter()
            .filter(|p| needs_grant(p))
            .cloned()
            .collect(),
    };
    let mut pending = state.pending.lock().unwrap();
    // Chỉ giữ vài lần cài đang chờ để không giữ nhiều zip trong bộ nhớ.
    if pending.len() >= 3 {
        pending.clear();
    }
    pending.insert(token, Pending { bytes, info });
    Ok(out)
}

/// Xem trước zip theo đường dẫn (kéo thả file vào cửa sổ).
#[tauri::command]
pub fn addon_inspect_zip_path(
    app: AppHandle,
    state: State<AddonsState>,
    path: String,
) -> Result<InstallPreview, String> {
    let p = PathBuf::from(&path);
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        return Err("not a .zip file".into());
    }
    let len = fs::metadata(&p).map_err(|e| e.to_string())?.len();
    if len > install::MAX_ZIP_BYTES as u64 {
        return Err(format!(
            "zip is larger than {} MB",
            install::MAX_ZIP_BYTES >> 20
        ));
    }
    let bytes = fs::read(&p).map_err(|e| e.to_string())?;
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    preview(&app, &state, bytes, &stem)
}

/// Xem trước zip từ nội dung file (nút "Cài từ zip"); tên file trong header `x-file-name`.
#[tauri::command]
pub fn addon_inspect_zip_bytes(
    app: AppHandle,
    state: State<AddonsState>,
    request: Request<'_>,
) -> Result<InstallPreview, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected raw zip bytes".into());
    };
    let stem = request
        .headers()
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .map(|n| n.trim_end_matches(".zip").to_string())
        .unwrap_or_default();
    preview(&app, &state, bytes.clone(), &stem)
}

/// Cài sau khi người dùng xác nhận; `grant`: đồng ý luôn các quyền addon xin.
#[tauri::command]
pub fn addon_install_confirm(
    app: AppHandle,
    state: State<AddonsState>,
    token: String,
    grant: bool,
) -> Result<String, String> {
    let p = state
        .pending
        .lock()
        .unwrap()
        .remove(&token)
        .ok_or("this install has expired, open the zip again")?;
    let dir = addons_dir(&app).ok_or("no app data dir")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    install::extract(&p.bytes, &p.info, &dir)?;
    let id = p.info.id.clone();
    // Bản trong `cats\` cũ (nếu có) không còn dùng.
    if let Some(old) = legacy_dir(&app).map(|d| d.join(&id))
        && old.is_dir()
    {
        let _ = fs::remove_dir_all(old);
    }
    let perms: Vec<String> = p
        .info
        .manifest
        .permissions
        .iter()
        .filter(|x| needs_grant(x))
        .cloned()
        .collect();
    update_state(&app, |s| {
        // Cài từ zip (đè lên) thì không còn là addon của mình.
        s.own.remove(&id);
        // Quyền cũ không còn khai báo thì bỏ.
        if let Some(g) = s.granted.get_mut(&id) {
            g.retain(|x| perms.contains(x));
        }
        if grant && !perms.is_empty() {
            s.granted.entry(id.clone()).or_default().extend(perms);
        }
        if s.granted.get(&id).is_some_and(|g| g.is_empty()) {
            s.granted.remove(&id);
        }
    })?;
    notify_changed(&app, vec![id.clone()], false);
    Ok(id)
}

#[tauri::command]
pub fn addon_install_cancel(state: State<AddonsState>, token: String) {
    state.pending.lock().unwrap().remove(&token);
}

/// Thả file zip lên con mèo: mở launcher ở trang Addons với hộp xác nhận cài.
#[tauri::command]
pub fn addon_drop_zip(
    app: AppHandle,
    state: State<AddonsState>,
    path: String,
) -> Result<(), String> {
    let result = addon_inspect_zip_path(app.clone(), state, path);
    crate::show_launcher_view(&app, "addons");
    let payload = match result {
        Ok(p) => serde_json::json!({ "preview": p }),
        Err(e) => serde_json::json!({ "error": e }),
    };
    let _ = app.emit_to("launcher", "addon-install", payload);
    Ok(())
}

// ---------- Migrate manifest ----------

/// v1 → v2: sao lưu `manifest.json` thành `manifest.v1.json`, thêm `manifestVersion` và `type`.
/// Không sửa file JS.
pub fn migrate_v1_to_v2(text: &str) -> Result<String, String> {
    let old: Map<String, Value> =
        serde_json::from_str(text).map_err(|e| format!("manifest.json: {e}"))?;
    if old.contains_key("manifestVersion") {
        return Err("already migrated".into());
    }
    let mut m = Map::new();
    m.insert("manifestVersion".into(), Value::from(2));
    m.insert("type".into(), Value::String("skin".into()));
    for (k, v) in old {
        if k != "type" {
            m.insert(k, v);
        }
    }
    serde_json::to_string_pretty(&m)
        .map(|s| s + "\n")
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn addon_migrate(app: AppHandle, id: String) -> Result<(), String> {
    let dir = addon_path(&app, &id).ok_or("addon not found")?;
    let path = dir.join("manifest.json");
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let m = manifest::parse(&text, &id)?;
    if m.manifest_version != 1 {
        return Err(format!("no migration from v{}", m.manifest_version));
    }
    let new = migrate_v1_to_v2(&text)?;
    manifest::parse(&new, &id)?;
    fs::write(dir.join("manifest.v1.json"), &text).map_err(|e| e.to_string())?;
    data::write_atomic(&path, new.as_bytes()).map_err(|e| e.to_string())?;
    notify_changed(&app, vec![id], false);
    Ok(())
}

#[tauri::command]
pub fn addon_migrate_undo(app: AppHandle, id: String) -> Result<(), String> {
    let dir = addon_path(&app, &id).ok_or("addon not found")?;
    let backup = dir.join("manifest.v1.json");
    let text = fs::read_to_string(&backup).map_err(|_| "no backup to restore")?;
    data::write_atomic(&dir.join("manifest.json"), text.as_bytes()).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(backup);
    notify_changed(&app, vec![id], false);
    Ok(())
}

// ---------- Tạo addon mới từ mẫu ----------

fn slug(name: &str) -> String {
    let mut out = String::new();
    let plain = crate::addons::fold_ascii(name);
    for c in plain.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let s: String = out.trim_end_matches('-').chars().take(32).collect();
    if s.is_empty() { "my-addon".into() } else { s }
}

/// Bỏ dấu tiếng Việt cơ bản để làm id.
pub(crate) fn fold_ascii(s: &str) -> String {
    const MAP: [(&str, char); 7] = [
        ("àáạảãâầấậẩẫăằắặẳẵ", 'a'),
        ("èéẹẻẽêềếệểễ", 'e'),
        ("ìíịỉĩ", 'i'),
        ("òóọỏõôồốộổỗơờớợởỡ", 'o'),
        ("ùúụủũưừứựửữ", 'u'),
        ("ỳýỵỷỹ", 'y'),
        ("đ", 'd'),
    ];
    s.to_lowercase()
        .chars()
        .map(|c| {
            MAP.iter()
                .find(|(set, _)| set.contains(c))
                .map_or(c, |(_, r)| *r)
        })
        .collect()
}

/// Tạo thư mục addon mới từ mẫu (`kind`: skin | app | gadget | theme), trả về id.
#[tauri::command]
pub fn addon_create(app: AppHandle, kind: String, name: String) -> Result<String, String> {
    create_from_template(&app, &kind, &name)
}

/// Addon tạo trong Mie (Mie được sửa khi bật chế độ dev).
pub fn is_own(app: &AppHandle, id: &str) -> bool {
    load_state(app).own.contains(id)
}

pub fn create_from_template(app: &AppHandle, kind: &str, name: &str) -> Result<String, String> {
    let app = app.clone();
    let files = TEMPLATES
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, f)| *f)
        .ok_or_else(|| format!("no template for \"{kind}\""))?;
    let name = name.trim();
    let name = if name.is_empty() { "My addon" } else { name };
    let dir = addons_dir(&app).ok_or("no app data dir")?;
    let base = slug(name);
    let id = (1..100)
        .map(|n| {
            if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            }
        })
        .find(|id| valid_id(id) && addon_path(&app, id).is_none() && !dir.join(id).exists())
        .ok_or("could not pick a folder name")?;
    let target = dir.join(&id);
    fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    let json_name = serde_json::to_string(name).map_err(|e| e.to_string())?;
    for (file, body) in files {
        let text = body
            .replace("\"__NAME__\"", &json_name)
            .replace("__ID__", &id);
        fs::write(target.join(file), text).map_err(|e| e.to_string())?;
    }
    update_state(&app, |s| {
        s.own.insert(id.clone());
    })?;
    notify_changed(&app, vec![id.clone()], false);
    Ok(id)
}

/// Launcher bấm nút hành động → chuyển sang cửa sổ mèo.
#[tauri::command]
pub fn cat_action(app: AppHandle, id: String) {
    let _ = app.emit_to("main", "cat-action", id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_keeps_fields_and_order() {
        let v1 = r#"{"name":"Ginger","author":"Mie","width":190}"#;
        let v2 = migrate_v1_to_v2(v1).unwrap();
        let m = manifest::parse(&v2, "ginger").unwrap();
        assert_eq!(m.manifest_version, 2);
        assert_eq!(m.kind, AddonType::Skin);
        assert_eq!(m.width, 190);
        assert!(v2.find("manifestVersion").unwrap() < v2.find("name").unwrap());
        assert!(migrate_v1_to_v2(&v2).is_err());
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Mèo Đen  của tôi!"), "meo-den-cua-toi");
        assert_eq!(slug("!!!"), "my-addon");
    }

    #[test]
    fn templates_are_valid() {
        for (kind, files) in TEMPLATES {
            let (_, text) = files.iter().find(|(f, _)| *f == "manifest.json").unwrap();
            let text = text.replace("\"__NAME__\"", "\"X\"").replace("__ID__", "x");
            let m = manifest::parse(&text, "x").unwrap();
            assert_eq!(
                serde_json::to_value(m.kind).unwrap(),
                Value::String(kind.into())
            );
            assert!(files.iter().any(|(f, _)| *f == m.entry));
        }
    }
}
