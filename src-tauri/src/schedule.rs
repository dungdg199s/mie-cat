//! Lịch chạy: việc Mie tự làm theo giờ (nhắc, mở web, mở VS Code, chạy lệnh) + nhật ký chạy.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, Duration as CDuration, Local, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

use crate::store::{JsonStore, next_id};
use crate::todo::now_ms;
use crate::tr;

pub type JobStore = JsonStore<Job>;
pub type RunStore = JsonStore<Run>;

const MAX_RUNS: usize = 200;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: u64,
    pub name: String,
    /// "remind" | "open_url" | "open_in_vscode" | "run_command"
    pub action: String,
    /// Nội dung nhắc / địa chỉ web / đường dẫn / câu lệnh
    pub target: String,
    /// "once" | "daily" | "weekdays" | "weekly" | "interval"
    pub repeat: String,
    /// "HH:MM" cho daily / weekdays / weekly
    #[serde(default)]
    pub time: Option<String>,
    /// Thứ trong tuần cho weekly: 1 = T2 ... 7 = CN
    #[serde(default)]
    pub days: Vec<u32>,
    /// epoch ms cho once
    #[serde(default)]
    pub at: Option<i64>,
    /// phút cho interval
    #[serde(default)]
    pub every_min: Option<u32>,
    pub enabled: bool,
    #[serde(default)]
    pub next_run: Option<i64>,
    #[serde(default)]
    pub last_run: Option<i64>,
    #[serde(default)]
    pub last_ok: Option<bool>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: u64,
    pub job_id: u64,
    pub name: String,
    pub at: i64,
    pub ok: bool,
    pub message: String,
}

impl Job {
    /// Bản xem trước (chưa lưu) để mô tả lịch trong thẻ duyệt.
    pub fn preview(input: &JobInput) -> Job {
        Job {
            id: 0,
            name: input.name.clone(),
            action: input.action.clone(),
            target: input.target.clone(),
            repeat: input.repeat.clone(),
            time: input.time.clone(),
            days: input.days.clone(),
            at: input.at,
            every_min: input.every_min,
            enabled: true,
            next_run: None,
            last_run: None,
            last_ok: None,
            created_at: 0,
        }
    }
}

/// Dữ liệu để tạo lịch (từ launcher hoặc từ Claude).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobInput {
    pub name: String,
    pub action: String,
    pub target: String,
    pub repeat: String,
    #[serde(default)]
    pub time: Option<String>,
    #[serde(default)]
    pub days: Vec<u32>,
    #[serde(default)]
    pub at: Option<i64>,
    #[serde(default)]
    pub every_min: Option<u32>,
}

fn parse_time(t: &Option<String>) -> Result<NaiveTime, String> {
    let s = t.as_deref().unwrap_or("").trim();
    NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| tr!(en: "Time must be HH:MM, got \"{s}\"", vi: "Giờ phải có dạng HH:MM, nhận được \"{s}\"", zh: "时间格式应为 HH:MM,收到 \"{s}\"", ja: "時刻は HH:MM 形式で指定してください(\"{s}\")"))
}

/// Mô tả lịch bằng tiếng Việt: "mỗi ngày 23:00", "T2–T6 08:30", "mỗi 30 phút"...
pub fn describe(job: &Job) -> String {
    let time = job.time.clone().unwrap_or_default();
    match job.repeat.as_str() {
        "daily" => {
            tr!(en: "Daily {time}", vi: "Mỗi ngày {time}", zh: "每天 {time}", ja: "毎日 {time}")
        }
        "weekdays" => {
            tr!(en: "Weekdays {time}", vi: "T2–T6 {time}", zh: "工作日 {time}", ja: "平日 {time}")
        }
        "weekly" => {
            let mut d = job.days.clone();
            d.sort();
            let names = d
                .iter()
                .map(|x| crate::i18n::weekday_short(*x))
                .collect::<Vec<_>>()
                .join(", ");
            tr!(en: "Weekly {names} {time}", vi: "{names} hằng tuần {time}", zh: "每周 {names} {time}", ja: "毎週 {names} {time}")
        }
        "interval" => {
            let m = job.every_min.unwrap_or(0);
            tr!(en: "Every {m} min", vi: "Mỗi {m} phút", zh: "每 {m} 分钟", ja: "{m} 分ごと")
        }
        _ => job
            .at
            .and_then(|ms| Local.timestamp_millis_opt(ms).single())
            .map(|d| {
                let w = crate::i18n::fmt_short(d.timestamp_millis());
                tr!(en: "Once · {w}", vi: "Một lần · {w}", zh: "一次 · {w}", ja: "1 回 · {w}")
            })
            .unwrap_or_else(|| tr!(en: "Once", vi: "Một lần", zh: "一次", ja: "1 回")),
    }
}

/// Lần chạy kế tiếp sau `after`; None = không còn lần nào.
pub fn compute_next(job: &Job, after: DateTime<Local>) -> Option<i64> {
    match job.repeat.as_str() {
        "once" => job.at.filter(|at| *at > after.timestamp_millis()),
        "interval" => {
            let m = job.every_min.filter(|m| *m > 0)?;
            Some((after + CDuration::minutes(m as i64)).timestamp_millis())
        }
        "daily" | "weekdays" | "weekly" => {
            let t = parse_time(&job.time).ok()?;
            for offset in 0..8 {
                let date = after.date_naive() + CDuration::days(offset);
                let dow = date.weekday().number_from_monday();
                let ok = match job.repeat.as_str() {
                    "daily" => true,
                    "weekdays" => dow <= 5,
                    _ => job.days.contains(&dow),
                };
                if !ok {
                    continue;
                }
                let cand = Local.from_local_datetime(&date.and_time(t)).earliest()?;
                if cand > after {
                    return Some(cand.timestamp_millis());
                }
            }
            None
        }
        _ => None,
    }
}

pub fn validate(input: &JobInput) -> Result<(), String> {
    if input.name.trim().is_empty() {
        return Err(
            tr!(en: "Schedule name is empty", vi: "Tên lịch đang trống", zh: "计划名称为空", ja: "スケジュール名が空です"),
        );
    }
    if !["remind", "open_url", "open_in_vscode", "run_command"].contains(&input.action.as_str()) {
        let a = &input.action;
        return Err(
            tr!(en: "Unknown action `{a}`", vi: "Không có hành động `{a}`", zh: "未知操作 `{a}`", ja: "不明なアクション `{a}`"),
        );
    }
    if input.target.trim().is_empty() {
        return Err(
            tr!(en: "Missing content (reminder text / URL / path / command)", vi: "Thiếu nội dung (lời nhắc / địa chỉ / đường dẫn / câu lệnh)", zh: "缺少内容(提醒文字 / 网址 / 路径 / 命令)", ja: "内容がありません(通知文 / URL / パス / コマンド)"),
        );
    }
    match input.repeat.as_str() {
        "daily" | "weekdays" => parse_time(&input.time).map(|_| ()),
        "weekly" => {
            parse_time(&input.time)?;
            if input.days.is_empty() || input.days.iter().any(|d| !(1..=7).contains(d)) {
                return Err(
                    tr!(en: "Weekly needs at least one day (1 = Mon … 7 = Sun)", vi: "Hằng tuần cần chọn thứ (1 = T2 … 7 = CN)", zh: "每周需要选择星期(1 = 周一 … 7 = 周日)", ja: "毎週の場合は曜日を選んでください(1 = 月 … 7 = 日)"),
                );
            }
            Ok(())
        }
        "interval" => match input.every_min {
            Some(m) if m >= 1 => Ok(()),
            _ => Err(
                tr!(en: "Every how many minutes? (≥ 1)", vi: "Mỗi bao nhiêu phút? (≥ 1)", zh: "每隔多少分钟?(≥ 1)", ja: "何分ごと?(1 以上)"),
            ),
        },
        "once" => match input.at {
            Some(at) if at > now_ms() => Ok(()),
            Some(_) => Err(
                tr!(en: "That time has already passed", vi: "Giờ chạy một lần đã qua rồi", zh: "该时间已经过去了", ja: "その時刻はすでに過ぎています"),
            ),
            None => Err(
                tr!(en: "A one-time schedule needs a date and time", vi: "Chạy một lần cần giờ cụ thể", zh: "一次性计划需要具体时间", ja: "1 回のスケジュールには日時が必要です"),
            ),
        },
        other => Err(
            tr!(en: "Invalid repeat `{other}`", vi: "Kiểu lặp `{other}` không hợp lệ", zh: "无效的重复方式 `{other}`", ja: "無効な繰り返し `{other}`"),
        ),
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit("jobs-changed", app.state::<JobStore>().snapshot());
}

/// Thêm lịch (đã kiểm tra hợp lệ; chạy lệnh thì phải duyệt trước khi gọi hàm này).
pub fn add(app: &AppHandle, input: JobInput) -> Result<Job, String> {
    validate(&input)?;
    let store = app.state::<JobStore>();
    let (job, _) = store.mutate(|items| {
        let mut job = Job {
            id: next_id(items, |j| j.id),
            name: input.name.trim().to_string(),
            action: input.action,
            target: input.target.trim().to_string(),
            repeat: input.repeat,
            time: input.time,
            days: input.days,
            at: input.at,
            every_min: input.every_min,
            enabled: true,
            next_run: None,
            last_run: None,
            last_ok: None,
            created_at: now_ms(),
        };
        job.next_run = compute_next(&job, Local::now());
        items.push(job.clone());
        job
    });
    changed(app);
    Ok(job)
}

#[tauri::command]
pub fn list_jobs(store: State<JobStore>) -> Vec<Job> {
    store.snapshot()
}

#[tauri::command]
pub fn list_runs(store: State<RunStore>) -> Vec<Run> {
    store.snapshot()
}

/// Người dùng tự tạo trong launcher: lệnh do chính họ gõ nên không cần duyệt thêm.
#[tauri::command]
pub fn add_job(app: AppHandle, input: JobInput) -> Result<Job, String> {
    add(&app, input)
}

#[tauri::command]
pub fn set_job_enabled(app: AppHandle, id: u64, enabled: bool) {
    app.state::<JobStore>().mutate(|items| {
        if let Some(j) = items.iter_mut().find(|j| j.id == id) {
            j.enabled = enabled;
            j.next_run = if enabled {
                compute_next(j, Local::now())
            } else {
                None
            };
        }
    });
    changed(&app);
}

#[tauri::command]
pub fn delete_job(app: AppHandle, id: u64) {
    app.state::<JobStore>()
        .mutate(|items| items.retain(|j| j.id != id));
    changed(&app);
}

#[tauri::command]
pub fn run_job_now(app: AppHandle, id: u64) -> Result<(), String> {
    let job = app
        .state::<JobStore>()
        .snapshot()
        .into_iter()
        .find(|j| j.id == id)
        .ok_or_else(|| tr!(en: "Schedule not found", vi: "Không tìm thấy lịch", zh: "找不到计划", ja: "スケジュールが見つかりません"))?;
    thread::spawn(move || execute(&app, &job, false));
    Ok(())
}

/// Chạy lệnh shell (cmd.exe), có giới hạn thời gian. Trả về (thành công, đầu ra rút gọn).
pub fn run_shell(command: &str) -> (bool, String) {
    let mut cmd = Command::new("cmd.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        // raw_arg: giữ nguyên câu lệnh người dùng đã duyệt, không escape thêm.
        cmd.raw_arg(format!("/D /S /C \"chcp 65001>nul & {command}\""));
    }
    #[cfg(not(windows))]
    cmd.arg("-c").arg(command);
    if let Some(home) = std::env::var_os("USERPROFILE") {
        cmd.current_dir(home);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return (
                false,
                tr!(en: "Could not start: {e}", vi: "Không chạy được: {e}", zh: "无法运行:{e}", ja: "起動できません:{e}"),
            );
        }
    };
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let out_t = thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(p) = out_pipe.as_mut() {
            let _ = p.read_to_end(&mut s);
        }
        s
    });
    let err_t = thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(p) = err_pipe.as_mut() {
            let _ = p.read_to_end(&mut s);
        }
        s
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if started.elapsed() > COMMAND_TIMEOUT => {
                let _ = child.kill();
                break None;
            }
            Ok(None) => thread::sleep(Duration::from_millis(200)),
            Err(_) => break None,
        }
    };
    let mut text = String::from_utf8_lossy(&out_t.join().unwrap_or_default()).to_string();
    let err = String::from_utf8_lossy(&err_t.join().unwrap_or_default()).to_string();
    if !err.trim().is_empty() {
        text.push('\n');
        text.push_str(&err);
    }
    let text = text.trim();
    let short: String = if text.chars().count() > 3000 {
        let tail: String = text
            .chars()
            .rev()
            .take(3000)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("…{tail}")
    } else {
        text.to_string()
    };
    match status {
        Some(s) if s.success() => (
            true,
            if short.is_empty() {
                tr!(en: "Done", vi: "Chạy xong", zh: "完成", ja: "完了")
            } else {
                short
            },
        ),
        Some(s) => {
            let code = s.code().unwrap_or(-1);
            (
                false,
                tr!(en: "Exit code {code}: {short}", vi: "Mã thoát {code}: {short}", zh: "退出码 {code}:{short}", ja: "終了コード {code}:{short}"),
            )
        }
        None => {
            let secs = COMMAND_TIMEOUT.as_secs();
            (
                false,
                tr!(en: "Stopped after {secs} s. {short}", vi: "Quá {secs} giây, đã dừng. {short}", zh: "超过 {secs} 秒,已停止。{short}", ja: "{secs} 秒を超えたため停止しました。{short}"),
            )
        }
    }
}

/// Thực hiện một lịch. `scheduled`: chạy theo giờ (tính lần kế tiếp) hay bấm "Chạy ngay".
fn execute(app: &AppHandle, job: &Job, scheduled: bool) {
    let (ok, message) = match job.action.as_str() {
        "remind" => {
            let _ = app.emit_to(
                "main",
                "reminder",
                json!({ "kind": "schedule", "id": job.id, "text": job.target }),
            );
            let _ = app
                .notification()
                .builder()
                .title(crate::todo::reminder_title())
                .body(&job.target)
                .show();
            let t = &job.target;
            (
                true,
                tr!(en: "Reminded: {t}", vi: "Đã nhắc: {t}", zh: "已提醒:{t}", ja: "通知しました:{t}"),
            )
        }
        "open_url" => {
            match crate::tools::run(app, "open_url", &json!({ "url": job.target }), "schedule") {
                Ok(v) => (true, v["summary"].as_str().unwrap_or_default().to_string()),
                Err(e) => (false, e),
            }
        }
        "open_in_vscode" => match crate::tools::run(
            app,
            "open_in_vscode",
            &json!({ "path": job.target }),
            "schedule",
        ) {
            Ok(v) => (true, v["summary"].as_str().unwrap_or_default().to_string()),
            Err(e) => (false, e),
        },
        "run_command" => run_shell(&job.target),
        other => (false, format!("Unknown action {other}")),
    };
    let first_line: String = message
        .lines()
        .next()
        .unwrap_or("")
        .chars()
        .take(200)
        .collect();
    let n = &job.name;
    crate::history::record(
        app,
        "schedule",
        tr!(en: "Schedule “{n}”: {first_line}", vi: "Lịch “{n}”: {first_line}", zh: "计划“{n}”:{first_line}", ja: "スケジュール「{n}」:{first_line}"),
        None,
        "schedule",
    );

    let at = now_ms();
    app.state::<RunStore>().mutate(|runs| {
        runs.push(Run {
            id: next_id(runs, |r| r.id),
            job_id: job.id,
            name: job.name.clone(),
            at,
            ok,
            message,
        });
        let overflow = runs.len().saturating_sub(MAX_RUNS);
        runs.drain(..overflow);
    });
    app.state::<JobStore>().mutate(|items| {
        if let Some(j) = items.iter_mut().find(|j| j.id == job.id) {
            j.last_run = Some(at);
            j.last_ok = Some(ok);
            if scheduled {
                j.next_run = compute_next(j, Local::now());
                if j.next_run.is_none() {
                    j.enabled = false; // chạy một lần xong thì tắt
                }
            }
        }
    });
    let _ = app.emit("runs-changed", app.state::<RunStore>().snapshot());
    changed(app);
    if !ok {
        let _ = app.notification().builder().title(tr!(en: "Schedule “{n}” failed", vi: "Lịch “{n}” bị lỗi", zh: "计划“{n}”出错", ja: "スケジュール「{n}」が失敗しました")).body(first_line).show();
    }
}

/// Mỗi 10 giây xem lịch nào tới giờ thì chạy.
pub fn spawn_scheduler(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(5));
        loop {
            let now = now_ms();
            let store = app.state::<JobStore>();
            let due: Vec<Job> = store
                .snapshot()
                .into_iter()
                .filter(|j| j.enabled && j.next_run.is_some_and(|n| n <= now))
                .collect();
            for job in due {
                let late = now - job.next_run.unwrap_or(now);
                if late > 5 * 60_000 {
                    // Máy tắt / ngủ lúc tới giờ: bỏ qua lần này, tính lần sau.
                    store.mutate(|items| {
                        if let Some(j) = items.iter_mut().find(|j| j.id == job.id) {
                            j.next_run = compute_next(j, Local::now());
                            if j.next_run.is_none() {
                                j.enabled = false;
                            }
                        }
                    });
                    changed(&app);
                    continue;
                }
                let app2 = app.clone();
                let job_id = job.id;
                thread::spawn(move || execute(&app2, &job, true));
                // Đánh dấu ngay để vòng sau không chạy trùng.
                store.mutate(|items| {
                    if let Some(j) = items.iter_mut().find(|j| j.id == job_id) {
                        j.next_run = compute_next(j, Local::now()).or(Some(i64::MAX));
                    }
                });
            }
            thread::sleep(Duration::from_secs(10));
        }
    });
}

/// Dữ liệu trả về cho Claude / launcher.
pub fn to_json(job: &Job) -> Value {
    json!({
        "id": job.id,
        "name": job.name,
        "action": job.action,
        "target": job.target,
        "when": describe(job),
        "enabled": job.enabled,
        "nextRun": job.next_run.filter(|n| *n < i64::MAX).map(crate::i18n::fmt_datetime),
    })
}
