mod addon_dev;
mod addon_tools;
mod addons;
mod approval;
mod bridge;
mod claude;
mod events;
mod history;
mod i18n;
mod inbox;
mod mcp;
mod memory;
mod office;
mod page_templates;
mod page_tools;
mod page_writer;
mod pages;
mod permissions;
mod public_mcp;
mod schedule;
mod settings;
mod shell;
mod store;
mod todo;
mod tools;
mod voice;

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// `mie-cat.exe --mcp`: chạy MCP server cho Claude CLI thay vì mở app.
pub fn run_mcp() {
    mcp::serve();
}

/// Vùng "thân mèo" trong cửa sổ (đơn vị logical px, tính từ góc trên-trái cửa sổ).
/// Chuột nằm trong vùng này thì cửa sổ nhận click; ngoài vùng này thì click xuyên qua.
#[derive(Clone, Copy)]
struct HitRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

struct CatState {
    hit: Mutex<Option<HitRect>>,
    /// Hệ số phóng to của con mèo (cài đặt "Cỡ mèo"). Cả cửa sổ lẫn WebView được phóng theo hệ số
    /// này (WebView zoom), nên trang web luôn thấy khung 220x210 CSS px; vùng bấm (CSS px) và toạ độ
    /// chuột (logical px) được quy đổi ở đây.
    zoom: Mutex<f64>,
}

impl Default for CatState {
    fn default() -> Self {
        Self {
            hit: Mutex::new(None),
            zoom: Mutex::new(1.0),
        }
    }
}

/// Kích thước gốc của cửa sổ mèo (logical px, khớp `tauri.conf.json`).
const CAT_BASE_W: f64 = 220.0;
/// Cao hơn con mèo (tối đa 200): phần trên trong suốt, chừa chỗ cho bong bóng chat mọc lên.
const CAT_BASE_H: f64 = 320.0;

/// Đổi cỡ mèo: phóng cửa sổ + WebView theo `scale`, giữ nguyên mép dưới và tâm ngang của mèo.
pub(crate) fn apply_cat_scale(app: &AppHandle, scale: f32) {
    let zoom = f64::from(settings::clamp_cat_scale(scale));
    *app.state::<CatState>().zoom.lock().unwrap() = zoom;
    let Some(win) = app.get_webview_window(MAIN) else {
        return;
    };
    let _ = win.set_zoom(zoom);
    let (Ok(pos), Ok(size), Ok(sf)) = (win.outer_position(), win.outer_size(), win.scale_factor())
    else {
        return;
    };
    let new_w = (CAT_BASE_W * zoom * sf).round() as i32;
    let new_h = (CAT_BASE_H * zoom * sf).round() as i32;
    if new_w == size.width as i32 && new_h == size.height as i32 {
        return;
    }
    let center = pos.x + size.width as i32 / 2;
    let bottom = pos.y + size.height as i32;
    let mut x = center - new_w / 2;
    let y = bottom - new_h;
    // Đừng để mèo phình ra ngoài màn hình đang đứng.
    if let Ok(Some(m)) = win.current_monitor() {
        let (mx, mw) = (m.position().x, m.size().width as i32);
        x = x.min(mx + mw - new_w).max(mx);
    }
    let _ = win.set_size(PhysicalSize::new(new_w as u32, new_h as u32));
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

/// Frontend gọi mỗi khi hình mèo đổi kích thước / vị trí để cập nhật vùng bấm được.
#[tauri::command]
fn set_hit_rect(state: tauri::State<CatState>, x: f64, y: f64, w: f64, h: f64) {
    *state.hit.lock().unwrap() = Some(HitRect { x, y, w, h });
}

/// Log từ frontend, in ra terminal chạy app.
#[tauri::command]
fn js_log(msg: String) {
    println!("[web] {msg}");
}

const MAIN: &str = "main";
const LAUNCHER: &str = "launcher";
static LAUNCHER_PLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Gửi một sự kiện cho con mèo (cửa sổ "main"): skin nào cũng nhận được qua `CatView.emit`.
/// Tên: chat, taskAdded, taskDone, launcher (sự kiện chuột / giờ do chính cửa sổ mèo tạo).
pub(crate) fn cat_event(app: &AppHandle, name: &str, data: serde_json::Value) {
    let _ = app.emit_to(
        MAIN,
        "cat-event",
        serde_json::json!({ "name": name, "data": data }),
    );
}

// ---------- Launcher (Ctrl + Shift + Space) ----------

/// Hiện launcher giữa màn hình đang có con trỏ chuột, hơi lệch lên trên như Spotlight.
/// `view`: "search" (luôn về ô tìm kiếm), "previous" (màn hình trước đó), hoặc tên một
/// công cụ: "todo", "events", "schedules", "settings", "chat".
fn show_launcher(app: &AppHandle, view: &str) {
    let Some(win) = app.get_webview_window(LAUNCHER) else {
        return;
    };
    // Launcher là một cửa sổ bình thường (kéo, đổi cỡ được): chỉ đặt giữa màn hình lần mở đầu,
    // sau đó giữ chỗ và cỡ bạn đã chọn.
    if !LAUNCHER_PLACED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let monitor = app
            .cursor_position()
            .ok()
            .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
            .or_else(|| win.primary_monitor().ok().flatten());
        if let (Some(m), Ok(size)) = (monitor, win.outer_size()) {
            let a = m.work_area();
            let x = a.position.x + (a.size.width as i32 - size.width as i32) / 2;
            let y = a.position.y + ((a.size.height as i32 - size.height as i32) / 5).max(0);
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    }
    let was_visible = win.is_visible().unwrap_or(false);
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit_to(
        LAUNCHER,
        "launcher-shown",
        serde_json::json!({ "view": view }),
    );
    if !was_visible {
        cat_event(app, "launcher", serde_json::json!({ "open": true }));
    }
}

/// Mở launcher ở một màn hình (dùng từ module khác, ví dụ "addons").
pub(crate) fn show_launcher_view(app: &AppHandle, view: &str) {
    show_launcher(app, view);
}

#[tauri::command]
fn hide_launcher(app: AppHandle) {
    if let Some(w) = app.get_webview_window(LAUNCHER)
        && w.is_visible().unwrap_or(false)
    {
        let _ = w.hide();
        cat_event(&app, "launcher", serde_json::json!({ "open": false }));
    }
}

#[tauri::command]
fn open_launcher(app: AppHandle, view: Option<String>) {
    show_launcher(&app, view.as_deref().unwrap_or("search"));
}

/// Đặt mèo ở góc dưới-phải màn hình chính, ngay trên taskbar.
fn place_bottom_right(win: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = win.primary_monitor()? else {
        return Ok(());
    };
    let area = monitor.work_area();
    let size = win.outer_size()?;
    let margin = (40.0 * monitor.scale_factor()) as i32;
    let x = area.position.x + area.size.width as i32 - size.width as i32 - margin;
    let y = area.position.y + area.size.height as i32 - size.height as i32;
    #[cfg(debug_assertions)]
    println!(
        "[mie] monitor={:?} pos={:?} work_area={:?} scale={} win={:?} -> ({x},{y})",
        monitor.name(),
        monitor.position(),
        area,
        monitor.scale_factor(),
        size
    );
    win.set_position(PhysicalPosition::new(x, y))
}

/// Vòng lặp nền: theo dõi con trỏ chuột, bật/tắt click-through tuỳ chuột có nằm trên mèo hay không.
/// Tauri không có hit-test theo vùng, nên đây là cách phổ biến cho desktop pet.
fn spawn_click_through_loop(app: AppHandle) {
    thread::spawn(move || {
        let mut ignoring: Option<bool> = None;
        // Vị trí con trỏ gửi lần trước (logical px so với cửa sổ mèo), để mắt mèo nhìn theo.
        let mut last_sent: Option<(f64, f64)> = None;
        loop {
            thread::sleep(Duration::from_millis(40));
            let Some(win) = app.get_webview_window(MAIN) else {
                continue;
            };
            if !win.is_visible().unwrap_or(false) {
                continue;
            }
            let (Ok(cursor), Ok(pos), Ok(scale)) = (
                win.cursor_position(),
                win.outer_position(),
                win.scale_factor(),
            ) else {
                continue;
            };
            // Đổi sang CSS px của trang (trang bị phóng `zoom` lần so với logical px).
            let zoom = *app.state::<CatState>().zoom.lock().unwrap();
            let lx = (cursor.x - pos.x as f64) / scale / zoom;
            let ly = (cursor.y - pos.y as f64) / scale / zoom;
            // Chỉ gửi khi chuột thật sự di chuyển (> 3 px) để không tốn IPC.
            let moved = last_sent.is_none_or(|(x, y)| (x - lx).abs() > 3.0 || (y - ly).abs() > 3.0);
            if moved {
                last_sent = Some((lx, ly));
                let _ = app.emit_to(MAIN, "cursor", serde_json::json!({ "x": lx, "y": ly }));
            }
            let hit = *app.state::<CatState>().hit.lock().unwrap();
            let over_cat = match hit {
                Some(r) => lx >= r.x && lx <= r.x + r.w && ly >= r.y && ly <= r.y + r.h,
                // Chưa biết vùng mèo thì cứ cho bấm để không "mất" con mèo.
                None => true,
            };
            let want_ignore = !over_cat;
            if ignoring != Some(want_ignore) && win.set_ignore_cursor_events(want_ignore).is_ok() {
                ignoring = Some(want_ignore);
            }
        }
    });
}

fn toggle_cat(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(MAIN) {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        } else {
            let _ = win.show();
        }
    }
}

fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id: &str, label: String, accel: Option<&str>| {
        MenuItem::with_id(app, id, label, true, accel)
    };
    let ask = item(
        "launcher",
        tr!(en: "Search & ask Mie", vi: "Tìm & hỏi Mie", zh: "搜索并询问 Mie", ja: "検索して Mie に質問"),
        Some("Ctrl+Shift+Space"),
    )?;
    let todos = item(
        "todos",
        tr!(en: "To-do", vi: "Việc cần làm", zh: "待办", ja: "タスク"),
        None,
    )?;
    let events = item(
        "events",
        tr!(en: "Events", vi: "Sự kiện", zh: "日程", ja: "予定"),
        None,
    )?;
    let jobs = item(
        "schedules",
        tr!(en: "Schedules", vi: "Lịch chạy", zh: "计划", ja: "スケジュール"),
        None,
    )?;
    let addons = item(
        "addons",
        tr!(en: "Add-ons", vi: "Addon", zh: "扩展", ja: "アドオン"),
        None,
    )?;
    let app_list = addons::enabled_apps(app);
    let apps_label = tr!(en: "Apps", vi: "App", zh: "应用", ja: "アプリ");
    let apps = if app_list.is_empty() {
        let none = MenuItem::with_id(
            app,
            "apps-none",
            tr!(en: "No apps yet", vi: "Chưa có app nào", zh: "还没有应用", ja: "アプリはまだありません"),
            false,
            None::<&str>,
        )?;
        Submenu::with_items(app, apps_label, true, &[&none])?
    } else {
        let items = app_list
            .iter()
            .map(|(id, name)| MenuItem::with_id(app, format!("app:{id}"), name, true, None::<&str>))
            .collect::<tauri::Result<Vec<_>>>()?;
        let refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = items
            .iter()
            .map(|i| i as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
            .collect();
        Submenu::with_items(app, apps_label, true, &refs)?
    };
    let gadgets = gadgets_submenu(app)?;
    let settings = item(
        "settings",
        tr!(en: "Settings", vi: "Cài đặt", zh: "设置", ja: "設定"),
        None,
    )?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let toggle = item(
        "toggle",
        tr!(en: "Show / hide Mie", vi: "Ẩn / hiện Mie", zh: "显示 / 隐藏 Mie", ja: "Mie を表示 / 非表示"),
        None,
    )?;
    let home = item(
        "home",
        tr!(en: "Bring Mie back to the corner", vi: "Gọi Mie về góc màn hình", zh: "让 Mie 回到屏幕角落", ja: "Mie を画面の隅に戻す"),
        None,
    )?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = item(
        "quit",
        tr!(en: "Quit", vi: "Thoát", zh: "退出", ja: "終了"),
        None,
    )?;
    Menu::with_items(
        app,
        &[
            &ask, &todos, &events, &jobs, &apps, &gadgets, &addons, &settings, &sep1, &toggle,
            &home, &sep2, &quit,
        ],
    )
}

/// Submenu "Gadget": mỗi gadget đang bật một mục "thêm lên desktop" (kèm số bản đang mở),
/// và "Ẩn / hiện tất cả gadget".
fn gadgets_submenu(app: &AppHandle) -> tauri::Result<Submenu<tauri::Wry>> {
    let label = tr!(en: "Gadgets", vi: "Gadget", zh: "小组件", ja: "ガジェット");
    let list = addons::enabled_gadgets(app);
    if list.is_empty() {
        let none = MenuItem::with_id(
            app,
            "gadgets-none",
            tr!(en: "No gadgets yet", vi: "Chưa có gadget nào", zh: "还没有小组件", ja: "ガジェットはまだありません"),
            false,
            None::<&str>,
        )?;
        return Submenu::with_items(app, label, true, &[&none]);
    }
    let counts = addons::gadget::counts(app);
    let mut items: Vec<MenuItem<tauri::Wry>> = vec![];
    for (id, name) in &list {
        let n = counts.iter().find(|(g, _)| g == id).map_or(0, |(_, c)| *c);
        let text = if n > 0 {
            tr!(en: "Add {name} ({n} on desktop)", vi: "Thêm {name} (đang có {n})", zh: "添加 {name}（已有 {n} 个）", ja: "{name} を追加（{n} 個表示中）")
        } else {
            tr!(en: "Add {name}", vi: "Thêm {name}", zh: "添加 {name}", ja: "{name} を追加")
        };
        items.push(MenuItem::with_id(
            app,
            format!("gadget:{id}"),
            text,
            true,
            None::<&str>,
        )?);
    }
    let sep = PredefinedMenuItem::separator(app)?;
    let any_open = !counts.is_empty();
    let toggle = MenuItem::with_id(
        app,
        "gadgets-toggle",
        if addons::gadget::hidden() {
            tr!(en: "Show gadgets", vi: "Hiện gadget", zh: "显示小组件", ja: "ガジェットを表示")
        } else {
            tr!(en: "Hide all gadgets", vi: "Ẩn tất cả gadget", zh: "隐藏所有小组件", ja: "すべてのガジェットを隠す")
        },
        any_open,
        None::<&str>,
    )?;
    let mut refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = items
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
        .collect();
    refs.push(&sep);
    refs.push(&toggle);
    Submenu::with_items(app, label, true, &refs)
}

/// Mở app / thêm gadget từ khay. Còn quyền chưa cấp thì mở launcher để hỏi trước.
fn open_addon_from_tray(app: &AppHandle, id: &str, gadget: bool) {
    if addons::has_missing_grants(app, id) {
        show_launcher_view(app, "addons");
        let _ = app.emit_to(LAUNCHER, "addon-use", serde_json::json!({ "id": id }));
        return;
    }
    let r = if gadget {
        addons::gadget::add(app, id).map(|_| ())
    } else {
        addons::window::open(app, id)
    };
    if let Err(e) = r {
        eprintln!("[mie] open add-on \"{id}\": {e}");
    }
}

/// Đổi ngôn ngữ thì dựng lại menu khay.
pub(crate) fn rebuild_tray_menu(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("mie-tray"), build_tray_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let menu = build_tray_menu(app.handle())?;

    TrayIconBuilder::with_id("mie-tray")
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip("Mie Cat")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "launcher" => show_launcher(app, "search"),
            v @ ("todos" | "events" | "schedules" | "addons" | "settings") => {
                show_launcher(app, if v == "todos" { "todo" } else { v })
            }
            id if id.starts_with("app:") => open_addon_from_tray(app, &id[4..], false),
            id if id.starts_with("gadget:") => open_addon_from_tray(app, &id[7..], true),
            "gadgets-toggle" => addons::gadget::toggle_hidden(app),
            "toggle" => toggle_cat(app),
            "home" => {
                if let Some(win) = app.get_webview_window(MAIN) {
                    let _ = place_bottom_right(&win);
                    let _ = win.show();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // Bấm chuột trái vào icon khay = ẩn/hiện mèo.
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_cat(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Chỉ bản dev: cầu nối MCP (mcp-server-tauri) để AI chụp/đọc/điều khiển webview khi phát triển.
    // Không xác thực nên chỉ nghe trên 127.0.0.1; bản release không có plugin này.
    #[cfg(debug_assertions)]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init_with_config(
        tauri_plugin_mcp_bridge::Config::localhost_only(),
    ));
    builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    // Lúc nào cũng mở và đưa con trỏ vào ô tìm kiếm.
                    if event.state() == ShortcutState::Pressed
                        && shortcut.matches(Modifiers::CONTROL | Modifiers::SHIFT, Code::Space)
                    {
                        show_launcher(app, "search");
                    }
                })
                .build(),
        )
        // Addon (skin, gadget, app): http://miecat.localhost/... (xem addons/protocol.rs)
        .register_uri_scheme_protocol(addons::SCHEME, |ctx, request| {
            addons::handle_protocol(ctx.app_handle(), &request)
        })
        // WebView2 có thể quên mức zoom khi trang tải lại (đổi skin): đặt lại mỗi lần tải xong.
        .on_page_load(|webview, payload| {
            if webview.label() == MAIN && payload.event() == PageLoadEvent::Finished {
                let zoom = *webview
                    .app_handle()
                    .state::<CatState>()
                    .zoom
                    .lock()
                    .unwrap();
                let _ = webview.set_zoom(zoom);
            }
        })
        .manage(CatState::default())
        .manage(approval::Approvals::default())
        .manage(addons::AddonsState::default())
        .manage(addons::watch::Watcher::default())
        .manage(pages::PagesWatcher::default())
        .manage(addons::window::CatLimiter::default())
        .manage(addons::sysapi::SysMonitor::default())
        .manage(addons::sysapi::FetchLimiter::default())
        .invoke_handler(tauri::generate_handler![
            set_hit_rect,
            js_log,
            todo::list_tasks,
            todo::add_task,
            todo::set_task_done,
            todo::delete_task,
            todo::snooze_task,
            todo::clear_done,
            hide_launcher,
            open_launcher,
            history::list_history,
            public_mcp::public_mcp_get,
            public_mcp::public_mcp_set,
            public_mcp::public_mcp_tool,
            public_mcp::public_mcp_client_add,
            public_mcp::public_mcp_client_revoke,
            public_mcp::public_mcp_log,
            public_mcp::public_mcp_log_clear,
            tools::run_tool,
            claude::chat_send,
            claude::chat_stop,
            claude::chat_new_session,
            claude::chat_info,
            claude::claude_status,
            claude::chat_open_dir,
            claude::chat_compact,
            voice::voice_typing,
            inbox::chat_attach_path,
            inbox::chat_attach_bytes,
            inbox::chat_open_file,
            memory::memory_list,
            memory::memory_read,
            memory::memory_write,
            memory::memory_delete,
            events::list_events,
            events::add_event,
            events::delete_event,
            schedule::list_jobs,
            schedule::list_runs,
            schedule::add_job,
            schedule::set_job_enabled,
            schedule::delete_job,
            schedule::run_job_now,
            approval::resolve_approval,
            settings::get_settings,
            settings::set_settings,
            addons::list_cat_skins,
            addons::list_addons,
            addons::open_addons_dir,
            addons::set_addon_enabled,
            addons::set_addon_permissions,
            addons::uninstall_addon,
            addons::addon_clear_data,
            addons::addon_storage,
            addons::addon_settings_get,
            addons::addon_settings_set,
            addons::addon_notify,
            addons::addon_clipboard_write,
            addons::get_theme_css,
            addons::addon_inspect_zip_path,
            addons::addon_inspect_zip_bytes,
            addons::addon_install_confirm,
            addons::addon_install_cancel,
            addons::addon_drop_zip,
            addons::addon_migrate,
            addons::addon_migrate_undo,
            addons::addon_create,
            addons::cat_action,
            addons::window::open_addon_app,
            addons::window::addon_app_shown,
            addons::window::addon_app_info,
            addons::window::addon_cat,
            addons::gadget::gadget_info,
            addons::gadget::gadget_menu,
            addons::gadget::gadget_add,
            addons::gadget::gadget_remove,
            addons::gadget::gadget_list,
            addons::gadget::gadget_settings_get,
            addons::gadget::gadget_settings_set,
            addons::gadget::gadget_storage,
            addons::gadget::gadget_drag_start,
            addons::gadget::gadget_drag_move,
            addons::gadget::gadget_drag_end,
            addons::sysapi::addon_system,
            addons::sysapi::addon_battery,
            addons::sysapi::addon_fetch,
            addons::sysapi::addon_mie,
            pages::pages_list,
            pages::page_info,
            pages::page_data,
            pages::page_state,
            pages::page_open,
            pages::page_reveal,
            pages::page_window,
            pages::page_windows,
            pages::page_rename,
            addon_dev::addon_error,
            pages::page_delete,
        ])
        .setup(|app| {
            // %APPDATA%\com.miecat.app\  (tasks, events, schedules, runs, history, settings, claude\)
            let data_dir = app.path().app_data_dir()?;
            app.manage(todo::TodoStore::load(data_dir.join("tasks.json")));
            app.manage(history::HistoryStore::load(data_dir.join("history.json")));
            app.manage(events::EventStore::load(data_dir.join("events.json")));
            app.manage(schedule::JobStore::load(data_dir.join("schedules.json")));
            app.manage(schedule::RunStore::load(data_dir.join("runs.json")));
            app.manage(settings::SettingsStore::load(
                data_dir.join("settings.json"),
            ));
            settings::sync_autostart(app.handle());
            let dev_mode = app.state::<settings::SettingsStore>().get().addon_dev_mode;
            addons::setup(app.handle(), dev_mode);
            app.manage(public_mcp::PublicMcp::load(&data_dir));
            let bridge = bridge::start(app.handle().clone())?;
            bridge::write_endpoint(&data_dir, bridge.port);
            app.manage(claude::setup(&data_dir, &bridge)?);
            pages::setup(app.handle());
            public_mcp::http::apply(app.handle());

            let hotkey = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space);
            if let Err(e) = app.global_shortcut().register(hotkey) {
                eprintln!("[mie] không đăng ký được Ctrl+Shift+Space (app khác đang dùng?): {e}");
            }

            build_tray(app)?;
            let win = app.get_webview_window(MAIN).expect("main window missing");
            let scale = app.state::<settings::SettingsStore>().get().cat_scale;
            apply_cat_scale(app.handle(), scale);
            place_bottom_right(&win)?;
            win.show()?;

            addons::gadget::restore(app.handle(), None);
            spawn_click_through_loop(app.handle().clone());
            todo::spawn_reminder_loop(app.handle().clone());
            schedule::spawn_scheduler(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running Mie Cat")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Ok(dir) = app.path().app_data_dir()
            {
                bridge::remove_endpoint(&dir);
            }
        });
}
