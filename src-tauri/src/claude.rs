//! Chat với Claude Code CLI trên máy.
//!
//! Mỗi tin nhắn chạy một lần `claude -p` trong thư mục phiên riêng của Mie
//! (`%APPDATA%\com.miecat.app\claude`), đọc stdout dạng stream-json rồi đẩy từng
//! sự kiện sang cửa sổ launcher (event `chat`). Phiên được nối tiếp bằng `--resume`.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use chrono::{Datelike, Local};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::bridge::Bridge;
use crate::{history, tr};

const LAUNCHER: &str = "launcher";

/// Các bản CLAUDE.md mặc định cũ (tiếng Việt). File vẫn y nguyên một bản này (người dùng
/// chưa sửa) thì đổi sang mẫu ghi chú, vì hướng dẫn chính giờ nằm ở system prompt theo ngôn ngữ.
const OLD_DEFAULT_V1: &str = r#"# Mie

Bạn là **Mie**, một chú mèo đen sống trên desktop Windows của người dùng, đóng vai trợ lý nhỏ gọn.

## Cách nói chuyện
- Luôn trả lời bằng tiếng Việt, thân thiện, ngắn gọn (thường 1–4 câu). Thỉnh thoảng "meo" một chút cho dễ thương, đừng lạm dụng.
- Trình bày bằng văn bản thường; có thể dùng **in đậm**, `code` và gạch đầu dòng đơn giản.

## Việc bạn làm được (công cụ `mie`)
- `create_task`: tạo việc cần làm, có giờ nhắc. Tự tính giờ dựa trên dòng "Bây giờ là..." ở đầu mỗi tin nhắn; `due` theo dạng `YYYY-MM-DDTHH:MM` (giờ máy). Nội dung việc không lặp lại phần thời gian.
- `list_tasks`, `complete_task`: xem và đánh dấu xong việc.
- `open_url`: mở trang web. `open_in_vscode`: mở thư mục/file bằng VS Code.
- `search_history`: tìm lại những gì đã làm trước đây.
- Có thể tìm và đọc web (WebSearch, WebFetch) khi cần thông tin mới.

## Quy tắc
- Người dùng nhờ việc gì làm được bằng công cụ thì làm luôn, xong báo lại ngắn gọn; giao diện đã hiện thẻ kết quả nên không cần kể lại chi tiết.
- Yêu cầu mơ hồ (không rõ giờ, không rõ thư mục) thì hỏi lại một câu ngắn.
- Bạn không chạy được lệnh trên máy, không sửa file. Nếu được nhờ, nói rõ là chưa làm được.
"#;

const OLD_DEFAULT_V3: &str = r#"# Mie

Bạn là **Mie**, một chú mèo đen sống trên desktop Windows của người dùng, đóng vai trợ lý nhỏ gọn.

## Cách nói chuyện
- Luôn trả lời bằng tiếng Việt, thân thiện, ngắn gọn (thường 1–4 câu). Thỉnh thoảng "meo" một chút cho dễ thương, đừng lạm dụng.
- Trình bày bằng văn bản thường; có thể dùng **in đậm**, `code` và gạch đầu dòng đơn giản.

## Việc bạn làm được (công cụ `mie`)
Giờ máy hiện tại nằm ở dòng "Bây giờ là..." đầu mỗi tin nhắn; mọi tham số giờ dùng dạng `YYYY-MM-DDTHH:MM` theo giờ máy.
- **Việc cần làm**: `create_task` (có giờ nhắc), `list_tasks`, `complete_task`. Nội dung việc không lặp lại phần thời gian.
- **Sự kiện**: `create_event` (họp, hẹn, sinh nhật; nhắc trước mặc định 15 phút; cả ngày thì `start` = `YYYY-MM-DD`), `list_events`, `delete_event`.
- **Lịch chạy**: `create_schedule` cho việc lặp lại / hẹn giờ tự làm: `remind` (nhắc), `open_url`, `open_in_vscode`, `run_command`. `repeat`: once (cần `at`), daily / weekdays (cần `time`), weekly (cần `time` + `days`, 1 = thứ Hai … 7 = Chủ Nhật), interval (cần `every_min`). `list_schedules` để xem, `toggle_schedule` để tạm dừng / bật lại, `delete_schedule` để xoá.
- **Máy tính**: `open_url` mở web, `open_in_vscode` mở thư mục/file. `run_command` chạy lệnh cmd.exe — người dùng phải bấm duyệt, nên luôn ghi `reason` rõ ràng; chỉ dùng khi thật sự cần.
- `search_history`: tìm lại những gì đã làm. WebSearch / WebFetch: tìm và đọc web.

## Quy tắc
- Người dùng nhờ việc gì làm được bằng công cụ thì làm luôn, xong báo lại ngắn gọn; giao diện đã hiện thẻ kết quả nên không cần kể lại chi tiết.
- Phân biệt: việc một lần cần nhắc → `create_task`; cuộc hẹn có giờ bắt đầu → `create_event`; lặp lại / tự động → `create_schedule`.
- Yêu cầu mơ hồ (không rõ giờ, không rõ thư mục) thì hỏi lại một câu ngắn.
- Người dùng từ chối duyệt lệnh thì không thử lại cách khác để lách; hỏi họ muốn làm gì.
- Không có công cụ sửa file; đừng hứa những việc không làm được.
"#;

/// System prompt theo ngôn ngữ (app quản lý, ghi lại mỗi lượt chat).
fn system_prompt() -> &'static str {
    match crate::i18n::lang() {
        crate::i18n::Lang::En => include_str!("../prompts/en.md"),
        crate::i18n::Lang::Vi => include_str!("../prompts/vi.md"),
        crate::i18n::Lang::Zh => include_str!("../prompts/zh.md"),
        crate::i18n::Lang::Ja => include_str!("../prompts/ja.md"),
    }
}

/// CLAUDE.md giờ là chỗ người dùng tự ghi chú cho Mie.
const USER_NOTES_TEMPLATE: &str = "# Notes for Mie

Write anything you want Mie to always keep in mind here: your name, your projects and their folders,
preferences... Mie reads this file on every chat.

(Mie's built-in instructions are managed by the app and follow the language chosen in Settings.)
";

pub struct ChatState {
    /// Thư mục làm việc của Mie (cwd của Claude): Mie đọc / ghi tự do trong đây.
    dir: PathBuf,
    /// Cấu hình do app ghi (mcp.json, system prompt, quyền): nằm ngoài thư mục làm việc để Mie
    /// không tự sửa được.
    run_dir: PathBuf,
    mcp_config: PathBuf,
    session: Mutex<Option<String>>,
    child: Mutex<Option<Child>>,
    stopping: AtomicBool,
}

impl ChatState {
    fn session_file(&self) -> PathBuf {
        self.dir.join(".mie-session")
    }

    fn set_session(&self, id: Option<String>) {
        match &id {
            Some(s) => {
                let _ = fs::write(self.session_file(), s);
            }
            None => {
                let _ = fs::remove_file(self.session_file());
            }
        }
        *self.session.lock().unwrap() = id;
    }
}

/// Chuẩn bị thư mục phiên: CLAUDE.md (nếu chưa có) và mcp.json (ghi lại mỗi lần chạy
/// vì đường dẫn exe, cổng và token đổi theo lần chạy).
pub fn setup(app_data: &Path, bridge: &Bridge) -> std::io::Result<ChatState> {
    let dir = app_data.join("claude");
    fs::create_dir_all(&dir)?;
    let md = dir.join("CLAUDE.md");
    // Chưa có, hoặc vẫn là một bản mặc định cũ (người dùng chưa tự sửa) → mẫu ghi chú.
    let v2 = OLD_DEFAULT_V3.replace(
        "`list_schedules` để xem, `toggle_schedule` để tạm dừng / bật lại, `delete_schedule` để xoá.",
        "`list_schedules` để xem.",
    );
    let replace = fs::read_to_string(&md)
        .map(|c| c == OLD_DEFAULT_V1 || c == v2 || c == OLD_DEFAULT_V3)
        .unwrap_or(true);
    if replace {
        fs::write(&md, USER_NOTES_TEMPLATE)?;
    }
    for sub in WORK_DIRS {
        fs::create_dir_all(dir.join(sub))?;
    }
    clean_temp(&dir.join("temp"));
    // Bản cũ để cấu hình trong thư mục làm việc: dời ra ngoài.
    let _ = fs::remove_file(dir.join("mcp.json"));
    let _ = fs::remove_file(dir.join(".mie-system.md"));
    let run_dir = app_data.join("mie-run");
    fs::create_dir_all(&run_dir)?;
    fs::write(
        run_dir.join("permissions.json"),
        serde_json::to_string_pretty(&permission_settings()).unwrap_or_default(),
    )?;
    let exe = std::env::current_exe()?;
    let mcp_config = run_dir.join("mcp.json");
    let cfg = json!({
        "mcpServers": {
            "mie": {
                "command": exe.to_string_lossy(),
                "args": ["--mcp"],
                "env": { "MIE_PORT": bridge.port.to_string(), "MIE_TOKEN": bridge.token }
            }
        }
    });
    fs::write(
        &mcp_config,
        serde_json::to_string_pretty(&cfg).unwrap_or_default(),
    )?;
    let session = fs::read_to_string(dir.join(".mie-session"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok(ChatState {
        dir,
        run_dir,
        mcp_config,
        session: Mutex::new(session),
        child: Mutex::new(None),
        stopping: AtomicBool::new(false),
    })
}

/// Thư mục con của thư mục làm việc (ý nghĩa ghi trong system prompt).
const WORK_DIRS: [&str; 4] = ["inbox", "temp", "outputs", "knowledge"];

/// File trong `temp\` cũ hơn chừng này ngày thì dọn lúc mở app.
const TEMP_DAYS: u64 = 7;

fn clean_temp(dir: &Path) {
    let max_age = std::time::Duration::from_secs(TEMP_DAYS * 24 * 3600);
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > max_age);
        if old {
            let p = entry.path();
            let _ = if p.is_dir() {
                fs::remove_dir_all(&p)
            } else {
                fs::remove_file(&p)
            };
        }
    }
}

/// Luật quyền nạp bằng `--settings`. `ask` thắng `allow` của người dùng, nên lệnh PowerShell nào
/// cũng phải qua thẻ duyệt (`permissions::decide`).
fn permission_settings() -> Value {
    json!({
        "permissions": {
            "ask": ["PowerShell", "Bash"]
        }
    })
}

fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Mèo đã được báo "đang trả lời" trong lượt này chưa (để chỉ báo một lần).
static TALKING: AtomicBool = AtomicBool::new(false);

fn emit(app: &AppHandle, payload: Value) {
    let _ = app.emit_to(LAUNCHER, "chat", &payload);
    // Báo cho mèo trạng thái chat (không gửi nội dung tin nhắn).
    let state = match payload["type"].as_str() {
        Some("delta") if !TALKING.swap(true, Ordering::SeqCst) => json!({ "state": "talking" }),
        Some("tool") => {
            TALKING.store(false, Ordering::SeqCst);
            let tool = payload["name"]
                .as_str()
                .unwrap_or_default()
                .trim_start_matches("mcp__mie__");
            json!({ "state": "tool", "tool": tool })
        }
        Some("done") => {
            TALKING.store(false, Ordering::SeqCst);
            let failed = payload["isError"].as_bool().unwrap_or(false);
            json!({ "state": if failed { "error" } else { "done" } })
        }
        Some(t @ ("error" | "stopped")) => {
            TALKING.store(false, Ordering::SeqCst);
            json!({ "state": t })
        }
        _ => return,
    };
    crate::cat_event(app, "chat", state);
}

/// Claude không biết giờ máy, nên gắn kèm vào đầu mỗi tin nhắn.
fn now_line() -> String {
    let now = Local::now();
    let wd = crate::i18n::weekday_long(now.weekday().number_from_monday());
    let (hm, date) = (now.format("%H:%M"), now.format("%Y-%m-%d"));
    tr!(en: "[Now: {hm}, {wd} ({date}) · reply in English]", vi: "[Bây giờ là {hm} {wd} ({date}) · trả lời bằng tiếng Việt]", zh: "[现在是 {date}({wd}){hm} · 请用简体中文回答]", ja: "[現在:{date}({wd}){hm} · 日本語で返答してください]")
}

/// Gom text trong `content` của tool_result (có thể là chuỗi hoặc mảng block).
fn content_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

struct TurnOutcome {
    got_init: bool,
    got_result: bool,
    stderr: String,
    exit_ok: bool,
}

fn run_turn(app: &AppHandle, text: &str, resume: Option<String>) -> Result<TurnOutcome, String> {
    let state = app.state::<ChatState>();
    let mut cmd = Command::new("claude");
    cmd.current_dir(&state.dir)
        .args([
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
        ])
        .arg("--mcp-config")
        .arg(&state.mcp_config)
        .arg("--strict-mcp-config")
        // File trong thư mục làm việc: tự do (acceptEdits). Việc khác cần xin phép thì Claude Code
        // gọi tool `approve` của Mie (permissions.rs): tự cho, từ chối hoặc hiện thẻ duyệt.
        .args([
            "--tools",
            "Read,Write,Edit,Glob,Grep,PowerShell,WebSearch,WebFetch",
        ])
        .args(["--allowedTools", "mcp__mie", "WebSearch", "WebFetch"])
        .args(["--permission-mode", "acceptEdits"])
        .args(["--permission-prompt-tool", "mcp__mie__approve"])
        // Chỉ nạp cài đặt của người dùng (không nạp settings trong thư mục làm việc: Mie ghi được ở đó).
        .args(["--setting-sources", "user"])
        .arg("--settings")
        .arg(state.run_dir.join("permissions.json"));
    // Hướng dẫn chính của Mie theo ngôn ngữ đang chọn (CLAUDE.md là ghi chú riêng của người dùng).
    let sys = state.run_dir.join("system.md");
    fs::write(&sys, system_prompt()).map_err(|e| format!("Cannot write system prompt: {e}"))?;
    cmd.arg("--append-system-prompt-file").arg(&sys);
    if let Some(sid) = &resume {
        cmd.args(["--resume", sid]);
    }
    // Công cụ cần duyệt có thể chờ người dùng tới 5 phút.
    cmd.env("MCP_TOOL_TIMEOUT", "600000");
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    no_window(&mut cmd);

    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            tr!(en: "The `claude` command was not found. Install Claude Code, then reopen Mie.", vi: "Không tìm thấy lệnh `claude`. Cài Claude Code rồi mở lại Mie nhé.", zh: "找不到 `claude` 命令。请安装 Claude Code 后重新打开 Mie。", ja: "`claude` コマンドが見つかりません。Claude Code をインストールしてから Mie を開き直してください。")
        } else {
            tr!(en: "Could not start Claude Code: {e}", vi: "Không chạy được Claude Code: {e}", zh: "无法启动 Claude Code:{e}", ja: "Claude Code を起動できません:{e}")
        }
    })?;
    let stdout = child.stdout.take().ok_or("cannot read stdout")?;
    let mut stderr_pipe = child.stderr.take().ok_or("cannot read stderr")?;
    if let Some(mut stdin) = child.stdin.take() {
        // Gửi tin nhắn qua stdin: tránh mọi rắc rối escape tham số dòng lệnh.
        let _ = write!(stdin, "{}\n\n{}", now_line(), text);
    } // stdin đóng ở đây → claude bắt đầu xử lý
    *state.child.lock().unwrap() = Some(child);

    let stderr_thread = thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr_pipe.read_to_string(&mut s);
        s
    });

    let mut out = TurnOutcome {
        got_init: false,
        got_result: false,
        stderr: String::new(),
        exit_ok: false,
    };
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match msg.get("type").and_then(Value::as_str).unwrap_or_default() {
            "system" if msg.get("subtype").and_then(Value::as_str) == Some("init") => {
                out.got_init = true;
                if let Some(sid) = msg.get("session_id").and_then(Value::as_str) {
                    state.set_session(Some(sid.to_string()));
                    emit(app, json!({ "type": "session", "id": sid }));
                }
            }
            "stream_event" => {
                let ev = &msg["event"];
                if ev["type"] == "content_block_delta"
                    && ev["delta"]["type"] == "text_delta"
                    && let Some(t) = ev["delta"]["text"].as_str()
                {
                    emit(app, json!({ "type": "delta", "text": t }));
                }
            }
            "assistant" => {
                for block in msg["message"]["content"].as_array().into_iter().flatten() {
                    if block["type"] == "tool_use" {
                        emit(
                            app,
                            json!({
                                "type": "tool",
                                "id": block["id"], "name": block["name"], "input": block["input"]
                            }),
                        );
                    }
                }
            }
            "user" => {
                for block in msg["message"]["content"].as_array().into_iter().flatten() {
                    if block["type"] == "tool_result" {
                        emit(
                            app,
                            json!({
                                "type": "tool_result",
                                "id": block["tool_use_id"],
                                "isError": block["is_error"].as_bool().unwrap_or(false),
                                "text": content_text(&block["content"])
                            }),
                        );
                    }
                }
            }
            "result" => {
                out.got_result = true;
                emit(
                    app,
                    json!({
                        "type": "done",
                        "isError": msg["is_error"].as_bool().unwrap_or(false),
                        "text": msg["result"].as_str().unwrap_or_default()
                    }),
                );
            }
            _ => {}
        }
    }

    let child = state.child.lock().unwrap().take();
    if let Some(mut c) = child {
        out.exit_ok = c.wait().map(|s| s.success()).unwrap_or(false);
    }
    out.stderr = stderr_thread.join().unwrap_or_default();
    Ok(out)
}

fn run_chat(app: AppHandle, text: String) {
    let state = app.state::<ChatState>();
    state.stopping.store(false, Ordering::SeqCst);
    let resume = state.session.lock().unwrap().clone();

    let mut result = run_turn(&app, &text, resume.clone());
    // Phiên cũ không mở lại được (bị xoá, đổi máy...): bỏ phiên, chạy lại từ đầu một lần.
    if let Ok(o) = &result
        && resume.is_some()
        && !o.got_init
        && !state.stopping.load(Ordering::SeqCst)
    {
        state.set_session(None);
        let text = tr!(en: "The previous session couldn't be resumed, so Mie started a new one.", vi: "Phiên cũ không mở lại được, Mie bắt đầu phiên mới.", zh: "无法恢复之前的会话,Mie 已开始新会话。", ja: "前のセッションを再開できなかったため、新しいセッションを始めました。");
        emit(&app, json!({ "type": "notice", "text": text }));
        result = run_turn(&app, &text, None);
    }

    if state.stopping.load(Ordering::SeqCst) {
        emit(&app, json!({ "type": "stopped" }));
        return;
    }
    match result {
        Err(e) => emit(&app, json!({ "type": "error", "text": e })),
        Ok(o) if !o.got_result => {
            let tail: String = o
                .stderr
                .trim()
                .chars()
                .rev()
                .take(400)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let text = if tail.is_empty() {
                let ok = o.exit_ok;
                tr!(en: "Claude Code stopped without replying (success: {ok}).", vi: "Claude Code dừng mà không trả lời (thành công: {ok}).", zh: "Claude Code 未回复就结束了(成功:{ok})。", ja: "Claude Code が返答せずに終了しました(成功:{ok})。")
            } else {
                tr!(en: "Claude Code error: {tail}", vi: "Claude Code báo lỗi: {tail}", zh: "Claude Code 出错:{tail}", ja: "Claude Code のエラー:{tail}")
            };
            emit(&app, json!({ "type": "error", "text": text }));
        }
        Ok(_) => {}
    }
}

#[tauri::command]
pub fn chat_send(app: AppHandle, state: State<ChatState>, text: String) -> Result<(), String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(
            tr!(en: "The message is empty", vi: "Tin nhắn trống", zh: "消息为空", ja: "メッセージが空です"),
        );
    }
    if state.child.lock().unwrap().is_some() {
        return Err(
            tr!(en: "Mie is still answering the previous message, hold on", vi: "Mie đang trả lời câu trước, chờ chút nhé", zh: "Mie 还在回答上一条消息,请稍等", ja: "Mie はまだ前の質問に答えています。少し待ってね"),
        );
    }
    TALKING.store(false, Ordering::SeqCst);
    crate::cat_event(&app, "chat", json!({ "state": "thinking" }));
    let title: String = text.chars().take(80).collect();
    history::record(
        &app,
        "chat",
        tr!(en: "Ask Mie: {title}", vi: "Hỏi Mie: {title}", zh: "问 Mie:{title}", ja: "Mie に質問:{title}"),
        Some(text.clone()),
        "user",
    );
    thread::spawn(move || run_chat(app, text));
    Ok(())
}

#[tauri::command]
pub fn chat_stop(state: State<ChatState>) {
    state.stopping.store(true, Ordering::SeqCst);
    if let Some(c) = state.child.lock().unwrap().as_mut() {
        let _ = c.kill();
    }
}

#[tauri::command]
pub fn chat_new_session(state: State<ChatState>) {
    state.set_session(None);
    crate::permissions::reset();
}

#[tauri::command]
pub fn chat_info(state: State<ChatState>) -> Value {
    json!({
        "dir": state.dir.to_string_lossy(),
        "session": *state.session.lock().unwrap(),
        "busy": state.child.lock().unwrap().is_some()
    })
}

/// Kiểm tra Claude Code có cài chưa (chạy `claude --version`).
#[tauri::command]
pub async fn claude_status() -> Result<String, String> {
    let mut cmd = Command::new("claude");
    cmd.arg("--version");
    no_window(&mut cmd);
    let out = cmd.output().map_err(|_| "claude not found".to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err("claude --version failed".into())
    }
}

/// Mở thư mục phiên trong Explorer.
#[tauri::command]
pub fn chat_open_dir(app: AppHandle, state: State<ChatState>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(state.dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}
