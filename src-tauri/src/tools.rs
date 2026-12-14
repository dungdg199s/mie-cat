//! Công cụ của Mie: dùng chung cho Claude (qua MCP), launcher (người dùng bấm) và lịch chạy.
//! Mỗi lần chạy đều ghi vào lịch sử để tìm lại được.
//! Mô tả công cụ viết bằng tiếng Anh (chỉ model đọc); câu tóm tắt trả về theo ngôn ngữ đang chọn.

use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::{Local, NaiveDateTime, TimeZone};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::i18n::{fmt_date, fmt_datetime};
use crate::todo::{self, TodoStore};
use crate::{approval, events, history, schedule, tr};

/// Danh sách công cụ theo chuẩn MCP `tools/list`. Không cần AppHandle nên tiến trình
/// `--mcp` (không chạy Tauri) cũng dùng được.
pub fn definitions() -> Value {
    let mut list = base_definitions();
    if let Value::Array(items) = &mut list {
        items.extend(crate::addon_tools::definitions());
        items.extend(crate::office::definitions());
        items.extend(crate::page_tools::definitions());
        items.extend(crate::addon_dev::definitions());
    }
    list
}

fn base_definitions() -> Value {
    json!([
      {
        "name": "create_task",
        "description": "Create a to-do item in Mie's task list, optionally with a reminder time. Mie alerts the user when it is due.",
        "inputSchema": {
          "type": "object",
          "properties": {
            "text": { "type": "string", "description": "Short task text without the time part, e.g. \"Call mom\"" },
            "due": { "type": "string", "description": "Reminder time in local time, format YYYY-MM-DDTHH:MM. Omit for no reminder." }
          },
          "required": ["text"]
        }
      },
      {
        "name": "list_tasks",
        "description": "List current to-do items (only unfinished ones by default).",
        "inputSchema": {
          "type": "object",
          "properties": { "include_done": { "type": "boolean", "description": "Also include finished tasks" } }
        }
      },
      {
        "name": "complete_task",
        "description": "Mark a task as done (id from list_tasks).",
        "inputSchema": { "type": "object", "properties": { "id": { "type": "integer" } }, "required": ["id"] }
      },
      {
        "name": "create_event",
        "description": "Create a calendar event (meeting, appointment, birthday...). Mie reminds the user beforehand.",
        "inputSchema": {
          "type": "object",
          "properties": {
            "title": { "type": "string" },
            "start": { "type": "string", "description": "Start time YYYY-MM-DDTHH:MM (local); all-day events use YYYY-MM-DD" },
            "end": { "type": "string", "description": "End time YYYY-MM-DDTHH:MM (optional)" },
            "all_day": { "type": "boolean" },
            "remind_before_min": { "type": "integer", "description": "Minutes before start to remind, default 15" }
          },
          "required": ["title", "start"]
        }
      },
      {
        "name": "list_events",
        "description": "List upcoming events.",
        "inputSchema": {
          "type": "object",
          "properties": { "days": { "type": "integer", "description": "How many days ahead, default 14" } }
        }
      },
      {
        "name": "delete_event",
        "description": "Delete an event (id from list_events).",
        "inputSchema": { "type": "object", "properties": { "id": { "type": "integer" } }, "required": ["id"] }
      },
      {
        "name": "create_schedule",
        "description": "Schedule something for Mie to do automatically: remind, open_url, open_in_vscode, or run_command (cmd.exe; the user must approve).",
        "inputSchema": {
          "type": "object",
          "properties": {
            "name": { "type": "string", "description": "Short name, e.g. Back up project folder" },
            "action": { "type": "string", "enum": ["remind", "open_url", "open_in_vscode", "run_command"] },
            "target": { "type": "string", "description": "Reminder text / URL / path / cmd command" },
            "repeat": { "type": "string", "enum": ["once", "daily", "weekdays", "weekly", "interval"] },
            "time": { "type": "string", "description": "HH:MM for daily, weekdays, weekly" },
            "days": { "type": "array", "items": { "type": "integer" }, "description": "weekly: 1 = Monday ... 7 = Sunday" },
            "at": { "type": "string", "description": "once: YYYY-MM-DDTHH:MM" },
            "every_min": { "type": "integer", "description": "interval: every N minutes" }
          },
          "required": ["name", "action", "target", "repeat"]
        }
      },
      {
        "name": "list_schedules",
        "description": "List existing schedules.",
        "inputSchema": { "type": "object", "properties": {} }
      },
      {
        "name": "toggle_schedule",
        "description": "Pause or resume a schedule (id from list_schedules).",
        "inputSchema": {
          "type": "object",
          "properties": { "id": { "type": "integer" }, "enabled": { "type": "boolean" } },
          "required": ["id", "enabled"]
        }
      },
      {
        "name": "delete_schedule",
        "description": "Delete a schedule permanently (id from list_schedules).",
        "inputSchema": { "type": "object", "properties": { "id": { "type": "integer" } }, "required": ["id"] }
      },
      {
        "name": "run_command",
        "description": "Run a cmd.exe command on the user's machine (in the user's home folder). The user must approve it first; returns the output. Use only when really needed.",
        "inputSchema": {
          "type": "object",
          "properties": {
            "command": { "type": "string" },
            "reason": { "type": "string", "description": "Short explanation of what this command does, written in the user's language, so they can decide" }
          },
          "required": ["command", "reason"]
        }
      },
      {
        "name": "open_url",
        "description": "Open a web page in the user's default browser.",
        "inputSchema": {
          "type": "object",
          "properties": { "url": { "type": "string", "description": "http(s) address, e.g. https://tauri.app" } },
          "required": ["url"]
        }
      },
      {
        "name": "open_in_vscode",
        "description": "Open a project folder or file on the machine in VS Code.",
        "inputSchema": {
          "type": "object",
          "properties": { "path": { "type": "string", "description": "Absolute path, e.g. F:\\my-project" } },
          "required": ["path"]
        }
      },
      {
        "name": "search_history",
        "description": "Search the log of things Mie did before (opened sites/projects, created tasks, questions asked...).",
        "inputSchema": {
          "type": "object",
          "properties": {
            "query": { "type": "string", "description": "Keyword; empty for most recent" },
            "limit": { "type": "integer", "description": "Max rows, default 20" }
          }
        }
      }
    ])
}

fn missing(key: &str) -> String {
    tr!(en: "Missing parameter `{key}`", vi: "Thiếu tham số `{key}`", zh: "缺少参数 `{key}`", ja: "パラメーター `{key}` がありません")
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| missing(key))
}

fn arg_id(args: &Value) -> Result<u64, String> {
    args.get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| missing("id"))
}

/// "2026-12-11T20:00" (giờ máy) → epoch ms
pub fn parse_due(s: &str) -> Result<i64, String> {
    let s = s.trim();
    let ndt = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M"))
        .map_err(|_| format!("Time must be YYYY-MM-DDTHH:MM, got \"{s}\""))?;
    Local
        .from_local_datetime(&ndt)
        .earliest()
        .map(|d| d.timestamp_millis())
        .ok_or_else(|| "Invalid local time".to_string())
}

fn normalize_url(raw: &str) -> Result<String, String> {
    let url = if raw.contains("://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(tr!(
            en: "Only http:// or https:// addresses can be opened",
            vi: "Chỉ mở được địa chỉ http:// hoặc https://",
            zh: "只能打开 http:// 或 https:// 地址",
            ja: "http:// または https:// のアドレスのみ開けます",
        ));
    }
    if url.chars().any(char::is_whitespace) {
        return Err(tr!(
            en: "A web address cannot contain spaces",
            vi: "Địa chỉ web không được có khoảng trắng",
            zh: "网址不能包含空格",
            ja: "URL に空白は使えません",
        ));
    }
    Ok(url)
}

fn vscode_exe() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let p = Path::new(&local)
        .join("Programs")
        .join("Microsoft VS Code")
        .join("Code.exe");
    p.exists().then_some(p)
}

fn open_vscode(path: &str) -> Result<(), String> {
    if !Path::new(path).exists() {
        return Err(
            tr!(en: "Path not found: {path}", vi: "Không tìm thấy đường dẫn {path}", zh: "找不到路径:{path}", ja: "パスが見つかりません:{path}"),
        );
    }
    let mut cmd = match vscode_exe() {
        Some(exe) => Command::new(exe),
        // Cài theo kiểu khác: dùng lệnh `code` trong PATH.
        None => Command::new("code.cmd"),
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.arg(path).spawn().map(|_| ()).map_err(|e| {
        tr!(en: "Could not open VS Code: {e}", vi: "Không mở được VS Code: {e}", zh: "无法打开 VS Code:{e}", ja: "VS Code を開けません:{e}")
    })
}

/// Chạy một công cụ. `by`: "claude", "user" hoặc "schedule".
pub fn run(app: &AppHandle, name: &str, args: &Value, by: &str) -> Result<Value, String> {
    if let Some(result) = crate::addon_tools::run(app, name, args, by) {
        return result;
    }
    if let Some(result) = crate::office::run(app, name, args, by) {
        return result;
    }
    if let Some(result) = crate::page_tools::run(app, name, args, by) {
        return result;
    }
    if let Some(result) = crate::addon_dev::run(app, name, args, by) {
        return result;
    }
    match name {
        "create_task" => {
            let text = arg_str(args, "text")?.to_string();
            let due = match args
                .get("due")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            {
                Some(s) => Some(parse_due(s)?),
                None => None,
            };
            let task = todo::add_task(app.clone(), text, due)?;
            let t = &task.text;
            let summary = match task.due.map(fmt_datetime) {
                Some(w) => {
                    tr!(en: "Created task “{t}” · remind at {w}", vi: "Đã tạo việc “{t}” · nhắc lúc {w}", zh: "已创建任务“{t}” · {w} 提醒", ja: "タスク「{t}」を作成 · {w} に通知")
                }
                None => {
                    tr!(en: "Created task “{t}”", vi: "Đã tạo việc “{t}”", zh: "已创建任务“{t}”", ja: "タスク「{t}」を作成")
                }
            };
            history::record(app, "create_task", summary.clone(), None, by);
            Ok(json!({ "summary": summary, "taskId": task.id }))
        }
        "list_tasks" => {
            let include_done = args
                .get("include_done")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let tasks: Vec<Value> = todo::list_tasks(app.state::<TodoStore>())
                .into_iter()
                .filter(|t| include_done || !t.done)
                .map(|t| json!({ "id": t.id, "text": t.text, "due": t.due.map(fmt_datetime), "done": t.done }))
                .collect();
            let n = tasks.len();
            let summary =
                tr!(en: "{n} task(s)", vi: "Có {n} việc", zh: "共 {n} 项任务", ja: "タスク {n} 件");
            Ok(json!({ "summary": summary, "tasks": tasks }))
        }
        "complete_task" => {
            let id = arg_id(args)?;
            let t = todo::list_tasks(app.state::<TodoStore>())
                .into_iter()
                .find(|t| t.id == id)
                .map(|t| t.text)
                .ok_or_else(|| tr!(en: "No task with id {id}", vi: "Không có việc id {id}", zh: "没有 id 为 {id} 的任务", ja: "id {id} のタスクはありません"))?;
            todo::set_task_done(app.clone(), id, true);
            let summary = tr!(en: "Marked “{t}” as done", vi: "Đã đánh dấu xong “{t}”", zh: "已完成“{t}”", ja: "「{t}」を完了にしました");
            history::record(app, "complete_task", summary.clone(), None, by);
            Ok(json!({ "summary": summary, "taskId": id }))
        }
        "create_event" => {
            let title = arg_str(args, "title")?.to_string();
            let start_s = arg_str(args, "start")?;
            let all_day = args
                .get("all_day")
                .and_then(Value::as_bool)
                .unwrap_or(start_s.len() == 10);
            let start = if start_s.len() == 10 {
                parse_due(&format!("{start_s}T00:00"))?
            } else {
                parse_due(start_s)?
            };
            let end = match args
                .get("end")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            {
                Some(s) => Some(parse_due(s)?),
                None => None,
            };
            let before = args
                .get("remind_before_min")
                .and_then(Value::as_i64)
                .unwrap_or(15);
            let ev = events::add(app, title, start, end, all_day, before)?;
            let t = &ev.title;
            let w = if ev.all_day {
                let d = fmt_date(ev.start);
                tr!(en: "all day {d}", vi: "cả ngày {d}", zh: "{d} 全天", ja: "{d} 終日")
            } else {
                fmt_datetime(ev.start)
            };
            let summary = tr!(en: "Created event “{t}” · {w}", vi: "Đã tạo sự kiện “{t}” · {w}", zh: "已创建日程“{t}” · {w}", ja: "予定「{t}」を作成 · {w}");
            history::record(app, "create_event", summary.clone(), None, by);
            Ok(json!({ "summary": summary, "eventId": ev.id }))
        }
        "list_events" => {
            let days = args.get("days").and_then(Value::as_i64).unwrap_or(14);
            let now = crate::todo::now_ms();
            let horizon = now + days * 86_400_000;
            let mut list = events::list_events(app.state::<events::EventStore>());
            list.retain(|e| e.end.unwrap_or(e.start + 3_600_000) >= now && e.start <= horizon);
            list.sort_by_key(|e| e.start);
            let items: Vec<Value> = list
                .iter()
                .map(|e| json!({ "id": e.id, "title": e.title, "start": fmt_datetime(e.start), "end": e.end.map(fmt_datetime), "allDay": e.all_day }))
                .collect();
            let n = items.len();
            let summary = tr!(en: "{n} event(s)", vi: "Có {n} sự kiện", zh: "共 {n} 个日程", ja: "予定 {n} 件");
            Ok(json!({ "summary": summary, "events": items }))
        }
        "delete_event" => {
            let id = arg_id(args)?;
            let t = events::list_events(app.state::<events::EventStore>())
                .into_iter()
                .find(|e| e.id == id)
                .map(|e| e.title)
                .ok_or_else(|| tr!(en: "No event with id {id}", vi: "Không có sự kiện id {id}", zh: "没有 id 为 {id} 的日程", ja: "id {id} の予定はありません"))?;
            events::delete_event(app.clone(), id);
            let summary = tr!(en: "Deleted event “{t}”", vi: "Đã xoá sự kiện “{t}”", zh: "已删除日程“{t}”", ja: "予定「{t}」を削除");
            history::record(app, "delete_event", summary.clone(), None, by);
            Ok(json!({ "summary": summary }))
        }
        "create_schedule" => {
            let at = match args
                .get("at")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            {
                Some(s) => Some(parse_due(s)?),
                None => None,
            };
            let input = schedule::JobInput {
                name: arg_str(args, "name")?.to_string(),
                action: arg_str(args, "action")?.to_string(),
                target: arg_str(args, "target")?.to_string(),
                repeat: arg_str(args, "repeat")?.to_string(),
                time: args.get("time").and_then(Value::as_str).map(str::to_string),
                days: args
                    .get("days")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_u64)
                            .map(|d| d as u32)
                            .collect()
                    })
                    .unwrap_or_default(),
                at,
                every_min: args
                    .get("every_min")
                    .and_then(Value::as_u64)
                    .map(|m| m as u32),
            };
            schedule::validate(&input)?;
            if input.action == "run_command" && by == "claude" {
                let preview = schedule::Job::preview(&input);
                let (n, w) = (&input.name, schedule::describe(&preview));
                let title = tr!(en: "Schedule: {n} · {w}", vi: "Lên lịch: {n} · {w}", zh: "计划:{n} · {w}", ja: "スケジュール:{n} · {w}");
                let detail = tr!(
                    en: "This command will run automatically on your computer on this schedule.",
                    vi: "Lệnh này sẽ tự chạy theo lịch trên máy bạn.",
                    zh: "该命令将按计划在你的电脑上自动运行。",
                    ja: "このコマンドはスケジュールどおりにあなたの PC で自動実行されます。",
                );
                if !approval::ask(app, "create_schedule", &title, &input.target, &detail) {
                    return Err(declined());
                }
            }
            let job = schedule::add(app, input)?;
            let (n, w) = (&job.name, schedule::describe(&job));
            let summary = tr!(en: "Scheduled “{n}” · {w}", vi: "Đã lên lịch “{n}” · {w}", zh: "已计划“{n}” · {w}", ja: "「{n}」をスケジュール · {w}");
            history::record(app, "create_schedule", summary.clone(), None, by);
            Ok(
                json!({ "summary": summary, "scheduleId": job.id, "schedule": schedule::to_json(&job) }),
            )
        }
        "list_schedules" => {
            let jobs: Vec<Value> = schedule::list_jobs(app.state::<schedule::JobStore>())
                .iter()
                .map(schedule::to_json)
                .collect();
            let n = jobs.len();
            let summary = tr!(en: "{n} schedule(s)", vi: "Có {n} lịch", zh: "共 {n} 个计划", ja: "スケジュール {n} 件");
            Ok(json!({ "summary": summary, "schedules": jobs }))
        }
        "toggle_schedule" | "delete_schedule" => {
            let id = arg_id(args)?;
            let job = schedule::list_jobs(app.state::<schedule::JobStore>())
                .into_iter()
                .find(|j| j.id == id)
                .ok_or_else(|| tr!(en: "No schedule with id {id}", vi: "Không có lịch id {id}", zh: "没有 id 为 {id} 的计划", ja: "id {id} のスケジュールはありません"))?;
            let n = &job.name;
            let summary = if name == "delete_schedule" {
                schedule::delete_job(app.clone(), id);
                tr!(en: "Deleted schedule “{n}”", vi: "Đã xoá lịch “{n}”", zh: "已删除计划“{n}”", ja: "スケジュール「{n}」を削除")
            } else {
                let enabled = args
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| missing("enabled"))?;
                schedule::set_job_enabled(app.clone(), id, enabled);
                if enabled {
                    tr!(en: "Resumed schedule “{n}”", vi: "Đã bật lại lịch “{n}”", zh: "已恢复计划“{n}”", ja: "スケジュール「{n}」を再開")
                } else {
                    tr!(en: "Paused schedule “{n}”", vi: "Đã tạm dừng lịch “{n}”", zh: "已暂停计划“{n}”", ja: "スケジュール「{n}」を一時停止")
                }
            };
            history::record(app, name, summary.clone(), None, by);
            Ok(json!({ "summary": summary }))
        }
        "run_command" => {
            let command = arg_str(args, "command")?.to_string();
            let reason = args
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let title = tr!(en: "Run a command on this computer", vi: "Chạy lệnh trên máy", zh: "在这台电脑上运行命令", ja: "この PC でコマンドを実行");
            if by == "claude" && !approval::ask(app, "run_command", &title, &command, &reason) {
                return Err(declined());
            }
            let (ok, output) = schedule::run_shell(&command);
            let first: String = output
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(120)
                .collect();
            let summary = if ok {
                tr!(en: "Ran: {command}", vi: "Đã chạy: {command}", zh: "已运行:{command}", ja: "実行しました:{command}")
            } else {
                tr!(en: "Command failed: {first}", vi: "Lệnh lỗi: {first}", zh: "命令失败:{first}", ja: "コマンド失敗:{first}")
            };
            history::record(
                app,
                "run_command",
                summary.clone(),
                Some(command.clone()),
                by,
            );
            if ok {
                Ok(json!({ "summary": summary, "output": output }))
            } else {
                Err(format!("{summary}\n{output}"))
            }
        }
        "open_url" => {
            let url = normalize_url(arg_str(args, "url")?)?;
            app.opener().open_url(&url, None::<&str>).map_err(|e| {
                tr!(en: "Could not open the page: {e}", vi: "Không mở được trang: {e}", zh: "无法打开网页:{e}", ja: "ページを開けません:{e}")
            })?;
            let summary = tr!(en: "Opened {url}", vi: "Đã mở {url}", zh: "已打开 {url}", ja: "{url} を開きました");
            history::record(app, "open_url", summary.clone(), Some(url.clone()), by);
            Ok(json!({ "summary": summary, "url": url }))
        }
        "open_in_vscode" => {
            let path = arg_str(args, "path")?.to_string();
            open_vscode(&path)?;
            let summary = tr!(en: "Opened {path} in VS Code", vi: "Đã mở {path} trong VS Code", zh: "已在 VS Code 中打开 {path}", ja: "{path} を VS Code で開きました");
            history::record(
                app,
                "open_in_vscode",
                summary.clone(),
                Some(path.clone()),
                by,
            );
            Ok(json!({ "summary": summary, "path": path }))
        }
        "search_history" => {
            let q = args
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_lowercase();
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize;
            let items: Vec<Value> = history::list_history(app.state::<history::HistoryStore>())
                .into_iter()
                .rev()
                .filter(|a| q.is_empty() || a.title.to_lowercase().contains(&q))
                .take(limit)
                .map(|a| json!({ "at": fmt_datetime(a.at), "tool": a.tool, "title": a.title }))
                .collect();
            let n = items.len();
            let summary = tr!(en: "Found {n} item(s)", vi: "Tìm thấy {n} dòng", zh: "找到 {n} 条", ja: "{n} 件見つかりました");
            Ok(json!({ "summary": summary, "items": items }))
        }
        _ => Err(format!("Unknown tool `{name}`")),
    }
}

fn declined() -> String {
    tr!(
        en: "The user did not allow this command",
        vi: "Người dùng không cho phép chạy lệnh này",
        zh: "用户没有允许运行此命令",
        ja: "ユーザーはこのコマンドを許可しませんでした",
    )
}

/// Công cụ giao diện được gọi trực tiếp (người dùng bấm). Chỉ những công cụ không nguy hiểm:
/// `run_command` không bao giờ được gọi từ webview, để một lỗi XSS (nếu có) không thể chạy lệnh.
const WEBVIEW_TOOLS: &[&str] = &["open_url", "open_in_vscode"];

#[tauri::command]
// async: mở trình duyệt / VS Code trên luồng chính làm treo app.
pub async fn run_tool(app: AppHandle, name: String, args: Value) -> Result<Value, String> {
    if !WEBVIEW_TOOLS.contains(&name.as_str()) {
        return Err(format!("Tool `{name}` cannot be called from the UI"));
    }
    run(&app, &name, &args, "user")
}
