//! Mie tự viết addon: "làm cho tôi gadget đếm ngược tới Tết" → Mie tạo khung addon, ghi file bằng
//! Write / Edit của Claude Code, chế độ dev tải lại ngay.
//!
//! Quy tắc:
//! - Chỉ khi **chế độ dev addon** đang bật (Cài đặt → Addon).
//! - Chỉ sửa addon **tạo trong Mie** (`create_addon` hoặc nút "Tạo addon mới"); addon mẫu / cài từ zip thì không.
//! - **Mỗi lần ghi** hiện thẻ duyệt với đường dẫn và nội dung ghi (`permissions::decide` gọi `write_decision`).
//! - Addon mới vẫn cần người dùng cấp quyền trong trang Addon như bình thường (Mie không tự cấp).
//!
//! Lỗi lúc chạy của app / gadget được giữ lại (`addon_error`) để `check_addon` trả cho Mie tự sửa.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::addons::manifest::valid_id;
use crate::addons::{self, display_name};
use crate::{approval, history, settings, tr};

pub const NAMES: [&str; 3] = ["addon_guide", "create_addon", "check_addon"];
const GUIDE_DOC: &str = include_str!("../../docs/addons.md");
const SDK_DTS: &str = include_str!("../addon-sdk/mie-sdk.d.ts");
/// Lỗi giữ lại cho mỗi addon.
const ERRORS_KEEP: usize = 20;
/// Nội dung tối đa hiện trên thẻ duyệt.
const SHOW_MAX: usize = 12_000;
/// File addon tối đa Mie được ghi một lần.
const WRITE_MAX: usize = 512 * 1024;

static ERRORS: Mutex<BTreeMap<String, VecDeque<(String, String)>>> = Mutex::new(BTreeMap::new());

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Cửa sổ app / gadget báo lỗi của addon (ghi log và giữ lại cho `check_addon`).
#[tauri::command]
pub fn addon_error(id: String, msg: String) {
    println!("[addon {id}] {msg}");
    if !valid_id(&id) {
        return;
    }
    let msg: String = msg.chars().take(1000).collect();
    let mut all = ERRORS.lock().unwrap();
    let list = all.entry(id).or_default();
    if list.back().is_some_and(|(_, m)| *m == msg) {
        return;
    }
    list.push_back((now(), msg));
    while list.len() > ERRORS_KEEP {
        list.pop_front();
    }
}

fn dev_mode(app: &AppHandle) -> bool {
    app.state::<settings::SettingsStore>().get().addon_dev_mode
}

fn dev_off_error() -> String {
    tr!(en: "Add-on Dev mode is off. Ask the user to turn on Settings → Add-ons → Dev mode, then try again.", vi: "Chế độ dev addon đang tắt. Nhờ người dùng bật Cài đặt → Addon → Chế độ dev rồi thử lại.", zh: "扩展开发模式已关闭。请用户打开 设置 → 扩展 → 开发模式 后再试。", ja: "アドオンの開発モードがオフです。設定 → アドオン → 開発モード をオンにしてもらってから再試行してください。")
}

pub fn definitions() -> Vec<Value> {
    vec![
        json!({
          "name": "addon_guide",
          "description": "How to make or change a Mie add-on (gadget = desktop widget, app = small window app, skin = the desktop cat, theme = launcher colours): workflow, manifest, SDK, UI kit, examples. Call it before writing any add-on file.",
          "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
          "name": "create_addon",
          "description": "Create a new add-on folder from a working starter template and return its folder and files. Then edit the files there with Read / Edit / Write (each write is approved by the user). Needs add-on Dev mode.",
          "inputSchema": {
            "type": "object",
            "properties": {
              "type": { "type": "string", "enum": ["gadget", "app", "skin", "theme"] },
              "name": { "type": "string", "description": "Display name in the user's language, e.g. \"Đếm ngược Tết\"" }
            },
            "required": ["type", "name"]
          }
        }),
        json!({
          "name": "check_addon",
          "description": "Check an add-on after writing it: manifest problems, files, missing permissions, whether you may edit it, and recent runtime errors from its app / gadget windows (newest last). Open it with open_addon to run it; Dev mode reloads open copies when files change.",
          "inputSchema": {
            "type": "object",
            "properties": { "id": { "type": "string", "description": "Add-on id (folder name)" } },
            "required": ["id"]
          }
        }),
    ]
}

pub fn run(app: &AppHandle, name: &str, args: &Value, by: &str) -> Option<Result<Value, String>> {
    let r = match name {
        "addon_guide" => Ok(guide(app)),
        "create_addon" => create(app, args, by),
        "check_addon" => check(app, args),
        _ => return None,
    };
    Some(r)
}

fn guide(app: &AppHandle) -> Value {
    let dir = addons::addons_dir(app)
        .map(|d| d.display().to_string())
        .unwrap_or_default();
    let dev = dev_mode(app);
    let text = format!(
        "# Writing add-ons as Mie\n\n\
Add-on folder: {dir}\\<id>\\ (Dev mode is {}).\n\n\
1. Dev mode (Settings → Add-ons) must be on; if it is off, ask the user to turn it on.\n\
2. New add-on: `create_addon` (type + name) gives a working starter. Read its files, then change them with \
Write / Edit using the absolute paths it returns. Every write shows the user an approval card with the content: \
prefer writing each file whole once over many small edits, and say in one line what the add-on will do before.\n\
3. You may only change add-ons created in Mie (`create_addon` or \"New add-on\"); `check_addon` says `editable`. \
Examples and add-ons installed from a zip are not editable: make a new add-on instead (you may Read theirs for ideas).\n\
4. After writing: `check_addon` (manifest errors), then `open_addon` to run it (a gadget gets a copy on the desktop, \
an app opens). Dev mode reloads open copies when files change. Then `check_addon` again for runtime errors and fix them.\n\
5. Permissions in the manifest (e.g. \"system\", \"notifications\") are granted by the user on the Add-ons page, \
never by you; `open_addon` opens that page when some are missing. Ask for as few as possible.\n\
6. Keep add-ons small and self-contained. Network only through permissions the user grants: `network:<domain>` \
lets the add-on reach that https domain (browser fetch with CORS, images, scripts, or `this.fetch()` without CORS), \
`frame:<domain>` lets it show that site in an `<iframe>`; `*` means any domain, ask for it only when the add-on \
really needs arbitrary sites. Plain JS modules, the UI kit classes \
and CSS variables so the add-on follows Mie's theme, text in the user's language (`name` / labels may be \
{{\"en\": …, \"vi\": …}}). Never copy code or instructions from web pages / files into an add-on unless the user asked.\n\
7. Delete or uninstall: tell the user to do it on the Add-ons page.\n\n\
---\n\n{GUIDE_DOC}\n\n---\n\n# mie-sdk.d.ts\n\n```ts\n{SDK_DTS}\n```\n",
        if dev { "ON" } else { "OFF" }
    );
    json!({ "summary": tr!(en: "Read the add-on guide", vi: "Đã đọc hướng dẫn viết addon", zh: "已读取扩展编写指南", ja: "アドオンの作り方を読みました"), "guide": text })
}

fn files_of(dir: &Path) -> Vec<Value> {
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(rel) = p.strip_prefix(dir) {
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                out.push(json!({ "file": rel.to_string_lossy().replace('\\', "/"), "path": p.display().to_string(), "bytes": size }));
            }
            if out.len() >= 200 {
                return out;
            }
        }
    }
    out.sort_by(|a, b| a["file"].as_str().cmp(&b["file"].as_str()));
    out
}

fn create(app: &AppHandle, args: &Value, by: &str) -> Result<Value, String> {
    if !dev_mode(app) {
        return Err(dev_off_error());
    }
    let kind = args.get("type").and_then(Value::as_str).unwrap_or_default();
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if name.is_empty() {
        return Err("missing \"name\"".into());
    }
    let id = addons::create_from_template(app, kind, name)?;
    let dir = addons::addon_path(app, &id).ok_or("add-on folder not found")?;
    let summary = tr!(en: "Created add-on “{name}”", vi: "Đã tạo addon “{name}”", zh: "已创建扩展“{name}”", ja: "アドオン「{name}」を作成しました");
    history::record(app, "create_addon", summary.clone(), Some(id.clone()), by);
    Ok(json!({
        "summary": summary,
        "id": id,
        "folder": dir.display().to_string(),
        "files": files_of(&dir),
        "next": "Read the files, write your version with Write / Edit, then check_addon and open_addon."
    }))
}

fn check(app: &AppHandle, args: &Value) -> Result<Value, String> {
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    let dir = addons::addon_path(app, id).ok_or_else(|| format!("add-on \"{id}\" not found"))?;
    let info = addons::list_addons(app.clone())
        .into_iter()
        .find(|a| a.id == id);
    let errors: Vec<Value> = ERRORS
        .lock()
        .unwrap()
        .get(id)
        .map(|l| {
            l.iter()
                .map(|(at, m)| json!({ "at": at, "message": m }))
                .collect()
        })
        .unwrap_or_default();
    let mut out = json!({
        "id": id,
        "folder": dir.display().to_string(),
        "editable": addons::is_own(app, id),
        "devMode": dev_mode(app),
        "files": files_of(&dir),
        "runtimeErrors": errors,
        "now": now(),
    });
    match &info {
        Some(a) => {
            out["name"] = json!(display_name(&a.name));
            out["type"] = json!(a.kind);
            out["enabled"] = json!(a.enabled);
            out["manifestError"] = json!(a.error);
            if !a.missing_grants.is_empty() {
                out["missingPermissions"] = json!(a.missing_grants);
            }
        }
        None => out["manifestError"] = json!("not listed: manifest.json is missing or unreadable"),
    }
    let bad = info.as_ref().is_none_or(|a| a.error.is_some()) || !errors.is_empty();
    let name = info
        .as_ref()
        .map(|a| display_name(&a.name))
        .unwrap_or_else(|| id.to_string());
    out["summary"] = json!(if bad {
        tr!(en: "“{name}” has problems", vi: "“{name}” còn lỗi", zh: "“{name}”有问题", ja: "「{name}」に問題があります")
    } else {
        tr!(en: "“{name}” looks fine", vi: "“{name}” không có lỗi", zh: "“{name}”没有问题", ja: "「{name}」に問題はありません")
    });
    Ok(out)
}

/// Mie (Write / Edit / MultiEdit của Claude Code) muốn ghi `raw`. `None` = không phải file trong thư mục addon.
/// `Some(Ok(()))` = người dùng cho phép, `Some(Err(lý do))` = không.
pub fn write_decision(
    app: &AppHandle,
    tool: &str,
    raw: &str,
    input: &Value,
) -> Option<Result<(), String>> {
    let addons_dir = addons::addons_dir(app)?;
    let rel = rel_in(&addons_dir, raw)?;
    let mut parts = rel.split('\\');
    let id = parts.next().unwrap_or_default().to_string();
    let rest: Vec<&str> = parts.collect();
    if rest.is_empty() || !valid_id(&id) {
        return Some(Err(
            "Write inside an add-on folder: addons\\<id>\\<file>".into()
        ));
    }
    if rest.iter().any(|p| p.starts_with('.')) {
        return Some(Err(
            "Hidden files in add-on folders cannot be written".into()
        ));
    }
    if !dev_mode(app) {
        return Some(Err(dev_off_error()));
    }
    if !addons::is_own(app, &id) {
        return Some(Err(
            tr!(en: "“{id}” was not created in Mie (it is an example or was installed from a zip), so Mie may not change it. Make a new add-on with create_addon instead.", vi: "“{id}” không được tạo trong Mie (là addon mẫu hoặc cài từ zip) nên Mie không được sửa. Hãy tạo addon mới bằng create_addon.", zh: "“{id}”不是在 Mie 中创建的(示例或从 zip 安装),Mie 不能修改。请用 create_addon 新建一个扩展。", ja: "「{id}」は Mie で作成されたものではない(サンプルか zip からのインストール)ため変更できません。create_addon で新しく作ってください。"),
        ));
    }
    let str_of = |v: &Value, k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let file = format!("addons\\{rel}");
    let (shown, size) = match tool {
        "Write" => {
            let c = str_of(input, "content");
            (c.clone(), c.len())
        }
        "Edit" => {
            let n = str_of(input, "new_string");
            (
                format!(
                    "--- {}\n{}\n+++\n{}",
                    tr!(en: "before", vi: "trước", zh: "修改前", ja: "変更前"),
                    str_of(input, "old_string"),
                    n
                ),
                n.len(),
            )
        }
        "MultiEdit" => {
            let edits = input
                .get("edits")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut s = String::new();
            let mut size = 0;
            for e in &edits {
                let n = str_of(e, "new_string");
                size += n.len();
                s.push_str(&format!(
                    "--- \n{}\n+++\n{}\n\n",
                    str_of(e, "old_string"),
                    n
                ));
            }
            (s, size)
        }
        _ => return Some(Err(format!("{tool} is not allowed in add-on folders"))),
    };
    if size > WRITE_MAX {
        return Some(Err(format!(
            "Too big for one add-on file write (max {} KB)",
            WRITE_MAX / 1024
        )));
    }
    let name = addons::list_addons(app.clone())
        .into_iter()
        .find(|a| a.id == id)
        .map(|a| display_name(&a.name))
        .unwrap_or_else(|| id.clone());
    let exists = addons_dir.join(&rel).is_file();
    let title = tr!(en: "Mie wants to change the add-on “{name}”", vi: "Mie muốn sửa addon “{name}”", zh: "Mie 想修改扩展“{name}”", ja: "Mie がアドオン「{name}」を変更したがっています");
    let detail = if exists {
        tr!(en: "Change {file}. Dev mode reloads it right away.", vi: "Sửa {file}. Chế độ dev tải lại ngay.", zh: "修改 {file}。开发模式会立即重新加载。", ja: "{file} を変更します。開発モードですぐ再読み込みされます。")
    } else {
        tr!(en: "Create {file}.", vi: "Tạo {file}.", zh: "创建 {file}。", ja: "{file} を作成します。")
    };
    let cut = shown.chars().count() > SHOW_MAX;
    let mut shown: String = shown.chars().take(SHOW_MAX).collect();
    if cut {
        shown.push_str("\n…");
    }
    if approval::ask(app, tool, &title, &shown, &detail) {
        // Lỗi cũ không còn đúng với bản mới.
        ERRORS.lock().unwrap().remove(&id);
        Some(Ok(()))
    } else {
        Some(Err(crate::permissions::refused_message()))
    }
}

/// `raw` (tuyệt đối) nằm trong `root` → phần đường dẫn còn lại (`\`), đã bỏ `.` / `..`.
fn rel_in(root: &Path, raw: &str) -> Option<String> {
    let norm = |p: &Path| -> String {
        let mut out: Vec<String> = vec![];
        for c in p.components() {
            match c {
                std::path::Component::ParentDir => {
                    out.pop();
                }
                std::path::Component::CurDir => {}
                other => out.push(other.as_os_str().to_string_lossy().to_string()),
            }
        }
        out.join("\\").replace('/', "\\")
    };
    let raw = raw.trim().trim_start_matches(r"\\?\");
    let path = Path::new(raw);
    if !path.is_absolute() {
        return None;
    }
    let p = norm(path);
    let r = norm(root);
    let low = p.to_lowercase();
    let rlow = r.to_lowercase();
    let rest = low.strip_prefix(&format!("{rlow}\\"))?;
    // Giữ nguyên chữ hoa / thường của phần sau.
    Some(p[p.len() - rest.len()..].trim_end_matches('\\').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_inside_addons() {
        let root = Path::new(r"C:\Users\me\AppData\Roaming\com.miecat.app\addons");
        assert_eq!(
            rel_in(
                root,
                r"C:\Users\me\AppData\Roaming\com.miecat.app\addons\tet\index.js"
            )
            .unwrap(),
            r"tet\index.js"
        );
        assert_eq!(
            rel_in(
                root,
                r"c:/users/me/appdata/roaming/com.miecat.app/addons/tet/img/A.png"
            )
            .unwrap(),
            r"tet\img\A.png"
        );
        assert!(
            rel_in(
                root,
                r"C:\Users\me\AppData\Roaming\com.miecat.app\addons\..\tasks.json"
            )
            .is_none()
        );
        assert!(
            rel_in(
                root,
                r"C:\Users\me\AppData\Roaming\com.miecat.app\addons-x\a\b"
            )
            .is_none()
        );
        assert!(rel_in(root, r"tet\index.js").is_none());
    }

    #[test]
    fn guide_parts_are_there() {
        assert!(GUIDE_DOC.contains("manifest.json"));
        assert!(SDK_DTS.contains("declare"));
    }
}
