//! Message-only Raw Input listener, isolated on its own GUI thread.
use crate::polling_rate::{Message, Service};
use std::{
    collections::HashMap,
    ffi::c_void,
    mem::size_of,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::{
                GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT,
                RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_DEVNOTIFY, RIDEV_INPUTSINK,
                RIDEV_REMOVE, RIDI_DEVICENAME, RID_INPUT, RIM_TYPEMOUSE,
            },
            WindowsAndMessaging::*,
        },
    },
};
const CLASS: PCWSTR = w!("RapooControlPollingRate");
const WM_STOP: u32 = WM_APP + 91;
thread_local! {
    static SENDER: std::cell::RefCell<Option<mpsc::SyncSender<Message>>> = const { std::cell::RefCell::new(None) };
    static LAST: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    static DEVICES: std::cell::RefCell<HashMap<usize, bool>> = std::cell::RefCell::new(HashMap::new());
}

fn is_mt760_receiver(device: HANDLE) -> bool {
    if device.is_invalid() {
        return false;
    }
    // SAFETY: the device name is copied to an owned, bounded UTF-16 buffer.
    unsafe {
        let mut size = 0u32;
        GetRawInputDeviceInfoW(Some(device), RIDI_DEVICENAME, None, &mut size);
        if size == 0 || size > 2048 {
            return false;
        }
        let mut buffer = vec![0u16; size as usize];
        if GetRawInputDeviceInfoW(
            Some(device),
            RIDI_DEVICENAME,
            Some(buffer.as_mut_ptr().cast::<c_void>()),
            &mut size,
        ) == u32::MAX
        {
            return false;
        }
        let path = String::from_utf16_lossy(&buffer);
        let lower = path.to_lowercase();
        lower.contains("vid_24ae") && lower.contains("pid_1870")
    }
}
unsafe extern "system" fn procedure(window: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_INPUT {
        // SAFETY: RAWINPUT is queried from this message's lParam into an owned
        // bounded buffer. The listener never consumes or modifies the input.
        unsafe {
            let raw = HRAWINPUT(lp.0 as *mut c_void);
            let mut size = 0u32;
            if GetRawInputData(
                raw,
                RID_INPUT,
                None,
                &mut size,
                size_of::<RAWINPUTHEADER>() as u32,
            ) == 0
                && (size_of::<RAWINPUT>() as u32..=4096).contains(&size)
            {
                // GetRawInputData requires DWORD alignment. Vec<u8> only has
                // byte alignment, so store the payload in native words.
                let words = (size as usize).div_ceil(size_of::<usize>());
                let mut bytes = vec![0usize; words];
                if GetRawInputData(
                    raw,
                    RID_INPUT,
                    Some(bytes.as_mut_ptr().cast::<c_void>()),
                    &mut size,
                    size_of::<RAWINPUTHEADER>() as u32,
                ) == size
                {
                    let input = &*(bytes.as_ptr().cast::<RAWINPUT>());
                    if input.header.dwType == RIM_TYPEMOUSE.0 {
                        let device = input.header.hDevice.0 as usize;
                        let matches = DEVICES.with(|devices| {
                            if let Some(matches) = devices.borrow().get(&device) {
                                return *matches;
                            }
                            let matches = is_mt760_receiver(input.header.hDevice);
                            devices.borrow_mut().insert(device, matches);
                            matches
                        });
                        if !matches {
                            return DefWindowProcW(window, message, wp, lp);
                        }
                        let mouse = input.data.mouse;
                        if mouse.lLastX != 0 || mouse.lLastY != 0 {
                            let now = Instant::now();
                            let previous = LAST.with(|last| last.get());
                            let interval = previous.map_or(Duration::from_millis(1), |previous| {
                                now.saturating_duration_since(previous)
                            });
                            SENDER.with(|sender| {
                                if let Some(sender) = sender.borrow().as_ref() {
                                    if sender.try_send(Message::Move { at: now, interval }).is_ok()
                                    {
                                        LAST.with(|last| last.set(Some(now)));
                                    }
                                }
                            });
                        }
                    }
                }
            }
        }
        return unsafe { DefWindowProcW(window, message, wp, lp) };
    }
    if message == WM_INPUT_DEVICE_CHANGE {
        let device = lp.0 as usize;
        DEVICES.with(|devices| {
            devices.borrow_mut().remove(&device);
        });
        return LRESULT(0);
    }
    if message == WM_STOP {
        unsafe {
            let device = RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02,
                dwFlags: RIDEV_REMOVE,
                hwndTarget: HWND::default(),
            };
            let _ = RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32);
            let _ = DestroyWindow(window);
        }
        return LRESULT(0);
    }
    if message == WM_DESTROY {
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(window, message, wp, lp) }
}
pub fn start(service: Service) -> Service {
    let Some(sender) = service.sender() else {
        return service;
    };
    let (ready_tx, ready_rx) = mpsc::sync_channel(1);
    let (ready_ack_tx, ready_ack_rx) = mpsc::sync_channel(1);
    let startup_cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_cancelled = startup_cancelled.clone();
    let worker = thread::spawn(move || {
        let result: Result<HWND, String> = (|| unsafe {
            let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            });
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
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
            .map_err(|e| e.to_string())?;
            let device = RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02,
                dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
                hwndTarget: window,
            };
            if let Err(error) =
                RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32)
            {
                let _ = DestroyWindow(window);
                return Err(error.to_string());
            }
            Ok(window)
        })();
        match result {
            Ok(window) => {
                SENDER.with(|cell| *cell.borrow_mut() = Some(sender));
                if ready_tx.send(Ok(window.0 as usize)).is_err()
                    || ready_ack_rx.recv_timeout(Duration::from_secs(5)).is_err()
                    || worker_cancelled.load(std::sync::atomic::Ordering::Acquire)
                {
                    unsafe {
                        let device = RAWINPUTDEVICE {
                            usUsagePage: 0x01,
                            usUsage: 0x02,
                            dwFlags: RIDEV_REMOVE,
                            hwndTarget: HWND::default(),
                        };
                        let _ =
                            RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32);
                        let _ = DestroyWindow(window);
                    }
                    SENDER.with(|cell| *cell.borrow_mut() = None);
                    return;
                }
                unsafe {
                    let mut message = MSG::default();
                    loop {
                        let result = GetMessageW(&mut message, None, 0, 0);
                        if result.0 <= 0 {
                            break;
                        }
                        let _ = TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                    let device = RAWINPUTDEVICE {
                        usUsagePage: 0x01,
                        usUsage: 0x02,
                        dwFlags: RIDEV_REMOVE,
                        hwndTarget: HWND::default(),
                    };
                    let _ = RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32);
                    let _ = DestroyWindow(window);
                }
                SENDER.with(|cell| *cell.borrow_mut() = None);
            }
            Err(error) => {
                let _ = ready_tx.send(Err(error));
            }
        }
    });
    let window = match ready_rx.recv_timeout(Duration::from_secs(3)) {
        Ok(window) => window,
        Err(_) => match ready_rx.try_recv() {
            Ok(window) => window,
            Err(_) => {
                startup_cancelled.store(true, std::sync::atomic::Ordering::Release);
                crate::log_background("回报率输入监听启动超时");
                return service;
            }
        },
    };
    let _ = ready_ack_tx.send(());
    match window {
        Ok(window) => {
            service
                .window
                .store(window, std::sync::atomic::Ordering::Relaxed);
            let stop_window = service.window.clone();
            thread::spawn(move || {
                while stop_window.load(std::sync::atomic::Ordering::Relaxed) != 0 {
                    thread::sleep(Duration::from_millis(100));
                }
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(window as *mut c_void)),
                        WM_STOP,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
                let _ = worker.join();
            });
            service
        }
        Err(error) => {
            crate::log_background(&format!("回报率输入监听启动失败：{error}"));
            let _ = worker.join();
            service
        }
    }
}
