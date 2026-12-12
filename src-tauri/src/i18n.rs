//! Đa ngôn ngữ phía Rust: en (mặc định), vi, zh, ja.
//! Dùng `tr!(en: "...", vi: "...", zh: "...", ja: "...")` — mỗi nhánh là một chuỗi format,
//! bắt biến trong ngoặc nhọn như `format!` (VD `"Created “{text}”"`).

use std::sync::atomic::{AtomicU8, Ordering};

use chrono::{DateTime, Local, TimeZone};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Vi,
    Zh,
    Ja,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn normalize(code: &str) -> &'static str {
    match code {
        "vi" => "vi",
        "zh" => "zh",
        "ja" => "ja",
        _ => "en",
    }
}

pub fn set(code: &str) {
    let v = match normalize(code) {
        "vi" => 1,
        "zh" => 2,
        "ja" => 3,
        _ => 0,
    };
    LANG.store(v, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::Vi,
        2 => Lang::Zh,
        3 => Lang::Ja,
        _ => Lang::En,
    }
}

#[macro_export]
macro_rules! tr {
    (en: $en:literal, vi: $vi:literal, zh: $zh:literal, ja: $ja:literal $(,)?) => {
        match $crate::i18n::lang() {
            $crate::i18n::Lang::En => format!($en),
            $crate::i18n::Lang::Vi => format!($vi),
            $crate::i18n::Lang::Zh => format!($zh),
            $crate::i18n::Lang::Ja => format!($ja),
        }
    };
}

/// Tên thứ ngắn, 1 = thứ Hai … 7 = Chủ Nhật
pub fn weekday_short(iso: u32) -> &'static str {
    let i = (iso.clamp(1, 7) - 1) as usize;
    match lang() {
        Lang::En => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][i],
        Lang::Vi => ["T2", "T3", "T4", "T5", "T6", "T7", "CN"][i],
        Lang::Zh => ["周一", "周二", "周三", "周四", "周五", "周六", "周日"][i],
        Lang::Ja => ["月", "火", "水", "木", "金", "土", "日"][i],
    }
}

/// Tên thứ đầy đủ (cho dòng "bây giờ là..." gửi Claude)
pub fn weekday_long(iso: u32) -> &'static str {
    let i = (iso.clamp(1, 7) - 1) as usize;
    match lang() {
        Lang::En => [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ][i],
        Lang::Vi => [
            "thứ Hai",
            "thứ Ba",
            "thứ Tư",
            "thứ Năm",
            "thứ Sáu",
            "thứ Bảy",
            "Chủ Nhật",
        ][i],
        Lang::Zh => [
            "星期一",
            "星期二",
            "星期三",
            "星期四",
            "星期五",
            "星期六",
            "星期日",
        ][i],
        Lang::Ja => [
            "月曜日",
            "火曜日",
            "水曜日",
            "木曜日",
            "金曜日",
            "土曜日",
            "日曜日",
        ][i],
    }
}

fn local(ms: i64) -> Option<DateTime<Local>> {
    Local.timestamp_millis_opt(ms).single()
}

/// Ngày giờ đầy đủ theo ngôn ngữ: "20:00, Dec 11 2026" / "20:00 11/12/2026" / "2026年12月11日 20:00"
pub fn fmt_datetime(ms: i64) -> String {
    let Some(d) = local(ms) else {
        return String::new();
    };
    match lang() {
        Lang::En => d.format("%H:%M, %b %-d %Y").to_string(),
        Lang::Vi => d.format("%H:%M %d/%m/%Y").to_string(),
        Lang::Zh | Lang::Ja => d.format("%Y年%-m月%-d日 %H:%M").to_string(),
    }
}

/// Giờ + ngày ngắn: "20:00 Dec 11" / "20:00 11/12" / "12月11日 20:00"
pub fn fmt_short(ms: i64) -> String {
    let Some(d) = local(ms) else {
        return String::new();
    };
    match lang() {
        Lang::En => d.format("%H:%M %b %-d").to_string(),
        Lang::Vi => d.format("%H:%M %d/%m").to_string(),
        Lang::Zh | Lang::Ja => d.format("%-m月%-d日 %H:%M").to_string(),
    }
}

/// Chỉ ngày: "Dec 20" / "20/12" / "12月20日"
pub fn fmt_date(ms: i64) -> String {
    let Some(d) = local(ms) else {
        return String::new();
    };
    match lang() {
        Lang::En => d.format("%b %-d").to_string(),
        Lang::Vi => d.format("%d/%m").to_string(),
        Lang::Zh | Lang::Ja => d.format("%-m月%-d日").to_string(),
    }
}
