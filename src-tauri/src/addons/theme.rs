//! Addon type `theme`: một file CSS chỉ khai báo biến màu. App không nạp file này nguyên văn mà
//! chỉ lấy các biến trong danh sách cho phép, giá trị đã lọc, rồi dựng lại `:root { ... }`.

/// Biến theme được phép đổi (khớp `src/launcher.css`).
pub const THEME_VARS: [&str; 17] = [
    "--bg",
    "--rail",
    "--side",
    "--fg",
    "--fg2",
    "--muted",
    "--line",
    "--line2",
    "--accent",
    "--accent-soft",
    "--hover",
    "--ok",
    "--ok-soft",
    "--err",
    "--err-soft",
    "--surface",
    "--on-accent",
];

/// Giá trị màu an toàn: không `url(`, không ký tự thoát khỏi khai báo, độ dài hợp lý.
fn safe_value(v: &str) -> bool {
    let lower = v.to_ascii_lowercase();
    !v.is_empty()
        && v.len() <= 80
        && !lower.contains("url(")
        && !lower.contains("expression")
        && !lower.contains("image")
        && v.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '#' | '(' | ')' | ',' | '.' | '%' | ' ' | '-' | '/')
        })
}

/// Bỏ chú thích `/* ... */`.
fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        rest = match rest[i + 2..].find("*/") {
            Some(j) => &rest[i + 2 + j + 2..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// Lấy các khai báo `--x: value` hợp lệ trong mọi khối `:root { }` của file.
pub fn sanitize(css: &str) -> Vec<(String, String)> {
    let css = strip_comments(css);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut rest = css.as_str();
    while let Some(open) = rest.find('{') {
        let selector = rest[..open].trim();
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let body = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        if selector.rsplit(['}', ';']).next().map(str::trim) != Some(":root") {
            continue;
        }
        for decl in body.split(';') {
            let Some((k, v)) = decl.split_once(':') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            if THEME_VARS.contains(&k) && safe_value(v) {
                out.retain(|(name, _)| name != k);
                out.push((k.to_string(), v.to_string()));
            }
        }
    }
    out
}

/// CSS dựng lại, sẵn sàng chèn vào trang.
pub fn to_css(vars: &[(String, String)]) -> String {
    if vars.is_empty() {
        return String::new();
    }
    let body: Vec<String> = vars.iter().map(|(k, v)| format!("{k}: {v};")).collect();
    format!(":root {{ {} }}", body.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_allowed_vars() {
        let css = "/* night */ :root { --bg: #101418; --accent: rgb(240, 144, 79); --x: red; color: red; }\n\
                   body { --fg: #fff; }\n:root{--fg:#eee;--line: url(http://evil)}";
        let v = sanitize(css);
        assert_eq!(
            v,
            vec![
                ("--bg".into(), "#101418".into()),
                ("--accent".into(), "rgb(240, 144, 79)".into()),
                ("--fg".into(), "#eee".into()),
            ]
        );
        assert_eq!(
            to_css(&v),
            ":root { --bg: #101418; --accent: rgb(240, 144, 79); --fg: #eee; }"
        );
    }

    #[test]
    fn refuses_escapes() {
        assert!(sanitize(":root{--bg: red} </style><script>").len() == 1);
        assert!(sanitize(":root{--bg: \"a\"}").is_empty());
        assert!(to_css(&[]).is_empty());
    }
}
