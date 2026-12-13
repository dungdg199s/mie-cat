//! Streamable HTTP cho MCP công khai: `POST http://127.0.0.1:<cổng>/mcp`, header
//! `Authorization: Bearer <token client>`. Trả JSON (không dùng SSE; spec cho phép), không phiên.
//!
//! Bảo mật: chỉ nghe loopback; kiểm tra `Host` (chống DNS rebinding) và `Origin` (trang web trong
//! trình duyệt không gọi được); body tối đa 1 MB; không có CORS.

use std::io::Read;
use std::sync::Arc;
use std::thread;

use serde_json::Value;
use tauri::{AppHandle, Manager};
use tiny_http::{Header, Method, Request, Response, Server};

use super::PublicMcp;
use crate::mcp;

const MAX_BODY: u64 = 1024 * 1024;

#[derive(Default)]
pub struct Status {
    server: Option<Arc<Server>>,
    port: u16,
    pub error: Option<String>,
}

impl Status {
    pub fn running(&self) -> bool {
        self.server.is_some()
    }
}

/// Mở / đóng / đổi cổng máy chủ theo cấu hình hiện tại.
pub fn apply(app: &AppHandle) {
    let state = app.state::<PublicMcp>();
    let cfg = state.config();
    let mut status = state.http.lock().unwrap();
    let want = cfg.enabled.then_some(cfg.port);
    if status.server.is_some() && want == Some(status.port) {
        return;
    }
    if let Some(old) = status.server.take() {
        old.unblock();
    }
    status.error = None;
    let Some(port) = want else {
        return;
    };
    match Server::http(("127.0.0.1", port)) {
        Ok(server) => {
            let server = Arc::new(server);
            status.server = Some(server.clone());
            status.port = port;
            let app = app.clone();
            thread::spawn(move || {
                for req in server.incoming_requests() {
                    let app = app.clone();
                    // Mỗi yêu cầu một luồng: lời gọi cần duyệt có thể chờ người dùng vài phút.
                    thread::spawn(move || respond(&app, req, port));
                }
            });
        }
        Err(e) => {
            eprintln!("[mie] MCP công khai: không mở được cổng {port}: {e}");
            status.error = Some(e.to_string());
        }
    }
}

fn header<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str())
}

/// Host / Origin hợp lệ: đúng loopback và đúng cổng.
fn host_ok(host: &str, port: u16) -> bool {
    let host = host.to_ascii_lowercase();
    ["127.0.0.1", "localhost", "[::1]"]
        .iter()
        .any(|h| host == format!("{h}:{port}"))
}

fn origin_ok(origin: Option<&str>, port: u16) -> bool {
    match origin {
        None => true,
        Some(o) => {
            let o = o.to_ascii_lowercase();
            o.strip_prefix("http://")
                .is_some_and(|rest| host_ok(rest, port))
        }
    }
}

fn bearer(req: &Request) -> Option<String> {
    let v = header(req, "Authorization")?.trim();
    let (scheme, token) = v.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| token.trim().to_string())
}

fn text(code: u16, body: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body).with_status_code(code)
}

fn json_header() -> Header {
    Header::from_bytes("Content-Type", "application/json").unwrap()
}

struct Http<'a> {
    app: &'a AppHandle,
    token: String,
}

impl mcp::Backend for Http<'_> {
    fn tools(&self) -> Result<Value, String> {
        super::list_tools(self.app, &self.token)
    }
    fn call(&self, name: &str, args: &Value) -> Result<Value, String> {
        super::call(self.app, &self.token, name, args)
    }
}

fn respond(app: &AppHandle, mut req: Request, port: u16) {
    let path = req.url().split('?').next().unwrap_or_default().to_string();
    let reply = if path != "/mcp" {
        text(404, "Not found. The MCP endpoint is /mcp")
    } else if !header(&req, "Host").is_some_and(|h| host_ok(h, port)) {
        text(403, "Bad Host header")
    } else if !origin_ok(header(&req, "Origin"), port) {
        text(403, "Requests from web pages are not allowed")
    } else if *req.method() != Method::Post {
        // Không có luồng SSE do máy chủ mở; không có phiên để xoá.
        text(405, "Use POST").with_header(Header::from_bytes("Allow", "POST").unwrap())
    } else {
        match bearer(&req) {
            None => text(401, "Missing Authorization: Bearer <token>")
                .with_header(Header::from_bytes("WWW-Authenticate", "Bearer").unwrap()),
            Some(token) if super::check_token(app, &token).is_err() => {
                text(401, &super::check_token(app, &token).unwrap_err())
                    .with_header(Header::from_bytes("WWW-Authenticate", "Bearer").unwrap())
            }
            Some(token) => rpc(app, &mut req, token),
        }
    };
    let _ = req.respond(reply);
}

fn rpc(app: &AppHandle, req: &mut Request, token: String) -> Response<std::io::Cursor<Vec<u8>>> {
    if req.body_length().is_some_and(|n| n as u64 > MAX_BODY) {
        return text(413, "Request too large");
    }
    let mut body = Vec::new();
    if req
        .as_reader()
        .take(MAX_BODY + 1)
        .read_to_end(&mut body)
        .is_err()
    {
        return text(400, "Could not read the request");
    }
    if body.len() as u64 > MAX_BODY {
        return text(413, "Request too large");
    }
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        return Response::from_string(
            r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#,
        )
        .with_status_code(400)
        .with_header(json_header());
    };
    let backend = Http { app, token };
    let out = match &msg {
        Value::Array(list) => {
            let replies: Vec<Value> = list
                .iter()
                .filter_map(|m| mcp::handle(m, &backend))
                .collect();
            (!replies.is_empty()).then(|| Value::Array(replies))
        }
        m => mcp::handle(m, &backend),
    };
    match out {
        // Chỉ có notification / response: 202, không body.
        None => text(202, ""),
        Some(v) => Response::from_string(v.to_string()).with_header(json_header()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_and_origin() {
        assert!(host_ok("127.0.0.1:47821", 47821));
        assert!(host_ok("LOCALHOST:47821", 47821));
        assert!(!host_ok("127.0.0.1:1", 47821));
        assert!(!host_ok("evil.example:47821", 47821));
        assert!(!host_ok("127.0.0.1", 47821));
        assert!(origin_ok(None, 47821));
        assert!(origin_ok(Some("http://localhost:47821"), 47821));
        assert!(!origin_ok(Some("https://evil.example"), 47821));
        assert!(!origin_ok(Some("null"), 47821));
        assert!(!origin_ok(
            Some("http://127.0.0.1:47821.evil.example"),
            47821
        ));
    }
}
