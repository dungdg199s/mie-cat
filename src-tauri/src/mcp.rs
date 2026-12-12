//! `mie-cat.exe --mcp`: MCP server qua stdio (JSON-RPC, mỗi dòng một message) để
//! Claude CLI dùng công cụ của Mie. Bản thân nó không giữ dữ liệu: mỗi lệnh gọi công
//! cụ được chuyển sang app Mie đang chạy qua cầu nối TCP (xem bridge.rs).

use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpStream;

use serde_json::{Value, json};

use crate::tools;

fn call_app(tool: &str, args: &Value) -> Result<Value, String> {
    let port = std::env::var("MIE_PORT").map_err(|_| "Thiếu MIE_PORT")?;
    let token = std::env::var("MIE_TOKEN").map_err(|_| "Thiếu MIE_TOKEN")?;
    let stream = TcpStream::connect((
        "127.0.0.1",
        port.parse::<u16>().map_err(|_| "MIE_PORT sai")?,
    ))
    .map_err(|e| format!("Không kết nối được app Mie (app đã tắt?): {e}"))?;
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    writeln!(
        writer,
        "{}",
        json!({ "token": token, "tool": tool, "args": args })
    )
    .map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    let reply: Value = serde_json::from_str(&line).map_err(|e| format!("Phản hồi lỗi: {e}"))?;
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(reply.get("result").cloned().unwrap_or(Value::Null))
    } else {
        Err(reply
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Lỗi không rõ")
            .to_string())
    }
}

fn handle(req: &Value) -> Option<Value> {
    let id = req.get("id").cloned()?; // notification: không trả lời
    let method = req
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = req.get("params").cloned().unwrap_or(json!({}));
    let result = match method {
        "initialize" => json!({
            "protocolVersion": params.get("protocolVersion").cloned().unwrap_or(json!("2024-11-05")),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "mie", "version": env!("CARGO_PKG_VERSION") }
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools::definitions() }),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match call_app(name, &args) {
                Ok(v) => {
                    json!({ "content": [{ "type": "text", "text": v.to_string() }], "isError": false })
                }
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            }
        }
        _ => {
            return Some(json!({
                "jsonrpc": "2.0", "id": id,
                "error": { "code": -32601, "message": format!("Không hỗ trợ {method}") }
            }));
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

pub fn serve() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(req) => handle(&req),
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
