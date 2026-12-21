//! Model nhẹ viết trang từ `brief` (khi không template nào vừa): chạy **một lượt** `claude -p` riêng,
//! không tool, không session, prompt hệ thống cố định (`page-writer/system.md`). Giai đoạn 0 đo được:
//! Haiku + effort low viết 10/10 trang chạy được, trung vị ~11 giây, ~$0,002 một trang.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

const SYSTEM: &str = include_str!("../page-writer/system.md");
/// Quá thời gian này thì dừng và báo lỗi cho Mie (Mie tự viết hoặc thử lại).
pub const TIMEOUT: Duration = Duration::from_secs(90);

/// Kết quả một lượt viết trang.
pub struct Written {
    pub html: String,
    pub secs: f64,
    pub cost: Option<f64>,
}

/// `model`: "haiku" (mặc định) hoặc "" (model mặc định của Claude Code, giống chat).
pub fn write(
    run_dir: &Path,
    model: &str,
    title: &str,
    brief: &str,
    data: Option<&Value>,
    lang: &str,
) -> Result<Written, String> {
    let sys = run_dir.join("page-writer.md");
    std::fs::write(&sys, SYSTEM)
        .map_err(|e| format!("Cannot write the page-writer prompt: {e}"))?;
    let mut msg = format!("Language: {lang}\nTitle: {title}\nRequest: {brief}\n");
    match data {
        Some(d) => msg.push_str(&format!(
            "\npage.data will be:\n```json\n{}\n```\n",
            serde_json::to_string(d).unwrap_or_default()
        )),
        None => msg.push_str("\npage.data will be null.\n"),
    }

    let mut cmd = Command::new("claude");
    // Thư mục của app (không có CLAUDE.md của người dùng / Mie): lượt viết trang không cần ngữ cảnh gì khác.
    cmd.current_dir(run_dir)
        .args([
            "-p",
            "--output-format",
            "json",
            "--no-session-persistence",
            "--strict-mcp-config",
        ])
        .args(["--tools", "", "--setting-sources", "", "--effort", "low"])
        .arg("--system-prompt-file")
        .arg(&sys);
    if !model.is_empty() {
        cmd.args(["--model", model]);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::claude::no_window(&mut cmd);

    let start = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start Claude Code for the page: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(msg.as_bytes());
    }
    // Đọc stdout / stderr ở luồng riêng (ống đầy thì tiến trình con bị chặn).
    let mut out_pipe = child.stdout.take().ok_or("cannot read stdout")?;
    let mut err_pipe = child.stderr.take().ok_or("cannot read stderr")?;
    let out_t = thread::spawn(move || {
        let mut s = String::new();
        let _ = out_pipe.read_to_string(&mut s);
        s
    });
    let err_t = thread::spawn(move || {
        let mut s = String::new();
        let _ = err_pipe.read_to_string(&mut s);
        s
    });
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "The page writer took longer than {} s and was stopped. Write the html yourself, or try a shorter brief.",
                    TIMEOUT.as_secs()
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(200)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let stdout = out_t.join().unwrap_or_default();
    let stderr = err_t.join().unwrap_or_default();
    let secs = start.elapsed().as_secs_f64();

    let j: Value = serde_json::from_str(stdout.trim()).map_err(|_| {
        let tail: String = stderr
            .trim()
            .chars()
            .rev()
            .take(300)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!(
            "The page writer failed: {}",
            if tail.is_empty() { "no answer" } else { &tail }
        )
    })?;
    let text = j.get("result").and_then(Value::as_str).unwrap_or_default();
    if j.get("is_error").and_then(Value::as_bool).unwrap_or(false) {
        return Err(format!(
            "The page writer failed: {}",
            text.chars().take(300).collect::<String>()
        ));
    }
    let html = extract_html(text)
        .ok_or("The page writer did not return an html code block. Write the html yourself.")?;
    check(&html)?;
    Ok(Written {
        html,
        secs,
        cost: j.get("total_cost_usd").and_then(Value::as_f64),
    })
}

/// Khối ```html đầu tiên (hoặc cả câu trả lời nếu nó là một trang HTML).
pub fn extract_html(text: &str) -> Option<String> {
    if let Some(i) = text.find("```html") {
        let rest = &text[i + 7..];
        let rest = rest
            .strip_prefix('\n')
            .or_else(|| rest.strip_prefix("\r\n"))
            .unwrap_or(rest);
        let end = rest.find("```")?;
        return Some(rest[..end].trim().to_string()).filter(|s| !s.is_empty());
    }
    let t = text.trim();
    (t.starts_with('<') && t.to_ascii_lowercase().contains("<html")).then(|| t.to_string())
}

/// Kiểm tra cơ bản: là trang, dùng SDK, gọi ready, script ngoài chỉ từ `/__page-sdk.js`, `/__lib/` hoặc
/// https (CDN; CSP chỉ cho khi bật "Trang dùng internet"). Để báo lỗi sớm cho Mie thay vì một thẻ trắng.
pub fn check(html: &str) -> Result<(), String> {
    let low = html.to_ascii_lowercase();
    if !low.contains("<body") && !low.contains("<html") {
        return Err("The page writer's answer is not an HTML page".into());
    }
    if !html.contains("/__page-sdk.js") || !html.contains("page.ready") {
        return Err(
            "The written page does not use the page SDK or never calls page.ready()".into(),
        );
    }
    let mut rest = low.as_str();
    while let Some(i) = rest.find("<script") {
        let tag_end = rest[i..].find('>').map_or(rest.len(), |e| i + e);
        let tag = &rest[i..tag_end];
        if let Some(s) = tag.find("src=") {
            let v = tag[s + 4..].trim_start_matches(['"', '\'']);
            if !(v.starts_with("/__page-sdk.js") || v.starts_with("/__lib/") || v.starts_with("https://")) {
                return Err(format!(
                    "The written page loads a script that is not https or bundled ({})",
                    &tag[s..].chars().take(80).collect::<String>()
                ));
            }
        }
        rest = &rest[tag_end..];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_first_html_block() {
        let t = "Here:\n```html\n<!doctype html><body>x</body>\n```\nmore ```html\nno\n```";
        assert_eq!(extract_html(t).unwrap(), "<!doctype html><body>x</body>");
        assert_eq!(
            extract_html("<html><body></body></html>").unwrap(),
            "<html><body></body></html>"
        );
        assert!(extract_html("no code").is_none());
    }

    #[test]
    fn checks_pages() {
        let ok = r#"<html><head><script src="/__lib/chart.umd.min.js"></script></head><body><script type="module">import { page } from "/__page-sdk.js"; page.ready();</script></body></html>"#;
        assert!(check(ok).is_ok());
        let cdn = ok.replace("/__lib/chart.umd.min.js", "https://cdn.x/chart.js");
        assert!(check(&cdn).is_ok());
        let http = ok.replace("/__lib/chart.umd.min.js", "http://cdn.x/chart.js");
        assert!(check(&http).unwrap_err().contains("not https"));
        assert!(check("<html><body>hi</body></html>").is_err());
        assert!(check("just text page.ready /__page-sdk.js").is_err());
    }

    #[test]
    fn spike_samples_pass() {
        let s = include_str!("../../docs/pages-spike/sample/spend.html");
        assert!(check(s).is_ok());
    }
}
