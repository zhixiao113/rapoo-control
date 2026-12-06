//! A short-lived copy of the current executable performs replacement only after
//! its verified parent exits. No shell, elevation, service or persistent helper.
use crate::updater::{file_hash, update_root, verify_exe, Prepared};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        },
    },
};

#[derive(Serialize, Deserialize)]
struct Ticket {
    parent: u32,
    target: PathBuf,
    previous_hash: String,
    digest: String,
    bytes: u64,
    version: String,
}
#[derive(Serialize, Deserialize)]
struct Ready {
    pid: u32,
}
#[derive(Serialize, Deserialize)]
struct Acknowledgement {
    pid: u32,
    version: String,
}
struct Parent(HANDLE);
impl Drop for Parent {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn plain_file(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
        return Err("更新文件类型无效".into());
    }
    Ok(())
}
fn json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    plain_file(path)?;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(32_769)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 32_768 {
        return Err("更新记录过大".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}
fn write_new(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(&serde_json::to_vec(value).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())
}
fn job(path: &Path) -> Result<PathBuf, String> {
    let root = fs::canonicalize(update_root()?).map_err(|e| e.to_string())?;
    let ticket = fs::canonicalize(path).map_err(|e| e.to_string())?;
    let folder = ticket.parent().ok_or("更新目录无效")?;
    if ticket.file_name().is_none_or(|s| s != "ticket.json")
        || folder.parent() != Some(root.as_path())
        || !folder
            .file_name()
            .is_some_and(|s| s.to_string_lossy().starts_with("job-"))
    {
        return Err("更新任务不在应用缓存目录".into());
    }
    plain_file(&ticket)?;
    Ok(folder.to_path_buf())
}
fn spawn(path: &Path) -> Command {
    let mut command = Command::new(path);
    command
        .current_dir(path.parent().unwrap_or(Path::new(".")))
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}
pub fn prepare(prepared: &Prepared) -> Result<(), String> {
    let target = fs::canonicalize(std::env::current_exe().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    plain_file(&target)?;
    verify_exe(
        &prepared.folder.join("package.exe"),
        prepared.bytes,
        &prepared.digest,
    )?;
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
    let next = semver::Version::parse(&prepared.version).map_err(|e| e.to_string())?;
    if !next.cmp_precedence(&current).is_gt() {
        return Err("已阻止安装相同或更旧版本".into());
    }
    let previous_hash = file_hash(&target)?;
    let ticket = prepared.folder.join("ticket.json");
    let helper = prepared.folder.join("helper.exe");
    let mut helper_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&helper)
        .map_err(|e| e.to_string())?;
    std::io::copy(
        &mut fs::File::open(&target).map_err(|e| e.to_string())?,
        &mut helper_file,
    )
    .map_err(|e| e.to_string())?;
    helper_file.sync_all().map_err(|e| e.to_string())?;
    drop(helper_file);
    if file_hash(&helper)? != previous_hash {
        return Err("更新助手校验失败".into());
    }
    write_new(
        &ticket,
        &Ticket {
            parent: std::process::id(),
            target,
            previous_hash,
            digest: prepared.digest.clone(),
            bytes: prepared.bytes,
            version: prepared.version.clone(),
        },
    )?;
    job(&ticket)?;
    let mut child = spawn(&helper)
        .arg("--apply-update")
        .arg(&ticket)
        .spawn()
        .map_err(|e| format!("无法启动更新助手：{e}"))?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(10) {
        if let Ok(ready) = json::<Ready>(&prepared.folder.join("ready.json")) {
            if ready.pid == child.id() {
                return Ok(());
            }
        }
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            return Err("更新助手未就绪，旧客户端保持运行".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    Err("更新助手准备超时，旧客户端保持运行".into())
}
fn parent(ticket: &Ticket) -> Result<Parent, String> {
    let process = Parent(
        unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                false,
                ticket.parent,
            )
        }
        .map_err(|e| e.to_string())?,
    );
    let mut buffer = vec![0; 32768];
    let mut len = buffer.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    }
    .map_err(|e| e.to_string())?;
    let actual = fs::canonicalize(PathBuf::from(String::from_utf16_lossy(
        &buffer[..len as usize],
    )))
    .map_err(|e| e.to_string())?;
    if actual != ticket.target || file_hash(&actual)? != ticket.previous_hash {
        return Err("更新目标与原客户端进程不匹配".into());
    }
    Ok(process)
}
fn replace(target: &Path, replacement: &Path, backup: Option<&Path>) -> Result<(), String> {
    if let Some(backup) = backup {
        if !backup.exists() {
            let mut saved = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(backup)
                .map_err(|e| e.to_string())?;
            std::io::copy(
                &mut fs::File::open(target).map_err(|e| e.to_string())?,
                &mut saved,
            )
            .map_err(|e| e.to_string())?;
            saved.sync_all().map_err(|e| e.to_string())?;
        }
        if file_hash(backup)? != file_hash(target)? {
            return Err("旧程序备份校验失败".into());
        }
    }
    // std::fs::rename uses MoveFileExW(REPLACE_EXISTING) on Windows. The
    // replacement is adjacent, so this is a same-volume atomic rename.
    fs::rename(replacement, target).map_err(|e| e.to_string())
}
fn rollback(target: &Path, backup: &Path, previous_hash: &str) -> Result<(), String> {
    if file_hash(target).ok().as_deref() == Some(previous_hash) {
        return Ok(());
    }
    if file_hash(backup)? != previous_hash {
        return Err("旧程序备份校验失败，已保留文件待恢复".into());
    }
    if target.exists() {
        replace(target, backup, None)?;
    } else {
        fs::rename(backup, target).map_err(|e| e.to_string())?;
    }
    if file_hash(target)? != previous_hash {
        return Err("旧程序恢复校验失败".into());
    }
    Ok(())
}
fn stop_child(child: &mut Child) -> Result<(), String> {
    if child.try_wait().map_err(|e| e.to_string())?.is_none() {
        child.kill().map_err(|e| e.to_string())?;
        child.wait().map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn install(folder: &Path, ticket_path: &Path, ticket: &Ticket) -> Result<(), String> {
    let target = &ticket.target;
    let id = folder.file_name().ok_or("更新任务无效")?.to_string_lossy();
    let adjacent = target.with_file_name(format!(".rapoo-{id}.new"));
    let backup = target.with_file_name(format!(".rapoo-{id}.bak"));
    plain_file(target)?;
    if file_hash(target)? != ticket.previous_hash {
        return Err("原程序已发生变化，请重新检查更新".into());
    }
    verify_exe(&folder.join("package.exe"), ticket.bytes, &ticket.digest)?;
    let mut temporary = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&adjacent)
        .map_err(|e| format!("程序所在目录不可写：{e}"))?;
    std::io::copy(
        &mut fs::File::open(folder.join("package.exe")).map_err(|e| e.to_string())?,
        &mut temporary,
    )
    .map_err(|e| e.to_string())?;
    temporary.sync_all().map_err(|e| e.to_string())?;
    drop(temporary);
    verify_exe(&adjacent, ticket.bytes, &ticket.digest)?;
    if backup.exists() {
        return Err("更新备份文件已存在，已停止替换".into());
    }
    let mut result = Err("程序文件仍被占用".to_owned());
    for _ in 0..20 {
        result = replace(target, &adjacent, Some(&backup));
        if result.is_ok() || !adjacent.exists() || !target.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    if let Err(error) = result {
        let recovery = rollback(target, &backup, &ticket.previous_hash);
        let _ = fs::remove_file(&adjacent);
        return Err(format!("程序替换失败：{error}；旧程序恢复：{recovery:?}"));
    }
    let launch: Result<(), String> = (|| {
        verify_exe(target, ticket.bytes, &ticket.digest)?;
        let mut child = {
            let mut command = spawn(target);
            #[cfg(debug_assertions)]
            if std::env::var_os("RAPOO_UPDATE_FIXTURE").is_some() {
                command.arg("--update-fixture-child");
            }
            command
                .arg("--update-ticket")
                .arg(ticket_path)
                .spawn()
                .map_err(|e| e.to_string())?
        };
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(30) {
            if let Ok(ack) = json::<Acknowledgement>(&folder.join("started.json")) {
                if ack.pid == child.id() && ack.version == ticket.version {
                    return Ok(());
                }
            }
            let running = match child.try_wait() {
                Ok(status) => status.is_none(),
                Err(error) => {
                    stop_child(&mut child)?;
                    return Err(error.to_string());
                }
            };
            if !running {
                return Err("新版本未完成启动".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        stop_child(&mut child)?;
        Err("新版本启动确认超时".into())
    })();
    if let Err(error) = launch {
        rollback(target, &backup, &ticket.previous_hash)?;
        return Err(format!("{error}，已恢复旧程序"));
    }
    // Preserve the old binary in the private update cache, not as another
    // launcher beside RapooControl.exe. Retain .bak if moving it fails.
    if fs::copy(&backup, folder.join("previous.exe")).is_ok()
        && file_hash(&folder.join("previous.exe")).ok().as_deref() == Some(&ticket.previous_hash)
    {
        let _ = fs::remove_file(&backup);
    }
    let _ = fs::remove_file(folder.join("package.exe"));
    Ok(())
}
pub fn helper(ticket_path: &Path) -> Result<(), String> {
    let folder = job(ticket_path)?;
    let ticket: Ticket = json(ticket_path)?;
    let own = fs::canonicalize(std::env::current_exe().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if own != folder.join("helper.exe") || file_hash(&own)? != ticket.previous_hash {
        return Err("更新助手身份不符".into());
    }
    let parent = parent(&ticket)?;
    verify_exe(&folder.join("package.exe"), ticket.bytes, &ticket.digest)?;
    write_new(
        &folder.join("ready.json"),
        &Ready {
            pid: std::process::id(),
        },
    )?;
    if unsafe { WaitForSingleObject(parent.0, 30_000) } != WAIT_OBJECT_0 {
        return Err("旧客户端未退出，已停止更新".into());
    }
    drop(parent);
    let result = install(&folder, ticket_path, &ticket);
    let receipt = serde_json::json!({"ok":result.is_ok(),"message":result.as_ref().err().cloned().unwrap_or_else(|| format!("已更新至 v{}", ticket.version))});
    let _ = write_new(&folder.join("result.json"), &receipt);
    if result.is_err() && file_hash(&ticket.target).ok().as_deref() == Some(&ticket.previous_hash) {
        let mut command = spawn(&ticket.target);
        #[cfg(debug_assertions)]
        if std::env::var_os("RAPOO_UPDATE_FIXTURE").is_some() {
            command.arg("--update-fixture-child");
        }
        let _ = command.arg("--update-result").arg(ticket_path).spawn();
    }
    result
}
fn argument(name: &str) -> Option<PathBuf> {
    let args: Vec<_> = std::env::args_os().collect();
    args.windows(2)
        .find(|a| a[0] == name)
        .map(|a| PathBuf::from(&a[1]))
}
pub fn confirm_startup() -> Result<(), String> {
    let Some(path) = argument("--update-ticket") else {
        return Ok(());
    };
    let folder = job(&path)?;
    let ticket: Ticket = json(&path)?;
    let own = fs::canonicalize(std::env::current_exe().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if own != ticket.target || file_hash(&own)? != ticket.digest {
        return Err("更新启动确认与程序不符".into());
    }
    let version = startup_version(&ticket);
    if version != ticket.version {
        return Err("更新程序版本不符".into());
    }
    write_new(
        &folder.join("started.json"),
        &Acknowledgement {
            pid: std::process::id(),
            version,
        },
    )
}
fn startup_version(ticket: &Ticket) -> String {
    #[cfg(debug_assertions)]
    if std::env::var_os("RAPOO_UPDATE_FIXTURE").is_some() {
        return ticket.version.clone();
    }
    let _ = ticket;
    env!("CARGO_PKG_VERSION").to_owned()
}
pub fn previous_result() -> Option<String> {
    let path = argument("--update-result")?;
    let folder = job(&path).ok()?;
    let ticket: Ticket = json(&path).ok()?;
    if fs::canonicalize(std::env::current_exe().ok()?).ok()? != ticket.target {
        return None;
    }
    let value: serde_json::Value = json(&folder.join("result.json")).ok()?;
    value["message"].as_str().map(str::to_owned)
}
pub fn dispatch() -> bool {
    if let Some(path) = argument("--apply-update") {
        if let Err(error) = helper(&path) {
            crate::log(&format!("更新未完成：{error}"));
        }
        return true;
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|s| s == "--update-fixture-parent")
        && std::env::var_os("RAPOO_UPDATE_FIXTURE").is_some()
    {
        let result = fixture_parent();
        if let Err(error) = result {
            crate::log(&format!("更新隔离验证失败：{error}"));
            std::process::exit(2);
        }
        return true;
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|s| s == "--update-fixture-child")
        && std::env::var_os("RAPOO_UPDATE_FIXTURE").is_some()
    {
        if std::env::var_os("RAPOO_UPDATE_FAIL_START").is_some() {
            return true;
        }
        if let Err(error) = confirm_startup() {
            crate::log(&error);
        }
        return true;
    }
    false
}
#[cfg(debug_assertions)]
fn fixture_parent() -> Result<(), String> {
    let root = update_root()?;
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let folder = root.join(format!("job-fixture-{}", std::process::id()));
    fs::create_dir(&folder).map_err(|e| e.to_string())?;
    let target = fs::canonicalize(std::env::current_exe().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    fs::copy(&target, folder.join("package.exe")).map_err(|e| e.to_string())?;
    // A harmless PE overlay gives the replacement a distinct hash without
    // executing production mode, opening HID, or using the user's settings.
    OpenOptions::new()
        .append(true)
        .open(folder.join("package.exe"))
        .map_err(|e| e.to_string())?
        .write_all(b"RAPOO-UPDATE-TEST-OVERLAY")
        .map_err(|e| e.to_string())?;
    let mut next = semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
    next.patch += 1;
    let prepared = Prepared {
        folder: folder.clone(),
        version: next.to_string(),
        digest: file_hash(&folder.join("package.exe"))?,
        bytes: fs::metadata(folder.join("package.exe"))
            .map_err(|e| e.to_string())?
            .len(),
    };
    write_new(
        &root.join("fixture.json"),
        &serde_json::json!({"folder":folder,"target":target,"before":file_hash(&target)?,"after":prepared.digest}),
    )?;
    prepare(&prepared)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_replacement_and_rollback_restore_the_exact_original_file() {
        let root = std::env::temp_dir().join(format!(
            "rapoo-replace-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let target = root.join("client.exe");
        let next = root.join("next.exe");
        let backup = root.join("old.bak");
        fs::write(&target, b"old client").unwrap();
        fs::write(&next, b"new client").unwrap();
        let hash = file_hash(&target).unwrap();
        replace(&target, &next, Some(&backup)).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new client");
        rollback(&target, &backup, &hash).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"old client");
        fs::remove_file(target).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
