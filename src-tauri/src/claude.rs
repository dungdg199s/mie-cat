//! Chat với Claude Code CLI trên máy.
//!
//! Mỗi tin nhắn chạy một lần `claude -p` trong thư mục phiên riêng của Mie
//! (`%APPDATA%\com.miecat.app\claude`), đọc stdout dạng stream-json rồi đẩy từng
//! sự kiện sang cửa sổ launcher (event `chat`). Phiên được nối tiếp bằng `--resume`.

use std::collections::{HashMap, HashSet};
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
use crate::memory::{self, Touched};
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
    /// Nội dung mcp.json của lần chạy này (cổng + token cầu nối). Ghi lại trước mỗi lượt: một bản Mie
    /// khác mở cùng lúc có thể đã ghi đè file bằng cổng của nó.
    mcp_json: String,
    session: Mutex<Option<String>>,
    child: Mutex<Option<Child>>,
    stopping: AtomicBool,
}

impl ChatState {
    pub fn work_dir(&self) -> &Path {
        &self.dir
    }

    /// Thư mục cấu hình do app ghi (ngoài thư mục làm việc).
    pub fn run_dir(&self) -> &Path {
        &self.run_dir
    }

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
    let mcp_json = serde_json::to_string_pretty(&cfg).unwrap_or_default();
    fs::write(&mcp_config, &mcp_json)?;
    let session = fs::read_to_string(dir.join(".mie-session"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok(ChatState {
        dir,
        run_dir,
        mcp_config,
        mcp_json,
        session: Mutex::new(session),
        child: Mutex::new(None),
        stopping: AtomicBool::new(false),
    })
}

/// Thư mục con của thư mục làm việc (ý nghĩa ghi trong system prompt).
const WORK_DIRS: [&str; 5] = ["inbox", "temp", "outputs", "knowledge", "skills"];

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

pub(crate) fn no_window(cmd: &mut Command) {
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

/// Kiểu lượt chạy.
#[derive(Clone, Copy, PartialEq)]
enum Turn {
    /// Tin nhắn của người dùng (gắn giờ máy ở đầu).
    Chat,
    /// Lệnh `/compact`: gửi nguyên văn.
    Compact,
    /// Lượt "lưu điều cần nhớ" trước khi sang phiên mới: không hiện trong chat, không đổi phiên.
    Memo,
}

struct TurnOutcome {
    got_init: bool,
    got_result: bool,
    stderr: String,
    exit_ok: bool,
}

fn run_turn(
    app: &AppHandle,
    text: &str,
    resume: Option<String>,
    kind: Turn,
) -> Result<TurnOutcome, String> {
    let state = app.state::<ChatState>();
    fs::write(&state.mcp_config, &state.mcp_json)
        .map_err(|e| format!("Cannot write MCP config: {e}"))?;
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
    // Kèm trí nhớ hiện có (knowledge\index.md + danh sách skill), đọc lại mỗi lượt.
    let pages_on = app
        .try_state::<crate::settings::SettingsStore>()
        .is_none_or(|s| s.get().pages_enabled);
    let prompt = format!(
        "{}{}",
        crate::page_tools::filter_prompt(system_prompt(), pages_on),
        memory::prompt_block(&state.dir)
    );
    fs::write(&sys, prompt).map_err(|e| format!("Cannot write system prompt: {e}"))?;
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
        let _ = if kind == Turn::Compact {
            write!(stdin, "{text}")
        } else {
            write!(stdin, "{}\n\n{}", now_line(), text)
        };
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
    let quiet = kind == Turn::Memo;
    let send = |payload: Value| {
        if !quiet {
            emit(app, payload);
        }
    };
    // Tool ghi vào trí nhớ đang chạy: id → (chỗ ghi, skill đã có từ trước chưa).
    let mut writes: HashMap<String, (Touched, bool)> = HashMap::new();
    let mut announced: HashSet<String> = HashSet::new();
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match msg.get("type").and_then(Value::as_str).unwrap_or_default() {
            "system" if msg.get("subtype").and_then(Value::as_str) == Some("init") => {
                out.got_init = true;
                if let Some(sid) = msg.get("session_id").and_then(Value::as_str)
                    && !quiet
                {
                    state.set_session(Some(sid.to_string()));
                    emit(app, json!({ "type": "session", "id": sid }));
                }
            }
            "system" if msg["subtype"] == "status" && msg["status"] == "compacting" => {
                send(json!({ "type": "compacting" }));
            }
            "system" if msg["subtype"] == "compact_boundary" => {
                let m = &msg["compact_metadata"];
                send(json!({
                    "type": "compacted",
                    "pre": m["pre_tokens"], "post": m["post_tokens"]
                }));
            }
            "stream_event" => {
                let ev = &msg["event"];
                if ev["type"] == "content_block_delta"
                    && ev["delta"]["type"] == "text_delta"
                    && let Some(t) = ev["delta"]["text"].as_str()
                {
                    send(json!({ "type": "delta", "text": t }));
                }
            }
            "assistant" => {
                for block in msg["message"]["content"].as_array().into_iter().flatten() {
                    if block["type"] == "tool_use" {
                        let name = block["name"].as_str().unwrap_or_default();
                        let path = block["input"]["file_path"]
                            .as_str()
                            .or(block["input"]["notebook_path"].as_str());
                        if matches!(name, "Write" | "Edit" | "MultiEdit" | "NotebookEdit")
                            && let Some(t) = path.and_then(|p| memory::touched(&state.dir, p))
                            && let Some(id) = block["id"].as_str()
                        {
                            let existed = match &t {
                                Touched::Skill(dir) => state
                                    .dir
                                    .join(memory::SKILLS)
                                    .join(dir)
                                    .join("SKILL.md")
                                    .exists(),
                                Touched::Knowledge => true,
                            };
                            writes.insert(id.to_string(), (t, existed));
                        }
                        send(json!({
                            "type": "tool",
                            "id": block["id"], "name": block["name"], "input": block["input"]
                        }));
                    }
                }
            }
            "user" => {
                for block in msg["message"]["content"].as_array().into_iter().flatten() {
                    if block["type"] == "tool_result" {
                        let is_error = block["is_error"].as_bool().unwrap_or(false);
                        send(json!({
                            "type": "tool_result",
                            "id": block["tool_use_id"],
                            "isError": is_error,
                            "text": content_text(&block["content"])
                        }));
                        let id = block["tool_use_id"].as_str().unwrap_or_default();
                        if let Some((t, existed)) = writes.remove(id)
                            && !is_error
                        {
                            memory::notify_changed(app);
                            if let Touched::Skill(dir) = t
                                && announced.insert(dir.clone())
                            {
                                skill_saved(app, &state.dir, &dir, !existed);
                            }
                        }
                    }
                }
            }
            "result" => {
                out.got_result = true;
                send(json!({
                    "type": "done",
                    "isError": msg["is_error"].as_bool().unwrap_or(false),
                    "text": msg["result"].as_str().unwrap_or_default()
                }));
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

/// Mie vừa tạo / sửa một skill: chip trong chat (kể cả lượt ẩn) và ghi lịch sử.
fn skill_saved(app: &AppHandle, work: &Path, dir: &str, created: bool) {
    let name = memory::skill_name(work, dir);
    let _ = app.emit_to(
        LAUNCHER,
        "chat",
        json!({ "type": "skill", "name": name, "dir": dir, "created": created }),
    );
    let title = if created {
        tr!(en: "Mie added a skill: {name}", vi: "Mie đã thêm skill: {name}", zh: "Mie 新增了技能:{name}", ja: "Mie がスキルを追加しました:{name}")
    } else {
        tr!(en: "Mie updated a skill: {name}", vi: "Mie đã cập nhật skill: {name}", zh: "Mie 更新了技能:{name}", ja: "Mie がスキルを更新しました:{name}")
    };
    history::record(app, "skill", title, Some(dir.to_string()), "claude");
}

fn run_chat(app: AppHandle, text: String, kind: Turn) {
    let state = app.state::<ChatState>();
    state.stopping.store(false, Ordering::SeqCst);
    let resume = state.session.lock().unwrap().clone();

    let mut result = run_turn(&app, &text, resume.clone(), kind);
    // Phiên cũ không mở lại được (bị xoá, đổi máy...): bỏ phiên, chạy lại từ đầu một lần.
    if let Ok(o) = &result
        && resume.is_some()
        && !o.got_init
        && !state.stopping.load(Ordering::SeqCst)
    {
        state.set_session(None);
        let text = tr!(en: "The previous session couldn't be resumed, so Mie started a new one.", vi: "Phiên cũ không mở lại được, Mie bắt đầu phiên mới.", zh: "无法恢复之前的会话,Mie 已开始新会话。", ja: "前のセッションを再開できなかったため、新しいセッションを始めました。");
        emit(&app, json!({ "type": "notice", "text": text }));
        result = run_turn(&app, &text, None, Turn::Chat);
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
pub fn chat_send(
    app: AppHandle,
    state: State<ChatState>,
    text: String,
    attachments: Option<Vec<String>>,
) -> Result<(), String> {
    let text = text.trim().to_string();
    let files = crate::inbox::attachment_lines(&state.dir, &attachments.unwrap_or_default());
    if text.is_empty() && files.is_empty() {
        return Err(
            tr!(en: "The message is empty", vi: "Tin nhắn trống", zh: "消息为空", ja: "メッセージが空です"),
        );
    }
    if state.child.lock().unwrap().is_some() {
        return Err(busy_error());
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
    let text = format!("{files}{text}");
    thread::spawn(move || run_chat(app, text, Turn::Chat));
    Ok(())
}

fn busy_error() -> String {
    tr!(en: "Mie is still answering the previous message, hold on", vi: "Mie đang trả lời câu trước, chờ chút nhé", zh: "Mie 还在回答上一条消息,请稍等", ja: "Mie はまだ前の質問に答えています。少し待ってね")
}

/// Gọn phiên: chạy `/compact` để Claude Code tóm tắt cuộc trò chuyện, giữ nguyên phiên.
#[tauri::command]
pub fn chat_compact(app: AppHandle, state: State<ChatState>) -> Result<(), String> {
    if state.session.lock().unwrap().is_none() {
        return Err(
            tr!(en: "There is no conversation to compact yet", vi: "Chưa có cuộc trò chuyện nào để gọn", zh: "还没有可以压缩的对话", ja: "まだ整理する会話がありません"),
        );
    }
    if state.child.lock().unwrap().is_some() {
        return Err(busy_error());
    }
    crate::cat_event(&app, "chat", json!({ "state": "thinking" }));
    thread::spawn(move || run_chat(app, "/compact".into(), Turn::Compact));
    Ok(())
}

/// Lời nhờ Mie lưu điều cần nhớ trước khi bỏ phiên.
fn memo_prompt() -> String {
    tr!(
        en: "[Automatic message from the app, not from the user] The user just started a new session, so this conversation is about to be closed. Look back over it: save anything worth remembering long term (about the user, their projects, preferences) that is not in knowledge yet, and save the steps of any repeatable task you completed successfully as a skill. Follow the memory rules. If there is nothing new, write nothing. Do not talk to the user; just reply `ok`.",
        vi: "[Tin nhắn tự động của app, không phải của người dùng] Người dùng vừa bấm Phiên mới, cuộc trò chuyện này sắp đóng lại. Hãy xem lại nó: điều gì đáng nhớ lâu dài (về người dùng, dự án, sở thích) mà knowledge chưa có thì lưu vào knowledge; việc lặp lại nào đã làm thành công thì lưu cách làm thành skill. Theo đúng quy tắc trí nhớ. Không có gì mới thì không ghi gì. Không cần nói với người dùng; chỉ trả lời `ok`.",
        zh: "[应用自动发送的消息,不是用户发的] 用户刚开始了新会话,这段对话即将关闭。请回顾一遍:值得长期记住、但 knowledge 里还没有的内容(关于用户、项目、偏好)存进 knowledge;成功完成的可重复任务,把做法存成技能。遵守记忆规则。没有新内容就什么都不写。不用回复用户,只回答 `ok`。",
        ja: "[アプリからの自動メッセージ(ユーザーからではありません)] ユーザーが新しいセッションを始めたので、この会話はまもなく閉じられます。振り返って、長く覚えておく価値があり knowledge にまだないこと(ユーザー、プロジェクト、好み)を knowledge に保存し、うまくできた繰り返し作業の手順はスキルとして保存してください。記憶のルールに従うこと。新しいことがなければ何も書かないでください。ユーザーへの返答は不要で、`ok` とだけ答えてください。"
    )
}

#[tauri::command]
pub fn chat_stop(state: State<ChatState>) {
    state.stopping.store(true, Ordering::SeqCst);
    if let Some(c) = state.child.lock().unwrap().as_mut() {
        let _ = c.kill();
    }
}

/// Phiên mới. Phiên cũ còn thì chạy một lượt ẩn để Mie lưu điều cần nhớ trước (event `memo` /
/// `memo_done`); trả về `true` khi lượt đó bắt đầu.
#[tauri::command]
pub fn chat_new_session(app: AppHandle, state: State<ChatState>) -> bool {
    let old = state.session.lock().unwrap().clone();
    state.set_session(None);
    crate::permissions::reset();
    let Some(old) = old else { return false };
    if state.child.lock().unwrap().is_some() {
        return false;
    }
    emit(&app, json!({ "type": "memo" }));
    thread::spawn(move || {
        let state = app.state::<ChatState>();
        state.stopping.store(false, Ordering::SeqCst);
        let _ = run_turn(&app, &memo_prompt(), Some(old), Turn::Memo);
        let _ = app.emit_to(LAUNCHER, "chat", json!({ "type": "memo_done" }));
    });
    true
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

/// Mở thư mục phiên trong Explorer. async: mở Explorer trên luồng chính làm treo app.
#[tauri::command]
pub async fn chat_open_dir(state: State<'_, ChatState>) -> Result<(), String> {
    crate::shell::open_folder(&state.dir)
}
