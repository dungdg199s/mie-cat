//! Addon kiểu gadget: widget nhỏ trên desktop. Mỗi bản là một cửa sổ `gadget-<id>-<n>` trong suốt,
//! không viền, không hiện trên taskbar, mặc định nằm dưới mọi cửa sổ (tuỳ chọn "luôn trên cùng").
//! Trang host là `addon-gadget.html` (chỉ có iframe sandbox chứa gadget).
//!
//! Dữ liệu từng bản ở `addon-data\<id>\instances\<n>\`: `instance.json` (vị trí, khoá, lớp),
//! `settings.json` (cài đặt riêng bản này), `storage.json` (`this.instance.storage`).
//! Danh sách bản đang mở nằm trong `addons.json` (`gadgets`) để khôi phục khi mở lại app.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use super::data::{self, GadgetRef};
use super::manifest::{AddonType, Manifest};
use crate::tr;

pub const PREFIX: &str = "gadget-";
/// Tối đa số bản của một gadget (mỗi bản là một WebView2, khoảng vài chục MB RAM).
const MAX_INSTANCES: usize = 8;

/// "Ẩn tất cả gadget" từ menu khay (không lưu, mở lại app thì hiện).
static HIDDEN: AtomicBool = AtomicBool::new(false);
/// Bản vừa bị kéo, chờ ghi vị trí (gom lại, ghi mỗi 0,7 s thay vì mỗi lần di chuột).
static DIRTY: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static FLUSHER: Once = Once::new();
static MENU_HANDLER: Once = Once::new();
/// Vị trí cửa sổ (px thật) lúc bắt đầu kéo, theo nhãn.
static DRAG_FROM: Mutex<Option<HashMap<String, (i32, i32)>>> = Mutex::new(None);

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct Inst {
    x: Option<f64>,
    y: Option<f64>,
    /// Khoá vị trí: không kéo được.
    locked: bool,
    /// Luôn trên cùng (mặc định: dưới mọi cửa sổ).
    top: bool,
}

pub fn label(id: &str, n: u32) -> String {
    format!("{PREFIX}{id}-{n}")
}

/// `gadget-<id>-<n>` → (id, n).
pub fn parse_label(label: &str) -> Option<(String, u32)> {
    let rest = label.strip_prefix(PREFIX)?;
    let (id, n) = rest.rsplit_once('-')?;
    Some((id.to_string(), n.parse().ok()?))
}

pub fn instance_dir(app: &AppHandle, id: &str, n: u32) -> Result<PathBuf, String> {
    Ok(super::data_dir_of(app, id)?
        .join("instances")
        .join(n.to_string()))
}

fn load_inst(app: &AppHandle, id: &str, n: u32) -> Inst {
    instance_dir(app, id, n)
        .ok()
        .and_then(|d| fs::read_to_string(d.join("instance.json")).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_inst(app: &AppHandle, id: &str, n: u32, inst: &Inst) {
    if let Ok(dir) = instance_dir(app, id, n)
        && let Ok(json) = serde_json::to_vec_pretty(inst)
    {
        let _ = data::write_atomic(&dir.join("instance.json"), &json);
    }
}

fn update_inst(app: &AppHandle, id: &str, n: u32, f: impl FnOnce(&mut Inst)) -> Inst {
    let mut inst = load_inst(app, id, n);
    f(&mut inst);
    save_inst(app, id, n, &inst);
    inst
}

fn gadget_manifest(app: &AppHandle, id: &str) -> Result<Manifest, String> {
    let (_, m) = super::runnable(app, id).ok_or("gadget not found or turned off")?;
    if m.kind != AddonType::Gadget {
        return Err("this add-on is not a gadget".into());
    }
    Ok(m)
}

/// Ghi vị trí hiện tại của cửa sổ vào `instance.json`.
fn save_position(app: &AppHandle, label: &str) {
    let (Some(win), Some((id, n))) = (app.get_webview_window(label), parse_label(label)) else {
        return;
    };
    let (Ok(scale), Ok(pos)) = (win.scale_factor(), win.outer_position()) else {
        return;
    };
    if win.is_minimized().unwrap_or(false) {
        return;
    }
    let p = pos.to_logical::<f64>(scale);
    update_inst(app, &id, n, |i| {
        i.x = Some(p.x);
        i.y = Some(p.y);
    });
}

fn start_flusher(app: &AppHandle) {
    let app = app.clone();
    FLUSHER.call_once(move || {
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(700));
                let labels = DIRTY.lock().unwrap().take();
                for l in labels.into_iter().flatten() {
                    save_position(&app, &l);
                }
            }
        });
    });
}

/// Vị trí cho bản mới: chỗ trống đầu tiên (không đè gadget đang mở), xếp từ góc trên bên phải
/// xuống dưới rồi sang trái.
fn default_position(app: &AppHandle, w: f64, h: f64) -> Option<(f64, f64)> {
    let m = app.primary_monitor().ok().flatten()?;
    let s = m.scale_factor();
    let a = m.work_area();
    let (ax, ay) = (a.position.x as f64 / s, a.position.y as f64 / s);
    let (aw, ah) = (a.size.width as f64 / s, a.size.height as f64 / s);
    // Khung (logical px) của các gadget đang mở.
    let taken: Vec<(f64, f64, f64, f64)> = app
        .webview_windows()
        .into_iter()
        .filter(|(l, _)| l.starts_with(PREFIX))
        .filter_map(|(_, win)| {
            let sc = win.scale_factor().ok()?;
            let p = win.outer_position().ok()?.to_logical::<f64>(sc);
            let z = win.outer_size().ok()?.to_logical::<f64>(sc);
            Some((p.x, p.y, z.width, z.height))
        })
        .collect();
    let free = |x: f64, y: f64| {
        !taken
            .iter()
            .any(|&(tx, ty, tw, th)| x < tx + tw && tx < x + w && y < ty + th && ty < y + h)
    };
    let gap = 12.0;
    let mut x = ax + aw - w - 24.0;
    while x >= ax {
        let mut y = ay + 24.0;
        while y + h <= ay + ah {
            if free(x, y) {
                return Some((x, y));
            }
            y += h + gap;
        }
        x -= w + gap;
    }
    Some((ax + aw - w - 24.0, ay + 24.0))
}

/// Vị trí đã lưu còn nằm (một phần) trên một màn hình đang cắm.
fn on_screen(app: &AppHandle, x: f64, y: f64, w: f64, h: f64) -> bool {
    let Ok(monitors) = app.available_monitors() else {
        return false;
    };
    monitors.iter().any(|m| {
        let s = m.scale_factor();
        let a = m.work_area();
        let (ax, ay) = (a.position.x as f64 / s, a.position.y as f64 / s);
        let (aw, ah) = (a.size.width as f64 / s, a.size.height as f64 / s);
        x + w - 24.0 > ax && x + 24.0 < ax + aw && y + h - 24.0 > ay && y + 24.0 < ay + ah
    })
}

/// Mở cửa sổ của bản `n` (đã mở thì thôi).
fn open_window(app: &AppHandle, id: &str, n: u32) -> Result<(), String> {
    let m = gadget_manifest(app, id)?;
    let label = label(id, n);
    if app.get_webview_window(&label).is_some() {
        return Ok(());
    }
    start_flusher(app);
    let inst = load_inst(app, id, n);
    let (w, h) = (f64::from(m.width), f64::from(m.height));
    let url = format!("addon-gadget.html?id={id}&n={n}");
    let mut b = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
        .title(super::display_name(&m.name))
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .focused(false)
        .inner_size(w, h)
        .visible(false)
        .on_page_load(move |w, p| {
            if matches!(p.event(), tauri::webview::PageLoadEvent::Finished)
                && !HIDDEN.load(Ordering::Relaxed)
            {
                let _ = w.show();
            }
        });
    b = if inst.top {
        b.always_on_top(true)
    } else {
        b.always_on_bottom(true)
    };
    let pos = match (inst.x, inst.y) {
        (Some(x), Some(y)) if on_screen(app, x, y, w, h) => Some((x, y)),
        _ => default_position(app, w, h),
    };
    if let Some((x, y)) = pos {
        b = b.position(x, y);
    }
    let win = b.build().map_err(|e| e.to_string())?;
    let l = label.clone();
    win.on_window_event(move |e| {
        if let WindowEvent::Moved(_) = e {
            DIRTY
                .lock()
                .unwrap()
                .get_or_insert_with(HashSet::new)
                .insert(l.clone());
        }
    });
    Ok(())
}

/// Thêm một bản mới của gadget `id` lên desktop.
pub fn add(app: &AppHandle, id: &str) -> Result<u32, String> {
    gadget_manifest(app, id)?;
    let mut created = None;
    super::update_state(app, |s| {
        let mine: Vec<u32> = s
            .gadgets
            .iter()
            .filter(|g| g.id == id)
            .map(|g| g.n)
            .collect();
        if mine.len() >= MAX_INSTANCES {
            return;
        }
        let n = mine.iter().max().map_or(1, |m| m + 1);
        s.gadgets.push(GadgetRef {
            id: id.to_string(),
            n,
        });
        created = Some(n);
    })?;
    let n = created.ok_or(format!("at most {MAX_INSTANCES} copies of one gadget"))?;
    // Bản mới bắt đầu sạch (có thể còn dữ liệu của bản cùng số đã đóng trước đó).
    if let Ok(dir) = instance_dir(app, id, n) {
        let _ = fs::remove_dir_all(dir);
    }
    if HIDDEN.swap(false, Ordering::Relaxed) {
        show_all(app);
    }
    open_window(app, id, n)?;
    crate::rebuild_tray_menu(app);
    let _ = app.emit("gadgets-changed", ());
    Ok(n)
}

/// Đóng (xoá) bản `n`: đóng cửa sổ, bỏ khỏi danh sách, xoá dữ liệu riêng của bản đó.
pub fn remove(app: &AppHandle, id: &str, n: u32) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(&label(id, n)) {
        let _ = w.destroy();
    }
    super::update_state(app, |s| s.gadgets.retain(|g| !(g.id == id && g.n == n)))?;
    if let Ok(dir) = instance_dir(app, id, n) {
        let _ = fs::remove_dir_all(dir);
    }
    crate::rebuild_tray_menu(app);
    let _ = app.emit("gadgets-changed", ());
    Ok(())
}

/// Đóng mọi cửa sổ của gadget `id` (tắt addon). `forget`: bỏ luôn khỏi danh sách (gỡ addon).
pub fn close_all(app: &AppHandle, id: &str, forget: bool) {
    for (label, w) in app.webview_windows() {
        if parse_label(&label).is_some_and(|(g, _)| g == id) {
            let _ = w.destroy();
        }
    }
    if forget {
        let _ = super::update_state(app, |s| s.gadgets.retain(|g| g.id != id));
    }
    let _ = app.emit("gadgets-changed", ());
}

/// Mở lại các bản đang có trong danh sách (lúc khởi động, hoặc khi bật lại addon `only`).
pub fn restore(app: &AppHandle, only: Option<&str>) {
    let list = super::load_state(app).gadgets;
    for g in &list {
        if only.is_some_and(|o| o != g.id) {
            continue;
        }
        if let Err(e) = open_window(app, &g.id, g.n) {
            eprintln!("[mie] gadget \"{}\" #{}: {e}", g.id, g.n);
        }
    }
}

/// Các bản đang mở, theo addon: (id, số bản).
pub fn counts(app: &AppHandle) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for g in super::load_state(app).gadgets {
        match out.iter_mut().find(|(id, _)| *id == g.id) {
            Some((_, c)) => *c += 1,
            None => out.push((g.id, 1)),
        }
    }
    out
}

pub fn hidden() -> bool {
    HIDDEN.load(Ordering::Relaxed)
}

fn show_all(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let _ = w.show();
        }
    }
}

/// Menu khay "Ẩn tất cả gadget" / "Hiện gadget".
pub fn toggle_hidden(app: &AppHandle) {
    let hide = !HIDDEN.load(Ordering::Relaxed);
    HIDDEN.store(hide, Ordering::Relaxed);
    if hide {
        for (label, w) in app.webview_windows() {
            if label.starts_with(PREFIX) {
                let _ = w.hide();
            }
        }
    } else {
        show_all(app);
    }
    crate::rebuild_tray_menu(app);
}

/// Đổi lớp: luôn trên cùng / dưới mọi cửa sổ.
fn set_top(app: &AppHandle, id: &str, n: u32, top: bool) {
    update_inst(app, id, n, |i| i.top = top);
    if let Some(w) = app.get_webview_window(&label(id, n)) {
        if top {
            let _ = w.set_always_on_bottom(false);
            let _ = w.set_always_on_top(true);
        } else {
            let _ = w.set_always_on_top(false);
            let _ = w.set_always_on_bottom(true);
        }
    }
}

fn set_locked(app: &AppHandle, id: &str, n: u32, locked: bool) {
    update_inst(app, id, n, |i| i.locked = locked);
    let _ = app.emit_to(
        label(id, n).as_str(),
        "gadget-state",
        serde_json::json!({ "locked": locked }),
    );
}

/// Một bộ xử lý menu chung cho mọi gadget. Sự kiện menu popup đến mọi cửa sổ, nên id mục menu mang
/// nhãn cửa sổ đã mở menu: "g:<việc>:<nhãn>". Đăng ký một lần (lần mở gadget đầu tiên).
fn init_menu_handler(app: &AppHandle) {
    MENU_HANDLER.call_once(|| {
        app.on_menu_event(|app, e| {
            let Some(rest) = e.id.as_ref().strip_prefix("g:") else {
                return;
            };
            let Some((item, label)) = rest.split_once(':') else {
                return;
            };
            let (app, item, label) = (app.clone(), item.to_string(), label.to_string());
            // Làm sau khi menu đã đóng hẳn (gỡ bản = huỷ chính cửa sổ đã mở menu).
            std::thread::spawn(move || on_menu(&app, &label, &item));
        });
    });
}

/// Mục menu chuột phải của cửa sổ `label`.
fn on_menu(app: &AppHandle, label: &str, item: &str) {
    let Some((id, n)) = parse_label(label) else {
        return;
    };
    let inst = load_inst(app, &id, n);
    match item {
        "settings" => {
            crate::show_launcher_view(app, "addons");
            let _ = app.emit_to(
                "launcher",
                "gadget-settings-open",
                serde_json::json!({ "id": id, "n": n }),
            );
        }
        "lock" => set_locked(app, &id, n, !inst.locked),
        "top" => set_top(app, &id, n, !inst.top),
        "add" => {
            if let Err(e) = add(app, &id) {
                eprintln!("[mie] add gadget: {e}");
            }
        }
        "close" => {
            let _ = remove(app, &id, n);
        }
        _ => {}
    }
}

fn build_menu(
    app: &AppHandle,
    label: &str,
    m: &Manifest,
    inst: &Inst,
) -> tauri::Result<Menu<tauri::Wry>> {
    let mid = |item: &str| format!("g:{item}:{label}");
    let settings = MenuItem::with_id(
        app,
        mid("settings"),
        tr!(en: "Settings…", vi: "Cài đặt…", zh: "设置…", ja: "設定…"),
        !m.settings.is_empty(),
        None::<&str>,
    )?;
    let lock = CheckMenuItem::with_id(
        app,
        mid("lock"),
        tr!(en: "Lock position", vi: "Khoá vị trí", zh: "锁定位置", ja: "位置を固定"),
        true,
        inst.locked,
        None::<&str>,
    )?;
    let top = CheckMenuItem::with_id(
        app,
        mid("top"),
        tr!(en: "Always on top", vi: "Luôn trên cùng", zh: "始终置顶", ja: "常に手前に表示"),
        true,
        inst.top,
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;
    let add = MenuItem::with_id(
        app,
        mid("add"),
        tr!(en: "Add another", vi: "Thêm một bản nữa", zh: "再添加一个", ja: "もう1つ追加"),
        true,
        None::<&str>,
    )?;
    let close = MenuItem::with_id(
        app,
        mid("close"),
        tr!(en: "Remove this gadget", vi: "Gỡ gadget này", zh: "移除此小组件", ja: "このガジェットを削除"),
        true,
        None::<&str>,
    )?;
    Menu::with_items(app, &[&settings, &lock, &top, &sep, &add, &close])
}

// ---------- Lệnh cho trang host / launcher ----------

/// Thông tin cho trang host của một bản gadget (lấy id, n từ nhãn cửa sổ, không tin trang).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GadgetInfo {
    id: String,
    n: u32,
    name: Value,
    width: u32,
    height: u32,
    locked: bool,
    drag_handle: String,
    settings: Map<String, Value>,
    granted: Vec<String>,
}

#[tauri::command]
pub fn gadget_info(app: AppHandle, window: tauri::WebviewWindow) -> Result<GadgetInfo, String> {
    let (id, n) = parse_label(window.label()).ok_or("not a gadget window")?;
    let m = gadget_manifest(&app, &id)?;
    let inst = load_inst(&app, &id, n);
    let settings = data::settings_get(&instance_dir(&app, &id, n)?, &m.settings);
    let granted = super::load_state(&app)
        .granted
        .get(&id)
        .map(|g| g.iter().cloned().collect())
        .unwrap_or_default();
    Ok(GadgetInfo {
        drag_handle: m
            .gadget
            .get("dragHandle")
            .and_then(Value::as_str)
            .unwrap_or("[data-drag]")
            .chars()
            .take(200)
            .collect(),
        width: m.width,
        height: m.height,
        locked: inst.locked,
        settings,
        granted,
        name: m.name,
        id,
        n,
    })
}

/// Chuột phải trên gadget: hiện menu của bản đó. async: menu popup chặn luồng chính cho tới khi đóng.
#[tauri::command]
pub async fn gadget_menu(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), String> {
    let (id, n) = parse_label(window.label()).ok_or("not a gadget window")?;
    let m = gadget_manifest(&app, &id)?;
    init_menu_handler(&app);
    let menu = build_menu(&app, window.label(), &m, &load_inst(&app, &id, n))
        .map_err(|e| e.to_string())?;
    window.popup_menu(&menu).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn gadget_add(app: AppHandle, id: String) -> Result<u32, String> {
    add(&app, &id)
}

#[tauri::command]
pub fn gadget_remove(app: AppHandle, id: String, n: u32) -> Result<(), String> {
    remove(&app, &id, n)
}

/// Các bản đang mở của mọi gadget (cho trang Addon).
#[tauri::command]
pub fn gadget_list(app: AppHandle) -> Vec<GadgetRef> {
    super::load_state(&app).gadgets
}

#[tauri::command]
pub fn gadget_settings_get(
    app: AppHandle,
    id: String,
    n: u32,
) -> Result<Map<String, Value>, String> {
    let m = gadget_manifest(&app, &id)?;
    Ok(data::settings_get(
        &instance_dir(&app, &id, n)?,
        &m.settings,
    ))
}

#[tauri::command]
pub fn gadget_settings_set(
    app: AppHandle,
    id: String,
    n: u32,
    values: Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let m = gadget_manifest(&app, &id)?;
    let dir = instance_dir(&app, &id, n)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let clean = data::settings_set(&dir, &m.settings, &values)?;
    let _ = app.emit_to(
        label(&id, n).as_str(),
        "gadget-settings",
        serde_json::json!({ "values": clean }),
    );
    Ok(clean)
}

/// `this.instance.storage` (riêng từng bản). id, n lấy từ nhãn cửa sổ gọi.
#[tauri::command]
pub fn gadget_storage(
    app: AppHandle,
    window: tauri::WebviewWindow,
    op: String,
    key: Option<String>,
    value: Option<Value>,
) -> Result<Value, String> {
    let (id, n) = parse_label(window.label()).ok_or("not a gadget window")?;
    gadget_manifest(&app, &id)?;
    let (result, _) = data::storage_op(&instance_dir(&app, &id, n)?, &op, key.as_deref(), value)?;
    Ok(result)
}

// Kéo gadget: bấm nằm trong iframe sandbox (tiến trình riêng của WebView2) nên kéo kiểu Windows
// (`start_dragging`) không ăn. SDK giữ chuột trong iframe và gửi độ dời; Rust dời cửa sổ.

/// Bắt đầu kéo. Trả false nếu bản này đang khoá vị trí.
#[tauri::command]
pub fn gadget_drag_start(app: AppHandle, window: tauri::WebviewWindow) -> Result<bool, String> {
    let (id, n) = parse_label(window.label()).ok_or("not a gadget window")?;
    if load_inst(&app, &id, n).locked {
        return Ok(false);
    }
    let p = window.outer_position().map_err(|e| e.to_string())?;
    DRAG_FROM
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(window.label().to_string(), (p.x, p.y));
    Ok(true)
}

/// Dời cửa sổ `dx`, `dy` px CSS so với lúc bắt đầu kéo.
#[tauri::command]
pub fn gadget_drag_move(window: tauri::WebviewWindow, dx: f64, dy: f64) -> Result<(), String> {
    if !(dx.is_finite() && dy.is_finite()) {
        return Ok(());
    }
    let from = DRAG_FROM
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|m| m.get(window.label()).copied());
    let Some((x, y)) = from else {
        return Ok(());
    };
    let s = window.scale_factor().unwrap_or(1.0);
    let to = tauri::PhysicalPosition::new(x + (dx * s).round() as i32, y + (dy * s).round() as i32);
    window.set_position(to).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn gadget_drag_end(window: tauri::WebviewWindow) {
    if let Some(m) = DRAG_FROM.lock().unwrap().as_mut() {
        m.remove(window.label());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip() {
        assert_eq!(label("clock", 3), "gadget-clock-3");
        assert_eq!(parse_label("gadget-clock-3"), Some(("clock".into(), 3)));
        assert_eq!(
            parse_label("gadget-cpu-ram-12"),
            Some(("cpu-ram".into(), 12))
        );
        assert_eq!(parse_label("gadget-clock"), None);
        assert_eq!(parse_label("app-clock-1"), None);
    }
}
