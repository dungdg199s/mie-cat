//! Công cụ cho Mie điều khiển addon: "mở addon GPU" → thêm gadget lên desktop.
//!
//! Cài / gỡ addon và cấp quyền **không** có tool: người dùng tự làm trong trang Addon. Addon còn
//! thiếu quyền thì Mie mở trang Addon để người dùng tự đồng ý, giống bấm từ khay.

use serde_json::{Map, Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::addons::manifest::{AddonType, valid_id};
use crate::addons::{self, AddonInfo, display_name, gadget};
use crate::{history, settings, tr};

pub fn definitions() -> Vec<Value> {
    let id = json!({ "type": "string", "description": "Add-on id from list_addons" });
    let n = json!({ "type": "integer", "description": "Gadget copy number (from list_addons `copies`). Omit when there is only one copy." });
    vec![
        json!({
          "name": "list_addons",
          "description": "List installed add-ons: id, names in every language, type (skin = cat look, theme = app colors, app = window, gadget = small desktop widget), enabled, gadget copies on the desktop, open app windows, missing permissions. Use it to match what the user calls an add-on (\"the GPU one\", \"đồng hồ\") to its id.",
          "inputSchema": {
            "type": "object",
            "properties": { "type": { "type": "string", "enum": ["skin", "theme", "app", "gadget"], "description": "Only this type" } }
          }
        }),
        json!({
          "name": "open_addon",
          "description": "Use an add-on: app → open its window; gadget → add one more copy to the desktop; skin → switch the cat to it; theme → switch Mie's colors to it. If the add-on still needs permissions, Mie opens the Add-ons page so the user can allow them (you cannot grant permissions).",
          "inputSchema": { "type": "object", "properties": { "id": id }, "required": ["id"] }
        }),
        json!({
          "name": "close_addon",
          "description": "Close an app window, or remove gadget copies from the desktop (one copy with `n`, all copies with all=true).",
          "inputSchema": {
            "type": "object",
            "properties": { "id": id, "n": n, "all": { "type": "boolean", "description": "Gadget: remove every copy" } },
            "required": ["id"]
          }
        }),
        json!({
          "name": "set_addon_enabled",
          "description": "Turn an add-on on or off. Turning a gadget off hides its copies (they come back when turned on).",
          "inputSchema": {
            "type": "object",
            "properties": { "id": id, "enabled": { "type": "boolean" } },
            "required": ["id", "enabled"]
          }
        }),
        json!({
          "name": "get_addon_settings",
          "description": "Read an add-on's settings: each setting's key, type, label, allowed options / range, and current value. Gadget settings belong to one copy (`n`).",
          "inputSchema": { "type": "object", "properties": { "id": id, "n": n }, "required": ["id"] }
        }),
        json!({
          "name": "set_addon_settings",
          "description": "Change some of an add-on's settings (keys and allowed values from get_addon_settings; other keys keep their value). Gadget settings belong to one copy (`n`).",
          "inputSchema": {
            "type": "object",
            "properties": { "id": id, "n": n, "values": { "type": "object", "description": "key → new value" } },
            "required": ["id", "values"]
          }
        }),
    ]
}

fn find(app: &AppHandle, args: &Value) -> Result<AddonInfo, String> {
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if !valid_id(id) {
        return Err(
            tr!(en: "Missing or invalid add-on `id` (see list_addons)", vi: "Thiếu hoặc sai `id` addon (xem list_addons)", zh: "缺少或无效的扩展 `id`(见 list_addons)", ja: "アドオンの `id` がないか不正です(list_addons を参照)"),
        );
    }
    addons::list_addons(app.clone())
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| tr!(en: "No add-on with id “{id}” is installed (see list_addons)", vi: "Không có addon id “{id}” (xem list_addons)", zh: "没有安装 id 为“{id}”的扩展(见 list_addons)", ja: "id「{id}」のアドオンはインストールされていません(list_addons を参照)"))
}

/// Addon phải chạy được (manifest đúng, đang bật).
fn runnable(a: &AddonInfo) -> Result<(), String> {
    let name = display_name(&a.name);
    if let Some(e) = &a.error {
        return Err(
            tr!(en: "“{name}” has a broken manifest: {e}", vi: "“{name}” có manifest lỗi: {e}", zh: "“{name}”的清单有误:{e}", ja: "「{name}」のマニフェストにエラーがあります:{e}"),
        );
    }
    if !a.enabled {
        return Err(
            tr!(en: "“{name}” is turned off. Turn it on with set_addon_enabled first.", vi: "“{name}” đang tắt. Bật bằng set_addon_enabled trước.", zh: "“{name}”已关闭。请先用 set_addon_enabled 开启。", ja: "「{name}」はオフです。先に set_addon_enabled でオンにしてください。"),
        );
    }
    Ok(())
}

fn copies(app: &AppHandle, id: &str) -> Vec<u32> {
    let mut v: Vec<u32> = gadget::gadget_list(app.clone())
        .into_iter()
        .filter(|g| g.id == id)
        .map(|g| g.n)
        .collect();
    v.sort_unstable();
    v
}

/// Bản gadget được nói tới: `n`, hoặc bản duy nhất.
fn copy_of(app: &AppHandle, a: &AddonInfo, args: &Value) -> Result<u32, String> {
    let list = copies(app, &a.id);
    let name = display_name(&a.name);
    match args.get("n").and_then(Value::as_u64) {
        Some(n) if list.contains(&(n as u32)) => Ok(n as u32),
        Some(n) => Err(
            tr!(en: "“{name}” has no copy #{n} on the desktop", vi: "“{name}” không có bản #{n} trên desktop", zh: "桌面上没有“{name}”的第 {n} 个副本", ja: "デスクトップに「{name}」の #{n} はありません"),
        ),
        None => match list.as_slice() {
            [n] => Ok(*n),
            [] => Err(
                tr!(en: "“{name}” is not on the desktop", vi: "“{name}” chưa có trên desktop", zh: "“{name}”不在桌面上", ja: "「{name}」はデスクトップにありません"),
            ),
            _ => {
                let l = list
                    .iter()
                    .map(|n| format!("#{n}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                Err(
                    tr!(en: "“{name}” has several copies ({l}): pass `n`", vi: "“{name}” có nhiều bản ({l}): cần `n`", zh: "“{name}”有多个副本({l}):请指定 `n`", ja: "「{name}」は複数あります({l}):`n` を指定してください"),
                )
            }
        },
    }
}

fn use_settings(app: &AppHandle, f: impl FnOnce(&mut settings::Settings)) -> Result<(), String> {
    let store = app.state::<settings::SettingsStore>();
    let mut s = store.get();
    f(&mut s);
    settings::set_settings(app.clone(), store, s).map(|_| ())
}

/// Chạy tool addon. `None` = không phải tool của module này.
pub fn run(app: &AppHandle, name: &str, args: &Value, by: &str) -> Option<Result<Value, String>> {
    let result = match name {
        "list_addons" => Ok(list(app, args)),
        "open_addon" => open(app, args, by),
        "close_addon" => close(app, args, by),
        "set_addon_enabled" => enable(app, args, by),
        "get_addon_settings" => get_settings(app, args),
        "set_addon_settings" => set_settings(app, args, by),
        _ => return None,
    };
    Some(result)
}

fn list(app: &AppHandle, args: &Value) -> Value {
    let only = args.get("type").and_then(Value::as_str);
    let cur = app.state::<settings::SettingsStore>().get();
    let items: Vec<Value> = addons::list_addons(app.clone())
        .into_iter()
        .filter(|a| only.is_none_or(|t| json!(a.kind) == json!(t)))
        .map(|a| {
            let mut o = json!({
                "id": a.id,
                "name": display_name(&a.name),
                "names": a.name,
                "type": a.kind,
                "enabled": a.enabled,
            });
            match a.kind {
                AddonType::Gadget => o["copies"] = json!(copies(app, &a.id)),
                AddonType::App => {
                    o["open"] = json!(
                        app.get_webview_window(&addons::window::label(&a.id))
                            .is_some()
                    )
                }
                AddonType::Skin => o["inUse"] = json!(cur.cat_skin == a.id),
                AddonType::Theme => o["inUse"] = json!(cur.theme == a.id),
            }
            if !a.missing_grants.is_empty() {
                o["missingPermissions"] = json!(a.missing_grants);
            }
            if let Some(e) = &a.error {
                o["error"] = json!(e);
            }
            if !a.settings.is_empty() {
                o["hasSettings"] = json!(true);
            }
            o
        })
        .collect();
    let n = items.len();
    let summary =
        tr!(en: "{n} add-on(s)", vi: "Có {n} addon", zh: "共 {n} 个扩展", ja: "アドオン {n} 件");
    json!({ "summary": summary, "addons": items })
}

fn open(app: &AppHandle, args: &Value, by: &str) -> Result<Value, String> {
    let a = find(app, args)?;
    runnable(&a)?;
    let name = display_name(&a.name);
    if !a.missing_grants.is_empty() && matches!(a.kind, AddonType::App | AddonType::Gadget) {
        crate::show_launcher_view(app, "addons");
        let _ = app.emit_to("launcher", "addon-use", json!({ "id": a.id }));
        let summary = tr!(en: "“{name}” needs permissions first: the Add-ons page is open for the user to allow them", vi: "“{name}” cần được cấp quyền trước: đã mở trang Addon để người dùng đồng ý", zh: "“{name}”需要先授权:已打开扩展页面供用户允许", ja: "「{name}」は先に権限が必要です:ユーザーが許可できるようアドオンページを開きました");
        return Ok(json!({ "summary": summary, "needsPermission": a.missing_grants }));
    }
    let summary = match a.kind {
        AddonType::App => {
            addons::window::open(app, &a.id)?;
            tr!(en: "Opened {name}", vi: "Đã mở {name}", zh: "已打开 {name}", ja: "{name} を開きました")
        }
        AddonType::Gadget => {
            let n = gadget::add(app, &a.id)?;
            tr!(en: "Added {name} to the desktop (copy #{n})", vi: "Đã thêm {name} lên desktop (bản #{n})", zh: "已将 {name} 添加到桌面(第 {n} 个)", ja: "{name} をデスクトップに追加しました(#{n})")
        }
        AddonType::Skin => {
            use_settings(app, |s| s.cat_skin = a.id.clone())?;
            tr!(en: "The cat is now {name}", vi: "Đã đổi mèo sang {name}", zh: "猫咪已换成 {name}", ja: "猫を {name} に変えました")
        }
        AddonType::Theme => {
            use_settings(app, |s| s.theme = a.id.clone())?;
            tr!(en: "Switched to the {name} theme", vi: "Đã dùng theme {name}", zh: "已切换到 {name} 主题", ja: "{name} テーマに切り替えました")
        }
    };
    history::record(app, "open_addon", summary.clone(), Some(a.id.clone()), by);
    Ok(json!({ "summary": summary, "id": a.id }))
}

fn close(app: &AppHandle, args: &Value, by: &str) -> Result<Value, String> {
    let a = find(app, args)?;
    let name = display_name(&a.name);
    let summary = match a.kind {
        AddonType::App => {
            addons::window::close(app, &a.id);
            tr!(en: "Closed {name}", vi: "Đã đóng {name}", zh: "已关闭 {name}", ja: "{name} を閉じました")
        }
        AddonType::Gadget if args.get("all").and_then(Value::as_bool) == Some(true) => {
            let list = copies(app, &a.id);
            for n in &list {
                gadget::remove(app, &a.id, *n)?;
            }
            let k = list.len();
            tr!(en: "Removed {k} copy(ies) of {name} from the desktop", vi: "Đã gỡ {k} bản {name} khỏi desktop", zh: "已从桌面移除 {k} 个 {name}", ja: "{name} を {k} 個デスクトップから外しました")
        }
        AddonType::Gadget => {
            let n = copy_of(app, &a, args)?;
            gadget::remove(app, &a.id, n)?;
            tr!(en: "Removed {name} #{n} from the desktop", vi: "Đã gỡ {name} #{n} khỏi desktop", zh: "已从桌面移除 {name} #{n}", ja: "{name} #{n} をデスクトップから外しました")
        }
        AddonType::Skin | AddonType::Theme => {
            return Err(
                tr!(en: "Skins and themes are not closed: switch to another one with open_addon", vi: "Skin và theme không đóng được: đổi sang cái khác bằng open_addon", zh: "皮肤和主题不能关闭:请用 open_addon 换成其他", ja: "スキンとテーマは閉じられません:open_addon で別のものに切り替えてください"),
            );
        }
    };
    history::record(app, "close_addon", summary.clone(), Some(a.id.clone()), by);
    Ok(json!({ "summary": summary }))
}

fn enable(app: &AppHandle, args: &Value, by: &str) -> Result<Value, String> {
    let a = find(app, args)?;
    let on = args
        .get("enabled")
        .and_then(Value::as_bool)
        .ok_or("Missing parameter `enabled`")?;
    addons::set_enabled(app, &a.id, on)?;
    let name = display_name(&a.name);
    let summary = if on {
        tr!(en: "Turned {name} on", vi: "Đã bật {name}", zh: "已开启 {name}", ja: "{name} をオンにしました")
    } else {
        tr!(en: "Turned {name} off", vi: "Đã tắt {name}", zh: "已关闭 {name}", ja: "{name} をオフにしました")
    };
    history::record(
        app,
        "set_addon_enabled",
        summary.clone(),
        Some(a.id.clone()),
        by,
    );
    Ok(json!({ "summary": summary }))
}

/// Cài đặt của addon kèm định nghĩa (để model biết giá trị nào hợp lệ).
fn get_settings(app: &AppHandle, args: &Value) -> Result<Value, String> {
    let a = find(app, args)?;
    let name = display_name(&a.name);
    if a.settings.is_empty() {
        return Ok(
            json!({ "summary": tr!(en: "{name} has no settings", vi: "{name} không có cài đặt", zh: "{name} 没有设置项", ja: "{name} には設定がありません"), "settings": [] }),
        );
    }
    let (values, copy) = if a.kind == AddonType::Gadget {
        let n = copy_of(app, &a, args)?;
        (
            gadget::gadget_settings_get(app.clone(), a.id.clone(), n)?,
            Some(n),
        )
    } else {
        (addons::addon_settings_get(app.clone(), a.id.clone())?, None)
    };
    let list: Vec<Value> = a
        .settings
        .iter()
        .map(|d| {
            let mut o = json!({
                "key": d.key,
                "type": d.kind,
                "label": display_name(&d.label),
                "value": values.get(&d.key).cloned().unwrap_or(Value::Null),
            });
            if let Some(opts) = &d.options {
                o["options"] = json!(
                    opts.iter()
                        .map(|x| match x {
                            Value::Object(m) => json!({ "value": m.get("value"), "label": display_name(m.get("label").unwrap_or(&Value::Null)) }),
                            v => json!({ "value": v }),
                        })
                        .collect::<Vec<_>>()
                );
            }
            if let Some(v) = d.min {
                o["min"] = json!(v);
            }
            if let Some(v) = d.max {
                o["max"] = json!(v);
            }
            o
        })
        .collect();
    let summary = tr!(en: "Settings of {name}", vi: "Cài đặt của {name}", zh: "{name} 的设置", ja: "{name} の設定");
    Ok(json!({ "summary": summary, "copy": copy, "settings": list }))
}

fn set_settings(app: &AppHandle, args: &Value, by: &str) -> Result<Value, String> {
    let a = find(app, args)?;
    let name = display_name(&a.name);
    let Some(changes) = args.get("values").and_then(Value::as_object) else {
        return Err("Missing parameter `values` (object key → value)".into());
    };
    if let Some(bad) = changes
        .keys()
        .find(|k| !a.settings.iter().any(|d| &d.key == *k))
    {
        return Err(
            tr!(en: "{name} has no setting “{bad}” (see get_addon_settings)", vi: "{name} không có cài đặt “{bad}” (xem get_addon_settings)", zh: "{name} 没有设置项“{bad}”(见 get_addon_settings)", ja: "{name} に設定「{bad}」はありません(get_addon_settings を参照)"),
        );
    }
    // Giữ các giá trị cũ, chỉ đổi những khoá được gửi.
    let (saved, copy) = if a.kind == AddonType::Gadget {
        let n = copy_of(app, &a, args)?;
        let mut all: Map<String, Value> =
            gadget::gadget_settings_get(app.clone(), a.id.clone(), n)?;
        all.extend(changes.clone());
        (
            gadget::gadget_settings_set(app.clone(), a.id.clone(), n, all)?,
            Some(n),
        )
    } else {
        let mut all = addons::addon_settings_get(app.clone(), a.id.clone())?;
        all.extend(changes.clone());
        (
            addons::addon_settings_set(app.clone(), a.id.clone(), all)?,
            None,
        )
    };
    // Giá trị không hợp lệ bị đưa về mặc định: báo lại cho model biết.
    let ignored: Vec<&String> = changes
        .iter()
        .filter(|(k, v)| saved.get(*k) != Some(*v))
        .map(|(k, _)| k)
        .collect();
    let summary = tr!(en: "Updated the settings of {name}", vi: "Đã đổi cài đặt của {name}", zh: "已更新 {name} 的设置", ja: "{name} の設定を変更しました");
    history::record(
        app,
        "set_addon_settings",
        summary.clone(),
        Some(a.id.clone()),
        by,
    );
    let mut out = json!({ "summary": summary, "copy": copy, "values": saved });
    if !ignored.is_empty() {
        out["notApplied"] = json!(ignored);
        out["note"] = json!(
            "Some values were not valid for their setting and were not applied; check get_addon_settings for allowed values."
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_are_unique_and_described() {
        let defs = definitions();
        let base = crate::tools::definitions();
        let all: Vec<&str> = base
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        for d in &defs {
            let name = d["name"].as_str().unwrap();
            assert_eq!(all.iter().filter(|n| **n == name).count(), 1, "{name}");
            assert!(d["description"].as_str().is_some_and(|s| s.len() > 20));
            assert_eq!(d["inputSchema"]["type"], "object");
        }
    }
}
