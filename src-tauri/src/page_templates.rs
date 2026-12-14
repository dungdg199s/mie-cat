//! Template trang có sẵn trong app (`src-tauri/page-templates/<name>/`): `index.html` chép vào trang khi
//! tạo, `template.json` = mô tả + schema của `data` + ví dụ. Mie chỉ cần sinh `data` (nhanh, ít token).
//! Trang đã tạo giữ bản template lúc tạo: template mới hơn không đổi trang cũ.

use serde_json::{Value, json};

pub struct Template {
    pub name: &'static str,
    pub html: &'static str,
    meta: &'static str,
}

macro_rules! template {
    ($name:literal) => {
        Template {
            name: $name,
            html: include_str!(concat!("../page-templates/", $name, "/index.html")),
            meta: include_str!(concat!("../page-templates/", $name, "/template.json")),
        }
    };
}

pub const TEMPLATES: [Template; 3] = [template!("table"), template!("chart"), template!("board")];

/// Thư viện đóng gói, phục vụ ở `/__lib/<name>` cho mọi trang (không CDN).
pub const LIBS: [(&str, &[u8]); 1] = [(
    "chart.umd.min.js",
    include_bytes!("../page-lib/chart.umd.min.js"),
)];

impl Template {
    pub fn meta(&self) -> Value {
        serde_json::from_str(self.meta).expect("template.json is valid JSON")
    }
    pub fn schema(&self) -> Value {
        self.meta()["schema"].clone()
    }
}

pub fn get(name: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.name == name)
}

pub fn names() -> Vec<&'static str> {
    TEMPLATES.iter().map(|t| t.name).collect()
}

/// Cho tool `list_templates`: tên, mô tả, schema, ví dụ.
pub fn list() -> Vec<Value> {
    TEMPLATES
        .iter()
        .map(|t| {
            let m = t.meta();
            json!({ "name": t.name, "description": m["description"], "schema": m["schema"], "example": m["example"] })
        })
        .collect()
}

/// Kiểm tra `v` theo một tập con JSON Schema (type, required, properties, items, enum, minItems).
/// Lỗi đầu tiên kèm đường dẫn, ví dụ `data.columns[0].key: required`.
pub fn validate(schema: &Value, v: &Value, path: &str) -> Result<(), String> {
    let fail = |msg: String| Err(format!("{path}: {msg}"));
    if let Some(ty) = schema.get("type").and_then(Value::as_str) {
        let ok = match ty {
            "object" => v.is_object(),
            "array" => v.is_array(),
            "string" => v.is_string(),
            "number" => v.is_number(),
            "integer" => v.is_i64() || v.is_u64(),
            "boolean" => v.is_boolean(),
            _ => true,
        };
        if !ok {
            return fail(format!("must be {ty}"));
        }
    }
    if let Some(options) = schema.get("enum").and_then(Value::as_array)
        && !options.contains(v)
    {
        return fail(format!("must be one of {}", Value::Array(options.clone())));
    }
    if let Some(o) = v.as_object() {
        for key in schema
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !o.contains_key(key) {
                return Err(format!("{path}.{key}: required"));
            }
        }
        if let Some(props) = schema.get("properties").and_then(Value::as_object) {
            for (k, sub) in props {
                if let Some(x) = o.get(k).filter(|x| !x.is_null()) {
                    validate(sub, x, &format!("{path}.{k}"))?;
                }
            }
        }
    }
    if let Some(a) = v.as_array() {
        if let Some(min) = schema.get("minItems").and_then(Value::as_u64)
            && (a.len() as u64) < min
        {
            return fail(format!("needs at least {min} item(s)"));
        }
        if let Some(items) = schema.get("items") {
            for (i, x) in a.iter().enumerate() {
                validate(items, x, &format!("{path}[{i}]"))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_well_formed() {
        for t in &TEMPLATES {
            let m = t.meta();
            assert_eq!(m["name"], t.name);
            assert!(m["description"].as_str().is_some_and(|s| s.len() > 30));
            assert!(
                t.html.contains("/__page-sdk.js") && t.html.contains("page.ready()"),
                "{}",
                t.name
            );
            // Ví dụ phải hợp schema của chính nó.
            validate(&m["schema"], &m["example"], "data")
                .unwrap_or_else(|e| panic!("{}: {e}", t.name));
        }
    }

    #[test]
    fn schema_errors_have_paths() {
        let s = get("table").unwrap().schema();
        let e = validate(
            &s,
            &json!({ "columns": [{ "label": "x" }], "rows": [] }),
            "data",
        )
        .unwrap_err();
        assert_eq!(e, "data.columns[0].key: required");
        let e = validate(&s, &json!({ "columns": [], "rows": [] }), "data").unwrap_err();
        assert!(e.starts_with("data.columns:"), "{e}");
        let c = get("chart").unwrap().schema();
        let e = validate(
            &c,
            &json!({ "charts": [{ "type": "donut", "labels": [], "series": [{ "values": [] }] }] }),
            "data",
        )
        .unwrap_err();
        assert!(e.starts_with("data.charts[0].type: must be one of"), "{e}");
        let e = validate(
            &c,
            &json!({ "charts": [{ "labels": ["a"], "series": [{ "values": ["1"] }] }] }),
            "data",
        )
        .unwrap_err();
        assert_eq!(e, "data.charts[0].series[0].values[0]: must be number");
    }
}
