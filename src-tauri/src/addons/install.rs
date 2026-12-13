//! Cài addon từ file `.zip`: kiểm tra trước (`inspect`), người dùng xác nhận quyền, rồi giải nén
//! (`extract`) vào `addons\<id>\`.
//!
//! Zip hợp lệ có `manifest.json` ở gốc, hoặc mọi file nằm trong đúng một thư mục chứa `manifest.json`.
//! Chặn: đường dẫn thoát ra ngoài (zip-slip), symlink, quá nhiều file, quá dung lượng.

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use serde_json::Value;
use zip::ZipArchive;

use super::manifest::{self, Manifest, safe_relative, valid_id};

pub const MAX_ZIP_BYTES: usize = 50 * 1024 * 1024;
const MAX_FILES: usize = 2000;
const MAX_UNPACKED: u64 = 200 * 1024 * 1024;

#[derive(Debug)]
pub struct Inspected {
    pub id: String,
    pub manifest: Manifest,
    pub files: usize,
    pub unpacked: u64,
    /// Thư mục bọc ngoài trong zip ("" nếu manifest ở gốc).
    pub prefix: String,
}

fn skip(name: &str) -> bool {
    name.starts_with("__MACOSX/") || name.ends_with(".DS_Store") || name.ends_with("Thumbs.db")
}

/// Tên file trong zip → đường dẫn tương đối an toàn sau khi bỏ `prefix`.
fn rel_path(name: &str, prefix: &str) -> Option<PathBuf> {
    let rest = name.strip_prefix(prefix)?;
    safe_relative(rest.trim_end_matches('/'))
}

/// id từ tên file zip: "Mie-Skin_Catgirl (1).zip" → "mie-skin_catgirl-1".
fn id_from_stem(stem: &str) -> String {
    let mut out = String::new();
    for c in stem.to_ascii_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').chars().take(40).collect()
}

pub fn inspect(bytes: &[u8], file_stem: &str) -> Result<Inspected, String> {
    if bytes.len() > MAX_ZIP_BYTES {
        return Err(format!("zip is larger than {} MB", MAX_ZIP_BYTES >> 20));
    }
    let mut zip =
        ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("not a zip file: {e}"))?;
    if zip.len() > MAX_FILES {
        return Err(format!("too many files (max {MAX_FILES})"));
    }
    let mut names = Vec::new();
    let mut unpacked = 0u64;
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(|e| e.to_string())?;
        let name = f.name().map_err(|e| e.to_string())?.replace('\\', "/");
        if skip(&name) {
            continue;
        }
        if f.enclosed_name().is_none() || name.starts_with('/') || name.contains("../") {
            return Err(format!("unsafe path in zip: {name}"));
        }
        if f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            return Err(format!("symlinks are not allowed: {name}"));
        }
        unpacked += f.size();
        if !f.is_dir() {
            names.push(name);
        }
    }
    if unpacked > MAX_UNPACKED {
        return Err(format!("unpacked size over {} MB", MAX_UNPACKED >> 20));
    }
    let prefix = if names.iter().any(|n| n == "manifest.json") {
        String::new()
    } else {
        let top = names
            .first()
            .and_then(|n| n.split_once('/'))
            .map(|(t, _)| format!("{t}/"))
            .ok_or("manifest.json not found in the zip")?;
        if !names.iter().all(|n| n.starts_with(&top))
            || !names.contains(&format!("{top}manifest.json"))
        {
            return Err("manifest.json not found in the zip".into());
        }
        top
    };
    let mut text = String::new();
    zip.by_name(&format!("{prefix}manifest.json"))
        .map_err(|e| e.to_string())?
        .take(256 * 1024)
        .read_to_string(&mut text)
        .map_err(|_| "manifest.json is not valid UTF-8 text")?;
    let raw: Value = serde_json::from_str(&text).map_err(|e| format!("manifest.json: {e}"))?;
    let id = raw
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| {
            if prefix.is_empty() {
                id_from_stem(file_stem)
            } else {
                prefix.trim_end_matches('/').to_ascii_lowercase()
            }
        });
    if !valid_id(&id) {
        return Err(format!(
            "bad addon id \"{id}\": use a-z, 0-9, - and _ (add \"id\" to manifest.json)"
        ));
    }
    let manifest = manifest::parse(&text, &id)?;
    let entry_name = format!("{prefix}{}", manifest.entry);
    if !names.contains(&entry_name) {
        return Err(format!("entry file \"{}\" is missing", manifest.entry));
    }
    Ok(Inspected {
        id,
        manifest,
        files: names
            .iter()
            .filter(|n| rel_path(n, &prefix).is_some())
            .count(),
        unpacked,
        prefix,
    })
}

/// Giải nén vào `addons_dir\<id>`; bản cũ (nếu có) chỉ bị thay khi giải nén xong.
pub fn extract(bytes: &[u8], info: &Inspected, addons_dir: &Path) -> Result<(), String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let tmp = addons_dir.join(format!(".install-{}", info.id));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let result = (|| -> Result<(), String> {
        let mut written = 0u64;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
            let name = f.name().map_err(|e| e.to_string())?.replace('\\', "/");
            if f.is_dir() || skip(&name) {
                continue;
            }
            let Some(rel) = rel_path(&name, &info.prefix) else {
                continue;
            };
            let out = tmp.join(&rel);
            if let Some(dir) = out.parent() {
                fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            let mut buf = Vec::new();
            // Không tin kích thước khai báo trong zip.
            (&mut f)
                .take(MAX_UNPACKED - written + 1)
                .read_to_end(&mut buf)
                .map_err(|e| format!("{name}: {e}"))?;
            written += buf.len() as u64;
            if written > MAX_UNPACKED {
                return Err(format!("unpacked size over {} MB", MAX_UNPACKED >> 20));
            }
            fs::write(&out, &buf).map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let target = addons_dir.join(&info.id);
    let old = addons_dir.join(format!(".old-{}", info.id));
    let _ = fs::remove_dir_all(&old);
    if target.exists() {
        fs::rename(&target, &old).map_err(|e| {
            let _ = fs::remove_dir_all(&tmp);
            format!("could not replace the old version (is a file open?): {e}")
        })?;
    }
    if let Err(e) = fs::rename(&tmp, &target) {
        if old.exists() {
            let _ = fs::rename(&old, &target);
        }
        let _ = fs::remove_dir_all(&tmp);
        return Err(e.to_string());
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::{SimpleFileOptions, ZipWriter};

    fn make_zip(files: &[(&str, &str)]) -> Vec<u8> {
        let mut w = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in files {
            w.start_file(*name, SimpleFileOptions::default()).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn wrapped_folder_gives_id() {
        let z = make_zip(&[
            ("catgirl/manifest.json", r#"{"name":"Cat girl"}"#),
            ("catgirl/cat.js", "export default class {}"),
            ("catgirl/parts/a.png", "x"),
        ]);
        let i = inspect(&z, "whatever").unwrap();
        assert_eq!(
            (i.id.as_str(), i.prefix.as_str(), i.files),
            ("catgirl", "catgirl/", 3)
        );
    }

    #[test]
    fn root_manifest_uses_file_name_or_id() {
        let z = make_zip(&[("manifest.json", "{}"), ("cat.js", "")]);
        assert_eq!(inspect(&z, "My Skin (2)").unwrap().id, "my-skin-2");
        let z = make_zip(&[
            (
                "manifest.json",
                r#"{"manifestVersion":2,"type":"app","id":"game-2048"}"#,
            ),
            ("index.js", ""),
        ]);
        assert_eq!(inspect(&z, "x").unwrap().id, "game-2048");
    }

    #[test]
    fn refuses_bad_zips() {
        let z = make_zip(&[("a/manifest.json", "{}"), ("b/cat.js", "")]);
        assert!(inspect(&z, "x").is_err());
        let z = make_zip(&[("manifest.json", "{}")]);
        assert!(inspect(&z, "x").unwrap_err().contains("entry"));
        let z = make_zip(&[("manifest.json", "{}"), ("cat.js", ""), ("../evil.js", "")]);
        assert!(inspect(&z, "x").is_err());
        assert!(inspect(b"not a zip", "x").is_err());
    }

    #[test]
    fn extract_and_replace() {
        let dir = std::env::temp_dir().join(format!("mie-install-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("pk")).unwrap();
        fs::write(dir.join("pk").join("stale.txt"), "old").unwrap();
        let z = make_zip(&[
            ("pk/manifest.json", "{}"),
            ("pk/cat.js", "1"),
            ("pk/img/a.png", "2"),
        ]);
        let i = inspect(&z, "pk").unwrap();
        extract(&z, &i, &dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("pk/img/a.png")).unwrap(), "2");
        assert!(!dir.join("pk/stale.txt").exists());
        assert!(!dir.join(".old-pk").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
