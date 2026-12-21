//! API theo quyền cho gadget / app: thông tin hệ thống (`system`), pin (`battery`), mạng qua proxy
//! (`network:<domain>`) và dữ liệu của Mie (`mie:tasks`, `mie:events`). Mọi lệnh kiểm tra quyền ở đây,
//! không tin trang host.

use std::collections::HashMap;
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};
use sysinfo::{Disks, Networks, System};
use tauri::{AppHandle, Manager, State};

const DENIED: &str = "PermissionDenied";
/// Phản hồi fetch tối đa 1 MB.
const MAX_BODY: u64 = 1024 * 1024;
const MAX_REQUEST_BODY: usize = 64 * 1024;
/// Tối đa 30 lần fetch / phút / addon.
const FETCH_PER_MINUTE: usize = 30;

fn require(app: &AppHandle, id: &str, perm: &str) -> Result<(), String> {
    if super::has_permission(app, id, perm) {
        Ok(())
    } else {
        Err(format!("{DENIED}: \"{perm}\""))
    }
}

// ---------- system ----------

/// Bộ đếm hệ thống dùng chung (CPU cần hai lần đọc cách nhau để tính %).
pub struct SysMonitor(Mutex<Mon>);

struct Mon {
    sys: System,
    disks: Disks,
    nets: Networks,
    last: Option<Instant>,
    net_rate: (f64, f64),
    disk_at: Option<Instant>,
}

impl Default for SysMonitor {
    fn default() -> Self {
        Self(Mutex::new(Mon {
            sys: System::new(),
            disks: Disks::new(),
            nets: Networks::new(),
            last: None,
            net_rate: (0.0, 0.0),
            disk_at: None,
        }))
    }
}

#[derive(Serialize)]
struct DiskInfo {
    name: String,
    mount: String,
    total: u64,
    used: u64,
}

impl Mon {
    /// Làm mới (tối đa mỗi 0,5 s) rồi trả các trường được hỏi.
    fn read(&mut self, fields: &[String]) -> Value {
        let now = Instant::now();
        let stale = self
            .last
            .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(500));
        let want = |f: &str| fields.is_empty() || fields.iter().any(|x| x == f);
        if stale {
            if self.last.is_none() {
                // Lần đầu: đọc CPU hai lần để có % thật.
                self.sys.refresh_cpu_usage();
                std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
                self.nets.refresh(true);
            }
            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();
            let secs = self
                .last
                .map_or(1.0, |t| now.duration_since(t).as_secs_f64().max(0.001));
            self.nets.refresh(true);
            let (rx, tx) = self.nets.iter().fold((0u64, 0u64), |(r, t), (_, d)| {
                (r + d.received(), t + d.transmitted())
            });
            self.net_rate = (rx as f64 / secs, tx as f64 / secs);
            self.last = Some(now);
        }
        let mut out = serde_json::Map::new();
        if want("cpu") {
            out.insert(
                "cpu".into(),
                json!({
                    "usage": (f64::from(self.sys.global_cpu_usage()) * 10.0).round() / 10.0,
                    "cores": self.sys.cpus().len(),
                }),
            );
        }
        if want("ram") {
            out.insert(
                "ram".into(),
                json!({ "total": self.sys.total_memory(), "used": self.sys.used_memory() }),
            );
        }
        if want("disk") {
            // Ổ đĩa đổi chậm: làm mới mỗi 10 s.
            if self
                .disk_at
                .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(10))
            {
                self.disks.refresh(true);
                if self.disks.list().is_empty() {
                    self.disks = Disks::new_with_refreshed_list();
                }
                self.disk_at = Some(now);
            }
            let list: Vec<DiskInfo> = self
                .disks
                .list()
                .iter()
                .map(|d| DiskInfo {
                    name: d.name().to_string_lossy().into_owned(),
                    mount: d.mount_point().to_string_lossy().into_owned(),
                    total: d.total_space(),
                    used: d.total_space().saturating_sub(d.available_space()),
                })
                .collect();
            out.insert("disk".into(), json!(list));
        }
        if want("net") {
            out.insert(
                "net".into(),
                json!({ "rx": self.net_rate.0.round(), "tx": self.net_rate.1.round() }),
            );
        }
        Value::Object(out)
    }
}

/// Đọc CPU / RAM / ổ đĩa / mạng. `fields`: "cpu" | "ram" | "disk" | "net" (rỗng = tất cả).
#[tauri::command]
pub async fn addon_system(
    app: AppHandle,
    id: String,
    fields: Vec<String>,
) -> Result<Value, String> {
    require(&app, &id, "system")?;
    tauri::async_runtime::spawn_blocking(move || {
        let mon = app.state::<SysMonitor>();
        let mut m = mon.0.lock().unwrap();
        m.read(&fields)
    })
    .await
    .map_err(|e| e.to_string())
}

// ---------- battery ----------

#[cfg(windows)]
fn battery_status() -> Value {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: con trỏ tới struct hợp lệ trên stack.
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return Value::Null;
    }
    // BatteryFlag 128 = không có pin; 255 = không rõ.
    if s.BatteryFlag & 128 != 0 {
        return json!({ "present": false });
    }
    json!({
        "present": true,
        "level": (s.BatteryLifePercent != 255).then_some(s.BatteryLifePercent),
        "charging": s.BatteryFlag & 8 != 0,
        "plugged": s.ACLineStatus == 1,
        "secondsLeft": (s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime),
    })
}

#[cfg(not(windows))]
fn battery_status() -> Value {
    Value::Null
}

/// Pin: { present, level (0–100), charging, plugged, secondsLeft }.
#[tauri::command]
pub fn addon_battery(app: AppHandle, id: String) -> Result<Value, String> {
    require(&app, &id, "battery")?;
    Ok(battery_status())
}

// ---------- fetch ----------

#[derive(Default)]
pub struct FetchLimiter(Mutex<HashMap<String, Vec<Instant>>>);

/// URL được phép: https, host khớp đúng một domain trong `network:<domain>` đã cấp (`network:*`: mọi host).
fn allowed_host(url: &str, domains: &[&str]) -> Result<(), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or("only https:// URLs are allowed")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err("URLs with a user name are not allowed".into());
    }
    let host = authority
        .rsplit_once(':')
        .map_or(authority, |(h, port)| {
            if port.chars().all(|c| c.is_ascii_digit()) {
                h
            } else {
                authority
            }
        })
        .to_ascii_lowercase();
    if domains.iter().any(|d| *d == "*" || d.eq_ignore_ascii_case(&host)) {
        Ok(())
    } else {
        Err(format!("{DENIED}: \"network:{host}\""))
    }
}

const SAFE_HEADERS: [&str; 3] = ["accept", "content-type", "accept-language"];

/// `this.fetch(url, { method, headers, body })` qua Rust: chỉ HTTPS, chỉ domain đã khai báo và được
/// cấp, không theo chuyển hướng, phản hồi tối đa 1 MB, 30 lần / phút.
#[tauri::command]
pub async fn addon_fetch(
    app: AppHandle,
    limiter: State<'_, FetchLimiter>,
    id: String,
    url: String,
    method: Option<String>,
    headers: Option<HashMap<String, String>>,
    body: Option<String>,
) -> Result<Value, String> {
    let (_, m) = super::runnable(&app, &id).ok_or("add-on not found or turned off")?;
    let granted = super::load_state(&app)
        .granted
        .get(&id)
        .cloned()
        .unwrap_or_default();
    let domains: Vec<&str> = m
        .permissions
        .iter()
        .filter(|p| granted.contains(*p))
        .filter_map(|p| p.strip_prefix("network:"))
        .collect();
    allowed_host(&url, &domains)?;
    {
        let mut map = limiter.0.lock().unwrap();
        let now = Instant::now();
        let list = map.entry(id.clone()).or_default();
        list.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        if list.len() >= FETCH_PER_MINUTE {
            return Err(format!(
                "too many requests (max {FETCH_PER_MINUTE} per minute)"
            ));
        }
        list.push(now);
    }
    let method = method.unwrap_or_else(|| "GET".into()).to_ascii_uppercase();
    if !matches!(method.as_str(), "GET" | "POST") {
        return Err("only GET and POST are allowed".into());
    }
    if body.as_ref().is_some_and(|b| b.len() > MAX_REQUEST_BODY) {
        return Err("request body too large".into());
    }
    let headers: Vec<(String, String)> = headers
        .unwrap_or_default()
        .into_iter()
        .filter(|(k, v)| SAFE_HEADERS.contains(&k.to_ascii_lowercase().as_str()) && v.len() <= 200)
        .collect();
    tauri::async_runtime::spawn_blocking(move || do_fetch(&url, &method, &headers, body))
        .await
        .map_err(|e| e.to_string())?
}

fn do_fetch(
    url: &str,
    method: &str,
    headers: &[(String, String)],
    body: Option<String>,
) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent("MieCat-addon")
        .build()
        .into();
    let result = if method == "POST" {
        let mut req = agent.post(url);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        req.send(body.unwrap_or_default())
    } else {
        let mut req = agent.get(url);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        req.call()
    };
    let mut resp = result.map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let mut bytes = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(MAX_BODY + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BODY {
        return Err("response larger than 1 MB".into());
    }
    Ok(json!({
        "status": status,
        "ok": (200..300).contains(&status),
        "contentType": content_type,
        "body": String::from_utf8_lossy(&bytes),
    }))
}

// ---------- mie:tasks / mie:events ----------

/// Việc cần làm (`what` = "tasks") hoặc sự kiện lịch ("events") của Mie, chỉ đọc.
#[tauri::command]
pub fn addon_mie(app: AppHandle, id: String, what: String) -> Result<Value, String> {
    match what.as_str() {
        "tasks" => {
            require(&app, &id, "mie:tasks")?;
            let tasks = crate::todo::list_tasks(app.state());
            Ok(Value::Array(
                tasks
                    .into_iter()
                    .map(|t| json!({ "id": t.id, "text": t.text, "due": t.due, "done": t.done }))
                    .collect(),
            ))
        }
        "events" => {
            require(&app, &id, "mie:events")?;
            let events = crate::events::list_events(app.state());
            Ok(Value::Array(
                events
                    .into_iter()
                    .map(|e| json!({ "id": e.id, "title": e.title, "start": e.start, "end": e.end, "allDay": e.all_day }))
                    .collect(),
            ))
        }
        _ => Err(format!("unknown data \"{what}\"")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_only_declared_https_hosts() {
        let d = ["api.open-meteo.com"];
        assert!(allowed_host("https://api.open-meteo.com/v1/forecast?x=1", &d).is_ok());
        assert!(allowed_host("https://API.open-meteo.com:443/", &d).is_ok());
        assert!(allowed_host("http://api.open-meteo.com/", &d).is_err());
        assert!(allowed_host("https://evil.com/?api.open-meteo.com", &d).is_err());
        assert!(allowed_host("https://api.open-meteo.com@evil.com/", &d).is_err());
        assert!(allowed_host("https://x.api.open-meteo.com/", &d).is_err());
        assert!(allowed_host("https://api.open-meteo.com.evil.com/", &d).is_err());
    }
}
