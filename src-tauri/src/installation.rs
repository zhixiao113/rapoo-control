//! Per-user installation identity. The installer owns deployment; the client
//! repairs its own entry points and redirects old standalone copies to it.
use serde::Serialize;
use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    core::{w, Interface, PCWSTR},
    Win32::{
        Foundation::CloseHandle,
        Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
            },
            Registry::*,
            Threading::{OpenEventW, OpenMutexW, SetEvent, EVENT_MODIFY_STATE, MUTEX_MODIFY_STATE},
        },
        UI::{
            Shell::{
                FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW,
                SHGetKnownFolderPath, ShellExecuteW, ShellLink, KNOWN_FOLDER_FLAG,
            },
            WindowsAndMessaging::*,
        },
    },
};
const INSTALL_KEY: &str = r"Software\RapooControl";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RapooControl";
fn wide(value: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.as_ref().encode_wide().chain(Some(0)).collect()
}
fn known(id: &windows::core::GUID) -> Result<PathBuf, String> {
    // SAFETY: the shell allocates a zero-terminated path; copy and free it once.
    unsafe {
        let text =
            SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).map_err(|e| e.to_string())?;
        let result = text
            .to_string()
            .map(PathBuf::from)
            .map_err(|e| e.to_string());
        CoTaskMemFree(Some(text.0.cast()));
        result
    }
}
pub fn default_directory() -> Result<PathBuf, String> {
    Ok(known(&FOLDERID_LocalAppData)?
        .join("Programs")
        .join("Rapoo Control"))
}
fn read_registry(key: &str, name: &str) -> Option<String> {
    let mut bytes = [0u16; 32768];
    let mut size = (bytes.len() * 2) as u32;
    // SAFETY: fixed HKCU key names, bounded UTF-16 output storage.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(wide(key).as_ptr()),
            PCWSTR(wide(name).as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    String::from_utf16(&bytes[..bytes.iter().position(|c| *c == 0)?]).ok()
}
fn write_registry(key: &str, name: &str, value: &str) -> Result<(), String> {
    // SAFETY: fixed HKCU app key, owned UTF-16 values, handle closed on all paths.
    unsafe {
        let mut handle = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide(key).as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut handle,
            None,
        )
        .ok()
        .map_err(|e| e.to_string())?;
        let text = wide(value);
        let bytes = std::slice::from_raw_parts(text.as_ptr().cast::<u8>(), text.len() * 2);
        let result = RegSetValueExW(
            handle,
            PCWSTR(wide(name).as_ptr()),
            None,
            REG_SZ,
            Some(bytes),
        )
        .ok()
        .map_err(|e| e.to_string());
        let _ = RegCloseKey(handle);
        result
    }
}
fn same_path(left: &Path, right: &Path) -> bool {
    let (Ok(left), Ok(right)) = (std::fs::canonicalize(left), std::fs::canonicalize(right)) else {
        return false;
    };
    left.as_os_str()
        .to_string_lossy()
        .eq_ignore_ascii_case(&right.as_os_str().to_string_lossy())
}
pub(crate) fn executable_version(path: &Path) -> Option<semver::Version> {
    // SAFETY: bounded, aligned version resource storage and validated pointers
    // returned inside it. This only reads the PE resource; it never runs it.
    unsafe {
        let path = wide(path);
        let size = GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None);
        if size == 0 || size > 1024 * 1024 {
            return None;
        }
        let mut bytes = vec![0u64; (size as usize).div_ceil(8)];
        GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, bytes.as_mut_ptr().cast()).ok()?;
        let mut value = std::ptr::null_mut();
        let mut length = 0;
        if !VerQueryValueW(bytes.as_ptr().cast(), w!("\\"), &mut value, &mut length).as_bool()
            || length < (std::mem::size_of::<VS_FIXEDFILEINFO>() as u32)
        {
            return None;
        }
        let info = *(value.cast::<VS_FIXEDFILEINFO>());
        if info.dwSignature != 0xfeef04bd {
            return None;
        }
        Some(semver::Version::new(
            u64::from(info.dwFileVersionMS >> 16),
            u64::from(info.dwFileVersionMS & 0xffff),
            u64::from(info.dwFileVersionLS >> 16),
        ))
    }
}
pub fn installed_executable() -> Option<PathBuf> {
    if read_registry(INSTALL_KEY, "InstalledBySetup").as_deref() != Some("1") {
        return None;
    }
    registered_executable(Path::new(&read_registry(INSTALL_KEY, "InstallDir")?))
}
fn registered_executable(directory: &Path) -> Option<PathBuf> {
    // Use the directory chosen in Setup, not a second hard-coded location.
    // Require an absolute, existing directory and a readable PE version.
    if !directory.is_absolute() || directory.parent().is_none() || !directory.is_dir() {
        return None;
    }
    let target = directory.join("RapooControl.exe");
    if !target.is_file() || executable_version(&target).is_none() {
        return None;
    }
    Some(target)
}
pub fn startup_executable() -> Result<PathBuf, String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(target) = installed_executable() {
        let current =
            semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
        if executable_version(&target).is_some_and(|installed| installed >= current) {
            return Ok(target);
        }
    }
    Ok(own)
}
fn should_forward(
    own: &Path,
    target: &Path,
    current: &semver::Version,
    installed: &semver::Version,
) -> bool {
    !same_path(own, target) && installed >= current
}
pub fn forward_to_installed() -> Result<bool, String> {
    // Helper/diagnostic/update-ticket arguments are never forwarded. The
    // explicit --portable option also keeps the standalone entry independent.
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|arg| arg != "--background") {
        return Ok(false);
    }
    let Some(target) = installed_executable() else {
        return Ok(false);
    };
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
    let Some(version) = executable_version(&target) else {
        return Ok(false);
    };
    if !should_forward(&own, &target, &current, &version) {
        return Ok(false);
    }
    Command::new(&target)
        .args(args)
        .current_dir(target.parent().ok_or("安装目录无效")?)
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(true)
}
pub fn runtime_available() -> bool {
    tauri::webview_version().is_ok()
}
fn open(target: &std::ffi::OsStr) -> Result<(), String> {
    // SAFETY: callers provide only a known local folder or a fixed HTTPS URL.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide(target).as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        Err("无法打开安装入口".into())
    } else {
        Ok(())
    }
}
pub fn ensure_runtime() -> bool {
    if runtime_available() {
        return true;
    }
    // Native guidance also works on machines without WebView2.
    let answer = unsafe {
        MessageBoxW(None,w!("Rapoo Control 需要 Microsoft Edge WebView2 Runtime 才能显示设置页面。\n\n安装版会自动引导安装；也可以现在打开 Microsoft 官方下载页面，安装后重新打开客户端。\n\n是否打开官方下载页面？"),w!("缺少 WebView2 Runtime"),MB_YESNO|MB_ICONINFORMATION)
    };
    if answer == IDYES {
        let _ = open(std::ffi::OsStr::new(
            "https://developer.microsoft.com/microsoft-edge/webview2/",
        ));
    }
    false
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub installed: bool,
    has_installed: bool,
    current_path: String,
    install_path: String,
    webview_version: Option<String>,
}
pub fn status() -> Result<Status, String> {
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    let target = installed_executable();
    Ok(Status {
        installed: target.as_ref().is_some_and(|p| same_path(p, &current)),
        has_installed: target.is_some(),
        current_path: current.display().to_string(),
        install_path: match target {
            Some(path) => path,
            None => default_directory()?.join("RapooControl.exe"),
        }
        .display()
        .to_string(),
        webview_version: tauri::webview_version().ok(),
    })
}
fn shortcut(path: &Path, target: &Path) -> Result<(), String> {
    unsafe {
        // SAFETY: called inside an initialized COM apartment. The fixed app
        // shortcut owns no arbitrary command arguments or executable content.
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        link.SetPath(PCWSTR(wide(target).as_ptr()))
            .map_err(|e| e.to_string())?;
        link.SetWorkingDirectory(PCWSTR(
            wide(target.parent().ok_or("安装目录无效")?).as_ptr(),
        ))
        .map_err(|e| e.to_string())?;
        link.SetIconLocation(PCWSTR(wide(target).as_ptr()), 0)
            .map_err(|e| e.to_string())?;
        link.SetDescription(w!("Rapoo Control · MT760"))
            .map_err(|e| e.to_string())?;
        let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        file.Save(PCWSTR(wide(path).as_ptr()), true)
            .map_err(|e| e.to_string())
    }
}
pub fn repair(start_at_login: bool) -> Result<Status, String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let target = installed_executable().ok_or("请先使用安装版完成安装")?;
    if !same_path(&own, &target) {
        return Err("请从已安装入口打开客户端后修复".into());
    }
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
    }
    let result = (|| {
        let menu = known(&FOLDERID_Programs)?.join("Rapoo Control");
        std::fs::create_dir_all(&menu).map_err(|e| e.to_string())?;
        shortcut(
            &known(&FOLDERID_Desktop)?.join("Rapoo Control.lnk"),
            &target,
        )?;
        shortcut(&menu.join("Rapoo Control.lnk"), &target)?;
        crate::platform::autostart(start_at_login)?;
        refresh_metadata()?;
        status()
    })();
    unsafe {
        CoUninitialize();
    }
    result
}
pub fn refresh_metadata() -> Result<(), String> {
    if installed_executable()
        .is_some_and(|p| std::env::current_exe().is_ok_and(|own| same_path(&own, &p)))
    {
        write_registry(UNINSTALL_KEY, "DisplayVersion", env!("CARGO_PKG_VERSION"))?;
    }
    Ok(())
}
pub fn open_installer() -> Result<(), String> {
    open(std::ffi::OsStr::new(&format!(
        "https://github.com/zhixiao113/rapoo-control/releases/download/v{}/RapooControl-Setup.exe",
        env!("CARGO_PKG_VERSION")
    )))
}
pub fn open_directory() -> Result<(), String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    open(own.parent().ok_or("程序目录无效")?.as_os_str())
}
pub fn request_install_exit() -> Result<(), String> {
    request_named_exit(
        r"Local\RapooControl.MT760",
        r"Local\RapooControl.MT760.InstallExit",
    )
}
fn request_named_exit(mutex_name: &str, event_name: &str) -> Result<(), String> {
    let mutex_name = wide(mutex_name);
    let event_name = wide(event_name);
    unsafe {
        let running = || -> bool {
            match OpenMutexW(MUTEX_MODIFY_STATE, false, PCWSTR(mutex_name.as_ptr())) {
                Ok(handle) => {
                    let _ = CloseHandle(handle);
                    true
                }
                Err(_) => false,
            }
        };
        if !running() {
            return Ok(());
        }
        let event =
            OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(event_name.as_ptr())).map_err(|_| {
                "旧版客户端暂不支持安装退出，请先在线更新，或从托盘退出后重试".to_string()
            })?;
        let result = SetEvent(event).map_err(|e| e.to_string());
        let _ = CloseHandle(event);
        result?;
        for _ in 0..200 {
            if !running() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err("客户端仍在完成操作，请稍后重试安装".into())
    }
}
pub fn dispatch() -> bool {
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--check-webview") {
        std::process::exit(if runtime_available() { 0 } else { 2 });
    }
    if args.iter().any(|arg| arg == "--prepare-installation") {
        match request_install_exit() {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                crate::log(&error);
                std::process::exit(3);
            }
        }
    }
    false
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installation_identity_uses_selected_directory_and_rejects_missing_or_relative_paths() {
        let root =
            std::env::temp_dir().join(format!("rapoo-custom-install-{}", std::process::id()));
        let selected = root.join("自选目录 with spaces");
        std::fs::create_dir_all(&selected).unwrap();
        let target = selected.join("RapooControl.exe");
        // A real PE fixture is copied, never executed, and no registry is changed.
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/release/RapooControl.exe");
        if fixture.is_file() {
            std::fs::copy(fixture, &target).unwrap();
            assert_eq!(registered_executable(&selected), Some(target.clone()));
        }
        assert!(registered_executable(Path::new("relative")).is_none());
        assert!(registered_executable(&root.join("missing")).is_none());
        std::fs::write(&target, b"not a PE").unwrap();
        assert!(registered_executable(&selected).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn redirect_requires_another_existing_path_and_never_downgrades() {
        let root = std::env::temp_dir().join(format!("rapoo-install-paths-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let own = root.join("portable.exe");
        let target = root.join("installed.exe");
        std::fs::write(&own, []).unwrap();
        std::fs::write(&target, []).unwrap();
        let version = semver::Version::new(0, 3, 51);
        assert!(!should_forward(&own, &own, &version, &version));
        assert!(!should_forward(
            &own,
            &target,
            &version,
            &semver::Version::new(0, 3, 50)
        ));
        assert!(should_forward(&own, &target, &version, &version));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn reads_own_pe_version_and_rejects_non_pe_without_executing() {
        let own = std::env::current_exe().unwrap();
        // Unit-test harness resources may be absent; production build is
        // checked separately in the staged installer validation.
        if let Some(version) = executable_version(&own) {
            assert_eq!(version.major, 0);
        }
        assert!(executable_version(Path::new("Cargo.toml")).is_none());
    }
    #[test]
    fn installer_exit_uses_an_isolated_event_and_waits_for_the_instance_handle() {
        use windows::Win32::{
            Foundation::WAIT_OBJECT_0,
            System::Threading::{CreateEventW, CreateMutexW, WaitForSingleObject},
        };
        let mutex_name = format!("Local\\RapooControl.InstallFixture.{}", std::process::id());
        let event_name = format!("{mutex_name}.Exit");
        assert!(request_named_exit(&mutex_name, &event_name).is_ok());
        unsafe {
            // SAFETY: unique fixture namespace; never opens production objects.
            let mutex = CreateMutexW(None, false, PCWSTR(wide(&mutex_name).as_ptr())).unwrap();
            assert!(request_named_exit(&mutex_name, &event_name)
                .unwrap_err()
                .contains("旧版"));
            let event =
                CreateEventW(None, false, false, PCWSTR(wide(&event_name).as_ptr())).unwrap();
            let sender = std::thread::spawn(move || request_named_exit(&mutex_name, &event_name));
            assert_eq!(WaitForSingleObject(event, 3000), WAIT_OBJECT_0);
            CloseHandle(mutex).unwrap();
            assert!(sender.join().unwrap().is_ok());
            CloseHandle(event).unwrap();
        }
    }
}
