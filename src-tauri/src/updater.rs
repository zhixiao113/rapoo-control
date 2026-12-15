//! On-demand updates from this project's public GitHub Releases. No updater
//! thread or network work remains active between explicit user operations.
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::Emitter;
use windows::{
    core::{w, PCWSTR},
    Win32::Networking::WinHttp::*,
};

pub const REPOSITORY: &str = "https://github.com/zhixiao113/rapoo-control";
pub const UPDATE_PUBLIC_KEY: &str = "RWQQLnbEIJttk7TXw9Y63u+HjSgUb76tkGvwFBPl2GAIEmLvWHdOWSi+";
const MAX_SIGNATURE: u64 = 4096;
const API: &str = "https://api.github.com/repos/zhixiao113/rapoo-control/releases?per_page=100";
pub const MAX_EXE: u64 = 128 * 1024 * 1024;
#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    #[default]
    Stable,
    Prerelease,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub sequence: u64,
    pub phase: String,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub channel: Channel,
    pub notes: String,
    pub message: String,
    pub received: u64,
    pub total: u64,
    pub can_download: bool,
    pub can_install: bool,
}
impl Default for Status {
    fn default() -> Self {
        Self {
            sequence: 0,
            phase: "idle".into(),
            current_version: env!("CARGO_PKG_VERSION").into(),
            latest_version: None,
            channel: Channel::Stable,
            notes: String::new(),
            message: "点击检查更新，获取已发布版本。".into(),
            received: 0,
            total: 0,
            can_download: false,
            can_install: false,
        }
    }
}
#[derive(Clone)]
struct Candidate {
    version: Version,
    url: String,
    signature_url: String,
    bytes: u64,
    digest: String,
}
#[derive(Clone)]
pub struct Prepared {
    pub folder: PathBuf,
    pub version: String,
    pub digest: String,
    pub bytes: u64,
}
#[derive(Default)]
struct Session {
    status: Status,
    candidate: Option<Candidate>,
    prepared: Option<Prepared>,
}
#[derive(Default)]
pub struct Updater {
    busy: AtomicBool,
    cancel: AtomicBool,
    session: Mutex<Session>,
}
struct Busy<'a>(&'a AtomicBool);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}
impl Updater {
    pub(crate) fn prepare_setup_exit(
        &self,
        core: &crate::Controller,
        skins: &crate::cursor_skins::Downloads,
    ) -> Result<(), String> {
        let _busy = self.gate()?;
        let _skins = skins
            .operation
            .try_lock()
            .map_err(|_| "指针皮肤操作尚未完成")?;
        let _io = core.io.try_lock().map_err(|_| "鼠标设置尚未保存完成")?;
        core.updating.store(true, Ordering::SeqCst);
        skins.updating.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn gate(&self) -> Result<Busy<'_>, String> {
        self.busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| "更新操作正在进行，请稍候")?;
        Ok(Busy(&self.busy))
    }
    fn publish(&self, app: &tauri::AppHandle, edit: impl FnOnce(&mut Session)) -> Status {
        let status = {
            let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
            edit(&mut session);
            session.status.sequence += 1;
            session.status.clone()
        };
        let _ = app.emit("update-status", &status);
        status
    }
    fn failure(&self, app: &tauri::AppHandle, error: String) -> Status {
        self.publish(app, |s| {
            s.status.phase = if error == "下载已取消" {
                "cancelled"
            } else {
                "error"
            }
            .into();
            s.status.message = error;
        })
    }
}
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    #[serde(default)]
    body: Option<String>,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    state: String,
    browser_download_url: String,
    digest: Option<String>,
}
fn version(tag: &str) -> Option<Version> {
    if tag.len() > 96 {
        return None;
    }
    Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()
}
fn sha256(value: &str) -> Option<String> {
    let value = value.strip_prefix("sha256:")?;
    (value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| value.to_ascii_lowercase())
}
fn select_release(releases: &[Release], channel: Channel) -> Option<(&Release, Version)> {
    releases
        .iter()
        .filter_map(|r| {
            let v = version(&r.tag_name)?;
            if r.draft || (channel == Channel::Stable && (r.prerelease || !v.pre.is_empty())) {
                return None;
            }
            Some((r, v))
        })
        .max_by(|a, b| a.1.cmp_precedence(&b.1))
}
fn candidate(release: &Release, v: Version) -> Result<Candidate, String> {
    let mut matches = release
        .assets
        .iter()
        .filter(|a| a.name == "RapooControl.exe" && a.state == "uploaded");
    let asset = matches
        .next()
        .ok_or("该版本尚未发布 RapooControl.exe，请稍后重试或打开发布页面")?;
    if matches.next().is_some() || !(100_000..=MAX_EXE).contains(&asset.size) {
        return Err("发布包数量或大小不符合要求".into());
    }
    // Use an exact URL derived from the selected tag; remote JSON never chooses
    // an arbitrary executable URL, local path, filename or install arguments.
    if release
        .tag_name
        .bytes()
        .any(|b| !b.is_ascii_alphanumeric() && !b".-+".contains(&b))
    {
        return Err("版本标签无效".into());
    }
    let expected = format!(
        "{REPOSITORY}/releases/download/{}/RapooControl.exe",
        release.tag_name
    );
    if asset.browser_download_url != expected {
        return Err("更新包地址不属于本项目发布版本".into());
    }
    let digest = asset
        .digest
        .as_deref()
        .and_then(sha256)
        .ok_or("发布包缺少 GitHub SHA256 摘要，已阻止自动安装")?;
    let signature_name = format!("{}.minisig", asset.name);
    let mut signatures = release
        .assets
        .iter()
        .filter(|a| a.name == signature_name && a.state == "uploaded");
    let signature = signatures.next().ok_or("更新包缺少签名，已拒绝")?;
    if signatures.next().is_some()
        || !(1..=MAX_SIGNATURE).contains(&signature.size)
        || !allowed_url(&signature.browser_download_url, false)
        || signature.browser_download_url != format!("{expected}.minisig")
    {
        return Err("更新包签名地址、数量或大小无效".into());
    }
    Ok(Candidate {
        signature_url: signature.browser_download_url.clone(),
        version: v,
        url: expected,
        bytes: asset.size,
        digest,
    })
}
pub fn update_root() -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    if let Some(root) = std::env::var_os("RAPOO_UPDATE_TEST_ROOT") {
        return Ok(PathBuf::from(root));
    }
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("com.rapoo.control").join("updates"))
        .ok_or("无法定位更新缓存目录".into())
}
fn new_folder() -> Result<PathBuf, String> {
    let root = update_root()?;
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let folder = root.join(format!("job-{}-{nonce}", std::process::id()));
    fs::create_dir(&folder).map_err(|e| e.to_string())?;
    Ok(folder)
}
pub fn file_hash(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
pub fn verify_exe(path: &Path, bytes: u64, digest: &str) -> Result<(), String> {
    use std::os::windows::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file()
        || meta.file_attributes() & 0x400 != 0
        || meta.len() != bytes
        || bytes > MAX_EXE
    {
        return Err("更新包大小或文件类型不符".into());
    }
    if file_hash(path)? != digest {
        return Err("更新包 SHA256 校验失败，请重新下载".into());
    }
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut dos = [0; 64];
    file.read_exact(&mut dos).map_err(|e| e.to_string())?;
    let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap()) as u64;
    if &dos[..2] != b"MZ" || offset > bytes.saturating_sub(26) {
        return Err("更新包不是有效 Windows 程序".into());
    }
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| e.to_string())?;
    let mut pe = [0; 26];
    file.read_exact(&mut pe).map_err(|e| e.to_string())?;
    if &pe[..4] != b"PE\0\0" || pe[4..6] != [0x64, 0x86] || pe[24..26] != [0x0b, 0x02] {
        return Err("更新包不是适用的 Windows x64 程序".into());
    }
    Ok(())
}
fn verify_signature(key: &str, bytes: &[u8], signature: &str) -> Result<(), String> {
    let public = minisign_verify::PublicKey::from_base64(key)
        .map_err(|_| "更新公钥未配置或无效，已拒绝更新")?;
    let signature =
        minisign_verify::Signature::decode(signature).map_err(|_| "更新包签名格式无效")?;
    public
        .verify(bytes, &signature, false)
        .map_err(|_| "更新包签名校验失败".into())
}

fn verify_download(path: &Path, c: &Candidate) -> Result<(), String> {
    let mut signature = Vec::new();
    fetch(&c.signature_url, MAX_SIGNATURE, |chunk| {
        signature.extend_from_slice(chunk);
        Ok(())
    })?;
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(c.bytes + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 != c.bytes || format!("{:x}", Sha256::digest(&bytes)) != c.digest {
        return Err("更新包已更改".into());
    }
    verify_signature(
        UPDATE_PUBLIC_KEY,
        &bytes,
        std::str::from_utf8(&signature).map_err(|_| "签名编码无效")?,
    )
}
struct Internet(*mut core::ffi::c_void);
impl Internet {
    fn new(handle: *mut core::ffi::c_void) -> Result<Self, String> {
        if handle.is_null() {
            Err(windows::core::Error::from_thread().to_string())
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
fn allowed_url(url: &str, final_url: bool) -> bool {
    let Ok(url) = tauri::Url::parse(url) else {
        return false;
    };
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && match url.host_str() {
            Some("api.github.com" | "github.com") => true,
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com") => {
                final_url
            }
            _ => false,
        }
}
fn fetch(
    url: &str,
    limit: u64,
    mut chunk: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<u64, String> {
    if !allowed_url(url, false) {
        return Err("更新地址无效".into());
    }
    let parsed = tauri::Url::parse(url).map_err(|e| e.to_string())?;
    let host = wide(parsed.host_str().ok_or("更新地址无主机")?);
    let resource = wide(&format!(
        "{}{}",
        parsed.path(),
        parsed.query().map(|q| format!("?{q}")).unwrap_or_default()
    ));
    let started = Instant::now();
    unsafe {
        let session = Internet::new(WinHttpOpen(
            w!("RapooControl/Updater"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 10000, 15000, 15000, 15000).map_err(|e| e.to_string())?;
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
        let headers =
            wide("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
        WinHttpSendRequest(
            request.0,
            Some(&headers[..headers.len() - 1]),
            None,
            0,
            0,
            0,
        )
        .map_err(|e| format!("无法连接 GitHub：{e}"))?;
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
            return Err(if status == 403 || status == 429 {
                "GitHub 请求受到限制，请稍后重试".into()
            } else {
                format!("GitHub 请求失败：HTTP {status}")
            });
        }
        let mut final_buffer = [0u16; 8192];
        let mut final_len = (final_buffer.len() * 2) as u32;
        WinHttpQueryOption(
            request.0,
            WINHTTP_OPTION_URL,
            Some(final_buffer.as_mut_ptr().cast()),
            &mut final_len,
        )
        .map_err(|e| e.to_string())?;
        let end = final_buffer
            .iter()
            .position(|v| *v == 0)
            .unwrap_or(final_buffer.len());
        if !allowed_url(&String::from_utf16_lossy(&final_buffer[..end]), true) {
            return Err("更新下载跳转到未允许的主机".into());
        }
        let mut buffer = [0; 65536];
        let mut total = 0u64;
        loop {
            if started.elapsed() > Duration::from_secs(300) {
                return Err("更新下载超时".into());
            }
            let mut read = 0;
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            )
            .map_err(|e| e.to_string())?;
            if read == 0 {
                break;
            }
            total += read as u64;
            if total > limit {
                return Err("更新响应超过预期大小".into());
            }
            chunk(&buffer[..read as usize])?;
        }
        Ok(total)
    }
}
fn releases() -> Result<Vec<Release>, String> {
    let mut bytes = Vec::new();
    fetch(API, 2 * 1024 * 1024, |chunk| {
        bytes.extend_from_slice(chunk);
        Ok(())
    })?;
    serde_json::from_slice(&bytes).map_err(|e| format!("发布信息无法解析：{e}"))
}
#[cfg(debug_assertions)]
pub fn network_probe() -> Result<serde_json::Value, String> {
    let all = releases()?;
    let (release, latest) = select_release(&all, Channel::Stable).ok_or("没有已发布的正式版本")?;
    let candidate = candidate(release, latest.clone())?;
    let folder = new_folder()?;
    let path = folder.join("network-readonly.exe");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    let downloaded = fetch(&candidate.url, candidate.bytes, |chunk| {
        file.write_all(chunk).map_err(|e| e.to_string())
    })?;
    file.sync_all().map_err(|e| e.to_string())?;
    drop(file);
    verify_exe(&path, candidate.bytes, &candidate.digest)?;
    verify_download(&path, &candidate)?;
    Ok(
        serde_json::json!({"latest":latest.to_string(),"current":env!("CARGO_PKG_VERSION"),"downloaded":downloaded,"digest":candidate.digest,"verified":true,"executed":false}),
    )
}
fn check(app: &tauri::AppHandle, state: &Updater, channel: Channel) -> Status {
    state.publish(app, |s| {
        s.candidate = None;
        s.prepared = None;
        let sequence = s.status.sequence;
        s.status = Status {
            sequence,
            channel,
            phase: "checking".into(),
            message: "正在检查 GitHub 发布版本…".into(),
            ..Status::default()
        };
    });
    let result = (|| {
        let all = releases()?;
        let (release, latest) = select_release(&all, channel).ok_or("当前通道尚无可用发布版本")?;
        let current = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
        let newer = latest.cmp_precedence(&current).is_gt();
        let selected = if newer {
            Some(candidate(release, latest.clone()))
        } else {
            None
        };
        Ok::<_, String>(state.publish(app, |s| {
            s.status.latest_version = Some(latest.to_string());
            s.status.notes = release
                .body
                .as_deref()
                .unwrap_or("该版本未提供更新日志。")
                .chars()
                .take(32_000)
                .collect();
            s.status.phase = if newer { "available" } else { "current" }.into();
            match selected {
                Some(Ok(c)) => {
                    s.status.total = c.bytes;
                    s.status.can_download = true;
                    s.candidate = Some(c);
                    s.status.message = "发现新版本。下载完成后可选择安装并重启。".into();
                }
                Some(Err(e)) => {
                    s.status.phase = "unavailable".into();
                    s.status.message = e;
                }
                None => {
                    s.status.message = if latest.cmp_precedence(&current).is_lt() {
                        "当前本地版本高于已发布版本，无需更新。"
                    } else {
                        "当前已是此通道的最新版本。"
                    }
                    .into()
                }
            }
        }))
    })();
    result.unwrap_or_else(|e| state.failure(app, e))
}
#[tauri::command]
pub fn update_status(state: tauri::State<'_, Arc<Updater>>) -> Status {
    let mut status = state
        .session
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .status
        .clone();
    if status.phase == "idle" {
        if let Some(message) = crate::update_install::previous_result() {
            status.message = message;
        }
    }
    status
}
#[tauri::command]
pub async fn check_updates(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Updater>>,
    channel: Channel,
) -> Result<Status, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = state.gate()?;
        Ok(check(&app, &state, channel))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn cancel_update(state: tauri::State<'_, Arc<Updater>>) {
    state.cancel.store(true, Ordering::SeqCst);
}
#[tauri::command]
pub async fn download_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Updater>>,
) -> Result<Status, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = state.gate()?;
        let c = state
            .session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .candidate
            .clone()
            .ok_or("请先检查并选择可用更新")?;
        state.cancel.store(false, Ordering::SeqCst);
        state.publish(&app, |s| {
            s.prepared = None;
            s.status.phase = "downloading".into();
            s.status.received = 0;
            s.status.can_install = false;
            s.status.can_download = false;
            s.status.message = "正在下载更新包…".into();
        });
        let result: Result<Prepared, String> = (|| {
            let folder = new_folder()?;
            let partial = folder.join("package.part");
            let attempt = (|| {
                let mut file = OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&partial)
                    .map_err(|e| e.to_string())?;
                let mut received = 0u64;
                let mut notified = Instant::now();
                fetch(&c.url, c.bytes, |chunk| {
                    if state.cancel.load(Ordering::SeqCst) {
                        return Err("下载已取消".into());
                    }
                    file.write_all(chunk).map_err(|e| e.to_string())?;
                    received += chunk.len() as u64;
                    if notified.elapsed() >= Duration::from_millis(250) {
                        state.publish(&app, |s| s.status.received = received);
                        notified = Instant::now();
                    }
                    Ok(())
                })?;
                file.sync_all().map_err(|e| e.to_string())?;
                drop(file);
                if state.cancel.load(Ordering::SeqCst) {
                    return Err("下载已取消".into());
                }
                verify_exe(&partial, c.bytes, &c.digest)?;
                verify_download(&partial, &c)?;
                if state.cancel.load(Ordering::SeqCst) {
                    return Err("下载已取消".into());
                }
                fs::rename(&partial, folder.join("package.exe")).map_err(|e| e.to_string())?;
                Ok(Prepared {
                    folder: folder.clone(),
                    version: c.version.to_string(),
                    digest: c.digest.clone(),
                    bytes: c.bytes,
                })
            })();
            if attempt.is_err() {
                let _ = fs::remove_file(&partial);
            }
            attempt
        })();
        Ok(match result {
            Ok(prepared) => state.publish(&app, |s| {
                s.prepared = Some(prepared);
                s.status.received = c.bytes;
                s.status.can_install = true;
                s.status.phase = "ready".into();
                s.status.message =
                    "下载与 SHA256 校验完成。安装将自动重启客户端，配置与皮肤保留。".into();
            }),
            Err(e) => {
                state.publish(&app, |s| s.status.can_download = true);
                state.failure(&app, e)
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn install_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Updater>>,
    core: tauri::State<'_, Arc<crate::Controller>>,
    skins: tauri::State<'_, Arc<crate::cursor_skins::Downloads>>,
) -> Result<(), String> {
    let state = state.inner().clone();
    let core = core.inner().clone();
    let install_app = app.clone();
    let skins = skins.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = state.gate()?;
        let _skins = skins
            .operation
            .try_lock()
            .map_err(|_| "指针皮肤正在处理，请完成后再安装更新")?;
        let _io = core
            .io
            .try_lock()
            .map_err(|_| "鼠标设置正在保存，请完成后再安装更新")?;
        core.updating.store(true, Ordering::SeqCst);
        skins.updating.store(true, Ordering::SeqCst);
        let result: Result<(), String> = (|| {
            let prepared = state
                .session
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .prepared
                .clone()
                .ok_or("请先下载并校验更新")?;
            crate::update_install::prepare(&prepared)?;
            state.publish(&install_app, |s| {
                s.status.phase = "installing".into();
                s.status.message = "正在重启并安装更新…".into();
            });
            Ok(())
        })();
        if result.is_err() {
            core.updating.store(false, Ordering::SeqCst);
            skins.updating.store(false, Ordering::SeqCst);
            state.publish(&install_app, |s| {
                s.prepared = None;
                s.status.can_install = false;
                s.status.can_download = s.candidate.is_some();
            });
            if let Err(error) = &result {
                state.failure(&install_app, error.clone());
            }
        }
        result
    })
    .await
    .map_err(|e| e.to_string())??;
    app.exit(0);
    Ok(())
}
#[tauri::command]
pub fn open_project_link(destination: String) -> Result<(), String> {
    let suffix = match destination.as_str() {
        "repository" => "",
        "issues" => "/issues",
        "releases" => "/releases",
        "license" => "/blob/main/LICENSE",
        "website" => {
            return crate::cursor_skins::open_project_url(
                "https://zhixiao113.github.io/rapoo-control/",
            );
        }
        "developer" => {
            return crate::cursor_skins::open_project_url("https://github.com/zhixiao113");
        }
        "email" => {
            return crate::cursor_skins::open_project_url("mailto:2893653041@qq.com");
        }
        _ => return Err("项目链接无效".into()),
    };
    crate::cursor_skins::open_project_url(&format!("{REPOSITORY}{suffix}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn setup_exit_waits_for_existing_operations_and_only_then_freezes_mutations() {
        let core = crate::Controller::new(std::env::temp_dir().join(format!(
            "rapoo-setup-gate-unused-{}.json",
            std::process::id()
        )))
        .unwrap();
        let skins = crate::cursor_skins::Downloads::default();
        let updater = Updater::default();
        {
            let _io = core.io.lock().unwrap();
            assert!(updater.prepare_setup_exit(&core, &skins).is_err());
        }
        {
            let _skins = skins.operation.lock().unwrap();
            assert!(updater.prepare_setup_exit(&core, &skins).is_err());
        }
        {
            let _updater = updater.gate().unwrap();
            assert!(updater.prepare_setup_exit(&core, &skins).is_err());
        }
        assert!(!core.updating.load(Ordering::SeqCst));
        assert!(!skins.updating.load(Ordering::SeqCst));
        updater.prepare_setup_exit(&core, &skins).unwrap();
        assert!(core.updating.load(Ordering::SeqCst));
        assert!(skins.updating.load(Ordering::SeqCst));
    }
    // Public prehashed vector from minisign-verify 0.3.0 (unsigned first line replaced).
    const TEST_KEY: &str = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const TEST_SIG: &str = "test vector
RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=
trusted comment: timestamp:1633700835\tfile:test\tprehashed
wLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==";

    #[test]
    fn signature_release_public_key_parses() {
        minisign_verify::PublicKey::from_base64(UPDATE_PUBLIC_KEY).unwrap();
        assert!(verify_signature(UPDATE_PUBLIC_KEY, b"test", TEST_SIG).is_err());
    }
    #[test]
    fn signature_valid() {
        verify_signature(TEST_KEY, b"test", TEST_SIG).unwrap();
    }
    #[test]
    fn signature_rejects_tampering() {
        assert!(verify_signature(TEST_KEY, b"Test", TEST_SIG).is_err());
    }
    #[test]
    fn signature_rejects_placeholder() {
        assert!(verify_signature("REPLACE_WITH_MINISIGN_PUBLIC_KEY", b"test", TEST_SIG).is_err());
    }
    #[test]
    fn signature_required() {
        let mut r = release("v1.0.0", false);
        r.assets.pop();
        assert_eq!(
            candidate(&r, Version::new(1, 0, 0)).err().as_deref(),
            Some("更新包缺少签名，已拒绝")
        );
    }
    #[test]
    fn signature_rejects_foreign_url() {
        let mut r = release("v1.0.0", false);
        r.assets[1].browser_download_url = "https://example.org/RapooControl.exe.minisig".into();
        assert!(candidate(&r, Version::new(1, 0, 0)).is_err());
    }
    fn release(tag: &str, prerelease: bool) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease,
            body: None,
            assets: vec![
                Asset {
                    name: "RapooControl.exe".into(),
                    size: 1_000_000,
                    state: "uploaded".into(),
                    browser_download_url: format!(
                        "{REPOSITORY}/releases/download/{tag}/RapooControl.exe"
                    ),
                    digest: Some(format!("sha256:{}", "a".repeat(64))),
                },
                Asset {
                    name: "RapooControl.exe.minisig".into(),
                    size: 300,
                    state: "uploaded".into(),
                    browser_download_url: format!(
                        "{REPOSITORY}/releases/download/{tag}/RapooControl.exe.minisig"
                    ),
                    digest: None,
                },
            ],
        }
    }
    #[test]
    fn channels_compare_semver_not_api_order_and_never_pick_a_draft() {
        let mut draft = release("v9.0.0", false);
        draft.draft = true;
        let list = vec![
            release("v0.3.9", false),
            release("v0.3.10", false),
            release("v0.4.0-beta.2", true),
            draft,
        ];
        assert_eq!(
            select_release(&list, Channel::Stable)
                .unwrap()
                .1
                .to_string(),
            "0.3.10"
        );
        assert_eq!(
            select_release(&list, Channel::Prerelease)
                .unwrap()
                .1
                .to_string(),
            "0.4.0-beta.2"
        );
        assert!(Version::parse("0.3.32")
            .unwrap()
            .cmp_precedence(&Version::parse("0.3.23").unwrap())
            .is_gt());
    }
    #[test]
    fn assets_require_exact_repository_url_size_and_github_digest() {
        let mut r = release("v0.4.0", false);
        r.assets.push(Asset {
            name: "RapooControl-Setup.exe".into(),
            size: 2_000_000,
            state: "uploaded".into(),
            browser_download_url: format!(
                "{REPOSITORY}/releases/download/v0.4.0/RapooControl-Setup.exe"
            ),
            digest: Some(format!("sha256:{}", "b".repeat(64))),
        });
        assert!(candidate(&r, version(&r.tag_name).unwrap()).is_ok());
        assert!(candidate(&r, version(&r.tag_name).unwrap())
            .unwrap()
            .url
            .ends_with("/RapooControl.exe"));
        r.assets[0].digest = None;
        assert!(candidate(&r, version(&r.tag_name).unwrap()).is_err());
        r.assets[0].digest = Some(format!("sha256:{}", "a".repeat(64)));
        r.assets[0].browser_download_url = "https://example.com/RapooControl.exe".into();
        assert!(candidate(&r, version(&r.tag_name).unwrap()).is_err());
        for url in [
            "http://github.com/x",
            "https://github.com.evil.test/x",
            "https://user@github.com/x",
            "file:///a.exe",
        ] {
            assert!(!allowed_url(url, true));
        }
        assert!(allowed_url(
            "https://release-assets.githubusercontent.com/x",
            true
        ));
        assert!(!allowed_url(
            "https://release-assets.githubusercontent.com/x",
            false
        ));
    }
    #[test]
    fn release_notes_are_data_and_sha256_is_strict() {
        assert_eq!(
            sha256(&format!("sha256:{}", "A".repeat(64))).unwrap(),
            "a".repeat(64)
        );
        assert!(sha256("sha256:1234").is_none());
        assert!(version("v0.3.33;calc.exe").is_none());
    }
    #[test]
    fn executable_verification_rejects_truncation_tampering_and_wrong_architecture() {
        let root = std::env::temp_dir().join(format!("rapoo-exe-check-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("package.exe");
        let mut bytes = vec![0u8; 256];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&64u32.to_le_bytes());
        bytes[64..68].copy_from_slice(b"PE\0\0");
        bytes[68..70].copy_from_slice(&[0x64, 0x86]);
        bytes[88..90].copy_from_slice(&[0x0b, 0x02]);
        fs::write(&path, &bytes).unwrap();
        let hash = file_hash(&path).unwrap();
        assert!(verify_exe(&path, 256, &hash).is_ok());
        assert!(verify_exe(&path, 257, &hash).is_err());
        bytes[100] = 1;
        fs::write(&path, &bytes).unwrap();
        assert!(verify_exe(&path, 256, &hash).is_err());
        bytes[68] = 0x4c;
        fs::write(&path, &bytes).unwrap();
        assert!(verify_exe(&path, 256, &file_hash(&path).unwrap()).is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
