//! Cửa sổ của addon kiểu app: mỗi app một cửa sổ nhãn `app-<id>`, trang host `addon-app.html`
//! (thanh tiêu đề của Mie + iframe sandbox chứa app). Vị trí và cỡ lưu ở `addon-data\<id>\window.json`.
//!
//! Đây cũng là nơi app nhờ con mèo nói / đổi tâm trạng / làm hành động, có giới hạn tần suất.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use super::manifest::{AddonType, Manifest};

pub const PREFIX: &str = "app-";

/// Giới hạn tần suất lệnh con mèo theo (addon, loại lệnh).
#[derive(Default)]
pub struct CatLimiter(Mutex<HashMap<(String, &'static str), Instant>>);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
struct Bounds {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    #[serde(default)]
    maximized: bool,
}

/// Kích thước cửa sổ theo `window` trong manifest.
#[derive(Debug, PartialEq)]
pub struct WindowOpts {
    pub width: f64,
    pub height: f64,
    pub min_width: f64,
    pub min_height: f64,
    pub resizable: bool,
}

pub fn window_opts(m: &Manifest) -> WindowOpts {
    let num = |k: &str| m.window.get(k).and_then(Value::as_f64);
    let width = f64::from(m.width);
    let height = f64::from(m.height);
    WindowOpts {
        width,
        height,
        min_width: num("minWidth").unwrap_or(240.0).clamp(200.0, width),
        min_height: num("minHeight").unwrap_or(200.0).clamp(160.0, height),
        resizable: m
            .window
            .get("resizable")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    }
}

pub fn label(id: &str) -> String {
    format!("{PREFIX}{id}")
}

fn bounds_path(app: &AppHandle, id: &str) -> Option<PathBuf> {
    super::data_dir_of(app, id)
        .ok()
        .map(|d| d.join("window.json"))
}

fn load_bounds(app: &AppHandle, id: &str) -> Option<Bounds> {
    let text = fs::read_to_string(bounds_path(app, id)?).ok()?;
    let b: Bounds = serde_json::from_str(&text).ok()?;
    [b.x, b.y, b.w, b.h]
        .iter()
        .all(|v| v.is_finite())
        .then_some(b)
}

fn save_bounds(win: &tauri::WebviewWindow, id: &str) {
    let app = win.app_handle();
    let (Ok(scale), Ok(pos), Ok(size)) =
        (win.scale_factor(), win.outer_position(), win.inner_size())
    else {
        return;
    };
    if win.is_minimized().unwrap_or(false) {
        return;
    }
    let maximized = win.is_maximized().unwrap_or(false);
    // Đang phóng to thì giữ cỡ thường lần trước, chỉ ghi lại cờ.
    let b = match (maximized, load_bounds(app, id)) {
        (true, Some(old)) => Bounds { maximized, ..old },
        _ => {
            let p = pos.to_logical::<f64>(scale);
            let s = size.to_logical::<f64>(scale);
            Bounds {
                x: p.x,
                y: p.y,
                w: s.width,
                h: s.height,
                maximized,
            }
        }
    };
    if let Some(path) = bounds_path(app, id)
        && let Some(dir) = path.parent()
        && fs::create_dir_all(dir).is_ok()
        && let Ok(json) = serde_json::to_vec_pretty(&b)
    {
        let _ = super::data::write_atomic(&path, &json);
    }
}

/// Vị trí đã lưu còn nằm (một phần) trên một màn hình đang cắm.
fn on_screen(app: &AppHandle, b: &Bounds) -> bool {
    let Ok(monitors) = app.available_monitors() else {
        return false;
    };
    monitors.iter().any(|m| {
        let s = m.scale_factor();
        let a = m.work_area();
        let (ax, ay) = (a.position.x as f64 / s, a.position.y as f64 / s);
        let (aw, ah) = (a.size.width as f64 / s, a.size.height as f64 / s);
        // Ít nhất 80×40 px của thanh tiêu đề nằm trong vùng làm việc.
        b.x + b.w - 80.0 > ax && b.x + 80.0 < ax + aw && b.y >= ay - 8.0 && b.y + 40.0 < ay + ah
    })
}

/// Mở cửa sổ app `id` (đang mở thì đưa lên trước).
pub fn open(app: &AppHandle, id: &str) -> Result<(), String> {
    let (_, m) = super::runnable(app, id).ok_or("app not found or turned off")?;
    if m.kind != AddonType::App {
        return Err("this add-on is not an app".into());
    }
    let label = label(id);
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    println!("[mie] open app \"{id}\"");
    let o = window_opts(&m);
    let url = format!("addon-app.html?id={id}");
    let mut b = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
        .title(super::display_name(&m.name))
        .decorations(false)
        .resizable(o.resizable)
        .inner_size(o.width, o.height)
        .min_inner_size(o.min_width, o.min_height)
        .visible(false)
        // Hiện khi trang host tải xong (tránh nháy trắng), không phụ thuộc JS của trang.
        .on_page_load(|w, p| {
            if matches!(p.event(), tauri::webview::PageLoadEvent::Finished) {
                let _ = w.show();
                let _ = w.set_focus();
            }
        });
    let saved = load_bounds(app, id).filter(|b| on_screen(app, b));
    match saved {
        Some(s) => {
            let (w, h) = if o.resizable {
                (s.w.max(o.min_width), s.h.max(o.min_height))
            } else {
                (o.width, o.height)
            };
            b = b.inner_size(w, h).position(s.x, s.y);
        }
        None => b = b.center(),
    }
    let win = b.build().map_err(|e| e.to_string())?;
    if saved.is_some_and(|s| s.maximized && o.resizable) {
        let _ = win.maximize();
    }
    let owned = id.to_string();
    let w = win.clone();
    win.on_window_event(move |e| {
        if let WindowEvent::CloseRequested { .. } = e {
            save_bounds(&w, &owned);
        }
    });
    Ok(())
}

/// Đóng cửa sổ app (khi tắt / gỡ addon).
pub fn close(app: &AppHandle, id: &str) {
    if let Some(w) = app.get_webview_window(&label(id)) {
        let _ = w.destroy();
    }
}

// async: tạo cửa sổ trong lệnh đồng bộ bị treo trên Windows (lệnh đồng bộ chạy trên luồng chính).
#[tauri::command]
pub async fn open_addon_app(app: AppHandle, id: String) -> Result<(), String> {
    open(&app, &id)?;
    if let Some(l) = app.get_webview_window("launcher") {
        let _ = l.hide();
    }
    Ok(())
}

/// Host báo trang đã sẵn sàng vẽ: lúc đó mới hiện cửa sổ (tránh nháy trắng).
#[tauri::command]
pub fn addon_app_shown(window: tauri::WebviewWindow) {
    if window.label().starts_with(PREFIX) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Thông tin cho trang host của cửa sổ app.
#[derive(Serialize)]
pub struct AppWindowInfo {
    id: String,
    name: Value,
    icon: Option<String>,
    resizable: bool,
}

#[tauri::command]
pub fn addon_app_info(app: AppHandle, id: String) -> Result<AppWindowInfo, String> {
    let (_, m) = super::runnable(&app, &id).ok_or("app not found or turned off")?;
    if m.kind != AddonType::App {
        return Err("this add-on is not an app".into());
    }
    Ok(AppWindowInfo {
        icon: m.icon.as_ref().map(|i| format!("/addons/{id}/{i}")),
        resizable: window_opts(&m).resizable,
        id,
        name: m.name,
    })
}

const MOODS: [&str; 4] = ["idle", "happy", "alert", "sleep"];

/// App / gadget nhờ con mèo: `op` = say | mood | action.
#[tauri::command]
pub fn addon_cat(
    app: AppHandle,
    limiter: State<CatLimiter>,
    id: String,
    op: String,
    params: Value,
) -> Result<(), String> {
    super::runnable(&app, &id).ok_or("add-on not found or turned off")?;
    let (key, gap): (&'static str, u64) = match op.as_str() {
        "say" => ("say", 2000),
        "mood" => ("mood", 1000),
        "action" => ("action", 3000),
        _ => return Err(format!("unknown cat call \"{op}\"")),
    };
    {
        let mut last = limiter.0.lock().unwrap();
        let now = Instant::now();
        let k = (id.clone(), key);
        if last
            .get(&k)
            .is_some_and(|t| now.duration_since(*t) < Duration::from_millis(gap))
        {
            return Err(format!("too many cat.{op} calls"));
        }
        last.insert(k, now);
    }
    let ms = |def: u64| {
        params
            .get("ms")
            .and_then(Value::as_u64)
            .unwrap_or(def)
            .clamp(500, 10_000)
    };
    let payload = match key {
        "say" => {
            let text: String = params
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .chars()
                .take(120)
                .collect();
            if text.trim().is_empty() {
                return Ok(());
            }
            serde_json::json!({ "op": "say", "text": text, "ms": ms(3000) })
        }
        "mood" => {
            let mood = params.get("mood").and_then(Value::as_str).unwrap_or("");
            if !MOODS.contains(&mood) {
                return Err(format!("unknown mood \"{mood}\""));
            }
            serde_json::json!({ "op": "mood", "mood": mood, "ms": ms(2000) })
        }
        _ => {
            let action: String = params
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .chars()
                .take(40)
                .collect();
            serde_json::json!({ "op": "action", "id": action })
        }
    };
    app.emit_to("main", "cat-command", payload)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_size_from_manifest() {
        let m = super::super::manifest::parse(
            r#"{"manifestVersion":2,"type":"app","window":{"width":400,"height":500,"minWidth":300,"minHeight":900,"resizable":false}}"#,
            "game",
        )
        .unwrap();
        let o = window_opts(&m);
        assert_eq!((o.width, o.height), (400.0, 500.0));
        assert_eq!((o.min_width, o.min_height), (300.0, 500.0));
        assert!(!o.resizable);
    }
}
