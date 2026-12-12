mod approval;
mod bridge;
mod catskins;
mod claude;
mod events;
mod history;
mod i18n;
mod mcp;
mod schedule;
mod settings;
mod store;
mod todo;
mod tools;

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow, WindowEvent};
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

#[derive(Default)]
struct CatState {
    hit: Mutex<Option<HitRect>>,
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
    if !win.is_visible().unwrap_or(false) {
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
            let lx = (cursor.x - pos.x as f64) / scale;
            let ly = (cursor.y - pos.y as f64) / scale;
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
            &ask, &todos, &events, &jobs, &settings, &sep1, &toggle, &home, &sep2, &quit,
        ],
    )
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
            v @ ("todos" | "events" | "schedules" | "settings") => {
                show_launcher(app, if v == "todos" { "todo" } else { v })
            }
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
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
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
        // Skin mèo dạng plugin: http://miecat.localhost/... (xem catskins.rs)
        .register_uri_scheme_protocol(catskins::SCHEME, |ctx, request| {
            catskins::handle_protocol(ctx.app_handle(), &request)
        })
        .manage(CatState::default())
        .manage(approval::Approvals::default())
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
            tools::run_tool,
            claude::chat_send,
            claude::chat_stop,
            claude::chat_new_session,
            claude::chat_info,
            claude::claude_status,
            claude::chat_open_dir,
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
            catskins::list_cat_skins,
            catskins::open_cats_dir,
            catskins::cat_action,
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
            catskins::install_examples(app.handle());
            let bridge = bridge::start(app.handle().clone())?;
            app.manage(claude::setup(&data_dir, &bridge)?);

            let hotkey = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space);
            if let Err(e) = app.global_shortcut().register(hotkey) {
                eprintln!("[mie] không đăng ký được Ctrl+Shift+Space (app khác đang dùng?): {e}");
            }

            // Launcher tự ẩn khi bấm ra ngoài.
            let launcher = app
                .get_webview_window(LAUNCHER)
                .expect("launcher window missing");
            let handle = app.handle().clone();
            launcher.on_window_event(move |event| {
                if let WindowEvent::Focused(false) = event
                    && let Some(w) = handle.get_webview_window(LAUNCHER)
                    && w.is_visible().unwrap_or(false)
                {
                    let _ = w.hide();
                    cat_event(&handle, "launcher", serde_json::json!({ "open": false }));
                }
            });

            build_tray(app)?;
            let win = app.get_webview_window(MAIN).expect("main window missing");
            place_bottom_right(&win)?;
            win.show()?;

            spawn_click_through_loop(app.handle().clone());
            todo::spawn_reminder_loop(app.handle().clone());
            schedule::spawn_scheduler(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Mie Cat");
}
