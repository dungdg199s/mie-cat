//! Trang tương tác của Mie: mỗi trang một thư mục `pages\<id>\` trong thư mục làm việc của Mie.
//!
//! ```text
//! pages\<id>\
//!   page.json    {"title", "template"?, "created", "modified"}
//!   index.html   trang (nạp trong iframe sandbox; mạng / iframe ngoài theo cài đặt `pagesWeb`)
//!   data.json    dữ liệu Mie đưa vào (trang đọc qua `page.data`)
//!   state.json   trạng thái người dùng tạo ra (trang gọi `page.state.set`, host ghi)
//! ```
//!
//! Phục vụ qua giao thức `miecat://` (`/pages/<id>/<path>`, xem `addons::protocol`). Watcher theo dõi
//! thư mục `pages\` để thẻ / cửa sổ đang mở tự tải lại khi Mie sửa file.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{Debouncer, new_debouncer};
use serde::Serialize;
use serde_json::Value;
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::addons::data::write_atomic;
use crate::addons::manifest::safe_relative;
use crate::addons::protocol::{ORIGIN, mime_of, not_found, respond};
use crate::claude::ChatState;

/// Trạng thái trang tối đa (state.json).
pub const STATE_MAX: usize = 256 * 1024;
pub const WINDOW_PREFIX: &str = "page-";

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub fn pages_dir(app: &AppHandle) -> Option<PathBuf> {
    app.try_state::<ChatState>()
        .map(|s| s.work_dir().join("pages"))
}

/// Thư mục của trang `id` (phải có sẵn).
pub fn page_dir(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    if !valid_id(id) {
        return Err(format!("bad page id \"{id}\""));
    }
    let d = pages_dir(app)
        .ok_or("Mie's working folder is not ready")?
        .join(id);
    if !d.join("index.html").is_file() {
        return Err(format!("page \"{id}\" not found"));
    }
    Ok(d)
}

/// CSP của trang `id`: file của trang, SDK, `ui.css`, thư viện đóng gói. `web` (cài đặt "Trang dùng
/// internet", mặc định bật): thêm mọi nguồn https (fetch / ảnh / script / font / media) và iframe tới
/// web ngoài; tắt thì không mạng, không iframe con. Script / style inline được phép (trang một file);
/// trang vẫn nằm trong iframe sandbox (origin rỗng) nên không gọi được Tauri hay API của app.
pub fn page_csp(id: &str, web: bool) -> String {
    let own = format!("{ORIGIN}/pages/{id}/");
    let lib = format!("{ORIGIN}/__lib/");
    let (net, connect, frame) = if web {
        (" https:", "https: wss:", "https:")
    } else {
        ("", "'none'", "'none'")
    };
    format!(
        "default-src 'none'; script-src {ORIGIN}/__page-sdk.js {lib} {own} 'unsafe-inline'{net}; \
         style-src {ORIGIN}/__ui.css {lib} {own} 'unsafe-inline'{net}; img-src {own} data: blob:{net}; \
         font-src {own}{net}; media-src {own} blob:{net}; connect-src {connect}; frame-src {frame}; \
         worker-src 'none'; base-uri 'none'; form-action 'none'"
    )
}

/// Cài đặt "Trang dùng internet".
fn web_allowed(app: &AppHandle) -> bool {
    app.try_state::<crate::settings::SettingsStore>()
        .is_none_or(|s| s.get().pages_web)
}

/// `/pages/<id>/<path>` (`rest` = `<id>/<path>`).
pub fn serve(app: &AppHandle, rest: &str) -> Response<Cow<'static, [u8]>> {
    let Some((id, file)) = rest.split_once('/') else {
        return not_found();
    };
    let file = if file.is_empty() { "index.html" } else { file };
    // state.json do host đọc / ghi qua lệnh, trang không nạp trực tiếp.
    let (Some(rel), true) = (safe_relative(file), valid_id(id)) else {
        return not_found();
    };
    let Some(base) = pages_dir(app).map(|d| d.join(id)) else {
        return not_found();
    };
    let full = base.join(&rel);
    // Chặn symlink / junction trỏ ra ngoài thư mục trang.
    let (Ok(cb), Ok(cf)) = (base.canonicalize(), full.canonicalize()) else {
        return not_found();
    };
    if !cf.starts_with(&cb) || !cf.is_file() {
        return not_found();
    }
    let Ok(bytes) = fs::read(&cf) else {
        return not_found();
    };
    // `mime_of` không trả text/html (file .html của addon không được chạy như trang); trang thì có CSP riêng.
    let is_html = cf
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"));
    let mime = if is_html {
        "text/html; charset=utf-8"
    } else {
        mime_of(&cf)
    };
    let mut r = respond(StatusCode::OK, mime, bytes);
    if let Ok(v) = page_csp(id, web_allowed(app)).parse() {
        r.headers_mut().insert("Content-Security-Policy", v);
    }
    r
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub id: String,
    pub title: String,
    pub template: Option<String>,
    pub created: Option<String>,
    pub modified: Option<String>,
    pub path: String,
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn info_of(id: &str, dir: &Path) -> PageInfo {
    let meta = read_json(&dir.join("page.json")).unwrap_or(Value::Null);
    let s = |k: &str| meta.get(k).and_then(Value::as_str).map(str::to_string);
    PageInfo {
        id: id.to_string(),
        title: s("title")
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| id.to_string()),
        template: s("template"),
        created: s("created"),
        modified: s("modified"),
        path: dir.display().to_string(),
    }
}

pub fn info(app: &AppHandle, id: &str) -> Result<PageInfo, String> {
    Ok(info_of(id, &page_dir(app, id)?))
}

pub fn list(app: &AppHandle) -> Vec<PageInfo> {
    let Some(root) = pages_dir(app) else {
        return vec![];
    };
    let Ok(rd) = fs::read_dir(&root) else {
        return vec![];
    };
    let mut out: Vec<PageInfo> = rd
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().to_string();
            let dir = e.path();
            (valid_id(&id) && dir.join("index.html").is_file()).then(|| info_of(&id, &dir))
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.id.cmp(&b.id)));
    out
}

#[tauri::command]
pub fn pages_list(app: AppHandle) -> Vec<PageInfo> {
    list(&app)
}

#[tauri::command]
pub fn page_info(app: AppHandle, id: String) -> Result<PageInfo, String> {
    info(&app, &id)
}

/// Nội dung data.json (không có / lỗi → null).
#[tauri::command]
pub fn page_data(app: AppHandle, id: String) -> Result<Value, String> {
    Ok(read_json(&page_dir(&app, &id)?.join("data.json")).unwrap_or(Value::Null))
}

/// Đọc / ghi state.json. Ghi thì báo các host khác đang mở cùng trang không cần (chỉ một bản sống).
#[tauri::command]
pub fn page_state(
    app: AppHandle,
    id: String,
    value: Option<Value>,
    set: bool,
) -> Result<Value, String> {
    let path = page_dir(&app, &id)?.join("state.json");
    if !set {
        return Ok(read_json(&path).unwrap_or(Value::Null));
    }
    let v = value.unwrap_or(Value::Null);
    let bytes = serde_json::to_vec(&v).map_err(|e| e.to_string())?;
    if bytes.len() > STATE_MAX {
        return Err(format!(
            "page state is too big ({} KB, max {} KB)",
            bytes.len() / 1024,
            STATE_MAX / 1024
        ));
    }
    write_atomic(&path, &bytes).map_err(|e| e.to_string())?;
    Ok(Value::Null)
}

/// Mở trang trong chat (thẻ trang). Mie (tool) và mục "Trang" gọi lệnh này.
pub fn open_in_chat(app: &AppHandle, id: &str) -> Result<PageInfo, String> {
    let info = info(app, id)?;
    app.emit_to("launcher", "page-open", &info)
        .map_err(|e| e.to_string())?;
    Ok(info)
}

#[tauri::command]
pub fn page_open(app: AppHandle, id: String) -> Result<PageInfo, String> {
    open_in_chat(&app, &id)
}

#[tauri::command]
pub async fn page_reveal(app: AppHandle, id: String) -> Result<(), String> {
    crate::shell::open_folder(&page_dir(&app, &id)?)
}

#[derive(Serialize, Clone)]
struct WindowState<'a> {
    id: &'a str,
    open: bool,
}

/// Mở trang ở cửa sổ riêng (`page-<id>`; đang mở thì đưa lên trước). Báo chat `page-window`
/// để thẻ trong chat nhường (cùng một trang chỉ một bản chạy).
// async: tạo cửa sổ trong lệnh đồng bộ bị treo trên Windows.
#[tauri::command]
pub async fn page_window(app: AppHandle, id: String) -> Result<(), String> {
    let info = info(&app, &id)?;
    let label = format!("{WINDOW_PREFIX}{id}");
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let url = format!("page-window.html?id={id}");
    let win = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(url.into()))
        .title(&info.title)
        .decorations(false)
        .inner_size(560.0, 640.0)
        .min_inner_size(320.0, 280.0)
        .center()
        .visible(false)
        .on_page_load(|w, p| {
            if matches!(p.event(), tauri::webview::PageLoadEvent::Finished) {
                let _ = w.show();
                let _ = w.set_focus();
            }
        })
        .build()
        .map_err(|e| e.to_string())?;
    let _ = app.emit(
        "page-window",
        WindowState {
            id: &id,
            open: true,
        },
    );
    let handle = app.clone();
    win.on_window_event(move |e| {
        if let WindowEvent::Destroyed = e {
            let _ = handle.emit(
                "page-window",
                WindowState {
                    id: &id,
                    open: false,
                },
            );
        }
    });
    Ok(())
}

/// Tên trang tối đa (ký tự).
pub const TITLE_MAX: usize = 80;
/// Thư mục chứa trang đã xoá (không hợp lệ làm id nên không hiện trong danh sách).
pub const TRASH: &str = ".trash";

/// Đổi tên trang (page.json). Báo chat / cửa sổ trang để đổi tiêu đề (`page-meta`).
#[tauri::command]
pub fn page_rename(app: AppHandle, id: String, title: String) -> Result<PageInfo, String> {
    let dir = page_dir(&app, &id)?;
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() || title.chars().count() > TITLE_MAX {
        return Err(format!("page name must be 1-{TITLE_MAX} characters"));
    }
    let path = dir.join("page.json");
    let mut meta = read_json(&path)
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    meta["title"] = Value::String(title.clone());
    let bytes = serde_json::to_vec_pretty(&meta).map_err(|e| e.to_string())?;
    write_atomic(&path, &bytes).map_err(|e| e.to_string())?;
    if let Some(w) = app.get_webview_window(&format!("{WINDOW_PREFIX}{id}")) {
        let _ = w.set_title(&title);
    }
    let info = info_of(&id, &dir);
    let _ = app.emit("page-meta", &info);
    Ok(info)
}

/// Xoá trang: đóng cửa sổ riêng, chuyển thư mục vào `pages/.trash/<id>-<giờ>` (lấy lại được bằng tay),
/// báo chat `page-deleted` để thẻ của trang thôi chạy.
#[tauri::command]
pub fn page_delete(app: AppHandle, id: String) -> Result<(), String> {
    let dir = page_dir(&app, &id)?;
    if let Some(w) = app.get_webview_window(&format!("{WINDOW_PREFIX}{id}")) {
        let _ = w.destroy();
    }
    let trash = dir.parent().ok_or("bad page folder")?.join(TRASH);
    fs::create_dir_all(&trash).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut to = trash.join(format!("{id}-{stamp}"));
    let mut n = 2;
    while to.exists() {
        to = trash.join(format!("{id}-{stamp}-{n}"));
        n += 1;
    }
    fs::rename(&dir, &to).map_err(|e| format!("Cannot delete the page: {e}"))?;
    let _ = app.emit("page-deleted", serde_json::json!({ "id": id }));
    Ok(())
}

/// Trang đang có cửa sổ riêng (chat dùng để biết thẻ nào nhường).
#[tauri::command]
pub fn page_windows(app: AppHandle) -> Vec<String> {
    app.webview_windows()
        .keys()
        .filter_map(|l| l.strip_prefix(WINDOW_PREFIX).map(str::to_string))
        .collect()
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PageChange {
    pub id: String,
    /// Chỉ data.json đổi: host đẩy dữ liệu mới, không tải lại.
    pub data_only: bool,
}

/// Gom đường dẫn đổi thành từng trang. Bỏ state.json (host tự ghi) và file ngoài thư mục trang.
pub fn changes_of(root: &Path, paths: &[PathBuf]) -> Vec<PageChange> {
    let mut out: Vec<PageChange> = Vec::new();
    for p in paths {
        let Ok(rel) = p.strip_prefix(root) else {
            continue;
        };
        let parts: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .collect();
        if parts.len() < 2 || !valid_id(&parts[0]) {
            continue;
        }
        let file = parts[1..].join("/").to_lowercase();
        // state.json do host ghi; page.json chỉ là tên / ngày (không cần tải lại trang).
        if file == "state.json" || file == "page.json" || file.ends_with(".tmp") {
            continue;
        }
        let data = file == "data.json";
        match out.iter_mut().find(|c| c.id == parts[0]) {
            Some(c) => c.data_only &= data,
            None => out.push(PageChange {
                id: parts[0].clone(),
                data_only: data,
            }),
        }
    }
    out
}

#[derive(Default)]
pub struct PagesWatcher(Mutex<Option<Debouncer<RecommendedWatcher>>>);

/// Tạo thư mục `pages\` và theo dõi nó: file đổi thì báo `pages-changed` (danh sách `PageChange`).
pub fn setup(app: &AppHandle) {
    let Some(dir) = pages_dir(app) else { return };
    if let Err(e) = fs::create_dir_all(&dir) {
        eprintln!("[mie] pages dir: {e}");
        return;
    }
    let handle = app.clone();
    let root = dir.clone();
    let deb = new_debouncer(
        Duration::from_millis(300),
        move |res: notify_debouncer_mini::DebounceEventResult| {
            // Mất sự kiện (tràn hàng đợi): bỏ qua, lần sửa sau sẽ báo lại.
            let Ok(notify_debouncer_mini::DebouncedEventBatch::Events(events)) = res else {
                return;
            };
            let paths: Vec<PathBuf> = events.into_iter().map(|e| e.path).collect();
            let changes = changes_of(&root, &paths);
            if !changes.is_empty() {
                let _ = handle.emit("pages-changed", &changes);
            }
        },
    );
    match deb {
        Ok(mut d) => {
            if let Err(e) = d.watcher().watch(&dir, RecursiveMode::Recursive) {
                eprintln!("[mie] pages watcher: {e}");
                return;
            }
            *app.state::<PagesWatcher>().0.lock().unwrap() = Some(d);
        }
        Err(e) => eprintln!("[mie] pages watcher: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        assert!(valid_id("chi-tieu-q4"));
        assert!(!valid_id("-x"));
        assert!(!valid_id("A"));
        assert!(!valid_id("a/b"));
        assert!(!valid_id(".."));
        assert!(!valid_id(""));
    }

    #[test]
    fn csp_blocks_network() {
        let c = page_csp("x", false);
        assert!(c.contains("connect-src 'none'"));
        assert!(c.contains("frame-src 'none'"));
        assert!(!c.contains("https:"));
        assert!(c.contains(&format!("{ORIGIN}/pages/x/")));
    }

    #[test]
    fn csp_opens_web_when_allowed() {
        let c = page_csp("x", true);
        assert!(c.contains("connect-src https: wss:"));
        assert!(c.contains("frame-src https:"));
        assert!(c.contains("img-src http://miecat.localhost/pages/x/ data: blob: https:"));
        assert!(c.contains("worker-src 'none'"));
    }

    #[test]
    fn changes() {
        let root = PathBuf::from(r"C:\w\pages");
        let p = |s: &str| root.join(s);
        let c = changes_of(
            &root,
            &[
                p(r"a\data.json"),
                p(r"b\state.json"),
                p(r"b\page.json"),
                p(r"c\index.html"),
                p(r"c\data.json"),
                p("README.md"),
                p(r"Bad\index.html"),
            ],
        );
        assert_eq!(
            c,
            vec![
                PageChange {
                    id: "a".into(),
                    data_only: true
                },
                PageChange {
                    id: "c".into(),
                    data_only: false
                },
            ]
        );
    }
}
