//! Skin mèo dạng plugin ngoài.
//!
//! Mỗi skin là một thư mục `%APPDATA%\com.miecat.app\cats\<id>\` gồm `manifest.json` và một ES module
//! (mặc định `cat.js`) export một class kế thừa `MieCat` (SDK, xem `cat-sdk/mie-cat-sdk.js`).
//!
//! App phục vụ skin qua giao thức nội bộ `miecat://` (trên Windows là `http://miecat.localhost/`):
//! - `/__sdk.js`               SDK
//! - `/__frame/<id>`           trang HTML chạy skin (nạp trong `<iframe sandbox="allow-scripts">`)
//! - `/__boot/<id>.js`         script khởi động: import SDK + skin rồi gọi `boot()`
//! - `/skins/<id>/<path>`      file của skin
//!
//! Bảo mật: skin chạy trong iframe sandbox (origin rỗng, không gọi được Tauri), CSP của trang skin
//! cấm mọi kết nối mạng; đường dẫn file bị chặn không cho thoát ra ngoài thư mục skin.

use std::borrow::Cow;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Emitter, Manager};

pub const SCHEME: &str = "miecat";
/// Gốc URL của giao thức trên Windows (WebView2).
const ORIGIN: &str = "http://miecat.localhost";

const SDK: &str = include_str!("../cat-sdk/mie-cat-sdk.js");
const GINGER_MANIFEST: &str = include_str!("../cat-sdk/ginger/manifest.json");
const GINGER_JS: &str = include_str!("../cat-sdk/ginger/cat.js");
const MOCHI_MANIFEST: &str = include_str!("../cat-sdk/mochi/manifest.json");
const MOCHI_JS: &str = include_str!("../cat-sdk/mochi/cat.js");
const MOCHI_SOUNDS: [(&str, &[u8]); 5] = [
    (
        "mochi/sounds/sparkle.wav",
        include_bytes!("../cat-sdk/mochi/sounds/sparkle.wav"),
    ),
    (
        "mochi/sounds/pop.wav",
        include_bytes!("../cat-sdk/mochi/sounds/pop.wav"),
    ),
    (
        "mochi/sounds/boing.wav",
        include_bytes!("../cat-sdk/mochi/sounds/boing.wav"),
    ),
    (
        "mochi/sounds/purr.wav",
        include_bytes!("../cat-sdk/mochi/sounds/purr.wav"),
    ),
    (
        "mochi/sounds/whoosh.wav",
        include_bytes!("../cat-sdk/mochi/sounds/whoosh.wav"),
    ),
];
const SKINS_README: &str = include_str!("../../docs/cat-skins.md");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: String,
    /// Mô tả: chuỗi, hoặc object theo ngôn ngữ {"en": "...", "vi": "..."}
    #[serde(default)]
    pub description: Value,
    /// Kích thước khung vẽ (CSS px), tối đa 220 x 200
    pub width: u32,
    pub height: u32,
}

#[derive(Deserialize)]
struct Manifest {
    name: Option<String>,
    author: Option<String>,
    version: Option<String>,
    description: Option<Value>,
    entry: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

pub fn skins_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("cats"))
}

/// id hợp lệ: chữ thường, số, `-`, `_`, tối đa 40 ký tự, không trùng skin có sẵn.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id != "mie"
        && id != "classic"
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn read_manifest(dir: &Path) -> Option<Manifest> {
    let s = fs::read_to_string(dir.join("manifest.json")).ok()?;
    serde_json::from_str(&s).ok()
}

/// Đường dẫn tương đối an toàn (không `..`, không tuyệt đối, chỉ ký tự bình thường).
fn safe_relative(path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.contains('\\') || path.contains(':') {
        return None;
    }
    let p = Path::new(path);
    if p.components().all(|c| matches!(c, Component::Normal(_))) {
        Some(p.to_path_buf())
    } else {
        None
    }
}

fn entry_of(m: &Manifest) -> String {
    m.entry
        .clone()
        .filter(|e| safe_relative(e).is_some() && e.ends_with(".js"))
        .unwrap_or_else(|| "cat.js".into())
}

/// FNV-1a 64-bit: dấu vân tay ổn định giữa các lần chạy để biết file mẫu có bị sửa không.
fn fingerprint(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Tạo thư mục skin, README và các skin mẫu "ginger", "mochi". File mẫu do app ghi được lưu dấu trong
/// `.mie-examples.json`: bản mới của app chỉ cập nhật những file người dùng chưa sửa.
pub fn install_examples(app: &AppHandle) {
    let Some(dir) = skins_dir(app) else { return };
    if fs::create_dir_all(dir.join("ginger")).is_err()
        || fs::create_dir_all(dir.join("mochi").join("sounds")).is_err()
    {
        return;
    }
    let marker_path = dir.join(".mie-examples.json");
    let marker_file = fs::read_to_string(&marker_path).ok();
    // Chưa có dấu (bản app cũ): coi các file mẫu đang có là chưa sửa.
    let first_run = marker_file.is_none();
    let mut marks: serde_json::Map<String, Value> = marker_file
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let texts = [
        ("README.md", SKINS_README),
        ("ginger/manifest.json", GINGER_MANIFEST),
        ("ginger/cat.js", GINGER_JS),
        ("mochi/manifest.json", MOCHI_MANIFEST),
        ("mochi/cat.js", MOCHI_JS),
    ];
    let files = texts
        .iter()
        .map(|(rel, s)| (*rel, s.as_bytes()))
        .chain(MOCHI_SOUNDS);
    for (rel, content) in files {
        let path = dir.join(rel);
        let write = match fs::read(&path) {
            Err(_) => true,
            Ok(current) => {
                let untouched = first_run
                    || marks.get(rel).and_then(Value::as_str)
                        == Some(fingerprint(&current).as_str());
                untouched && current != content
            }
        };
        if write && fs::write(&path, content).is_err() {
            continue;
        }
        if write || first_run {
            marks.insert(rel.into(), Value::String(fingerprint(content)));
        }
    }
    let _ = fs::write(
        &marker_path,
        serde_json::to_string_pretty(&marks).unwrap_or_default(),
    );
}

#[tauri::command]
pub fn list_cat_skins(app: AppHandle) -> Vec<SkinInfo> {
    let Some(dir) = skins_dir(&app) else {
        return vec![];
    };
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let id = entry.file_name().to_string_lossy().to_string();
        if !valid_id(&id) || !entry.path().is_dir() {
            continue;
        }
        let Some(m) = read_manifest(&entry.path()) else {
            continue;
        };
        if !entry.path().join(entry_of(&m)).is_file() {
            continue;
        }
        out.push(SkinInfo {
            name: m.name.clone().unwrap_or_else(|| id.clone()),
            author: m.author.clone().unwrap_or_default(),
            version: m.version.clone().unwrap_or_default(),
            description: m.description.clone().unwrap_or(Value::Null),
            width: m.width.unwrap_or(190).clamp(60, 220),
            height: m.height.unwrap_or(162).clamp(60, 200),
            id,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[tauri::command]
pub fn open_cats_dir(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = skins_dir(&app).ok_or("no app data dir")?;
    let _ = fs::create_dir_all(&dir);
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Launcher bấm nút hành động → chuyển sang cửa sổ mèo.
#[tauri::command]
pub fn cat_action(app: AppHandle, id: String) {
    let _ = app.emit_to("main", "cat-action", id);
}

// ---------- Giao thức miecat:// ----------

fn respond(status: StatusCode, mime: &str, body: Vec<u8>) -> Response<Cow<'static, [u8]>> {
    let mut b = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        // Trang skin có origin rỗng (sandbox) nên module script cần CORS.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header("X-Content-Type-Options", "nosniff")
        .header(header::CACHE_CONTROL, "no-store");
    if mime.starts_with("text/html") {
        b = b.header(
            "Content-Security-Policy",
            format!(
                "default-src 'none'; script-src {ORIGIN}; style-src {ORIGIN} 'unsafe-inline'; \
                 img-src {ORIGIN} data:; font-src {ORIGIN}; media-src {ORIGIN}; base-uri 'none'; form-action 'none'"
            ),
        );
    }
    b.body(Cow::Owned(body)).unwrap()
}

fn not_found() -> Response<Cow<'static, [u8]>> {
    respond(StatusCode::NOT_FOUND, "text/plain", b"not found".to_vec())
}

fn mime_of(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        "woff2" => "font/woff2",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

pub fn handle_protocol(
    app: &AppHandle,
    request: &Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let path = request.uri().path().trim_start_matches('/');
    let Some(dir) = skins_dir(app) else {
        return not_found();
    };

    if path == "__sdk.js" {
        return respond(
            StatusCode::OK,
            "text/javascript; charset=utf-8",
            SDK.as_bytes().to_vec(),
        );
    }
    if let Some(id) = path.strip_prefix("__frame/") {
        if !valid_id(id) {
            return not_found();
        }
        let html = format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"><style>html,body{{margin:0;height:100%;\
             overflow:hidden;background:transparent}}#root{{position:absolute;inset:0}}</style>\
             <script type=\"module\" src=\"{ORIGIN}/__boot/{id}.js\"></script></head>\
             <body><div id=\"root\"></div></body></html>"
        );
        return respond(
            StatusCode::OK,
            "text/html; charset=utf-8",
            html.into_bytes(),
        );
    }
    if let Some(file) = path.strip_prefix("__boot/") {
        let Some(id) = file.strip_suffix(".js").filter(|id| valid_id(id)) else {
            return not_found();
        };
        let Some(m) = read_manifest(&dir.join(id)) else {
            return not_found();
        };
        let js = format!(
            "import {{ boot }} from \"{ORIGIN}/__sdk.js\";\n\
             import Skin from \"{ORIGIN}/skins/{id}/{}\";\n\
             boot(Skin);\n",
            entry_of(&m)
        );
        return respond(
            StatusCode::OK,
            "text/javascript; charset=utf-8",
            js.into_bytes(),
        );
    }
    if let Some(rest) = path.strip_prefix("skins/") {
        let Some((id, file)) = rest.split_once('/') else {
            return not_found();
        };
        let Some(rel) = safe_relative(file) else {
            return not_found();
        };
        if !valid_id(id) {
            return not_found();
        }
        let base = dir.join(id);
        let full = base.join(&rel);
        // Chặn symlink / junction trỏ ra ngoài thư mục skin.
        let (Ok(cb), Ok(cf)) = (base.canonicalize(), full.canonicalize()) else {
            return not_found();
        };
        if !cf.starts_with(&cb) || !cf.is_file() {
            return not_found();
        }
        return match fs::read(&cf) {
            Ok(bytes) => respond(StatusCode::OK, mime_of(&cf), bytes),
            Err(_) => not_found(),
        };
    }
    not_found()
}
