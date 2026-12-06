use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::c_void,
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::GetLastError,
        Networking::WinHttp::*,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
};

#[derive(Deserialize)]
struct Theme {
    id: String,
    repository: String,
    #[serde(rename = "licenseUrl")]
    license_url: String,
    filename: String,
    url: String,
    bytes: u64,
    preview: String,
    release: String,
    #[serde(default)]
    layout: String,
}
fn themes() -> Vec<Theme> {
    serde_json::from_str(include_str!("../../src/cursor-themes.json"))
        .expect("bundled cursor catalog must be valid")
}
fn theme(id: &str) -> Result<Theme, String> {
    themes()
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| "皮肤不存在".into())
}
pub(crate) fn preview_source(id: &str) -> Result<(String, String), String> {
    let selected = theme(id)?;
    Ok((selected.preview, selected.release))
}
#[derive(Clone, Serialize)]
pub struct Download {
    pub id: String,
    pub status: String,
    pub received: u64,
    pub message: String,
    pub enabled: bool,
}
#[derive(Default)]
pub struct Downloads {
    busy: AtomicBool,
    cancel: AtomicBool,
    records: Mutex<BTreeMap<String, Download>>,
    pub(crate) operation: Mutex<()>,
    pub(crate) updating: AtomicBool,
}
struct BusyGuard<'a>(&'a AtomicBool);
impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}
struct Internet(*mut c_void);
impl Internet {
    fn new(handle: *mut c_void) -> Result<Self, String> {
        if handle.is_null() {
            Err(format!("网络连接失败：{}", unsafe {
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
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn directory(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|p| p.join("cursor-skins"))
        .map_err(|e| e.to_string())
}
fn read_zip(path: &Path, expected: u64) -> bool {
    use std::os::windows::fs::MetadataExt;
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return false;
    };
    if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 || metadata.len() != expected
    {
        return false;
    }
    let mut signature = [0; 4];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut signature))
        .is_ok()
        && signature == *b"PK\x03\x04"
}
fn publish(app: &tauri::AppHandle, state: &Downloads, record: Download) {
    state
        .records
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .insert(record.id.clone(), record.clone());
    let _ = app.emit("cursor-skin-progress", record);
}
fn record(id: &str, status: &str, received: u64, message: &str) -> Download {
    Download {
        id: id.into(),
        status: status.into(),
        received,
        message: message.into(),
        enabled: false,
    }
}

#[tauri::command]
pub async fn cursor_skin_status(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Downloads>>,
) -> Result<Vec<Download>, String> {
    let folder = directory(&app)?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = state
            .operation
            .lock()
            .map_err(|_| "皮肤操作状态异常，请重启客户端")?;
        let active = crate::cursor_scheme::active_id(&folder)?;
        let mut records = state
            .records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        for t in themes() {
            if records
                .get(&t.id)
                .is_some_and(|r| r.status == "downloading")
            {
                continue;
            }
            if read_zip(&folder.join(&t.filename), t.bytes) {
                records.insert(t.id.clone(), record(&t.id, "downloaded", t.bytes, ""));
            } else if records.get(&t.id).is_some_and(|r| r.status == "downloaded") {
                records.remove(&t.id);
            }
        }
        for item in records.values_mut() {
            item.enabled = active.as_deref() == Some(&item.id);
        }
        Ok(records.values().cloned().collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn cancel_cursor_skin(
    id: String,
    state: tauri::State<'_, Arc<Downloads>>,
) -> Result<(), String> {
    theme(&id)?;
    if state
        .records
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .get(&id)
        .is_some_and(|r| r.status == "downloading")
    {
        state.cancel.store(true, Ordering::SeqCst);
    }
    Ok(())
}

#[tauri::command]
pub async fn download_cursor_skin(
    app: tauri::AppHandle,
    id: String,
    state: tauri::State<'_, Arc<Downloads>>,
) -> Result<Download, String> {
    let selected = theme(&id)?;
    let folder = directory(&app)?;
    if state
        .busy
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("已有皮肤正在下载".into());
    }
    state.cancel.store(false, Ordering::SeqCst);
    publish(&app, &state, record(&id, "downloading", 0, ""));
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BusyGuard(&state.busy);
        let result = match state.operation.lock() {
            Ok(_operation) => {
                if state.updating.load(Ordering::SeqCst) {
                    Err("正在安装更新，请稍候".into())
                } else {
                    transfer(&app, &state, &selected, &folder)
                }
            }
            Err(_) => Err("皮肤操作状态异常，请重启客户端".into()),
        };
        let final_record = match result {
            Ok(()) => record(&selected.id, "downloaded", selected.bytes, ""),
            Err(error) => record(
                &selected.id,
                if error == "下载已取消" {
                    "cancelled"
                } else {
                    "error"
                },
                0,
                &error,
            ),
        };
        publish(&app, &state, final_record.clone());
        final_record
    })
    .await
    .map_err(|e| e.to_string())
}

fn transfer(
    app: &tauri::AppHandle,
    state: &Downloads,
    t: &Theme,
    folder: &Path,
) -> Result<(), String> {
    // Both URL and filename come from the bundled catalog, never from IPC paths.
    let object = t
        .url
        .strip_prefix("https://github.com/")
        .ok_or("下载地址无效")?;
    if !t.filename.ends_with(".zip")
        || t.filename.contains(['/', '\\'])
        || t.bytes > 64 * 1024 * 1024
    {
        return Err("皮肤目录条目无效".into());
    }
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let destination = folder.join(&t.filename);
    if read_zip(&destination, t.bytes) {
        return Ok(());
    }
    if destination.exists() {
        return Err("同名文件不完整，请打开皮肤目录移走该文件后重试".into());
    }
    // Each attempt owns a new partial file; no existing file is truncated.
    let partial = folder.join(format!(
        "{}.{}.part",
        t.id,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&partial)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        unsafe {
            let session = Internet::new(WinHttpOpen(
                w!("RapooControl/CursorSkins"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            WinHttpSetTimeouts(session.0, 10000, 15000, 15000, 15000).map_err(|e| e.to_string())?;
            let connection = Internet::new(WinHttpConnect(session.0, w!("github.com"), 443, 0))?;
            let resource = wide(&format!("/{object}"));
            let request = Internet::new(WinHttpOpenRequest(
                connection.0,
                w!("GET"),
                PCWSTR(resource.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
            WinHttpSetOption(
                Some(request.0),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&policy.to_ne_bytes()),
            )
            .map_err(|e| e.to_string())?;
            WinHttpSendRequest(request.0, None, None, 0, 0, 0)
                .map_err(|e| format!("下载连接失败：{e}"))?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut())
                .map_err(|e| format!("无法获取下载响应：{e}"))?;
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
                return Err(format!("下载失败：HTTP {status}"));
            }
            let start = Instant::now();
            let mut last_event = Instant::now();
            let mut received = 0u64;
            let mut buffer = [0u8; 65536];
            loop {
                if state.cancel.load(Ordering::SeqCst) {
                    return Err("下载已取消".into());
                }
                if start.elapsed() > Duration::from_secs(300) {
                    return Err("下载超时，请重试".into());
                }
                let mut count = 0;
                WinHttpReadData(
                    request.0,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    &mut count,
                )
                .map_err(|e| format!("下载中断：{e}"))?;
                if count == 0 {
                    break;
                }
                received += count as u64;
                if received > t.bytes {
                    return Err("下载文件大小与目录不符".into());
                }
                file.write_all(&buffer[..count as usize])
                    .map_err(|e| e.to_string())?;
                if last_event.elapsed() > Duration::from_millis(300) {
                    publish(app, state, record(&t.id, "downloading", received, ""));
                    last_event = Instant::now();
                }
            }
            if state.cancel.load(Ordering::SeqCst) {
                return Err("下载已取消".into());
            }
            if received != t.bytes {
                return Err("下载不完整，请重试".into());
            }
        }
        file.sync_all().map_err(|e| e.to_string())?;
        Ok(())
    })();
    drop(file);
    let result = result.and_then(|()| {
        if !read_zip(&partial, t.bytes) {
            return Err("下载内容不是预期的 ZIP 压缩包".into());
        }
        if destination.exists() {
            return Err("同名文件已存在，请先打开皮肤目录检查".into());
        }
        fs::rename(&partial, &destination).map_err(|e| e.to_string())
    });
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

pub(crate) fn open_project_url(target: &str) -> Result<(), String> {
    shell_open(target)
}
fn shell_open(target: &str) -> Result<(), String> {
    let target = wide(target);
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        Err("无法打开，请稍后重试".into())
    } else {
        Ok(())
    }
}
#[tauri::command]
pub fn open_cursor_skin_link(id: String, license: bool) -> Result<(), String> {
    let t = theme(&id)?;
    shell_open(if license {
        &t.license_url
    } else {
        &t.repository
    })
}
#[tauri::command]
pub fn open_cursor_collection(id: String) -> Result<(), String> {
    let url = match id.as_str() {
        "personal" => "https://github.com/marcelofrau/personal-cursor-set",
        "anime" => "https://github.com/SamToki/Sam-Toki-Mouse-Cursors",
        _ => return Err("收集库不存在".into()),
    };
    shell_open(url)
}
#[tauri::command]
pub fn open_cursor_skin_folder(app: tauri::AppHandle, id: String) -> Result<(), String> {
    theme(&id)?;
    let folder = directory(&app)?;
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    shell_open(&folder.to_string_lossy())
}

fn plain_directory(path: &Path) -> Result<(), String> {
    use std::os::windows::fs::MetadataExt;
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
        return Err("皮肤目录不是普通本地目录".into());
    }
    Ok(())
}
fn remove_installed(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    plain_directory(path)?;
    // Only generated, flat files under this exact skin directory may be deleted.
    let entries = fs::read_dir(path)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    for entry in &entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((role, extension)) = name.rsplit_once('.') else {
            return Err("皮肤目录包含未知文件".into());
        };
        let metadata = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
        use std::os::windows::fs::MetadataExt;
        if !crate::cursor_package::ROLES.iter().any(|(r, _)| *r == role)
            || !["cur", "ani"].contains(&extension)
            || !metadata.is_file()
            || metadata.file_attributes() & 0x400 != 0
        {
            return Err("皮肤目录包含未知文件或链接".into());
        }
    }
    for entry in entries {
        fs::remove_file(entry.path()).map_err(|e| e.to_string())?;
    }
    fs::remove_dir(path).map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn enable_cursor_skin(
    app: tauri::AppHandle,
    id: String,
    state: tauri::State<'_, Arc<Downloads>>,
) -> Result<Vec<Download>, String> {
    let selected = theme(&id)?;
    let folder = directory(&app)?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = state
            .operation
            .lock()
            .map_err(|_| "皮肤操作状态异常，请重启客户端")?;
        if state.updating.load(Ordering::SeqCst) {
            return Err("正在安装更新，请稍候".into());
        }
        if state.busy.load(Ordering::SeqCst) {
            return Err("请先等待下载完成".into());
        }
        plain_directory(&folder)?;
        let package = folder.join(&selected.filename);
        if !read_zip(&package, selected.bytes) {
            return Err("皮肤包未下载完成，请重新下载".into());
        }
        let roles = crate::cursor_package::extract_roles_for(
            &fs::read(package).map_err(|e| e.to_string())?,
            &selected.layout,
        )?;
        let installed = folder.join(format!("installed-{}", selected.id));
        let mut files = BTreeMap::new();
        if installed.exists() {
            plain_directory(&installed)?;
        } else {
            fs::create_dir(&installed).map_err(|e| e.to_string())?;
        }
        for (role, (filename, data)) in roles {
            let path = installed.join(filename);
            if path.exists() {
                use std::os::windows::fs::MetadataExt;
                let metadata = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
                if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
                    return Err("指针文件不是普通本地文件".into());
                }
                if fs::read(&path).map_err(|e| e.to_string())? != data {
                    return Err("已安装指针内容不一致，请先删除该皮肤后重试".into());
                }
            } else {
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .map_err(|e| e.to_string())?;
                file.write_all(&data).map_err(|e| e.to_string())?;
            }
            files.insert(role, path);
        }
        crate::cursor_scheme::enable(&folder, &selected.id, &files)?;
        let mut records = state
            .records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        for item in records.values_mut() {
            item.enabled = false;
        }
        let mut item = record(&selected.id, "downloaded", selected.bytes, "");
        item.enabled = true;
        records.insert(selected.id, item);
        Ok(records.values().cloned().collect())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn delete_cursor_skin(
    app: tauri::AppHandle,
    id: String,
    state: tauri::State<'_, Arc<Downloads>>,
) -> Result<Vec<Download>, String> {
    let selected = theme(&id)?;
    let folder = directory(&app)?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = state
            .operation
            .lock()
            .map_err(|_| "皮肤操作状态异常，请重启客户端")?;
        if state.updating.load(Ordering::SeqCst) {
            return Err("正在安装更新，请稍候".into());
        }
        if state.busy.load(Ordering::SeqCst) {
            return Err("请先等待下载完成".into());
        }
        if folder.exists() {
            plain_directory(&folder)?;
        }
        crate::cursor_scheme::restore_for_delete(&folder, &selected.id)?;
        remove_installed(&folder.join(format!("installed-{}", selected.id)))?;
        let package = folder.join(&selected.filename);
        if package.exists() {
            fs::remove_file(package).map_err(|e| e.to_string())?;
        }
        state
            .records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .remove(&selected.id);
        let active = crate::cursor_scheme::active_id(&folder)?;
        let mut records = state
            .records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        for item in records.values_mut() {
            item.enabled = active.as_deref() == Some(&item.id);
        }
        Ok(records.values().cloned().collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_contains_only_unique_pinned_windows_packages() {
        let mut ids = std::collections::HashSet::new();
        for t in themes() {
            assert!(ids.insert(t.id.clone()));
            assert!(t
                .url
                .starts_with(&(t.repository.clone() + "/releases/download/v")));
            assert!(t.filename.to_lowercase().ends_with(".zip"));
            assert!(!t.filename.contains(['/', '\\']));
            assert!(t.bytes > 1000 && t.bytes < 64 * 1024 * 1024);
        }
        assert!(theme("../../settings.json").is_err());
    }
    #[test]
    fn status_rejects_incomplete_or_non_zip_packages() {
        let p = std::env::temp_dir().join(format!("rapoo-cursor-{}.zip", std::process::id()));
        fs::write(&p, b"PK\x03\x04test").unwrap();
        assert!(read_zip(&p, 8));
        assert!(!read_zip(&p, 9));
        fs::write(&p, b"<html>!!").unwrap();
        assert!(!read_zip(&p, 8));
        fs::remove_file(p).unwrap();
    }
}
