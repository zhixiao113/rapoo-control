use core::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
static DEVICE_EPOCH: AtomicU64 = AtomicU64::new(0);
pub fn device_epoch() -> u64 {
    DEVICE_EPOCH.load(Ordering::Relaxed)
}
pub fn note_device_event(message: u32, code: usize) {
    use windows::Win32::UI::WindowsAndMessaging::{
        PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, WM_DEVICECHANGE, WM_POWERBROADCAST,
    };
    // DBT_DEVNODES_CHANGED is broadcast to top-level windows. The existing OSD
    // owns that window even while hidden; no extra helper or UI is required.
    if (message == WM_DEVICECHANGE && code == 0x0007)
        || (message == WM_POWERBROADCAST
            && (code == PBT_APMRESUMEAUTOMATIC as usize || code == PBT_APMRESUMESUSPEND as usize))
    {
        DEVICE_EPOCH.fetch_add(1, Ordering::Relaxed);
    }
}
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, WAIT_OBJECT_0,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcessId, OpenEventW, OpenProcess,
    QueryFullProcessImageNameW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    SystemParametersInfoW, GA_ROOTOWNER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETMOUSESPEED,
    SPI_SETMOUSESPEED, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

struct Handle(HANDLE);
// Owned kernel handles can be used from multiple threads; Arc keeps them alive.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
pub struct AppInstance {
    _mutex: Handle,
    event: Handle,
    exit: Handle,
}
impl AppInstance {
    pub fn take_open_request(&self) -> bool {
        unsafe { WaitForSingleObject(self.event.0, 0) == WAIT_OBJECT_0 }
    }
    pub fn take_exit_request(&self) -> bool {
        unsafe { WaitForSingleObject(self.exit.0, 0) == WAIT_OBJECT_0 }
    }
}
pub fn single_instance() -> Result<Option<AppInstance>, String> {
    unsafe {
        let name = wide(r"Local\RapooControl.MT760");
        let event_name = wide(r"Local\RapooControl.MT760.Open");
        let mutex =
            Handle(CreateMutexW(None, false, PCWSTR(name.as_ptr())).map_err(|e| e.to_string())?);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(event_name.as_ptr())) {
                let event = Handle(event);
                let _ = SetEvent(event.0);
            }
            return Ok(None);
        }
        let event = Handle(
            CreateEventW(None, false, false, PCWSTR(event_name.as_ptr()))
                .map_err(|e| e.to_string())?,
        );
        let exit_name = wide(r"Local\RapooControl.MT760.InstallExit");
        let exit = Handle(
            CreateEventW(None, false, false, PCWSTR(exit_name.as_ptr()))
                .map_err(|e| e.to_string())?,
        );
        Ok(Some(AppInstance {
            _mutex: mutex,
            event,
            exit,
        }))
    }
}
pub fn foreground_window_id() -> usize {
    unsafe { GetForegroundWindow().0 as usize }
}
pub fn is_client_window(window_id: usize) -> bool {
    if window_id == 0 {
        return false;
    }
    unsafe {
        let window = HWND(window_id as *mut c_void);
        let owner = GetAncestor(window, GA_ROOTOWNER);
        let mut window_pid = 0;
        let mut owner_pid = 0;
        GetWindowThreadProcessId(window, Some(&mut window_pid));
        if !owner.0.is_null() {
            GetWindowThreadProcessId(owner, Some(&mut owner_pid));
        }
        let client_pid = GetCurrentProcessId();
        window_pid == client_pid || owner_pid == client_pid
    }
}

pub fn is_browser(process: &str) -> bool {
    [
        "chrome.exe",
        "msedge.exe",
        "firefox.exe",
        "brave.exe",
        "vivaldi.exe",
        "opera.exe",
        "arc.exe",
        "browser.exe",
        "360chrome.exe",
    ]
    .contains(&process)
}
pub fn foreground_title() -> String {
    let mut buffer = [0u16; 1024];
    let length = unsafe { GetWindowTextW(GetForegroundWindow(), &mut buffer) };
    String::from_utf16_lossy(&buffer[..length.max(0) as usize])
}

pub fn pointer_speed() -> Result<u32, String> {
    let mut value = 0u32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETMOUSESPEED,
            0,
            Some((&mut value as *mut u32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(value)
}
pub fn set_pointer_speed(value: u32) -> Result<u32, String> {
    if !(1..=20).contains(&value) {
        return Err("指针速度需为 1–20".into());
    }
    unsafe {
        SystemParametersInfoW(
            SPI_SETMOUSESPEED,
            0,
            Some(value as usize as *mut c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| e.to_string())?;
    }
    let readback = pointer_speed()?;
    if readback != value {
        return Err("Windows 指针速度回读不一致".into());
    }
    Ok(readback)
}
pub fn process_path_for_window(window_id: usize) -> Option<String> {
    unsafe {
        let window = HWND(window_id as *mut c_void);
        if window.0.is_null() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let process = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let mut buffer = [0u16; 32768];
        let mut size = buffer.len() as u32;
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
        .ok()?;
        crate::bindings::normalize_path(&String::from_utf16_lossy(&buffer[..size as usize])).ok()
    }
}
pub fn launcher_ancestors(
    roots: &[String],
    expected_path: &str,
) -> Vec<crate::process_tree::Process> {
    // Neither an unbound setup nor an unknown foreground path can inherit a
    // launcher rule. Avoid opening a process and allocating its path buffer.
    if roots.is_empty() || expected_path.is_empty() {
        return Vec::new();
    }
    use std::{
        collections::HashSet,
        sync::{Mutex, OnceLock},
        time::{Duration, Instant},
    };
    struct Cache {
        tree: crate::process_tree::Tree,
        refreshed: Instant,
        roots: Vec<String>,
    }
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Mutex::new(Cache {
            tree: Default::default(),
            refreshed: Instant::now() - Duration::from_secs(2),
            roots: Vec::new(),
        })
    });
    let Ok(mut cache) = cache.lock() else {
        return Vec::new();
    };
    // SAFETY: Windows fills owned, bounded buffers. Kernel and snapshot handles
    // are scoped by Handle; no target process memory is accessed.
    unsafe {
        let mut foreground_pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut foreground_pid));
        let Some((born, path)) = process_identity(foreground_pid) else {
            return Vec::new();
        };
        if path != expected_path {
            return Vec::new();
        }
        if cache.roots != roots || cache.refreshed.elapsed() >= Duration::from_secs(1) {
            let Ok(raw) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return Vec::new();
            };
            let snapshot = Handle(raw);
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut live = HashSet::new();
            let mut entries = Vec::new();
            if Process32FirstW(snapshot.0, &mut entry).is_ok() {
                loop {
                    live.insert(entry.th32ProcessID);
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|v| *v == 0)
                        .unwrap_or(entry.szExeFile.len());
                    entries.push((
                        entry.th32ProcessID,
                        entry.th32ParentProcessID,
                        String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase(),
                    ));
                    if live.len() >= 8192 || Process32NextW(snapshot.0, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let mut selected = if cache.roots == roots {
                cache.tree.tracked()
            } else {
                HashSet::new()
            };
            for (pid, _, name) in &entries {
                if roots.contains(name) {
                    selected.insert(*pid);
                }
            }
            for _ in 0..24 {
                let count = selected.len();
                for (pid, parent, _) in &entries {
                    if selected.contains(parent) {
                        selected.insert(*pid);
                    }
                }
                if count == selected.len() {
                    break;
                }
            }
            let processes = entries
                .into_iter()
                .filter(|(pid, _, _)| selected.contains(pid))
                .filter_map(|(pid, parent, _)| {
                    process_identity(pid).map(|(born, path)| crate::process_tree::Process {
                        pid,
                        parent,
                        born,
                        path,
                    })
                })
                .collect();
            cache.tree.refresh(processes, &live);
            cache.refreshed = Instant::now();
            cache.roots = roots.to_vec();
        }
        cache.tree.ancestors(foreground_pid, born)
    }
}
unsafe fn process_identity(pid: u32) -> Option<(u64, String)> {
    // SAFETY: query-only owned process handle and valid FILETIME/path buffers.
    use windows::Win32::{Foundation::FILETIME, System::Threading::GetProcessTimes};
    let process = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
    let mut born = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    GetProcessTimes(process.0, &mut born, &mut exit, &mut kernel, &mut user).ok()?;
    let mut buffer = vec![0u16; 32768];
    let mut len = buffer.len() as u32;
    QueryFullProcessImageNameW(
        process.0,
        PROCESS_NAME_WIN32,
        PWSTR(buffer.as_mut_ptr()),
        &mut len,
    )
    .ok()?;
    let path =
        crate::bindings::normalize_path(&String::from_utf16_lossy(&buffer[..len as usize])).ok()?;
    Some((
        (u64::from(born.dwHighDateTime) << 32) | u64::from(born.dwLowDateTime),
        path,
    ))
}
pub fn processes() -> Result<Vec<String>, String> {
    unsafe {
        let snapshot =
            Handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|e| e.to_string())?);
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut names = std::collections::BTreeSet::new();
        if Process32FirstW(snapshot.0, &mut entry).is_ok() {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase();
                if name.ends_with(".exe") {
                    names.insert(name);
                }
                if Process32NextW(snapshot.0, &mut entry).is_err() {
                    break;
                }
            }
        }
        Ok(names.into_iter().collect())
    }
}
pub fn autostart(enabled: bool) -> Result<(), String> {
    unsafe {
        let path = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let name = wide("RapooControl");
        let mut key = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        status.ok().map_err(|e| e.to_string())?;
        let result = if enabled {
            let exe = crate::installation::startup_executable();
            match exe {
                Ok(exe) => {
                    let command = wide(&format!("\"{}\" --background", exe.display()));
                    let data = std::slice::from_raw_parts(
                        command.as_ptr().cast::<u8>(),
                        command.len() * 2,
                    );
                    RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(data))
                        .ok()
                        .map_err(|e| e.to_string())
                }
                Err(e) => Err(e),
            }
        } else {
            let status = RegDeleteValueW(key, PCWSTR(name.as_ptr()));
            if status.0 == 2 {
                Ok(())
            } else {
                status.ok().map_err(|e| e.to_string())
            }
        };
        let _ = RegCloseKey(key);
        result
    }
}

#[cfg(test)]
mod focus_tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetDesktopWindow, WINDOW_EX_STYLE, WS_CHILD, WS_POPUP,
    };

    #[test]
    fn client_window_identity_includes_its_child_and_owned_dialog_without_exe_names() {
        unsafe {
            let root = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("STATIC"),
                windows::core::w!("Rapoo focus fixture"),
                WS_POPUP,
                0,
                0,
                100,
                100,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let child = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("STATIC"),
                windows::core::w!("Child"),
                WS_CHILD,
                0,
                0,
                10,
                10,
                Some(root),
                None,
                None,
                None,
            )
            .unwrap();
            let dialog = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("STATIC"),
                windows::core::w!("Owned dialog"),
                WS_POPUP,
                0,
                0,
                10,
                10,
                Some(root),
                None,
                None,
                None,
            )
            .unwrap();
            let result = [root, child, dialog].map(|window| is_client_window(window.0 as usize));
            let paths =
                [root, child, dialog].map(|window| process_path_for_window(window.0 as usize));
            let desktop_is_client = is_client_window(GetDesktopWindow().0 as usize);
            DestroyWindow(dialog).unwrap();
            DestroyWindow(child).unwrap();
            DestroyWindow(root).unwrap();
            assert_eq!(result, [true, true, true]);
            let executable =
                crate::bindings::normalize_path(std::env::current_exe().unwrap().to_str().unwrap())
                    .unwrap();
            assert!(paths.iter().all(|path| path.as_ref() == Some(&executable)));
            assert!(process_path_for_window(0).is_none());
            assert!(!desktop_is_client);
            assert!(!is_client_window(0));
        }
    }
}
