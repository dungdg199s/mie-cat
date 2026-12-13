//! Cầu nối nội bộ: app lắng nghe 127.0.0.1:<cổng ngẫu nhiên>, tiến trình MCP
//! (`mie-cat.exe --mcp`, do Claude CLI chạy) gửi lệnh gọi công cụ vào đây.
//! Giao thức: mỗi dòng một JSON `{"token","tool","args"}` → một dòng `{"ok","result"|"error"}`.
//!
//! App bên ngoài (MCP công khai, xem public_mcp.rs) gửi `{"client_token","op":"list"|"call",
//! "tool","args"}` thay cho token nội bộ; cổng ghi ở `mcp-endpoint.json` để `--mcp` tìm thấy.
//!
//! Bảo mật: chỉ nghe ở loopback; mỗi lần chạy app sinh token 256-bit ngẫu nhiên (CSPRNG của
//! hệ điều hành), so sánh thời gian hằng; mỗi dòng giới hạn 1 MB. Lệnh gọi qua đây được coi là
//! của Claude (`by = "claude"`), nên `run_command` luôn phải qua thẻ duyệt.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use serde_json::{Value, json};
use tauri::AppHandle;

use crate::{public_mcp, tools};

/// Một yêu cầu lớn hơn chừng này bị coi là bất thường và đóng kết nối.
const MAX_LINE: u64 = 1024 * 1024;

pub struct Bridge {
    pub port: u16,
    pub token: String,
}

fn random_token() -> std::io::Result<String> {
    let mut buf = [0u8; 32];
    getrandom::fill(&mut buf).map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

/// So sánh không lộ thông tin qua thời gian.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Lời gọi từ app bên ngoài: token client, quyền theo Cài đặt → MCP công khai.
fn external(app: &AppHandle, req: &Value) -> Value {
    let token = req
        .get("client_token")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let result = match req.get("op").and_then(Value::as_str) {
        Some("list") => public_mcp::list_tools(app, token),
        Some("call") => {
            let tool = req.get("tool").and_then(Value::as_str).unwrap_or_default();
            let args = req.get("args").cloned().unwrap_or(json!({}));
            public_mcp::call(app, token, tool, &args)
        }
        _ => Err("unknown op".into()),
    };
    match result {
        Ok(result) => json!({ "ok": true, "result": result }),
        Err(error) => json!({ "ok": false, "error": error }),
    }
}

/// Ghi cổng cầu nối cho `mie-cat.exe --mcp` của app bên ngoài (thư mục dữ liệu của user này).
pub fn write_endpoint(dir: &std::path::Path, port: u16) {
    let body = json!({ "port": port, "pid": std::process::id() }).to_string();
    if let Err(e) = std::fs::write(dir.join("mcp-endpoint.json"), body) {
        eprintln!("[mie] không ghi được mcp-endpoint.json: {e}");
    }
}

pub fn remove_endpoint(dir: &std::path::Path) {
    let _ = std::fs::remove_file(dir.join("mcp-endpoint.json"));
}

pub fn start(app: AppHandle) -> std::io::Result<Bridge> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let token = random_token()?;
    let expected = token.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let app = app.clone();
            let expected = expected.clone();
            thread::spawn(move || {
                if let Err(e) = handle(&app, stream, &expected) {
                    eprintln!("[mie] bridge: {e}");
                }
            });
        }
    });
    Ok(Bridge { port, token })
}

fn handle(app: &AppHandle, stream: TcpStream, expected: &str) -> std::io::Result<()> {
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    loop {
        let mut line = String::new();
        let n = (&mut reader).take(MAX_LINE).read_line(&mut line)?;
        if n == 0 {
            return Ok(());
        }
        if !line.ends_with('\n') && n as u64 >= MAX_LINE {
            return Err(std::io::Error::other("request too large"));
        }
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(req) if req.get("client_token").is_some() => external(app, &req),
            Ok(req) => {
                let token = req.get("token").and_then(Value::as_str).unwrap_or_default();
                if constant_time_eq(token.as_bytes(), expected.as_bytes()) {
                    let tool = req.get("tool").and_then(Value::as_str).unwrap_or_default();
                    let args = req.get("args").cloned().unwrap_or(json!({}));
                    // Lời xin phép của Claude Code (chỉ Claude trong Mie, không có ở MCP công khai).
                    if tool == crate::permissions::TOOL {
                        json!({ "ok": true, "result": crate::permissions::decide(app, &args) })
                    } else {
                        match tools::run(app, tool, &args, "claude") {
                            Ok(result) => json!({ "ok": true, "result": result }),
                            Err(error) => json!({ "ok": false, "error": error }),
                        }
                    }
                } else {
                    json!({ "ok": false, "error": "invalid token" })
                }
            }
            Err(e) => json!({ "ok": false, "error": format!("invalid JSON: {e}") }),
        };
        writeln!(writer, "{reply}")?;
        writer.flush()?;
    }
}
