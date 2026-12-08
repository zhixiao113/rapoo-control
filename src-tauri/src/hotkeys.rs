//! One event-driven Windows hotkey. No keyboard hook, polling or worker thread.
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT,
            },
            WindowsAndMessaging::*,
        },
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Shortcut {
    text: String,
    modifiers: u32,
    key: u32,
}
fn parse(text: &str) -> Result<Shortcut, String> {
    if text.len() > 80 {
        return Err("快捷键格式无效".into());
    }
    let mut parts: Vec<_> = text.split('+').collect();
    let key = parts.pop().unwrap_or_default();
    let mut modifiers = 0;
    for part in parts {
        let bit = match part {
            "Ctrl" => 2,
            "Shift" => 4,
            "Alt" => 1,
            "Win" => 8,
            _ => return Err("快捷键修饰键无效".into()),
        };
        if modifiers & bit != 0 {
            return Err("快捷键修饰键重复".into());
        }
        modifiers |= bit;
    }
    if modifiers & (1 | 2 | 8) == 0 {
        return Err("请至少使用 Ctrl、Alt 或 Win 中的一个修饰键".into());
    }
    let code = match key {
        "Space" => 0x20,
        "Tab" => 9,
        "Enter" => 13,
        "Escape" => 27,
        "Backspace" => 8,
        "Delete" => 46,
        "Home" => 36,
        "End" => 35,
        "PageUp" => 33,
        "PageDown" => 34,
        "ArrowLeft" => 37,
        "ArrowUp" => 38,
        "ArrowRight" => 39,
        "ArrowDown" => 40,
        _ if key.len() == 1 && key.as_bytes()[0].is_ascii_uppercase() => {
            u32::from(key.as_bytes()[0])
        }
        _ if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() => u32::from(key.as_bytes()[0]),
        _ => key
            .strip_prefix('F')
            .filter(|s| !s.starts_with('0'))
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| (1..=11).contains(n))
            .map(|n| 111 + n)
            .ok_or("不支持此按键；F12 由 Windows 保留，请选择其他键")?,
    };
    if modifiers & 8 != 0 && ["L", "U"].contains(&key) || modifiers & 3 == 3 && key == "Delete" {
        return Err("该组合由 Windows 保留，请选择其他快捷键".into());
    }
    let prefix = [("Ctrl", 2), ("Shift", 4), ("Alt", 1), ("Win", 8)]
        .into_iter()
        .filter(|(_, bit)| modifiers & bit != 0)
        .map(|(name, _)| name)
        .collect::<Vec<_>>()
        .join("+");
    Ok(Shortcut {
        text: format!("{prefix}+{key}"),
        modifiers,
        key: code,
    })
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Preference {
    shortcut: Option<String>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub shortcut: Option<String>,
    pub registered: bool,
    pub message: String,
    pub revision: u64,
}
struct Registration {
    window: HWND,
    id: i32,
    shortcut: Shortcut,
}
impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: registrations are owned and released on their GUI thread.
        unsafe {
            let _ = UnregisterHotKey(Some(self.window), self.id);
        }
    }
}
struct Service {
    window: HWND,
    path: PathBuf,
    preference: Preference,
    registration: Option<Registration>,
    next_id: i32,
    message: String,
    revision: u64,
    capturing: bool,
    callback: Rc<dyn Fn()>,
}
impl Drop for Service {
    fn drop(&mut self) {
        self.registration = None;
        // SAFETY: message-only window owned by this GUI thread.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}
impl Service {
    fn status(&self) -> Status {
        Status {
            shortcut: self.preference.shortcut.clone(),
            registered: self.registration.is_some(),
            message: self.message.clone(),
            revision: self.revision,
        }
    }
    fn register(&mut self, shortcut: Shortcut) -> Result<Registration, String> {
        if self.next_id > 0xbfff {
            return Err("快捷键修改次数过多，请重启客户端".into());
        }
        let id = self.next_id;
        self.next_id += 1;
        // SAFETY: valid private HWND, bounded application-owned ID and VK.
        unsafe {
            RegisterHotKey(
                Some(self.window),
                id,
                HOT_KEY_MODIFIERS(shortcut.modifiers | MOD_NOREPEAT.0),
                shortcut.key,
            )
        }
        .map_err(|_| "该快捷键已被其他应用占用或由系统保留，请更换组合键".to_string())?;
        Ok(Registration {
            window: self.window,
            id,
            shortcut,
        })
    }
    fn set(&mut self, text: Option<String>, revision: u64) -> Result<Status, String> {
        if revision != self.revision {
            return Err("快捷键设置已更新，请重新打开设置".into());
        }
        let shortcut = text.as_deref().map(parse).transpose()?;
        if shortcut.as_ref().is_some_and(|key| {
            self.registration
                .as_ref()
                .is_some_and(|r| &r.shortcut == key)
        }) {
            return Ok(self.status());
        }
        // Reserve the replacement while the previous binding remains active.
        // The new ID cannot dispatch until both registration and disk succeed.
        let replacement = shortcut.clone().map(|key| self.register(key)).transpose()?;
        let preference = Preference {
            shortcut: shortcut.map(|key| key.text),
        };
        persist(&self.path, &preference)?;
        self.registration = replacement;
        self.preference = preference;
        self.message.clear();
        self.revision += 1;
        Ok(self.status())
    }
}
fn persist(path: &Path, preference: &Preference) -> Result<(), String> {
    use std::io::Write;
    let temp = path.with_extension("json.tmp");
    let result = (|| {
        std::fs::create_dir_all(path.parent().ok_or("快捷键目录无效")?)
            .map_err(|e| e.to_string())?;
        let mut file = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec(preference).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        std::fs::rename(&temp, path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temp);
    }
    result
}
thread_local! { static SERVICE:RefCell<Option<Service>>=const { RefCell::new(None) }; }
unsafe extern "system" fn procedure(window: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_HOTKEY {
        let callback = SERVICE.with(|cell| {
            cell.borrow()
                .as_ref()
                .filter(|s| {
                    s.registration.as_ref().is_some_and(|r| {
                        r.id == wp.0 as i32
                            && lp.0 as u32 == (r.shortcut.key << 16 | r.shortcut.modifiers)
                    }) && !(s.capturing
                        && crate::platform::is_client_window(
                            crate::platform::foreground_window_id(),
                        ))
                })
                .map(|s| s.callback.clone())
        });
        if let Some(callback) = callback {
            callback();
        }
        LRESULT(0)
    } else {
        // SAFETY: pass unhandled messages back to Windows with unchanged args.
        DefWindowProcW(window, message, wp, lp)
    }
}
pub fn start(path: PathBuf, callback: impl Fn() + 'static) -> Result<Status, String> {
    stop();
    // SAFETY: setup and all access are on the GUI thread. Static procedure
    // outlives the private message-only window; no input hooks are installed.
    let window = unsafe {
        let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: w!("RapooControlLockHotkey"),
            ..Default::default()
        });
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("RapooControlLockHotkey"),
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|e| e.to_string())?
    };
    let loaded = (|| {
        if !path.exists() {
            return Ok(Preference::default());
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        if bytes.len() > 4096 {
            return Err("快捷键设置文件过大".into());
        }
        serde_json::from_slice::<Preference>(&bytes).map_err(|e| format!("快捷键设置无法读取：{e}"))
    })();
    let mut service = Service {
        window,
        path,
        preference: loaded.clone().unwrap_or_default(),
        registration: None,
        next_id: 1,
        message: loaded.err().unwrap_or_default(),
        revision: 0,
        capturing: false,
        callback: Rc::new(callback),
    };
    if let Some(text) = service.preference.shortcut.clone() {
        match parse(&text).and_then(|key| service.register(key)) {
            Ok(registration) => service.registration = Some(registration),
            Err(error) => service.message = error,
        }
    }
    let status = service.status();
    SERVICE.with(|cell| *cell.borrow_mut() = Some(service));
    Ok(status)
}
pub fn stop() {
    drop(SERVICE.with(|cell| cell.borrow_mut().take()));
}
pub fn status() -> Result<Status, String> {
    SERVICE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(Service::status)
            .ok_or("全局快捷键服务不可用".into())
    })
}
pub fn set(text: Option<String>, revision: u64) -> Result<Status, String> {
    SERVICE.with(|cell| {
        cell.borrow_mut()
            .as_mut()
            .ok_or("全局快捷键服务不可用")?
            .set(text, revision)
    })
}
pub fn capture(active: bool) {
    SERVICE.with(|cell| {
        if let Some(service) = cell.borrow_mut().as_mut() {
            service.capturing = active;
        }
    });
}
#[cfg(debug_assertions)]
pub(crate) fn smoke_dispatch() -> Result<(), String> {
    let (window, id, modifiers, key) = SERVICE
        .with(|cell| {
            let service = cell.borrow();
            let registration = service.as_ref()?.registration.as_ref()?;
            Some((
                registration.window,
                registration.id,
                registration.shortcut.modifiers,
                registration.shortcut.key,
            ))
        })
        .ok_or("smoke hotkey is not registered")?;
    // SAFETY: private fixture HWND and its registered ID. No keyboard input is
    // injected and no message is sent to another application's window.
    unsafe {
        SendMessageW(
            window,
            WM_HOTKEY,
            Some(WPARAM(id as usize)),
            Some(LPARAM(((key << 16) | modifiers) as isize)),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_rules_are_canonical_and_reject_reserved_or_plain_keys() {
        assert_eq!(
            parse("Alt+Ctrl+Shift+F8").unwrap().text,
            "Ctrl+Shift+Alt+F8"
        );
        assert_eq!(parse("Win+ArrowLeft").unwrap().key, 37);
        for key in [
            "A",
            "Shift+A",
            "Ctrl+Ctrl+K",
            "Ctrl+F12",
            "Win+L",
            "Ctrl+Alt+Delete",
            "Ctrl+Numpad1",
            "",
        ] {
            assert!(parse(key).is_err(), "{key}");
        }
    }
    #[test]
    fn native_conflict_persistence_rollback_stale_messages_and_restart() {
        use std::cell::Cell;
        let folder = std::env::temp_dir().join(format!("rapoo-hotkey-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("shortcut.json");
        let _ = std::fs::remove_file(&path);
        let count = Rc::new(Cell::new(0));
        let calls = count.clone();
        assert!(start(path.clone(), move || calls.set(calls.get() + 1))
            .unwrap()
            .shortcut
            .is_none());
        let first = [
            "Ctrl+Alt+Shift+F11",
            "Ctrl+Alt+Shift+F10",
            "Ctrl+Alt+Shift+F9",
        ]
        .iter()
        .find_map(|s| set(Some((*s).into()), 0).ok())
        .expect("one test hotkey must be free");
        let (window, id, key) = SERVICE.with(|s| {
            let s = s.borrow();
            let r = s.as_ref().unwrap().registration.as_ref().unwrap();
            (r.window, r.id, r.shortcut.clone())
        });
        unsafe {
            // SAFETY: private fixture window; no synthetic system keyboard input.
            assert!(RegisterHotKey(
                Some(window),
                0xbffe,
                HOT_KEY_MODIFIERS(key.modifiers),
                key.key
            )
            .is_err());
            SendMessageW(
                window,
                WM_HOTKEY,
                Some(WPARAM(id as usize)),
                Some(LPARAM(((key.key << 16) | key.modifiers) as isize)),
            );
        }
        assert_eq!(count.get(), 1);
        // Reserve another chord using a fixture window to reproduce another
        // application's conflict without changing its process or settings.
        let occupied = parse("Ctrl+Alt+Shift+F7").unwrap();
        let competitor = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                PCWSTR::null(),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
            .unwrap()
        };
        let competitor_registration = unsafe {
            RegisterHotKey(
                Some(competitor),
                1,
                HOT_KEY_MODIFIERS(occupied.modifiers),
                occupied.key,
            )
            .is_ok()
        };
        if competitor_registration {
            assert!(set(Some(occupied.text.clone()), first.revision).is_err());
            assert_eq!(status().unwrap().shortcut, first.shortcut);
            // Startup also preserves the saved shortcut while reporting that
            // the registration could not become active.
            let occupied_path = folder.join("occupied.json");
            persist(
                &occupied_path,
                &Preference {
                    shortcut: Some(occupied.text.clone()),
                },
            )
            .unwrap();
            stop();
            let startup = start(occupied_path, || {}).unwrap();
            assert_eq!(startup.shortcut.as_deref(), Some(occupied.text.as_str()));
            assert!(!startup.registered);
            assert!(startup.message.contains("占用"));
            stop();
            let calls = count.clone();
            let restored = start(path.clone(), move || calls.set(calls.get() + 1)).unwrap();
            assert!(restored.registered);
            assert_eq!(restored.shortcut, first.shortcut);
            unsafe {
                let _ = UnregisterHotKey(Some(competitor), 1);
            }
        }
        unsafe {
            DestroyWindow(competitor).unwrap();
        }
        // Re-query handles because the startup checks recreated the service.
        let (window, id) = SERVICE.with(|s| {
            let s = s.borrow();
            let r = s.as_ref().unwrap().registration.as_ref().unwrap();
            (r.window, r.id)
        });
        let first = status().unwrap();
        assert!(set(None, first.revision + 1).is_err());
        // A filesystem error must leave the old registered shortcut intact.
        SERVICE.with(|s| s.borrow_mut().as_mut().unwrap().path = folder.clone());
        assert!(set(None, first.revision).is_err());
        assert_eq!(status().unwrap().shortcut, first.shortcut);
        assert!(status().unwrap().registered);
        SERVICE.with(|s| s.borrow_mut().as_mut().unwrap().path = path.clone());
        set(None, first.revision).unwrap();
        unsafe {
            SendMessageW(
                window,
                WM_HOTKEY,
                Some(WPARAM(id as usize)),
                Some(LPARAM(((key.key << 16) | key.modifiers) as isize)),
            );
        }
        assert_eq!(
            count.get(),
            1,
            "queued old WM_HOTKEY cannot toggle after clear"
        );
        assert!(status().unwrap().shortcut.is_none());
        stop();
        assert!(start(path.clone(), || {}).unwrap().shortcut.is_none());
        stop();
        assert_eq!(
            serde_json::from_slice::<Preference>(&std::fs::read(path).unwrap())
                .unwrap()
                .shortcut,
            None
        );
        std::fs::remove_dir_all(folder).unwrap();
    }
}
