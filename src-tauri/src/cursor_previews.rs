use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::c_void,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::Manager;
use windows::{
    core::{w, PCWSTR},
    Win32::{Foundation::GetLastError, Networking::WinHttp::*},
};

const MAX_IMAGE: u64 = 8 * 1024 * 1024;
const CACHE_BUDGET: u64 = 256 * 1024 * 1024;
const EXTENSIONS: [&str; 5] = ["png", "gif", "jpg", "webp", "svg"];
#[derive(Default)]
pub struct PreviewCache {
    gates: Mutex<BTreeMap<String, Arc<Mutex<()>>>>,
}
#[derive(serde::Serialize)]
pub struct Preview {
    path: String,
    stamp: String,
}
fn cache_key(url: &str, release: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("{url}\n{release}").as_bytes())
    )
}

fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("gif");
    }
    if bytes.starts_with(b"\xff\xd8\xff") {
        return Some("jpg");
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return Some("webp");
    }
    let decoded = String::from_utf8_lossy(bytes);
    let text = decoded.trim_start_matches('\u{feff}').trim_start();
    let text = if text.starts_with("<?xml") {
        text.split_once("?>")?.1.trim_start()
    } else {
        text
    };
    if text.starts_with("<svg ")
        || text.starts_with("<svg\n")
        || text.starts_with("<svg\r")
        || text.starts_with("<svg>")
    {
        Some("svg")
    } else {
        None
    }
}
fn validated_extension(path: &Path) -> Option<&'static str> {
    let bytes = fs::read(path).ok()?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_IMAGE {
        return None;
    }
    let ext = image_extension(&bytes[..bytes.len().min(512)])?;
    if ext == "svg" {
        resvg::usvg::Tree::from_data(&bytes, &resvg::usvg::Options::default()).ok()?;
    } else {
        let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        reader.decode().ok()?;
    }
    Some(ext)
}
fn cached_file(folder: &Path, key: &str) -> Option<PathBuf> {
    EXTENSIONS
        .iter()
        .filter_map(|ext| {
            let path = folder.join(format!("{key}.{ext}"));
            let metadata = fs::symlink_metadata(&path).ok()?;
            use std::os::windows::fs::MetadataExt;
            if !metadata.is_file()
                || metadata.file_attributes() & 0x400 != 0
                || metadata.len() == 0
                || metadata.len() > MAX_IMAGE
            {
                return None;
            }
            (validated_extension(&path) == Some(*ext))
                .then(|| (metadata.modified().unwrap_or(UNIX_EPOCH), path))
        })
        .max_by_key(|item| item.0)
        .map(|item| item.1)
}
fn prune(folder: &Path, keep: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if stem.len() != 64
            || !stem.bytes().all(|c| c.is_ascii_hexdigit())
            || !path
                .extension()
                .is_some_and(|ext| EXTENSIONS.iter().any(|item| ext == *item))
        {
            continue;
        }
        if let Ok(meta) = fs::symlink_metadata(&path) {
            if meta.is_file() {
                files.push((meta.modified().unwrap_or(UNIX_EPOCH), path, meta.len()));
            }
        }
    }
    let mut total = files.iter().map(|item| item.2).sum::<u64>();
    files.sort_by_key(|item| item.0);
    for (_, path, bytes) in files {
        if total <= CACHE_BUDGET {
            break;
        }
        if path != keep && fs::remove_file(path).is_ok() {
            total = total.saturating_sub(bytes);
        }
    }
}
fn get_or_fetch(
    folder: &Path,
    url: &str,
    release: &str,
    force: bool,
    fetch: impl FnOnce(&mut fs::File) -> Result<(), String>,
) -> Result<PathBuf, String> {
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    use std::os::windows::fs::MetadataExt;
    if fs::symlink_metadata(folder)
        .map_err(|e| e.to_string())?
        .file_attributes()
        & 0x400
        != 0
    {
        return Err("预览缓存目录不能是链接".into());
    }
    let key = cache_key(url, release);
    let existing = cached_file(folder, &key);
    if !force {
        if let Some(path) = &existing {
            return Ok(path.clone());
        }
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let partial = folder.join(format!("{key}.{}.{nonce}.part", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&partial)
            .map_err(|e| e.to_string())?;
        fetch(&mut file)?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        let metadata = fs::metadata(&partial).map_err(|e| e.to_string())?;
        if metadata.len() == 0 || metadata.len() > MAX_IMAGE {
            return Err("预览图片大小无效".into());
        }
        let ext = validated_extension(&partial).ok_or("预览图片不完整或格式无效")?;
        let destination = folder.join(format!("{key}.{ext}"));
        fs::rename(&partial, &destination).map_err(|e| e.to_string())?;
        for old_ext in EXTENSIONS {
            let old = folder.join(format!("{key}.{old_ext}"));
            if old != destination {
                let _ = fs::remove_file(old);
            }
        }
        prune(folder, &destination);
        Ok(destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result.or_else(|error| existing.ok_or(error))
}

struct Internet(*mut c_void);
fn thumbnail_or_fetch(
    folder: &Path,
    url: &str,
    release: &str,
    force: bool,
    fetch: impl FnOnce(&mut fs::File) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let key = cache_key(url, &format!("{release}\nthumbnail-v1"));
    let existing = cached_file(folder, &key);
    if !force {
        if let Some(path) = &existing {
            return Ok(path.clone());
        }
    }
    let original = get_or_fetch(folder, url, release, force, fetch)?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let partial = folder.join(format!("{key}.{}.{nonce}.part", std::process::id()));
    let result = (|| {
        let bytes = crate::cursor_thumbnail::encode(&original)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&partial)
            .map_err(|e| e.to_string())?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        let destination = folder.join(format!("{key}.webp"));
        fs::rename(&partial, &destination).map_err(|e| e.to_string())?;
        prune(folder, &destination);
        Ok(destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result.or_else(|error| existing.ok_or(error))
}
impl Internet {
    fn new(handle: *mut c_void) -> Result<Self, String> {
        if handle.is_null() {
            Err(format!("预览连接失败：{}", unsafe {
                GetLastError().0
            }))
        } else {
            Ok(Self(handle))
        }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn fetch_image(url: &str, file: &mut fs::File) -> Result<(), String> {
    let url = tauri::Url::parse(url).map_err(|e| e.to_string())?;
    if url.scheme() != "https"
        || !matches!(
            url.host_str(),
            Some("github.com" | "raw.githubusercontent.com")
        )
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("预览地址无效".into());
    }
    let host = wide(url.host_str().ok_or("预览地址缺少主机")?);
    let resource = wide(&format!(
        "{}{}",
        url.path(),
        url.query().map(|q| format!("?{q}")).unwrap_or_default()
    ));
    let started = Instant::now();
    unsafe {
        let session = Internet::new(WinHttpOpen(
            w!("RapooControl/CursorPreviews"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 10000, 10000, 10000, 10000).map_err(|e| e.to_string())?;
        let connection = Internet::new(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), 443, 0))?;
        let request = Internet::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            PCWSTR(resource.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_ne_bytes()),
        )
        .map_err(|e| e.to_string())?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|e| e.to_string())?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|e| e.to_string())?;
        let mut status = 0u32;
        let mut length = 4;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut length,
            std::ptr::null_mut(),
        )
        .map_err(|e| e.to_string())?;
        if status != 200 {
            return Err(format!("预览下载失败：HTTP {status}"));
        }
        let mut buffer = [0u8; 65536];
        let mut total = 0u64;
        loop {
            if started.elapsed() > Duration::from_secs(60) {
                return Err("预览下载超时".into());
            }
            let mut count = 0;
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut count,
            )
            .map_err(|e| e.to_string())?;
            if count == 0 {
                break;
            }
            total += count as u64;
            if total > MAX_IMAGE {
                return Err("预览图片超过 8 MB".into());
            }
            file.write_all(&buffer[..count as usize])
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn cursor_skin_preview(
    app: tauri::AppHandle,
    id: String,
    force: Option<bool>,
    state: tauri::State<'_, Arc<PreviewCache>>,
) -> Result<Preview, String> {
    let (url, release) = crate::cursor_skins::preview_source(&id)?;
    let folder = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("cursor-previews");
    let key = cache_key(&url, &release);
    let gate = state
        .gates
        .lock()
        .map_err(|_| "预览缓存状态异常")?
        .entry(key)
        .or_default()
        .clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = gate.lock().map_err(|_| "预览缓存状态异常")?;
        let path = thumbnail_or_fetch(&folder, &url, &release, force.unwrap_or(false), |file| {
            fetch_image(&url, file)
        })?;
        let meta = fs::metadata(&path).map_err(|e| e.to_string())?;
        let stamp = meta
            .modified()
            .unwrap_or(UNIX_EPOCH)
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        Ok(Preview {
            path: path.to_string_lossy().into_owned(),
            stamp: format!("{stamp}-{}", meta.len()),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnail_cache_migrates_original_offline_and_bounds_dimensions() {
        let root = std::env::temp_dir().join(format!(
            "rapoo-thumbnail-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let url = "https://github.com/test/thumbnail";
        let release = "v1";
        let png = resvg::tiny_skia::Pixmap::new(1600, 1000)
            .unwrap()
            .encode_png()
            .unwrap();
        let original = root.join(format!("{}.png", cache_key(url, release)));
        fs::write(&original, png).unwrap();
        let thumb = thumbnail_or_fetch(&root, url, release, false, |_| {
            panic!("existing original must migrate without network")
        })
        .unwrap();
        assert_eq!(thumb.extension().unwrap(), "webp");
        let decoded = image::open(&thumb).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (640, 400));
        assert!(fs::metadata(&thumb).unwrap().len() < fs::metadata(&original).unwrap().len());
        fs::remove_file(&original).unwrap();
        assert_eq!(
            thumbnail_or_fetch(&root, url, release, false, |_| panic!(
                "thumbnail must not need the original or network"
            ))
            .unwrap(),
            thumb
        );
        fs::remove_file(thumb).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    #[ignore = "Read-only upstream preview download; requires RAPOO_PREVIEW_NETWORK_TEST=1"]
    fn upstream_preview_download_then_offline_cache_hit() {
        assert_eq!(
            std::env::var("RAPOO_PREVIEW_NETWORK_TEST").as_deref(),
            Ok("1")
        );
        let (url, release) = crate::cursor_skins::preview_source("bibata-ice").unwrap();
        let root =
            std::env::temp_dir().join(format!("rapoo-preview-network-{}", std::process::id()));
        let file =
            get_or_fetch(&root, &url, &release, false, |out| fetch_image(&url, out)).unwrap();
        assert_eq!(
            get_or_fetch(&root, &url, &release, false, |_| panic!(
                "second read must be offline"
            ))
            .unwrap(),
            file
        );
        println!(
            "preview cached and reused offline: {} bytes",
            fs::metadata(&file).unwrap().len()
        );
        fs::remove_file(file).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn cache_persists_offline_and_invalidates_by_url_or_release_without_clobbering_good_data() {
        let root = std::env::temp_dir().join(format!(
            "rapoo-preview-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"></svg>";
        let first = get_or_fetch(&root, "https://github.com/a", "v1", false, |file| {
            file.write_all(svg).map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(
            get_or_fetch(&root, "https://github.com/a", "v1", false, |_| panic!(
                "cached image must not use network"
            ))
            .unwrap(),
            first
        );
        assert_eq!(
            get_or_fetch(&root, "https://github.com/a", "v1", true, |_| Err(
                "offline".into()
            ))
            .unwrap(),
            first
        );
        assert!(
            get_or_fetch(&root, "https://github.com/a", "v2", false, |_| Err(
                "offline".into()
            ))
            .is_err()
        );
        assert!(
            get_or_fetch(&root, "https://github.com/b", "v1", false, |file| file
                .write_all(b"<html>failure</html>")
                .map_err(|e| e.to_string()))
            .is_err()
        );
        fs::write(&first, b"corrupt").unwrap();
        let repaired = get_or_fetch(&root, "https://github.com/a", "v1", false, |file| {
            file.write_all(svg).map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(fs::read(&repaired).unwrap(), svg);
        for truncated in [&b"<svg "[..], &b"\x89PNG\r\n\x1a\n"[..]] {
            let result = get_or_fetch(&root, "https://github.com/a", "v1", true, |file| {
                file.write_all(truncated).map_err(|e| e.to_string())
            })
            .unwrap();
            assert_eq!(
                fs::read(result).unwrap(),
                svg,
                "invalid refresh must keep the old image"
            );
        }
        let png = resvg::tiny_skia::Pixmap::new(1, 1)
            .unwrap()
            .encode_png()
            .unwrap();
        let png_file = get_or_fetch(&root, "https://github.com/a", "v1", true, |file| {
            file.write_all(&png).map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(png_file.extension().unwrap(), "png");
        let repaired = get_or_fetch(&root, "https://github.com/a", "v1", true, |file| {
            file.write_all(svg).map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(
            cached_file(&root, &cache_key("https://github.com/a", "v1")),
            Some(repaired.clone())
        );
        assert!(!png_file.exists());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_file(repaired).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
