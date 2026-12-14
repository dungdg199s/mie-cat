//! MCP công khai: app AI khác trên cùng máy (Claude Desktop, Claude Code, Cursor...) dùng công cụ
//! của Mie, mỗi app một "client" có token riêng.
//!
//! - Mặc định tắt. Chỉ các tool an toàn bật sẵn; tool nguy hiểm (chạy lệnh, mở web / VS Code,
//!   lịch, xoá) phải tự bật và **luôn** qua thẻ duyệt có tên client.
//! - Token 256-bit chỉ hiện một lần; Mie chỉ lưu băm SHA-256 của nó.
//! - Hai đường vào: stdio (`mie-cat.exe --mcp` với `MIE_CLIENT_TOKEN`, đi qua cầu nối nội bộ,
//!   xem bridge.rs) và Streamable HTTP (`http://127.0.0.1:<cổng>/mcp`, xem `http`).
//! - Mỗi lần gọi ghi vào nhật ký (`public-mcp-log.json`) và lịch sử với `by = "external:<tên>"`.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::todo::now_ms;
use crate::{approval, tools, tr};

pub mod http;

pub const DEFAULT_PORT: u16 = 47_821;
/// Bật sẵn khi người dùng mới bật MCP công khai.
const SAFE_DEFAULT: &[&str] = &[
    "list_tasks",
    "create_task",
    "complete_task",
    "list_events",
    "create_event",
    "search_history",
    "list_addons",
    "open_addon",
];
/// Gọi từ ngoài thì luôn phải qua thẻ duyệt, kể cả khi trong Mie không cần.
const RISKY: &[&str] = &[
    "run_command",
    "open_url",
    "open_in_vscode",
    "create_schedule",
    "toggle_schedule",
    "delete_schedule",
    "delete_event",
];
const MAX_CLIENTS: usize = 20;
const LOG_DAYS: i64 = 14;
const LOG_MAX: usize = 2000;
/// Lần gọi tối đa mỗi phút cho một client.
const RATE_PER_MIN: usize = 60;
/// Mèo báo "client X vừa dùng Mie" tối đa một lần trong chừng này.
const SAY_EVERY: Duration = Duration::from_secs(60);

pub fn is_risky(tool: &str) -> bool {
    RISKY.contains(&tool)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Client {
    pub id: String,
    pub name: String,
    /// SHA-256 (hex) của token.
    hash: String,
    pub created: i64,
    #[serde(default)]
    pub last_used: Option<i64>,
    #[serde(default)]
    pub last_tool: Option<String>,
}

/// Client như giao diện thấy: không có băm token.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientView {
    id: String,
    name: String,
    created: i64,
    last_used: Option<i64>,
    last_tool: Option<String>,
}

impl From<&Client> for ClientView {
    fn from(c: &Client) -> Self {
        Self {
            id: c.id.clone(),
            name: c.name.clone(),
            created: c.created,
            last_used: c.last_used,
            last_tool: c.last_tool.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub enabled: bool,
    pub port: u16,
    /// Chỉ ghi những tool người dùng đã đổi; còn lại theo mặc định.
    pub tools: BTreeMap<String, bool>,
    pub clients: Vec<Client>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            tools: BTreeMap::new(),
            clients: Vec::new(),
        }
    }
}

impl Config {
    pub fn tool_on(&self, name: &str) -> bool {
        // Viết addon chỉ dành cho Mie trong app (cần Write / Edit + thẻ duyệt trong chat).
        if crate::addon_dev::NAMES.contains(&name) {
            return false;
        }
        self.tools
            .get(name)
            .copied()
            .unwrap_or(SAFE_DEFAULT.contains(&name))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub at: i64,
    pub client: String,
    pub tool: String,
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
}

pub struct PublicMcp {
    dir: PathBuf,
    cfg: Mutex<Config>,
    log: Mutex<Vec<LogEntry>>,
    rate: Mutex<HashMap<String, VecDeque<Instant>>>,
    said: Mutex<Option<Instant>>,
    pub(crate) http: Mutex<http::Status>,
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_json<T: Serialize>(path: &Path, value: &T) {
    let Ok(json) = serde_json::to_string_pretty(value) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, json)
        .and_then(|_| fs::rename(&tmp, path))
        .is_err()
    {
        eprintln!("[mie] không lưu được {}", path.display());
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_token(token: &str) -> String {
    hex(&Sha256::digest(token.trim().as_bytes()))
}

fn random_hex(n: usize) -> Result<String, String> {
    let mut buf = vec![0u8; n];
    getrandom::fill(&mut buf).map_err(|e| e.to_string())?;
    Ok(hex(&buf))
}

/// So sánh không lộ thông tin qua thời gian.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl PublicMcp {
    pub fn load(dir: &Path) -> Self {
        let cfg: Config = read_json(&dir.join("public-mcp.json"));
        let log: Vec<LogEntry> = read_json(&dir.join("public-mcp-log.json"));
        Self {
            dir: dir.to_path_buf(),
            cfg: Mutex::new(cfg),
            log: Mutex::new(log),
            rate: Mutex::new(HashMap::new()),
            said: Mutex::new(None),
            http: Mutex::new(http::Status::default()),
        }
    }

    pub fn config(&self) -> Config {
        self.cfg.lock().unwrap().clone()
    }

    fn update(&self, f: impl FnOnce(&mut Config)) -> Config {
        let mut cfg = self.cfg.lock().unwrap();
        f(&mut cfg);
        write_json(&self.dir.join("public-mcp.json"), &*cfg);
        cfg.clone()
    }

    /// Client của token này (None nếu sai hoặc đã thu hồi).
    fn client_for(&self, token: &str) -> Option<Client> {
        let hash = hash_token(token);
        self.cfg
            .lock()
            .unwrap()
            .clients
            .iter()
            .find(|c| constant_time_eq(c.hash.as_bytes(), hash.as_bytes()))
            .cloned()
    }

    fn add_log(&self, entry: LogEntry) {
        let mut log = self.log.lock().unwrap();
        let oldest = now_ms() - LOG_DAYS * 86_400_000;
        log.retain(|e| e.at >= oldest);
        log.push(entry);
        if log.len() > LOG_MAX {
            let extra = log.len() - LOG_MAX;
            log.drain(..extra);
        }
        write_json(&self.dir.join("public-mcp-log.json"), &*log);
    }

    fn allow_rate(&self, client: &str) -> bool {
        let mut rate = self.rate.lock().unwrap();
        let q = rate.entry(client.to_string()).or_default();
        let now = Instant::now();
        while q
            .front()
            .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60))
        {
            q.pop_front();
        }
        if q.len() >= RATE_PER_MIN {
            return false;
        }
        q.push_back(now);
        true
    }
}

fn invalid_token() -> String {
    "Invalid or revoked Mie client token. Create a client in Mie: Settings → Public MCP.".into()
}

fn turned_off() -> String {
    "Mie's public MCP is turned off (Mie: Settings → Public MCP).".into()
}

/// Kiểm tra token và công tắc chung; trả client.
pub fn check_token(app: &AppHandle, token: &str) -> Result<Client, String> {
    let state = app.state::<PublicMcp>();
    let client = state.client_for(token).ok_or_else(invalid_token)?;
    if !state.config().enabled {
        return Err(turned_off());
    }
    Ok(client)
}

/// `tools/list` cho client: chỉ những tool đang bật.
pub fn list_tools(app: &AppHandle, token: &str) -> Result<Value, String> {
    check_token(app, token)?;
    let cfg = app.state::<PublicMcp>().config();
    let all = tools::definitions();
    let list: Vec<Value> = all
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| {
            t.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| cfg.tool_on(n))
        })
        .cloned()
        .collect();
    Ok(Value::Array(list))
}

/// Phần lệnh hiện trên thẻ duyệt.
fn preview(tool: &str, args: &Value) -> String {
    let key = match tool {
        "run_command" => "command",
        "open_url" => "url",
        "open_in_vscode" => "path",
        "create_schedule" => "target",
        _ => "",
    };
    args.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| args.to_string())
        .chars()
        .take(2000)
        .collect()
}

/// `tools/call` từ một client bên ngoài.
pub fn call(app: &AppHandle, token: &str, tool: &str, args: &Value) -> Result<Value, String> {
    let client = check_token(app, token)?;
    let state = app.state::<PublicMcp>();
    let result = run_for(app, &state, &client, tool, args);
    let now = now_ms();
    state.update(|cfg| {
        if let Some(c) = cfg.clients.iter_mut().find(|c| c.id == client.id) {
            c.last_used = Some(now);
            c.last_tool = Some(tool.to_string());
        }
    });
    state.add_log(LogEntry {
        at: now,
        client: client.name.clone(),
        tool: tool.chars().take(60).collect(),
        ok: result.is_ok(),
        error: result.as_ref().err().map(|e| e.chars().take(300).collect()),
    });
    let _ = app.emit_to("launcher", "public-mcp-changed", ());
    if result.is_ok() {
        say_used(app, &state, &client.name);
    }
    result
}

fn run_for(
    app: &AppHandle,
    state: &PublicMcp,
    client: &Client,
    tool: &str,
    args: &Value,
) -> Result<Value, String> {
    let known = tools::definitions()
        .as_array()
        .into_iter()
        .flatten()
        .any(|t| t.get("name").and_then(Value::as_str) == Some(tool));
    if !known {
        return Err(format!("Unknown tool `{tool}`"));
    }
    if !state.config().tool_on(tool) {
        return Err(format!(
            "Tool `{tool}` is turned off for outside apps (Mie: Settings → Public MCP)."
        ));
    }
    if !state.allow_rate(&client.id) {
        return Err(format!(
            "Too many calls: at most {RATE_PER_MIN} per minute per client."
        ));
    }
    if is_risky(tool) {
        let who = &client.name;
        let title = tr!(
            en: "{who} (outside app) wants to use {tool}",
            vi: "{who} (app bên ngoài) muốn dùng {tool}",
            zh: "{who}(外部应用)想使用 {tool}",
            ja: "{who}(外部アプリ)が {tool} を使おうとしています",
        );
        let detail = args
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .chars()
            .take(500)
            .collect::<String>();
        if !approval::ask_from(app, tool, &title, &preview(tool, args), &detail, Some(who)) {
            return Err(tr!(
                en: "The user did not allow this",
                vi: "Người dùng không cho phép",
                zh: "用户没有允许",
                ja: "ユーザーは許可しませんでした",
            ));
        }
    }
    tools::run(app, tool, args, &format!("external:{}", client.name))
}

/// Mèo báo ngắn khi có app bên ngoài dùng Mie (không quá một lần mỗi phút).
fn say_used(app: &AppHandle, state: &PublicMcp, who: &str) {
    let mut said = state.said.lock().unwrap();
    if said.is_some_and(|t| t.elapsed() < SAY_EVERY) {
        return;
    }
    *said = Some(Instant::now());
    let text = tr!(
        en: "{who} is using Mie 🐾",
        vi: "{who} đang dùng Mie 🐾",
        zh: "{who} 正在使用 Mie 🐾",
        ja: "{who} が Mie を使っています 🐾",
    );
    let _ = app.emit_to(
        "main",
        "cat-command",
        json!({ "op": "say", "text": text, "ms": 3000 }),
    );
}

// ---------- Lệnh cho trang Cài đặt ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    name: String,
    on: bool,
    risky: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    enabled: bool,
    port: u16,
    tools: Vec<ToolInfo>,
    clients: Vec<ClientView>,
    /// Máy chủ HTTP đang nghe không, và lỗi nếu không mở được cổng.
    http_running: bool,
    http_error: Option<String>,
    /// Đường dẫn `mie-cat.exe` để tạo cấu hình stdio.
    exe: String,
}

fn info(app: &AppHandle) -> Info {
    let state = app.state::<PublicMcp>();
    let cfg = state.config();
    let tools = tools::definitions()
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.get("name").and_then(Value::as_str))
        .filter(|n| !crate::addon_dev::NAMES.contains(n))
        .map(|n| ToolInfo {
            name: n.to_string(),
            on: cfg.tool_on(n),
            risky: is_risky(n),
        })
        .collect();
    let http = state.http.lock().unwrap();
    Info {
        enabled: cfg.enabled,
        port: cfg.port,
        tools,
        clients: cfg.clients.iter().map(ClientView::from).collect(),
        http_running: http.running(),
        http_error: http.error.clone(),
        exe: std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
    }
}

#[tauri::command]
pub fn public_mcp_get(app: AppHandle) -> Info {
    info(&app)
}

/// Bật / tắt và đổi cổng. Máy chủ HTTP mở / đóng theo.
#[tauri::command]
pub fn public_mcp_set(
    app: AppHandle,
    state: State<PublicMcp>,
    enabled: bool,
    port: u16,
) -> Result<Info, String> {
    if port < 1024 {
        return Err(tr!(
            en: "Pick a port from 1024 to 65535",
            vi: "Chọn cổng từ 1024 đến 65535",
            zh: "请选择 1024 到 65535 之间的端口",
            ja: "1024〜65535 のポートを選んでください",
        ));
    }
    state.update(|c| {
        c.enabled = enabled;
        c.port = port;
    });
    http::apply(&app);
    Ok(info(&app))
}

#[tauri::command]
pub fn public_mcp_tool(
    app: AppHandle,
    state: State<PublicMcp>,
    name: String,
    on: bool,
) -> Result<Info, String> {
    let known = tools::definitions()
        .as_array()
        .into_iter()
        .flatten()
        .any(|t| t.get("name").and_then(Value::as_str) == Some(&name));
    if !known {
        return Err(format!("Unknown tool `{name}`"));
    }
    state.update(|c| {
        c.tools.insert(name, on);
    });
    Ok(info(&app))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewClient {
    client: ClientView,
    /// Chỉ trả về đúng lần này.
    token: String,
}

#[tauri::command]
pub fn public_mcp_client_add(state: State<PublicMcp>, name: String) -> Result<NewClient, String> {
    let name: String = name.trim().chars().take(40).collect();
    if name.is_empty() {
        return Err(tr!(
            en: "Give the client a name",
            vi: "Đặt tên cho client",
            zh: "请给客户端起个名字",
            ja: "クライアントに名前を付けてください",
        ));
    }
    let cfg = state.config();
    if cfg.clients.len() >= MAX_CLIENTS {
        return Err(format!("At most {MAX_CLIENTS} clients"));
    }
    if cfg
        .clients
        .iter()
        .any(|c| c.name.eq_ignore_ascii_case(&name))
    {
        return Err(tr!(
            en: "A client named “{name}” already exists",
            vi: "Đã có client tên “{name}”",
            zh: "已存在名为“{name}”的客户端",
            ja: "「{name}」という名前のクライアントは既にあります",
        ));
    }
    let token = format!("mie_{}", random_hex(32)?);
    let client = Client {
        id: random_hex(6)?,
        name,
        hash: hash_token(&token),
        created: now_ms(),
        last_used: None,
        last_tool: None,
    };
    state.update(|c| c.clients.push(client.clone()));
    Ok(NewClient {
        client: ClientView::from(&client),
        token,
    })
}

/// Thu hồi: token của client này bị từ chối ngay từ lần gọi sau.
#[tauri::command]
pub fn public_mcp_client_revoke(app: AppHandle, state: State<PublicMcp>, id: String) -> Info {
    state.update(|c| c.clients.retain(|x| x.id != id));
    info(&app)
}

/// Nhật ký, mới nhất trước.
#[tauri::command]
pub fn public_mcp_log(state: State<PublicMcp>) -> Vec<LogEntry> {
    let mut log = state.log.lock().unwrap().clone();
    log.reverse();
    log
}

#[tauri::command]
pub fn public_mcp_log_clear(state: State<PublicMcp>) {
    let mut log = state.log.lock().unwrap();
    log.clear();
    write_json(&state.dir.join("public-mcp-log.json"), &*log);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_defaults() {
        let cfg = Config::default();
        assert!(!cfg.enabled);
        assert!(cfg.tool_on("list_tasks"));
        assert!(!cfg.tool_on("run_command"));
        assert!(!cfg.tool_on("delete_event"));
        for t in SAFE_DEFAULT {
            assert!(!is_risky(t), "{t}");
        }
    }

    #[test]
    fn tokens_are_hashed_and_compared() {
        let dir = std::env::temp_dir().join(format!("mie-pmcp-{}", random_hex(4).unwrap()));
        fs::create_dir_all(&dir).unwrap();
        let state = PublicMcp::load(&dir);
        let token = format!("mie_{}", random_hex(32).unwrap());
        state.update(|c| {
            c.clients.push(Client {
                id: "a".into(),
                name: "Test".into(),
                hash: hash_token(&token),
                created: 0,
                last_used: None,
                last_tool: None,
            })
        });
        let saved = fs::read_to_string(dir.join("public-mcp.json")).unwrap();
        assert!(!saved.contains(&token), "plain token must not be stored");
        assert_eq!(
            state.client_for(&token).map(|c| c.name),
            Some("Test".into())
        );
        assert!(state.client_for("mie_wrong").is_none());
        assert!(state.client_for("").is_none());
        state.update(|c| c.clients.clear());
        assert!(state.client_for(&token).is_none(), "revoked");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rate_limit() {
        let state = PublicMcp::load(&std::env::temp_dir().join("mie-pmcp-none"));
        for _ in 0..RATE_PER_MIN {
            assert!(state.allow_rate("x"));
        }
        assert!(!state.allow_rate("x"));
        assert!(state.allow_rate("y"));
    }
}
