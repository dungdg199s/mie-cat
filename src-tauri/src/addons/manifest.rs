//! Đọc và kiểm tra `manifest.json` của addon (v1 = skin cũ, v2 = skin / gadget / app / theme).

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Phiên bản manifest mới nhất app hiểu được.
pub const LATEST: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AddonType {
    Skin,
    Gadget,
    App,
    Theme,
}

impl AddonType {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "skin" => Some(Self::Skin),
            "gadget" => Some(Self::Gadget),
            "app" => Some(Self::App),
            "theme" => Some(Self::Theme),
            _ => None,
        }
    }

    fn default_entry(self) -> &'static str {
        match self {
            Self::Skin => "cat.js",
            Self::Gadget | Self::App => "index.js",
            Self::Theme => "theme.css",
        }
    }

    /// Type có chạy JS trong iframe hay không (theme chỉ là CSS).
    pub fn runs_code(self) -> bool {
        self != Self::Theme
    }
}

/// Quyền addon dùng được mà không cần hỏi (và không cần khai báo).
pub const AUTO_PERMISSIONS: [&str; 2] = ["storage", "notify"];

/// Quyền phải khai báo trong manifest và được người dùng đồng ý.
pub fn needs_grant(p: &str) -> bool {
    !AUTO_PERMISSIONS.contains(&p)
}

fn valid_domain(d: &str) -> bool {
    !d.is_empty()
        && d.len() <= 253
        && d.contains('.')
        && !d.starts_with('.')
        && !d.ends_with('.')
        && !d.contains("..")
        && d.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
}

/// Quyền hợp lệ: storage, notify, clipboard, system, battery, mie:tasks, mie:events,
/// network:<domain> (internet tới domain đó), frame:<domain> (iframe tới domain đó); `*` = mọi domain.
pub fn valid_permission(p: &str) -> bool {
    match p {
        "storage" | "notify" | "clipboard" | "system" | "battery" | "mie:tasks" | "mie:events" => {
            true
        }
        _ => p
            .strip_prefix("network:")
            .or_else(|| p.strip_prefix("frame:"))
            .is_some_and(|d| d == "*" || valid_domain(d)),
    }
}

/// Đường dẫn tương đối an toàn (không `..`, không tuyệt đối, chỉ ký tự bình thường).
pub fn safe_relative(path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.contains('\\') || path.contains(':') {
        return None;
    }
    let p = Path::new(path);
    if p.components().all(|c| matches!(c, Component::Normal(_))) {
        Some(p.to_path_buf())
    } else {
        None
    }
}

/// id hợp lệ: chữ thường, số, `-`, `_`, tối đa 40 ký tự, không trùng skin có sẵn.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id != "mie"
        && id != "classic"
        && !id.starts_with('-')
        && !id.starts_with('_')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Một mục trong `settings` của manifest: app tự vẽ form cài đặt từ đây.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SettingDef {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub label: Value,
    #[serde(default)]
    pub default: Value,
    /// select: ["a", "b"] hoặc [{ "value": "a", "label": "A" }]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
}

const SETTING_TYPES: [&str; 5] = ["string", "number", "boolean", "select", "color"];
const MAX_SETTINGS: usize = 30;

fn valid_color(s: &str) -> bool {
    let h = s.strip_prefix('#').unwrap_or("");
    matches!(h.len(), 3 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())
}

impl SettingDef {
    fn option_values(&self) -> Vec<Value> {
        self.options
            .iter()
            .flatten()
            .map(|o| o.get("value").cloned().unwrap_or_else(|| o.clone()))
            .collect()
    }

    /// Giá trị hợp lệ với mục này thì trả về (đã chuẩn hoá), không thì None.
    pub fn coerce(&self, v: &Value) -> Option<Value> {
        match self.kind.as_str() {
            "string" => v
                .as_str()
                .map(|s| Value::String(s.chars().take(500).collect())),
            "boolean" => v.as_bool().map(Value::Bool),
            "number" => {
                let n = v.as_f64()?;
                if !n.is_finite() {
                    return None;
                }
                let n = self.min.map_or(n, |m| n.max(m));
                let n = self.max.map_or(n, |m| n.min(m));
                serde_json::Number::from_f64(n).map(Value::Number)
            }
            "select" => self.option_values().contains(v).then(|| v.clone()),
            "color" => v
                .as_str()
                .filter(|s| valid_color(s))
                .map(|s| Value::String(s.to_ascii_lowercase())),
            _ => None,
        }
    }

    /// Giá trị mặc định (dùng `default` nếu hợp lệ, không thì giá trị "rỗng" của kiểu).
    pub fn default_value(&self) -> Value {
        if let Some(v) = self.coerce(&self.default) {
            return v;
        }
        match self.kind.as_str() {
            "boolean" => Value::Bool(false),
            "number" => serde_json::json!(self.min.unwrap_or(0.0)),
            "select" => self
                .option_values()
                .into_iter()
                .next()
                .unwrap_or(Value::Null),
            "color" => Value::String("#000000".into()),
            _ => Value::String(String::new()),
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Raw {
    manifest_version: Option<Value>,
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    name: Option<Value>,
    author: Option<String>,
    version: Option<String>,
    description: Option<Value>,
    icon: Option<String>,
    entry: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    min_app_version: Option<String>,
    permissions: Option<Vec<String>>,
    settings: Option<Vec<SettingDef>>,
    window: Option<Value>,
    gadget: Option<Value>,
}

/// Manifest đã kiểm tra.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub manifest_version: u32,
    #[serde(rename = "type")]
    pub kind: AddonType,
    /// Chuỗi, hoặc object theo ngôn ngữ {"en": "...", "vi": "..."}
    pub name: Value,
    pub author: String,
    pub version: String,
    pub description: Value,
    pub icon: Option<String>,
    pub entry: String,
    /// Skin: khung vẽ (tối đa 220 x 200). Gadget / app: cỡ cửa sổ mặc định.
    pub width: u32,
    pub height: u32,
    pub permissions: Vec<String>,
    pub settings: Vec<SettingDef>,
    pub window: Value,
    pub gadget: Value,
}

fn text_value(v: Option<Value>) -> Option<Value> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() => {
            Some(Value::String(s.chars().take(200).collect()))
        }
        Some(Value::Object(o)) => {
            let m: serde_json::Map<String, Value> = o
                .into_iter()
                .filter_map(|(k, v)| match v {
                    Value::String(s) if k.len() <= 8 => {
                        Some((k, Value::String(s.chars().take(500).collect())))
                    }
                    _ => None,
                })
                .collect();
            (!m.is_empty()).then_some(Value::Object(m))
        }
        _ => None,
    }
}

/// "1.2.3" → (1, 2, 3); phần thiếu = 0, phần sau `-` / `+` bỏ qua.
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.trim().split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>());
    let a = it.next()?.ok()?;
    let b = it.next().unwrap_or(Ok(0)).ok()?;
    let c = it.next().unwrap_or(Ok(0)).ok()?;
    Some((a, b, c))
}

fn dim(obj: &Value, key: &str) -> Option<u32> {
    obj.get(key)
        .and_then(Value::as_u64)
        .map(|n| n.min(u64::from(u32::MAX)) as u32)
}

/// Kiểm tra manifest. `folder_id` là tên thư mục (id của addon).
pub fn parse(text: &str, folder_id: &str) -> Result<Manifest, String> {
    let raw: Raw = serde_json::from_str(text).map_err(|e| format!("manifest.json: {e}"))?;
    let mv = match &raw.manifest_version {
        None => 1,
        Some(v) => v
            .as_u64()
            .filter(|n| *n >= 1)
            .ok_or("manifestVersion must be a positive integer")? as u32,
    };
    if mv > LATEST {
        return Err(format!(
            "manifestVersion {mv} needs a newer version of Mie (this one supports up to {LATEST})"
        ));
    }
    let kind = if mv == 1 {
        AddonType::Skin
    } else {
        let t = raw.kind.as_deref().ok_or("\"type\" is required")?;
        AddonType::parse(t).ok_or_else(|| format!("unknown type \"{t}\""))?
    };
    if let Some(id) = &raw.id
        && id != folder_id
    {
        return Err(format!(
            "\"id\" is \"{id}\" but the folder is named \"{folder_id}\""
        ));
    }
    if let Some(min) = &raw.min_app_version {
        let need = parse_version(min).ok_or("bad minAppVersion")?;
        let have = parse_version(env!("CARGO_PKG_VERSION")).unwrap_or((0, 0, 0));
        if need > have {
            return Err(format!("needs Mie {min} or newer"));
        }
    }
    let entry = match &raw.entry {
        None => kind.default_entry().to_string(),
        Some(e) => {
            let ok_ext = if kind.runs_code() {
                e.ends_with(".js") || e.ends_with(".mjs")
            } else {
                e.ends_with(".css")
            };
            if safe_relative(e).is_none() || !ok_ext {
                // v1 cũ: entry sai thì về mặc định như trước đây.
                if mv == 1 {
                    kind.default_entry().to_string()
                } else {
                    return Err(format!("bad entry \"{e}\""));
                }
            } else {
                e.clone()
            }
        }
    };
    let icon = match raw.icon {
        None => None,
        Some(i) => {
            let lower = i.to_ascii_lowercase();
            let ok = safe_relative(&i).is_some()
                && [".svg", ".png", ".webp", ".ico"]
                    .iter()
                    .any(|x| lower.ends_with(x));
            if !ok {
                return Err(format!("bad icon \"{i}\""));
            }
            Some(i)
        }
    };
    let mut permissions: Vec<String> = Vec::new();
    for p in raw.permissions.unwrap_or_default() {
        if !valid_permission(&p) {
            return Err(format!("unknown permission \"{p}\""));
        }
        if !permissions.contains(&p) {
            permissions.push(p);
        }
    }
    let settings = raw.settings.unwrap_or_default();
    if settings.len() > MAX_SETTINGS {
        return Err(format!("too many settings (max {MAX_SETTINGS})"));
    }
    for (i, s) in settings.iter().enumerate() {
        let key_ok = !s.key.is_empty()
            && s.key.len() <= 40
            && s.key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !key_ok {
            return Err(format!("settings[{i}]: bad key \"{}\"", s.key));
        }
        if settings[..i].iter().any(|o| o.key == s.key) {
            return Err(format!("settings: duplicate key \"{}\"", s.key));
        }
        if !SETTING_TYPES.contains(&s.kind.as_str()) {
            return Err(format!("settings.{}: unknown type \"{}\"", s.key, s.kind));
        }
        if s.kind == "select" && s.option_values().is_empty() {
            return Err(format!("settings.{}: select needs options", s.key));
        }
    }
    let window = raw.window.unwrap_or(Value::Null);
    let gadget = raw.gadget.unwrap_or(Value::Null);
    let (width, height) = match kind {
        AddonType::Skin => (
            raw.width.unwrap_or(190).clamp(60, 220),
            raw.height.unwrap_or(162).clamp(60, 200),
        ),
        AddonType::App => (
            dim(&window, "width").unwrap_or(420).clamp(240, 1600),
            dim(&window, "height").unwrap_or(520).clamp(200, 1200),
        ),
        AddonType::Gadget => (
            dim(&gadget, "width").unwrap_or(200).clamp(40, 800),
            dim(&gadget, "height").unwrap_or(120).clamp(40, 800),
        ),
        AddonType::Theme => (0, 0),
    };
    Ok(Manifest {
        manifest_version: mv,
        kind,
        name: text_value(raw.name).unwrap_or_else(|| Value::String(folder_id.to_string())),
        author: raw.author.unwrap_or_default().chars().take(100).collect(),
        version: raw.version.unwrap_or_default().chars().take(40).collect(),
        description: text_value(raw.description).unwrap_or(Value::Null),
        icon,
        entry,
        width,
        height,
        permissions,
        settings,
        window,
        gadget,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_manifest_is_a_skin() {
        let m = parse(
            r#"{"name":"Ginger","width":500,"height":150,"entry":"../x.js"}"#,
            "ginger",
        )
        .unwrap();
        assert_eq!(m.manifest_version, 1);
        assert_eq!(m.kind, AddonType::Skin);
        assert_eq!((m.width, m.height), (220, 150));
        assert_eq!(m.entry, "cat.js");
    }

    #[test]
    fn v2_needs_type_and_valid_entry() {
        assert!(parse(r#"{"manifestVersion":2}"#, "a").is_err());
        assert!(parse(r#"{"manifestVersion":2,"type":"widget"}"#, "a").is_err());
        assert!(
            parse(
                r#"{"manifestVersion":2,"type":"app","entry":"../a.js"}"#,
                "a"
            )
            .is_err()
        );
        assert!(
            parse(
                r#"{"manifestVersion":2,"type":"theme","entry":"a.js"}"#,
                "a"
            )
            .is_err()
        );
        let m = parse(r#"{"manifestVersion":2,"type":"theme"}"#, "a").unwrap();
        assert_eq!(m.entry, "theme.css");
        let m = parse(r#"{"manifestVersion":2,"type":"app"}"#, "a").unwrap();
        assert_eq!(
            (m.entry.as_str(), m.width, m.height),
            ("index.js", 420, 520)
        );
    }

    #[test]
    fn newer_manifest_version_is_refused() {
        let e = parse(r#"{"manifestVersion":3,"type":"skin"}"#, "a").unwrap_err();
        assert!(e.contains("newer"));
    }

    #[test]
    fn id_must_match_folder() {
        assert!(parse(r#"{"manifestVersion":2,"type":"skin","id":"b"}"#, "a").is_err());
        assert!(parse(r#"{"manifestVersion":2,"type":"skin","id":"a"}"#, "a").is_ok());
    }

    #[test]
    fn permissions_are_checked() {
        let ok = r#"{"manifestVersion":2,"type":"gadget","permissions":["storage","network:api.open-meteo.com","system","system","network:*","frame:www.youtube.com","frame:*"]}"#;
        let m = parse(ok, "g").unwrap();
        assert_eq!(m.permissions.len(), 6);
        for bad in [
            "fs",
            "network:",
            "frame:",
            "frame:http://x.com",
            "network:*.x.com",
            "network:http://x.com",
            "network:localhost",
        ] {
            let t = format!(r#"{{"manifestVersion":2,"type":"app","permissions":["{bad}"]}}"#);
            assert!(parse(&t, "a").is_err(), "{bad}");
        }
    }

    #[test]
    fn settings_schema_is_checked() {
        let ok = r#"{"manifestVersion":2,"type":"gadget","settings":[
            {"key":"city","type":"string","default":"Hanoi"},
            {"key":"unit","type":"select","options":["c",{"value":"f","label":"F"}],"default":"f"},
            {"key":"size","type":"number","min":1,"max":5,"default":9}]}"#;
        let m = parse(ok, "g").unwrap();
        assert_eq!(m.settings[1].default_value(), Value::String("f".into()));
        assert_eq!(m.settings[2].default_value(), serde_json::json!(5.0));
        assert!(
            parse(
                r#"{"manifestVersion":2,"type":"app","settings":[{"key":"a b","type":"string"}]}"#,
                "a"
            )
            .is_err()
        );
        assert!(
            parse(
                r#"{"manifestVersion":2,"type":"app","settings":[{"key":"a","type":"select"}]}"#,
                "a"
            )
            .is_err()
        );
    }

    #[test]
    fn coerce_setting_values() {
        let s = SettingDef {
            key: "c".into(),
            kind: "color".into(),
            label: Value::Null,
            default: Value::Null,
            options: None,
            min: None,
            max: None,
            step: None,
        };
        assert_eq!(
            s.coerce(&Value::String("#ABC".into())),
            Some(Value::String("#abc".into()))
        );
        assert_eq!(s.coerce(&Value::String("red".into())), None);
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("1.2.3-beta"), Some((1, 2, 3)));
        assert_eq!(parse_version("2"), Some((2, 0, 0)));
        assert_eq!(parse_version("x"), None);
        assert!(
            parse(
                r#"{"manifestVersion":2,"type":"app","minAppVersion":"99.0.0"}"#,
                "a"
            )
            .is_err()
        );
    }
}
