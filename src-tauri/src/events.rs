//! Sự kiện có ngày giờ (họp, sinh nhật...) + nhắc trước.

use chrono::{Local, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::store::{JsonStore, next_id};
use crate::todo::now_ms;
use crate::tr;

pub type EventStore = JsonStore<Event>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: u64,
    pub title: String,
    /// epoch ms (sự kiện cả ngày: 00:00 ngày đó)
    pub start: i64,
    #[serde(default)]
    pub end: Option<i64>,
    #[serde(default)]
    pub all_day: bool,
    /// Nhắc trước bao nhiêu phút (sự kiện cả ngày: nhắc 08:00 sáng hôm đó)
    #[serde(default = "default_remind")]
    pub remind_before: i64,
    #[serde(default)]
    pub notified: bool,
    pub created_at: i64,
}

fn default_remind() -> i64 {
    15
}

impl Event {
    /// Thời điểm cần nhắc.
    pub fn remind_at(&self) -> i64 {
        if self.all_day {
            self.start + 8 * 3_600_000
        } else {
            self.start - self.remind_before * 60_000
        }
    }
}

fn changed(app: &AppHandle, snapshot: &[Event]) {
    let _ = app.emit("events-changed", snapshot);
}

/// 00:00 của ngày chứa `ms` (giờ máy)
pub fn start_of_day(ms: i64) -> i64 {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .and_then(|d| {
            d.with_hour(0)?
                .with_minute(0)?
                .with_second(0)?
                .with_nanosecond(0)
        })
        .map(|d| d.timestamp_millis())
        .unwrap_or(ms)
}

pub fn add(
    app: &AppHandle,
    title: String,
    start: i64,
    end: Option<i64>,
    all_day: bool,
    remind_before: i64,
) -> Result<Event, String> {
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err(
            tr!(en: "Event title is empty", vi: "Tên sự kiện đang trống", zh: "日程标题为空", ja: "予定のタイトルが空です"),
        );
    }
    let start = if all_day { start_of_day(start) } else { start };
    if let Some(e) = end
        && e < start
    {
        return Err(
            tr!(en: "End time must be after start time", vi: "Giờ kết thúc phải sau giờ bắt đầu", zh: "结束时间必须晚于开始时间", ja: "終了時刻は開始時刻より後にしてください"),
        );
    }
    let store = app.state::<EventStore>();
    let (ev, snap) = store.mutate(|items| {
        let mut ev = Event {
            id: next_id(items, |e| e.id),
            title,
            start,
            end,
            all_day,
            remind_before: remind_before.max(0),
            notified: false,
            created_at: now_ms(),
        };
        // Lúc tạo mà giờ nhắc đã qua thì không réo nữa.
        ev.notified = ev.remind_at() < now_ms() - 60_000;
        items.push(ev.clone());
        ev
    });
    changed(app, &snap);
    Ok(ev)
}

#[tauri::command]
pub fn list_events(store: State<EventStore>) -> Vec<Event> {
    store.snapshot()
}

#[tauri::command]
pub fn add_event(
    app: AppHandle,
    title: String,
    start: i64,
    end: Option<i64>,
    all_day: bool,
    remind_before: i64,
) -> Result<Event, String> {
    add(&app, title, start, end, all_day, remind_before)
}

#[tauri::command]
pub fn delete_event(app: AppHandle, id: u64) {
    let (_, snap) = app
        .state::<EventStore>()
        .mutate(|items| items.retain(|e| e.id != id));
    changed(&app, &snap);
}

/// Sự kiện tới giờ nhắc mà chưa nhắc → đánh dấu đã nhắc và trả về.
pub fn take_due(app: &AppHandle, now: i64) -> Vec<Event> {
    let store = app.state::<EventStore>();
    let mut fired = Vec::new();
    // Chỉ lưu khi có thay đổi.
    let pending = store
        .snapshot()
        .iter()
        .any(|e| !e.notified && e.remind_at() <= now);
    if !pending {
        return fired;
    }
    let (_, snap) = store.mutate(|items| {
        for e in items.iter_mut() {
            if !e.notified && e.remind_at() <= now {
                e.notified = true;
                // Bỏ qua sự kiện đã kết thúc từ lâu (máy tắt cả ngày...)
                if e.end.unwrap_or(e.start + 3_600_000) >= now - 3_600_000 {
                    fired.push(e.clone());
                }
            }
        }
    });
    changed(app, &snap);
    fired
}
