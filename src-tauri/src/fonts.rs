use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::state::{emit_to_active_windows, lock_or_recover};

pub const EVENT_FONTS_UPDATED: &str = "fonts://updated";
const MAX_FONT_FILE_BYTES: usize = 25 * 1024 * 1024;
const ALLOWED_EXTENSIONS: &[&str] = &["ttf", "otf", "woff", "woff2"];

static SYSTEM_FONTS_CACHE: Mutex<Option<Vec<String>>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportedFontInfo {
    pub family_name: String,
    pub file_name: String,
}

fn fonts_dir_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| format!("failed to resolve app_data_dir: {e}"))?
        .join("fonts"))
}

fn decode_percent_utf8(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyImportFontPayload {
    file_name: String,
    bytes: Vec<u8>,
}

/// Validates and sanitizes an uploaded font filename to a safe single-component filename.
pub fn sanitize_font_filename(raw_name: &str) -> Result<String, String> {
    let base = Path::new(raw_name)
        .file_name()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Invalid font filename".to_string())?;

    let ext = Path::new(base)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .ok_or_else(|| "Font file must have an extension (.ttf, .otf, .woff, .woff2)".to_string())?;

    if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
        return Err(format!(
            "Unsupported font format '.{ext}'. Use .ttf, .otf, .woff, or .woff2."
        ));
    }

    let stem = Path::new(base)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom-font");

    let clean_stem: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string();

    let safe_stem = if clean_stem.is_empty() {
        "custom-font".to_string()
    } else {
        clean_stem
    };

    Ok(format!("{safe_stem}.{ext}"))
}

/// Derives a readable CSS family name from a stored font filename (e.g., `My_Cool-Font.ttf` -> `My Cool Font`).
pub fn derive_family_name(file_name: &str) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Custom Font");

    let normalized: String = stem
        .chars()
        .map(|c| match c {
            '_' | '-' => ' ',
            other => other,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    if normalized.is_empty() {
        "Custom Font".to_string()
    } else {
        normalized
    }
}

fn validate_existing_file_name(file_name: &str) -> Result<String, String> {
    let trimmed = file_name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains("..")
    {
        return Err("Invalid font filename".to_string());
    }
    let mut components = Path::new(trimmed).components();
    match (components.next(), components.next()) {
        (Some(std::path::Component::Normal(_)), None) => {}
        _ => return Err("Invalid font filename".to_string()),
    }
    let ext = Path::new(trimmed)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
        return Err("Unsupported font file extension".to_string());
    }
    Ok(trimmed.to_string())
}

fn scan_imported_fonts(dir: &Path) -> Vec<ImportedFontInfo> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !ALLOWED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        list.push(ImportedFontInfo {
            family_name: derive_family_name(file_name),
            file_name: file_name.to_string(),
        });
    }

    list.sort_by(|a, b| {
        a.family_name
            .to_lowercase()
            .cmp(&b.family_name.to_lowercase())
    });
    list
}

#[cfg(target_os = "windows")]
fn enumerate_windows_system_fonts(check_for_updates: bool) -> Result<Vec<String>, String> {
    use windows::{
        core::{w, BOOL},
        Win32::Graphics::DirectWrite::{
            DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, DWRITE_FACTORY_TYPE_SHARED,
        },
    };

    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
            .map_err(|e| format!("DirectWrite factory init failed: {e}"))?;

        let mut collection: Option<IDWriteFontCollection> = None;
        factory
            .GetSystemFontCollection(&mut collection, check_for_updates)
            .map_err(|e| format!("DirectWrite GetSystemFontCollection failed: {e}"))?;

        let Some(collection) = collection else {
            return Ok(Vec::new());
        };

        let count = collection.GetFontFamilyCount();
        let mut unique: BTreeSet<(String, String)> = BTreeSet::new();

        for i in 0..count {
            let Ok(family) = collection.GetFontFamily(i) else {
                continue;
            };
            let Ok(names) = family.GetFamilyNames() else {
                continue;
            };
            if names.GetCount() == 0 {
                continue;
            }

            let mut idx: u32 = 0;
            let mut exists = BOOL(0);
            let target_idx = if names.FindLocaleName(w!("en-us"), &mut idx, &mut exists).is_ok()
                && exists.as_bool()
            {
                idx
            } else {
                0
            };

            let Ok(len) = names.GetStringLength(target_idx) else {
                continue;
            };
            if len == 0 {
                continue;
            }

            let mut buf = vec![0u16; (len + 1) as usize];
            if names.GetString(target_idx, &mut buf).is_ok() {
                let family_name = String::from_utf16_lossy(&buf[..len as usize])
                    .trim()
                    .to_string();
                if !family_name.is_empty() {
                    unique.insert((family_name.to_lowercase(), family_name));
                }
            }
        }

        Ok(unique.into_iter().map(|(_, name)| name).collect())
    }
}

#[cfg(not(target_os = "windows"))]
fn enumerate_windows_system_fonts(_check_for_updates: bool) -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

#[tauri::command]
pub async fn list_system_fonts(refresh: Option<bool>) -> Result<Vec<String>, String> {
    let force_refresh = refresh.unwrap_or(false);
    if !force_refresh {
        if let Some(cached) = lock_or_recover(&SYSTEM_FONTS_CACHE).clone() {
            return Ok(cached);
        }
    }

    let fonts = tokio::task::spawn_blocking(move || enumerate_windows_system_fonts(force_refresh))
        .await
        .map_err(|e| format!("system font scan task failed: {e}"))??;
    *lock_or_recover(&SYSTEM_FONTS_CACHE) = Some(fonts.clone());
    Ok(fonts)
}

#[tauri::command]
pub async fn list_imported_fonts(app: AppHandle) -> Result<Vec<ImportedFontInfo>, String> {
    let dir = fonts_dir_path(&app)?;
    tokio::task::spawn_blocking(move || {
        let _ = fs::create_dir_all(&dir);
        scan_imported_fonts(&dir)
    })
    .await
    .map_err(|e| format!("imported font scan task failed: {e}"))
}

#[tauri::command]
pub async fn import_font_file(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<ImportedFontInfo, String> {
    let (file_name, bytes) = match request.body() {
        tauri::ipc::InvokeBody::Raw(raw) => {
            let header_name = request
                .headers()
                .get("x-file-name")
                .and_then(|v| v.to_str().ok())
                .map(decode_percent_utf8)
                .ok_or_else(|| "Missing x-file-name header".to_string())?;
            (header_name, raw.clone())
        }
        tauri::ipc::InvokeBody::Json(val) => {
            let parsed: LegacyImportFontPayload = serde_json::from_value(val.clone())
                .map_err(|e| format!("Invalid font import payload: {e}"))?;
            (parsed.file_name, parsed.bytes)
        }
    };

    if bytes.is_empty() {
        return Err("Font file is empty".to_string());
    }
    if bytes.len() > MAX_FONT_FILE_BYTES {
        return Err("Font file exceeds 25 MB limit".to_string());
    }

    let safe_name = sanitize_font_filename(&file_name)?;
    let dir = fonts_dir_path(&app)?;

    let (info, all) = tokio::task::spawn_blocking(move || {
        fs::create_dir_all(&dir).map_err(|e| format!("failed to create fonts directory: {e}"))?;
        let target_path = dir.join(&safe_name);
        fs::write(&target_path, &bytes).map_err(|e| format!("Failed to save font file: {e}"))?;
        let info = ImportedFontInfo {
            family_name: derive_family_name(&safe_name),
            file_name: safe_name,
        };
        let all = scan_imported_fonts(&dir);
        Ok::<_, String>((info, all))
    })
    .await
    .map_err(|e| format!("font import task failed: {e}"))??;

    emit_to_active_windows(&app, EVENT_FONTS_UPDATED, &all);
    Ok(info)
}

#[tauri::command]
pub async fn read_imported_font_bytes(
    app: AppHandle,
    file_name: String,
) -> Result<tauri::ipc::Response, String> {
    let safe_name = validate_existing_file_name(&file_name)?;
    let dir = fonts_dir_path(&app)?;
    let bytes = tokio::task::spawn_blocking(move || {
        let path = dir.join(safe_name);
        fs::read(&path).map_err(|e| format!("Failed to read font file: {e}"))
    })
    .await
    .map_err(|e| format!("font read task failed: {e}"))??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub async fn delete_imported_font(
    app: AppHandle,
    file_name: String,
) -> Result<Vec<ImportedFontInfo>, String> {
    let safe_name = validate_existing_file_name(&file_name)?;
    let dir = fonts_dir_path(&app)?;

    let remaining = tokio::task::spawn_blocking(move || {
        let path = dir.join(safe_name);
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("Failed to delete font file: {e}"))?;
        }
        Ok::<_, String>(scan_imported_fonts(&dir))
    })
    .await
    .map_err(|e| format!("font delete task failed: {e}"))??;

    emit_to_active_windows(&app, EVENT_FONTS_UPDATED, &remaining);
    Ok(remaining)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_font_filenames_and_rejects_bad_extensions() {
        assert_eq!(
            sanitize_font_filename("C:\\Downloads\\Inter-Bold.ttf").unwrap(),
            "Inter-Bold.ttf"
        );
        assert_eq!(
            sanitize_font_filename("my font (v2).WOFF2").unwrap(),
            "my font _v2_.woff2"
        );
        assert!(sanitize_font_filename("malware.exe").is_err());
        assert!(sanitize_font_filename("noextension").is_err());
    }

    #[test]
    fn validates_existing_font_filenames_strictly() {
        assert_eq!(validate_existing_file_name("Inter-Bold.ttf").unwrap(), "Inter-Bold.ttf");
        assert_eq!(validate_existing_file_name("font.WOFF2").unwrap(), "font.WOFF2");
        assert!(validate_existing_file_name("C:secret.ttf").is_err());
        assert!(validate_existing_file_name("D:other.otf").is_err());
        assert!(validate_existing_file_name("font.ttf:ads").is_err());
        assert!(validate_existing_file_name("../escape.ttf").is_err());
        assert!(validate_existing_file_name("sub/font.ttf").is_err());
        assert!(validate_existing_file_name("notes.txt").is_err());
        assert!(validate_existing_file_name("").is_err());
    }

    #[test]
    fn derives_readable_family_name() {
        assert_eq!(derive_family_name("JetBrains_Mono-Regular.ttf"), "JetBrains Mono Regular");
        assert_eq!(derive_family_name("Outfit.woff2"), "Outfit");
    }

    #[test]
    fn decodes_percent_encoded_font_filenames() {
        assert_eq!(
            decode_percent_utf8("My%20Font%20%28v2%29.ttf"),
            "My Font (v2).ttf"
        );
        assert_eq!(
            decode_percent_utf8("%E6%97%A5%E6%9C%AC%E8%AA%9E.otf"),
            "日本語.otf"
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn enumerates_installed_windows_fonts() {
        let fonts = enumerate_windows_system_fonts(false).expect("DirectWrite enumeration");
        assert!(!fonts.is_empty());
        assert!(fonts.iter().any(|f| f.eq_ignore_ascii_case("Segoe UI")));
    }
}
