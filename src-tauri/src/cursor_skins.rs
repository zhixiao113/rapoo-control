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
        Foundation::{GetLastError, ERROR_CANCELLED, HWND},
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
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub imported: bool,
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
        name: String::new(),
        imported: false,
    }
}

/// 本地导入皮肤的注册表条目（cursor-skins/imported.json）。
#[derive(Clone, Serialize, Deserialize)]
pub struct ImportedSkin {
    pub id: String,
    pub name: String,
    pub filename: String,
    pub bytes: u64,
}
fn imported_skins(folder: &Path) -> Result<Vec<ImportedSkin>, String> {
    let path = folder.join("imported.json");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
    if metadata.len() > 256 * 1024 {
        return Err("导入注册表过大".into());
    }
    let text = fs::read(&path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&text).map_err(|e| format!("读取导入注册表失败：{e}"))
}
fn save_imported(folder: &Path, skins: &[ImportedSkin]) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(skins).map_err(|e| e.to_string())?;
    let temporary = folder.join("imported.json.tmp");
    fs::write(&temporary, &text).map_err(|e| e.to_string())?;
    fs::rename(&temporary, folder.join("imported.json")).map_err(|e| e.to_string())
}
struct Resolved {
    id: String,
    name: String,
    filename: String,
    bytes: u64,
    layout: String,
    imported: bool,
}
/// 按 id 统一解析皮肤：目录主题或本地导入皮肤（id 以 local- 开头）。
fn resolve(folder: &Path, id: &str) -> Result<Resolved, String> {
    if id.starts_with("local-") {
        let entry = imported_skins(folder)?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| "皮肤不存在".to_string())?;
        return Ok(Resolved {
            id: entry.id,
            name: entry.name,
            filename: entry.filename,
            bytes: entry.bytes,
            layout: "windows".into(),
            imported: true,
        });
    }
    let t = theme(id)?;
    Ok(Resolved {
        id: t.id,
        name: String::new(),
        filename: t.filename,
        bytes: t.bytes,
        layout: t.layout,
        imported: false,
    })
}
fn short_hash(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))[..8].to_string()
}
fn imported_id(name: &str, hash: &str) -> String {
    let mut slug = String::new();
    for c in name.chars().map(|c| {
        if c.is_ascii_alphanumeric() {
            c.to_ascii_lowercase()
        } else {
            '-'
        }
    }) {
        if c == '-' && (slug.is_empty() || slug.ends_with('-')) {
            continue;
        }
        slug.push(c);
    }
    let slug: String = slug.trim_matches('-').chars().take(24).collect();
    let slug = if slug.is_empty() {
        "skin".to_string()
    } else {
        slug
    };
    format!("local-{slug}-{hash}")
}
fn display_name(source: &Path) -> String {
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "本地皮肤".into());
    let cleaned: String = stem
        .chars()
        .filter(|c| !c.is_control() && !['/', '\\', ':', '*', '?', '"', '<', '>', '|'].contains(c))
        .collect();
    let trimmed: String = cleaned.trim().chars().take(48).collect();
    if trimmed.is_empty() {
        "本地皮肤".into()
    } else {
        trimmed
    }
}
/// 扫描目录（含至多两层子目录）中可识别角色的指针文件；要求角色齐全且内容合法。
fn roles_from_directory(dir: &Path) -> Result<BTreeMap<String, (String, Vec<u8>)>, String> {
    use std::os::windows::fs::MetadataExt;
    let mut candidates: BTreeMap<String, (usize, PathBuf)> = BTreeMap::new();
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    let mut scanned = 0usize;
    while let Some((current, depth)) = stack.pop() {
        for entry in fs::read_dir(&current).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            let reparse = metadata.file_attributes() & 0x400 != 0;
            if metadata.is_dir() {
                if !reparse && depth < 2 {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            if !metadata.is_file() || reparse {
                continue;
            }
            scanned += 1;
            if scanned > 4096 {
                return Err("文件夹内文件过多".into());
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some((stem, ext)) = name.rsplit_once('.') else {
                continue;
            };
            let ext = ext.to_lowercase();
            if !["cur", "ani"].contains(&ext.as_str()) {
                continue;
            }
            let Some(role) = crate::cursor_package::match_imported_role(stem) else {
                continue;
            };
            match candidates.entry(role.to_string()) {
                std::collections::btree_map::Entry::Vacant(vacant) => {
                    vacant.insert((depth, path));
                }
                std::collections::btree_map::Entry::Occupied(mut occupied) => {
                    if depth < occupied.get().0 {
                        occupied.insert((depth, path));
                    }
                }
            }
        }
    }
    if candidates.len() < 15
        || !(candidates.contains_key("Arrow")
            && candidates.contains_key("Hand")
            && candidates.contains_key("IBeam"))
    {
        return Err(
            "文件夹没有完整的 Windows 指针角色文件（至少需要含 Arrow、Hand、IBeam 的 15 个角色）"
                .into(),
        );
    }
    let mut result = BTreeMap::new();
    for (role, (_, path)) in candidates {
        let data = fs::read(&path).map_err(|e| e.to_string())?;
        if data.len() > 8 * 1024 * 1024 {
            return Err(format!("{role} 指针文件过大"));
        }
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !crate::cursor_package::cursor_signature(&data, &ext) {
            return Err(format!("{role} 不是有效指针文件"));
        }
        result.insert(role.clone(), (format!("{role}.{ext}"), data));
    }
    Ok(result)
}
/// 把规范化角色文件写入 imported-{id}/ 并登记注册表；相同内容重复导入按同一 id 覆盖。
fn store_imported(
    folder: &Path,
    name: String,
    hash: String,
    roles: BTreeMap<String, (String, Vec<u8>)>,
) -> Result<ImportedSkin, String> {
    let id = imported_id(&name, &hash);
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let filename = format!("imported-{id}");
    let target = folder.join(&filename);
    if target.exists() {
        remove_installed(&target)?;
    }
    fs::create_dir(&target).map_err(|e| e.to_string())?;
    let mut bytes = 0u64;
    let stored = (|| -> Result<(), String> {
        for (file_name, data) in roles.values() {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(target.join(file_name))
                .map_err(|e| e.to_string())?;
            file.write_all(data).map_err(|e| e.to_string())?;
            bytes += data.len() as u64;
        }
        Ok(())
    })();
    if let Err(e) = stored {
        let _ = remove_installed(&target);
        return Err(e);
    }
    let entry = ImportedSkin {
        id: id.clone(),
        name: name.clone(),
        filename,
        bytes,
    };
    let mut skins = imported_skins(folder)?;
    skins.retain(|s| s.id != entry.id);
    skins.push(entry.clone());
    skins.sort_by(|a, b| a.id.cmp(&b.id));
    if let Err(e) = save_imported(folder, &skins) {
        let _ = remove_installed(&target);
        return Err(e);
    }
    Ok(entry)
}
fn import_zip(folder: &Path, source: &Path) -> Result<ImportedSkin, String> {
    use std::os::windows::fs::MetadataExt;
    if !source
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        return Err("仅支持 ZIP 压缩包".into());
    }
    let metadata = fs::symlink_metadata(source).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
        return Err("请选择普通的本地 ZIP 文件".into());
    }
    if metadata.len() > 64 * 1024 * 1024 {
        return Err("压缩包超过 64MB 上限".into());
    }
    let bytes = fs::read(source).map_err(|e| e.to_string())?;
    if bytes.len() < 4 || bytes[..4] != *b"PK\x03\x04" {
        return Err("文件不是有效的 ZIP 压缩包".into());
    }
    let mut layout_error = "压缩包没有完整的Windows指针角色文件".to_string();
    let mut detected = None;
    for layout in ["windows", "clickgen", "samtoki-btr"] {
        match crate::cursor_package::extract_roles_for(&bytes, layout) {
            Ok(roles) => {
                detected = Some(roles);
                break;
            }
            Err(e) => layout_error = e,
        }
    }
    let Some(roles) = detected else {
        return Err(format!("无法识别该压缩包：{layout_error}"));
    };
    let name = display_name(source);
    let hash = short_hash(&bytes);
    store_imported(folder, name, hash, roles)
}
fn import_folder(folder: &Path, source: &Path) -> Result<ImportedSkin, String> {
    use std::os::windows::fs::MetadataExt;
    let metadata = fs::symlink_metadata(source).map_err(|e| e.to_string())?;
    if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
        return Err("请选择普通的本地文件夹".into());
    }
    let roles = roles_from_directory(source)?;
    let name = display_name(source);
    let mut combined = Vec::new();
    for (file_name, data) in roles.values() {
        combined.extend_from_slice(file_name.as_bytes());
        combined.extend_from_slice(data);
    }
    let hash = short_hash(&combined);
    store_imported(folder, name, hash, roles)
}
/// 原生文件/文件夹选择对话框；用户取消时返回 None。
fn pick_import_path(owner: Option<usize>, folder_mode: bool) -> Result<Option<PathBuf>, String> {
    use windows::{
        core::HRESULT,
        Win32::{
            Foundation::RPC_E_CHANGED_MODE,
            System::Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
            },
            UI::Shell::{
                FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
                FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
            },
        },
    };
    struct ComGuard;
    impl Drop for ComGuard {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let _com = if hr == RPC_E_CHANGED_MODE {
        None // 线程已按 MTA 初始化，复用且不做 CoUninitialize
    } else if hr.is_err() {
        return Err(format!("初始化文件选择器失败：{hr}"));
    } else {
        Some(ComGuard)
    };
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("无法创建文件选择器：{e}"))?;
        let mut options = FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        options |= if folder_mode {
            FOS_PICKFOLDERS
        } else {
            FOS_FILEMUSTEXIST
        };
        dialog.SetOptions(options).map_err(|e| e.to_string())?;
        if folder_mode {
            let _ = dialog.SetTitle(w!("导入指针皮肤文件夹"));
        } else {
            let _ = dialog.SetTitle(w!("导入指针皮肤压缩包（ZIP）"));
        }
        let hwnd = owner.map(|o| HWND(o as *mut c_void));
        match dialog.Show(hwnd) {
            Ok(()) => {}
            Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => return Ok(None),
            Err(e) => return Err(format!("文件选择器异常关闭：{e}")),
        }
        let item = dialog.GetResult().map_err(|e| e.to_string())?;
        let raw = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| e.to_string())?;
        let path = PathBuf::from(String::from_utf16_lossy(raw.as_wide()));
        CoTaskMemFree(Some(raw.0 as *const c_void));
        if path.as_os_str().is_empty() {
            return Err("无法读取所选路径".into());
        }
        Ok(Some(path))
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
        let mut missing = Vec::new();
        for entry in imported_skins(&folder)? {
            if records
                .get(&entry.id)
                .is_some_and(|r| r.status == "downloading")
            {
                continue;
            }
            if folder.join(&entry.filename).is_dir() {
                let mut item = record(&entry.id, "downloaded", entry.bytes, "");
                item.name = entry.name.clone();
                item.imported = true;
                records.insert(entry.id.clone(), item);
            } else {
                records.remove(&entry.id);
                missing.push(entry.id);
            }
        }
        if !missing.is_empty() {
            let skins: Vec<ImportedSkin> = imported_skins(&folder)?
                .into_iter()
                .filter(|s| !missing.contains(&s.id))
                .collect();
            save_imported(&folder, &skins)?;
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
    let folder = directory(&app)?;
    resolve(&folder, &id)?;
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
    let folder = directory(&app)?;
    let selected = resolve(&folder, &id)?;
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
        let roles = if selected.imported {
            let source = folder.join(&selected.filename);
            if !source.is_dir() {
                return Err("导入的皮肤文件缺失，请重新导入".into());
            }
            roles_from_directory(&source)?
        } else {
            let package = folder.join(&selected.filename);
            if !read_zip(&package, selected.bytes) {
                return Err("皮肤包未下载完成，请重新下载".into());
            }
            crate::cursor_package::extract_roles_for(
                &fs::read(package).map_err(|e| e.to_string())?,
                &selected.layout,
            )?
        };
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
        item.name = selected.name.clone();
        item.imported = selected.imported;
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
    let folder = directory(&app)?;
    let selected = resolve(&folder, &id)?;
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
        if selected.imported {
            remove_installed(&folder.join(&selected.filename))?;
            let mut skins = imported_skins(&folder)?;
            skins.retain(|s| s.id != selected.id);
            save_imported(&folder, &skins)?;
        } else {
            let package = folder.join(&selected.filename);
            if package.exists() {
                fs::remove_file(package).map_err(|e| e.to_string())?;
            }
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
/// 取消启用：恢复启用前的指针方案，保留皮肤文件，可随时重新启用。
#[tauri::command]
pub async fn disable_cursor_skin(
    app: tauri::AppHandle,
    id: String,
    state: tauri::State<'_, Arc<Downloads>>,
) -> Result<Vec<Download>, String> {
    let folder = directory(&app)?;
    resolve(&folder, &id)?;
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
        crate::cursor_scheme::disable(&folder, &id)?;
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
#[derive(Serialize)]
pub struct ImportResult {
    pub cancelled: bool,
    pub records: Vec<Download>,
}
/// 导入本地指针皮肤：mode="file" 选择 ZIP，mode="folder" 选择文件夹；cancelled=true 表示用户取消。
#[tauri::command]
pub async fn import_cursor_skin(
    app: tauri::AppHandle,
    mode: String,
    state: tauri::State<'_, Arc<Downloads>>,
) -> Result<ImportResult, String> {
    if !["file", "folder"].contains(&mode.as_str()) {
        return Err("导入方式无效".into());
    }
    let folder = directory(&app)?;
    let owner = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .map(|hwnd| hwnd.0 as usize);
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
        let picked = pick_import_path(owner, mode == "folder")?;
        let Some(source) = picked else {
            return Ok(ImportResult {
                cancelled: true,
                records: Vec::new(),
            });
        };
        let imported = if mode == "folder" {
            import_folder(&folder, &source)?
        } else {
            import_zip(&folder, &source)?
        };
        let active = crate::cursor_scheme::active_id(&folder)?;
        let mut records = state
            .records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut item = record(&imported.id, "downloaded", imported.bytes, "");
        item.name = imported.name.clone();
        item.imported = true;
        records.insert(imported.id.clone(), item);
        for item in records.values_mut() {
            item.enabled = active.as_deref() == Some(&item.id);
        }
        Ok(ImportResult {
            cancelled: false,
            records: records.values().cloned().collect(),
        })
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
    fn imported_role_names_cover_windows_and_clickgen_conventions() {
        use crate::cursor_package::match_imported_role as role;
        assert_eq!(role("Arrow"), Some("Arrow"));
        assert_eq!(role("arrow"), Some("Arrow"));
        assert_eq!(role("Normal Select"), Some("Arrow"));
        assert_eq!(role("pointer"), Some("Arrow"));
        assert_eq!(role("default"), Some("Arrow"));
        assert_eq!(role("IBeam"), Some("IBeam"));
        assert_eq!(role("beam"), Some("IBeam"));
        assert_eq!(role("text"), Some("IBeam"));
        assert_eq!(role("Handwriting"), Some("NWPen"));
        assert_eq!(role("pen"), Some("NWPen"));
        assert_eq!(role("Working"), Some("AppStarting"));
        assert_eq!(role("work"), Some("AppStarting"));
        assert_eq!(role("Busy"), Some("Wait"));
        assert_eq!(role("spinner"), Some("Wait"));
        assert_eq!(role("Unavailiable"), Some("No"));
        assert_eq!(role("not allowed"), Some("No"));
        assert_eq!(role("Vertical"), Some("SizeNS"));
        assert_eq!(role("ns"), Some("SizeNS"));
        assert_eq!(role("Horizontal"), Some("SizeWE"));
        assert_eq!(role("ew"), Some("SizeWE"));
        assert_eq!(role("Diagonal_1"), Some("SizeNWSE"));
        assert_eq!(role("nwse"), Some("SizeNWSE"));
        assert_eq!(role("Diagonal_2"), Some("SizeNESW"));
        assert_eq!(role("nesw"), Some("SizeNESW"));
        assert_eq!(role("Move"), Some("SizeAll"));
        assert_eq!(role("size all"), Some("SizeAll"));
        assert_eq!(role("Alternate"), Some("UpArrow"));
        assert_eq!(role("up arrow"), Some("UpArrow"));
        assert_eq!(role("mirrored pointer"), Some("UpArrow"));
        assert_eq!(role("Hand"), Some("Hand"));
        assert_eq!(role("finger"), Some("Hand"));
        assert_eq!(role("Help"), Some("Help"));
        assert_eq!(role("help select"), Some("Help"));
        assert_eq!(role("Crosshair"), Some("Crosshair"));
        assert_eq!(role("precision select"), Some("Crosshair"));
        assert_eq!(role("Pin"), Some("Pin"));
        assert_eq!(role("Person"), Some("Person"));
        assert_eq!(role("people"), Some("Person"));
        assert_eq!(role("unknown-role"), None);
    }
    #[test]
    fn imported_id_builds_safe_unique_slugs() {
        assert_eq!(
            imported_id("My Skin!!", "abcd1234"),
            "local-my-skin-abcd1234"
        );
        assert_eq!(imported_id("？？？", "abcd1234"), "local-skin-abcd1234");
        assert_eq!(imported_id("a--b", "h"), "local-a-b-h");
        assert_eq!(imported_id("", "h"), "local-skin-h");
    }
    #[test]
    fn imported_registry_round_trips() {
        let dir = std::env::temp_dir().join(format!("rapoo-cursor-reg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(imported_skins(&dir).unwrap().is_empty());
        let entry = ImportedSkin {
            id: "local-demo-ab12cd34".into(),
            name: "演示".into(),
            filename: "imported-local-demo-ab12cd34".into(),
            bytes: 42,
        };
        save_imported(&dir, std::slice::from_ref(&entry)).unwrap();
        let loaded = imported_skins(&dir).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, entry.id);
        assert_eq!(loaded[0].bytes, 42);
        // 覆盖写：注册表仍可解析且不重复
        save_imported(&dir, std::slice::from_ref(&entry)).unwrap();
        assert_eq!(imported_skins(&dir).unwrap().len(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn store_imported_writes_normalized_files_and_registry() {
        let dir = std::env::temp_dir().join(format!("rapoo-cursor-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut roles = BTreeMap::new();
        roles.insert(
            "Arrow".to_string(),
            ("Arrow.cur".to_string(), vec![0u8, 0, 2, 0, 1, 0]),
        );
        let entry = store_imported(&dir, "测试皮肤".into(), "deadbeef".into(), roles).unwrap();
        assert_eq!(entry.id, "local-skin-deadbeef");
        assert!(dir.join(&entry.filename).join("Arrow.cur").exists());
        assert_eq!(imported_skins(&dir).unwrap().len(), 1);
        // 相同内容重复导入按同一 id 覆盖，不产生重复注册
        let mut again = BTreeMap::new();
        again.insert(
            "Arrow".to_string(),
            ("Arrow.cur".to_string(), vec![0u8, 0, 2, 0, 1, 0]),
        );
        let entry2 = store_imported(&dir, "测试皮肤".into(), "deadbeef".into(), again).unwrap();
        assert_eq!(entry2.id, entry.id);
        assert_eq!(imported_skins(&dir).unwrap().len(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn roles_from_directory_requires_complete_valid_roles() {
        let dir = std::env::temp_dir().join(format!("rapoo-cursor-dir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cur = [0u8, 0, 2, 0, 1, 0];
        for (role, _) in crate::cursor_package::ROLES.iter() {
            fs::write(dir.join(format!("{role}.cur")), cur).unwrap();
        }
        let found = roles_from_directory(&dir).unwrap();
        assert_eq!(found.len(), 17);
        assert_eq!(found["Arrow"].0, "Arrow.cur");
        // 缺失关键角色应失败
        fs::remove_file(dir.join("Hand.cur")).unwrap();
        fs::remove_file(dir.join("IBeam.cur")).unwrap();
        assert!(roles_from_directory(&dir).is_err());
        // 签名损坏应失败
        fs::write(dir.join("Hand.cur"), b"junk!!").unwrap();
        fs::write(dir.join("IBeam.cur"), cur).unwrap();
        assert!(roles_from_directory(&dir).is_err());
        // 浅层优先：子目录同名文件不覆盖根目录角色
        fs::write(dir.join("Hand.cur"), cur).unwrap();
        let nested = dir.join("sub");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("Hand.cur"), b"other!").unwrap();
        let found = roles_from_directory(&dir).unwrap();
        assert_eq!(found["Hand"].1, cur.to_vec());
        fs::remove_dir_all(&dir).unwrap();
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
