//! Giao thức nội bộ `miecat://` (trên Windows là `http://miecat.localhost/`):
//!
//! - `/__sdk.js`               SDK (`MieAddon`, `MieCat`, …)
//! - `/__frame/<id>`           trang HTML chạy addon (nạp trong `<iframe sandbox="allow-scripts">`)
//! - `/__boot/<id>.js`         script khởi động: import SDK + addon rồi gọi `boot()`
//! - `/addons/<id>/<path>`     file của addon (`/skins/<id>/<path>`: tên cũ, vẫn chạy)
//! - `/pages/<id>/<path>`      trang tương tác của Mie (xem `crate::pages`), `/__page-sdk.js` SDK của trang,
//!   `/__ui.css` bộ giao diện dùng chung, `/__lib/<name>` thư viện đóng gói cho trang (Chart.js)
//!
//! Bảo mật: addon chạy trong iframe sandbox (origin rỗng, không gọi được Tauri). CSP của trang addon
//! chỉ cho nạp SDK và file trong chính thư mục addon đó; mạng ra ngoài (https) chỉ tới domain trong
//! quyền `network:<domain>` và iframe chỉ tới domain trong `frame:<domain>` mà người dùng đã cấp
//! (`*` = mọi domain). Đường dẫn file bị chặn không cho thoát ra ngoài thư mục addon (kể cả qua
//! symlink / junction).

use std::borrow::Cow;
use std::fs;
use std::path::Path;

use tauri::AppHandle;
use tauri::http::{Request, Response, StatusCode, header};

use super::manifest::{safe_relative, valid_id};

pub const SCHEME: &str = "miecat";
/// Gốc URL của giao thức trên Windows (WebView2).
pub const ORIGIN: &str = "http://miecat.localhost";

const SDK: &str = include_str!("../../addon-sdk/mie-sdk.js");
const UI_CSS: &str = include_str!("../../addon-sdk/ui.css");
const PAGE_SDK: &str = include_str!("../../addon-sdk/page-sdk.js");

pub(crate) fn respond(
    status: StatusCode,
    mime: &str,
    body: Vec<u8>,
) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        // Trang addon có origin rỗng (sandbox) nên module script / fetch cần CORS.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header("X-Content-Type-Options", "nosniff")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Cow::Owned(body))
        .unwrap()
}

pub(crate) fn not_found() -> Response<Cow<'static, [u8]>> {
    respond(StatusCode::NOT_FOUND, "text/plain", b"not found".to_vec())
}

/// Nguồn CSP (https) cho các quyền `<prefix><domain>` trong `perms`; `*` → mọi nguồn https.
fn web_sources(perms: &[String], prefix: &str) -> String {
    let mut out = String::new();
    for d in perms.iter().filter_map(|p| p.strip_prefix(prefix)) {
        if d == "*" {
            return " https:".into();
        }
        out.push_str(&format!(" https://{d}"));
    }
    out
}

/// CSP cho trang chạy addon `id`: SDK + thư mục của addon đó, cộng domain trong các quyền
/// `network:` (fetch / ảnh / script / style / font / media) và `frame:` (iframe) đã cấp (`granted`).
pub fn frame_csp(id: &str, granted: &[String]) -> String {
    let own = format!("{ORIGIN}/addons/{id}/ {ORIGIN}/skins/{id}/");
    let net = web_sources(granted, "network:");
    let frames = web_sources(granted, "frame:");
    let frame_src = if frames.is_empty() {
        " 'none'".to_string()
    } else {
        frames
    };
    format!(
        "default-src 'none'; script-src {ORIGIN}/__sdk.js {ORIGIN}/__boot/{id}.js {own}{net}; \
         style-src {ORIGIN}/__sdk/ui.css {own} 'unsafe-inline'{net}; img-src {own} data: blob:{net}; \
         font-src {own}{net}; media-src {own} blob:{net}; connect-src {own}{net}; frame-src{frame_src}; \
         base-uri 'none'; form-action 'none'"
    )
}

pub fn mime_of(path: &Path) -> &'static str {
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
        "txt" | "md" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
}

pub fn handle(app: &AppHandle, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = request.uri().path().trim_start_matches('/');

    if path == "__sdk.js" {
        return respond(
            StatusCode::OK,
            "text/javascript; charset=utf-8",
            SDK.as_bytes().to_vec(),
        );
    }
    if path == "__page-sdk.js" {
        return respond(
            StatusCode::OK,
            "text/javascript; charset=utf-8",
            PAGE_SDK.as_bytes().to_vec(),
        );
    }
    if let Some(name) = path.strip_prefix("__lib/") {
        return match crate::page_templates::LIBS.iter().find(|(n, _)| *n == name) {
            Some((n, bytes)) => respond(StatusCode::OK, mime_of(Path::new(n)), bytes.to_vec()),
            None => not_found(),
        };
    }
    if let Some(rest) = path.strip_prefix("pages/") {
        return crate::pages::serve(app, rest);
    }
    if path == "__sdk/ui.css" || path == "__ui.css" {
        return respond(
            StatusCode::OK,
            "text/css; charset=utf-8",
            UI_CSS.as_bytes().to_vec(),
        );
    }
    if let Some(id) = path.strip_prefix("__frame/") {
        // Chỉ addon chạy code và đang bật mới có trang.
        let Some((_, m)) = super::runnable(app, id) else {
            return not_found();
        };
        let granted = super::load_state(app)
            .granted
            .get(id)
            .cloned()
            .unwrap_or_default();
        let perms: Vec<String> = m
            .permissions
            .into_iter()
            .filter(|p| granted.contains(p))
            .collect();
        let html = format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"><style>html,body{{margin:0;height:100%;\
             overflow:hidden;background:transparent}}#root{{position:absolute;inset:0}}</style>\
             <script type=\"module\" src=\"{ORIGIN}/__boot/{id}.js\"></script></head>\
             <body><div id=\"root\"></div></body></html>"
        );
        let mut r = respond(
            StatusCode::OK,
            "text/html; charset=utf-8",
            html.into_bytes(),
        );
        if let Ok(v) = frame_csp(id, &perms).parse() {
            r.headers_mut().insert("Content-Security-Policy", v);
        }
        return r;
    }
    if let Some(file) = path.strip_prefix("__boot/") {
        let Some(id) = file.strip_suffix(".js") else {
            return not_found();
        };
        let Some((_, m)) = super::runnable(app, id) else {
            return not_found();
        };
        let kind = serde_json::to_string(&m.kind).unwrap_or_default();
        let js = format!(
            "import {{ boot }} from \"{ORIGIN}/__sdk.js\";\n\
             import Addon from \"{ORIGIN}/addons/{id}/{}\";\n\
             boot(Addon, {kind});\n",
            m.entry
        );
        return respond(
            StatusCode::OK,
            "text/javascript; charset=utf-8",
            js.into_bytes(),
        );
    }
    let rest = path
        .strip_prefix("addons/")
        .or_else(|| path.strip_prefix("skins/"));
    if let Some(rest) = rest {
        let Some((id, file)) = rest.split_once('/') else {
            return not_found();
        };
        let (Some(rel), true) = (safe_relative(file), valid_id(id)) else {
            return not_found();
        };
        let Some(base) = super::addon_path(app, id) else {
            return not_found();
        };
        let full = base.join(&rel);
        // Chặn symlink / junction trỏ ra ngoài thư mục addon.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csp_is_scoped_to_the_addon() {
        let c = frame_csp("ginger", &[]);
        assert!(c.contains("connect-src http://miecat.localhost/addons/ginger/ "));
        assert!(c.contains("script-src http://miecat.localhost/__sdk.js"));
        assert!(!c.contains("script-src http://miecat.localhost;"));
        assert!(c.contains("frame-src 'none'"));
        assert!(!c.contains("https:"));
    }

    #[test]
    fn csp_follows_network_and_frame_permissions() {
        let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let c = frame_csp("w", &p(&["system", "network:api.x.com", "frame:www.youtube.com"]));
        assert!(c.contains("skins/w/ https://api.x.com; frame-src https://www.youtube.com;"));
        assert!(c.contains("img-src http://miecat.localhost/addons/w/ http://miecat.localhost/skins/w/ data: blob: https://api.x.com;"));
        let c = frame_csp("w", &p(&["network:a.com", "network:*", "frame:*"]));
        assert!(c.contains("connect-src http://miecat.localhost/addons/w/ http://miecat.localhost/skins/w/ https:;"));
        assert!(c.contains("frame-src https:;"));
    }
}
