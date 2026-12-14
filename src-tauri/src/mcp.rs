//! `mie-cat.exe --mcp`: MCP server qua stdio (JSON-RPC, mỗi dòng một message). Bản thân nó không
//! giữ dữ liệu: mỗi lệnh gọi công cụ được chuyển sang app Mie đang chạy qua cầu nối TCP (bridge.rs).
//!
//! Hai kiểu chạy:
//! - **Claude bên trong Mie**: `MIE_PORT` + `MIE_TOKEN` (Mie tự đặt khi chạy Claude CLI).
//! - **App bên ngoài** (MCP công khai): `MIE_CLIENT_TOKEN` = token client tạo trong Cài đặt;
//!   cổng cầu nối đọc từ `%APPDATA%\com.miecat.app\mcp-endpoint.json`.
//!
//! `handle` (xử lý một message JSON-RPC) dùng chung với máy chủ Streamable HTTP.

use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::tools;

/// Nơi trả lời `tools/list` và `tools/call`.
pub trait Backend {
    fn tools(&self) -> Result<Value, String>;
    fn call(&self, name: &str, args: &Value) -> Result<Value, String>;
}

/// Xử lý một message JSON-RPC. `None` = notification (không trả lời).
pub fn handle(req: &Value, backend: &dyn Backend) -> Option<Value> {
    let id = req.get("id").cloned()?;
    let method = req
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = req.get("params").cloned().unwrap_or(json!({}));
    let error = |code: i64, message: String| json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } });
    let result = match method {
        "initialize" => json!({
            "protocolVersion": params.get("protocolVersion").cloned().unwrap_or(json!("2024-11-05")),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "mie", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Mie is a desktop cat assistant. Its tools manage the user's tasks, calendar events and schedules, and can open things on this computer. Risky tools need the user's approval in Mie."
        }),
        "ping" => json!({}),
        "tools/list" => match backend.tools() {
            Ok(tools) => json!({ "tools": tools }),
            Err(e) => return Some(error(-32001, e)),
        },
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match backend.call(name, &args) {
                Ok(v) => {
                    json!({ "content": [{ "type": "text", "text": v.to_string() }], "isError": false })
                }
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            }
        }
        _ => return Some(error(-32601, format!("Method not supported: {method}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// Gửi một dòng JSON tới cầu nối, đọc một dòng trả lời.
fn bridge_request(port: u16, req: &Value) -> Result<Value, String> {
    let stream = TcpStream::connect(("127.0.0.1", port))
        .map_err(|e| format!("Cannot reach the Mie app (is it running?): {e}"))?;
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    writeln!(writer, "{req}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    let reply: Value = serde_json::from_str(&line).map_err(|e| format!("Bad reply: {e}"))?;
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(reply.get("result").cloned().unwrap_or(Value::Null))
    } else {
        Err(reply
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Unknown error")
            .to_string())
    }
}

/// Claude chạy bên trong Mie: mọi tool, token nội bộ của lần chạy app này.
struct Internal {
    port: u16,
    token: String,
}

impl Backend for Internal {
    fn tools(&self) -> Result<Value, String> {
        let mut list = tools::definitions();
        if let Value::Array(items) = &mut list {
            items.push(crate::permissions::definition());
            if !pages_enabled() {
                items.retain(|t| {
                    !t.get("name")
                        .and_then(Value::as_str)
                        .is_some_and(|n| crate::page_tools::NAMES.contains(&n))
                });
            }
        }
        Ok(list)
    }
    fn call(&self, name: &str, args: &Value) -> Result<Value, String> {
        bridge_request(
            self.port,
            &json!({ "token": self.token, "tool": name, "args": args }),
        )
    }
}

/// Cài đặt "Mie tạo trang tương tác" (đọc thẳng settings.json: tiến trình này không chạy Tauri).
/// Không đọc được → coi như bật (giống mặc định).
fn pages_enabled() -> bool {
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return true;
    };
    let path = PathBuf::from(appdata)
        .join("com.miecat.app")
        .join("settings.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("pagesEnabled").and_then(Value::as_bool))
        .unwrap_or(true)
}

/// App bên ngoài: token client; app quyết định tool nào được dùng.
struct External {
    token: String,
}

/// `%APPDATA%\com.miecat.app\mcp-endpoint.json` (app ghi lúc chạy).
pub fn endpoint_file() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("com.miecat.app")
            .join("mcp-endpoint.json"),
    )
}

/// Cổng cầu nối của app Mie đang chạy. Kiểm tra tiến trình ghi file còn sống (và đúng là Mie),
/// để không gửi token tới một chương trình khác tình cờ dùng lại cổng cũ.
fn endpoint_port() -> Result<u16, String> {
    let not_running = || "The Mie app is not running. Start Mie, then try again.".to_string();
    let path = endpoint_file().ok_or_else(not_running)?;
    let v: Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .ok_or_else(not_running)?;
    let port = v
        .get("port")
        .and_then(Value::as_u64)
        .ok_or_else(not_running)?;
    let pid = v
        .get("pid")
        .and_then(Value::as_u64)
        .ok_or_else(not_running)?;
    if !mie_alive(pid as u32) {
        return Err(not_running());
    }
    u16::try_from(port).map_err(|_| not_running())
}

fn mie_alive(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let pid = Pid::from_u32(pid);
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(pid).is_some_and(|p| {
        p.name()
            .to_string_lossy()
            .to_ascii_lowercase()
            .starts_with("mie")
    })
}

impl Backend for External {
    fn tools(&self) -> Result<Value, String> {
        bridge_request(
            endpoint_port()?,
            &json!({ "client_token": self.token, "op": "list" }),
        )
    }
    fn call(&self, name: &str, args: &Value) -> Result<Value, String> {
        bridge_request(
            endpoint_port()?,
            &json!({ "client_token": self.token, "op": "call", "tool": name, "args": args }),
        )
    }
}

/// Chưa cấu hình: trả lời rõ ràng thay vì im lặng.
struct Unconfigured;

impl Backend for Unconfigured {
    fn tools(&self) -> Result<Value, String> {
        Err(
            "Set MIE_CLIENT_TOKEN to a client token from Mie (Settings → Public MCP → Add client)."
                .into(),
        )
    }
    fn call(&self, _: &str, _: &Value) -> Result<Value, String> {
        self.tools()
    }
}

fn backend_from_env() -> Box<dyn Backend> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    if let (Some(port), Some(token)) = (var("MIE_PORT"), var("MIE_TOKEN"))
        && let Ok(port) = port.parse()
    {
        return Box::new(Internal { port, token });
    }
    match var("MIE_CLIENT_TOKEN") {
        Some(token) => Box::new(External {
            token: token.trim().to_string(),
        }),
        None => Box::new(Unconfigured),
    }
}

pub fn serve() {
    let backend = backend_from_env();
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(req) => handle(&req, backend.as_ref()),
            Err(e) => Some(json!({
                "jsonrpc": "2.0", "id": null,
                "error": { "code": -32700, "message": format!("Parse error: {e}") }
            })),
        };
        if let Some(r) = reply
            && writeln!(stdout, "{r}")
                .and_then(|_| stdout.flush())
                .is_err()
        {
            break;
        }
    }
}
