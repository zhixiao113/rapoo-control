#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod actions;
mod applications;
mod auto_switch;
mod battery;
mod battery_status;
mod bindings;
mod connection;
mod controller;
mod cursor_package;
mod cursor_previews;
mod cursor_scheme;
mod cursor_skins;
mod cursor_thumbnail;
mod hid;
mod hotkeys;
#[cfg(debug_assertions)]
mod hotkeys_smoke;
mod installation;
mod low_battery;
mod platform;
mod polling_input;
mod polling_rate;
mod process_tree;
pub use polling_rate::Service as PollingService;
mod protocol;
#[cfg(debug_assertions)]
mod resource_probe;
mod switch_notice;
mod switch_popup;
mod taskbar;
#[cfg(debug_assertions)]
mod taskbar_lifecycle;
mod update_install;
mod updater;

use controller::{Controller, Snapshot, StateView, UiState, NORMAL_MOUSE_KEYS};
use std::{
    io::Write,
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager};

fn log(message: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("rapoo-control.log"))
    {
        let _ = writeln!(file, "{message}");
    }
}
pub(crate) fn log_background(message: &str) {
    log(message);
}
async fn task<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn read_snapshot(core: tauri::State<'_, Arc<Controller>>) -> Result<Snapshot, String> {
    let core = core.inner().clone();
    task(move || core.read()).await
}
#[tauri::command]
async fn load_state(core: tauri::State<'_, Arc<Controller>>) -> Result<StateView, String> {
    let core = core.inner().clone();
    task(move || core.view()).await
}
#[tauri::command]
async fn installation_status() -> Result<installation::Status, String> {
    task(installation::status).await?
}
#[tauri::command]
async fn installation_action(
    app: tauri::AppHandle,
    action: String,
) -> Result<installation::Status, String> {
    let core = app.state::<Arc<Controller>>().inner().clone();
    task(move || {
        match action.as_str() {
            "installer" => installation::open_installer()?,
            "folder" => installation::open_directory()?,
            "repair" => {
                let _io = core.io.lock().map_err(|_| "设备状态锁不可用")?;
                if core.updating.load(Ordering::SeqCst) {
                    return Err("正在安装更新，请稍候".into());
                }
                let enabled = core
                    .saved
                    .lock()
                    .map_err(|_| "配置状态锁不可用")?
                    .ui
                    .as_ref()
                    .is_some_and(|ui| ui.settings.start_at_login);
                return installation::repair(enabled);
            }
            _ => return Err("安装操作无效".into()),
        }
        installation::status()
    })
    .await?
}
#[tauri::command]
async fn initialize_state(
    core: tauri::State<'_, Arc<Controller>>,
    ui: UiState,
) -> Result<StateView, String> {
    let core = core.inner().clone();
    task(move || core.initialize(ui)).await?
}
#[tauri::command]
async fn apply_profile(
    core: tauri::State<'_, Arc<Controller>>,
    id: String,
) -> Result<StateView, String> {
    let core = core.inner().clone();
    task(move || core.apply_profile(&id)).await?
}
#[tauri::command]
async fn save_state(
    core: tauri::State<'_, Arc<Controller>>,
    ui: UiState,
    revision: Option<u64>,
) -> Result<StateView, String> {
    let core = core.inner().clone();
    task(move || core.save_ui(ui, revision)).await?
}
#[tauri::command]
async fn set_profile_preference(
    core: tauri::State<'_, Arc<Controller>>,
    profile_id: String,
    revision: u64,
    field: String,
    value: u32,
) -> Result<StateView, String> {
    let core = core.inner().clone();
    task(move || core.set_profile_preference(&profile_id, revision, &field, value)).await?
}
#[tauri::command]
async fn set_dpi(core: tauri::State<'_, Arc<Controller>>, dpi: u32) -> Result<u32, String> {
    let core = core.inner().clone();
    task(move || core.set_dpi(dpi)).await?
}
#[tauri::command]
async fn set_polling(core: tauri::State<'_, Arc<Controller>>, rate: u32) -> Result<u32, String> {
    let core = core.inner().clone();
    task(move || core.set_polling(rate)).await?
}
#[tauri::command]
async fn set_pointer_speed(
    core: tauri::State<'_, Arc<Controller>>,
    value: u32,
) -> Result<u32, String> {
    let core = core.inner().clone();
    task(move || core.set_pointer(value)).await?
}
#[tauri::command]
fn polling_rate_snapshot(
    monitor: tauri::State<'_, polling_rate::Store>,
) -> Result<polling_rate::Snapshot, String> {
    Ok(monitor.snapshot())
}
#[tauri::command]
async fn list_processes() -> Result<Vec<String>, String> {
    task(platform::processes).await?
}
#[tauri::command]
async fn list_applications() -> Result<applications::Catalog, String> {
    task(applications::catalog).await?
}
#[tauri::command]
async fn list_game_executables(path: String) -> Result<Vec<applications::Application>, String> {
    task(move || applications::game_executables(&path)).await?
}
#[tauri::command]
async fn choose_program_files(
    app: tauri::AppHandle,
) -> Result<Vec<applications::Application>, String> {
    let owner = app
        .get_webview_window("main")
        .ok_or("设置窗口未打开")?
        .hwnd()
        .map_err(|e| e.to_string())?
        .0 as usize;
    task(move || applications::choose_programs(owner)).await?
}

fn open_window(app: &tauri::AppHandle) -> Result<(), String> {
    struct Opening(Arc<Controller>);
    impl Drop for Opening {
        fn drop(&mut self) {
            self.0.opening_client.store(false, Ordering::Relaxed);
        }
    }
    let core = app.state::<Arc<Controller>>().inner().clone();
    core.opening_client.store(true, Ordering::Relaxed);
    let _opening = Opening(core);
    if let Some(window) = app.get_webview_window("main") {
        window.unminimize().map_err(|e| e.to_string())?;
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())
    } else {
        let window = tauri::WebviewWindowBuilder::new(
            app,
            "main",
            tauri::WebviewUrl::App("index.html".into()),
        )
        .title("Rapoo Control")
        .inner_size(1180., 780.)
        .min_inner_size(900., 620.)
        .center()
        .decorations(false)
        .build()
        .map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())
    }
}
#[cfg(debug_assertions)]
fn open_lifecycle_window(app: &tauri::AppHandle) -> Result<(), String> {
    if app.get_webview_window("main").is_none() {
        tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
            .visible(false)
            .build()
            .map_err(|e| e.to_string())?;
    }
    let window = app
        .get_webview_window("main")
        .ok_or("lifecycle window missing")?;
    window
        .set_position(tauri::PhysicalPosition::new(-30000, -30000))
        .map_err(|e| e.to_string())?;
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
            windows::Win32::Foundation::HWND(window.hwnd().map_err(|e| e.to_string())?.0),
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
        );
    }
    Ok(())
}
fn close_window(app: &tauri::AppHandle, core: &Controller) -> Result<(), String> {
    hotkeys::capture(false);
    if let Some(window) = app.get_webview_window("main") {
        let release = core
            .saved
            .lock()
            .unwrap()
            .ui
            .as_ref()
            .is_none_or(|ui| ui.settings.release_window);
        if release {
            window.destroy().map_err(|e| e.to_string())?;
        } else {
            window.hide().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
#[tauri::command]
fn window_action(
    app: tauri::AppHandle,
    core: tauri::State<'_, Arc<Controller>>,
    action: String,
) -> Result<(), String> {
    match action.as_str() {
        "close" => close_window(&app, &core),
        "minimize" => app
            .get_webview_window("main")
            .ok_or("窗口未打开")?
            .minimize()
            .map_err(|e| e.to_string()),
        "maximize" => {
            let window = app.get_webview_window("main").ok_or("窗口未打开")?;
            if window.is_maximized().map_err(|e| e.to_string())? {
                window.unmaximize()
            } else {
                window.maximize()
            }
            .map_err(|e| e.to_string())
        }
        "open" => open_window(&app),
        "quit" => {
            app.exit(0);
            Ok(())
        }
        _ => Err("窗口操作无效".into()),
    }
}
struct LockControl {
    menu: tauri::menu::CheckMenuItem<tauri::Wry>,
    pending: Arc<std::sync::atomic::AtomicBool>,
}
fn toggle_profile_lock(app: &tauri::AppHandle) {
    let control = app.state::<LockControl>();
    if control.pending.swap(true, Ordering::SeqCst) {
        return;
    }
    let menu = control.menu.clone();
    let pending = control.pending.clone();
    let _ = menu.set_enabled(false);
    let app = app.clone();
    let core = app.state::<Arc<Controller>>().inner().clone();
    tauri::async_runtime::spawn(async move {
        let result = task(move || core.toggle_profile_lock())
            .await
            .and_then(|r| r);
        match result {
            Ok(view) => {
                let _ = menu.set_checked(view.profile_locked);
                let _ = app.emit("state-changed", view);
            }
            Err(error) => {
                let core = app.state::<Arc<Controller>>().inner().clone();
                if let Ok(view) = task(move || core.view()).await {
                    let _ = menu.set_checked(view.profile_locked);
                }
                let message = format!("临时锁定未完成：{error}");
                log(&message);
                let _ = app.emit("native-error", message);
            }
        }
        let _ = menu.set_enabled(true);
        pending.store(false, Ordering::SeqCst);
    });
}
async fn hotkey_on_main<T: Send + 'static>(
    app: tauri::AppHandle,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        let _ = send.send(work());
    })
    .map_err(|e| e.to_string())?;
    task(move || receive.recv().map_err(|e| e.to_string())).await??
}
#[tauri::command]
async fn lock_hotkey_status(app: tauri::AppHandle) -> Result<hotkeys::Status, String> {
    hotkey_on_main(app, hotkeys::status).await
}
#[tauri::command]
async fn set_lock_hotkey(
    app: tauri::AppHandle,
    shortcut: Option<String>,
    revision: u64,
) -> Result<hotkeys::Status, String> {
    if app
        .state::<Arc<Controller>>()
        .updating
        .load(Ordering::SeqCst)
    {
        return Err("正在安装更新，请稍候".into());
    }
    hotkey_on_main(app, move || hotkeys::set(shortcut, revision)).await
}
#[tauri::command]
async fn lock_hotkey_capture(app: tauri::AppHandle, active: bool) -> Result<(), String> {
    let handle = app.clone();
    hotkey_on_main(app, move || {
        if active && handle.get_webview_window("main").is_none() {
            return Err("设置窗口已关闭".into());
        }
        hotkeys::capture(active);
        Ok(())
    })
    .await
}
fn tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::{
        menu::{CheckMenuItem, Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };
    let open = MenuItem::with_id(app, "open", "打开设置", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 Rapoo Control", true, None::<&str>)?;
    let lock = CheckMenuItem::with_id(
        app,
        "profile-lock",
        "临时锁定当前配置",
        true,
        false,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&open, &lock, &quit])?;
    app.manage(LockControl {
        menu: lock,
        pending: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });
    let mut builder = TrayIconBuilder::new()
        .tooltip("Rapoo Control · MT760")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "profile-lock" => toggle_profile_lock(app),
            "open" => {
                if let Err(e) = open_window(app) {
                    log(&e);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                if let Err(e) = open_window(tray.app_handle()) {
                    log(&e);
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
fn background(app: tauri::AppHandle, core: Arc<Controller>, instance: Arc<platform::AppInstance>) {
    enum Completion {
        Battery(Option<Snapshot>),
        Configuration(Option<Snapshot>),
        Connection(Option<Snapshot>),
        Recovery {
            epoch: u64,
            snapshot: Option<Snapshot>,
        },
        Switch {
            sample: auto_switch::ForegroundSample,
            result: Result<Option<UiState>, String>,
            current: bool,
        },
    }
    std::thread::spawn(move || {
        let mut work = auto_switch::BackgroundTask::new();
        let mut recovery = auto_switch::RecoveryGate::new(platform::device_epoch());
        let mut battery_poll = battery_status::Poll::new(Instant::now());
        let mut configuration_at = Instant::now();
        let mut connection_at = Instant::now();
        let mut previous = None;
        let mut previous_target = None;
        let mut title_rules = false;
        let mut preserve_client_profile = true;
        let mut fallback = auto_switch::DefaultFallback::default();
        let mut title_generation = u64::MAX;
        let mut window_id = usize::MAX;
        let mut process = String::new();
        let mut process_path = String::new();
        let mut path_at = Instant::now();
        let mut retry_at: Option<Instant> = None;
        let mut last_error = String::new();
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if core.updating.load(Ordering::SeqCst) {
                continue;
            }
            if recovery.observe(platform::device_epoch(), Instant::now()) {
                window_id = usize::MAX;
                previous = None;
                previous_target = None;
                retry_at = None;
                fallback = auto_switch::DefaultFallback::default();
            }
            if let Some(completed) = work.poll() {
                match completed {
                    Ok(Completion::Connection(snapshot)) => {
                        connection_at = Instant::now() + Duration::from_secs(3);
                        if let Some(snapshot) = snapshot {
                            battery_poll.request(Instant::now());
                            configuration_at = Instant::now();
                            let _ = app.emit("device-snapshot", &snapshot);
                        }
                    }
                    Ok(Completion::Recovery { epoch, snapshot }) => {
                        let ready = snapshot.as_ref().is_some_and(|snapshot| {
                            snapshot.connection.is_some_and(|mode| {
                                mode != connection::Connection::Radio || snapshot.connected
                            })
                        });
                        recovery.complete(epoch, ready, Instant::now());
                        if let Some(snapshot) = snapshot {
                            previous = None;
                            window_id = usize::MAX;
                            retry_at = None;
                            let delay = Duration::from_secs(if ready { 30 } else { 5 });
                            battery_poll.complete(Some(snapshot.battery), Instant::now());
                            configuration_at = Instant::now() + delay;
                            connection_at = Instant::now();
                            let _ = app.emit("device-snapshot", &snapshot);
                        }
                    }
                    Ok(Completion::Battery(snapshot)) => {
                        battery_poll.complete(
                            snapshot.as_ref().map(|snapshot| snapshot.battery),
                            Instant::now(),
                        );
                        if let Some(snapshot) = snapshot {
                            let _ = app.emit("device-snapshot", &snapshot);
                        }
                    }
                    Ok(Completion::Configuration(snapshot)) => {
                        configuration_at = Instant::now()
                            + Duration::from_secs(if snapshot.is_some() { 30 } else { 1 });
                        if let Some(snapshot) = snapshot {
                            let _ = app.emit("device-snapshot", &snapshot);
                        }
                    }
                    Ok(Completion::Switch {
                        sample,
                        result,
                        current,
                    }) => {
                        previous = auto_switch::completed_sample(sample, current);
                        if !current {
                            window_id = usize::MAX;
                        }
                        match result {
                            Ok(Some(_)) => {
                                if app.get_webview_window("main").is_some() {
                                    let _ = app.emit("state-changed", core.view());
                                }
                                last_error.clear();
                            }
                            Ok(None) => {}
                            Err(error) => {
                                if app.get_webview_window("main").is_some() {
                                    let _ = app.emit("state-changed", core.view());
                                }
                                if !error.contains("编码尚未核验") {
                                    retry_at = Some(Instant::now() + Duration::from_secs(5));
                                }
                                if error != last_error {
                                    log(&error);
                                    let _ = app.emit("native-error", &error);
                                    last_error = error;
                                }
                            }
                        }
                    }
                    Err(error) => {
                        log(&error);
                        retry_at = Some(Instant::now() + Duration::from_secs(1));
                    }
                }
            }
            if !work.busy() {
                if instance.take_exit_request() {
                    let updater = app.state::<Arc<updater::Updater>>();
                    let skins = app.state::<Arc<cursor_skins::Downloads>>();
                    match updater.prepare_setup_exit(&core, &skins) {
                        Ok(()) => {
                            app.exit(0);
                            return;
                        }
                        Err(error) => {
                            log(&format!("安装等待：{error}"));
                            let _ = app.emit("native-error", error);
                        }
                    }
                }
                if let Some(epoch) = recovery.ready(Instant::now()) {
                    let device_core = core.clone();
                    work.start(move || Completion::Recovery {
                        epoch,
                        snapshot: device_core.recover_after_wake(),
                    });
                }
            }
            // Give a due battery query the next serial IO slot before choosing
            // another profile. Continuous focus changes must not starve it.
            if !work.busy() && !recovery.pending() && battery_poll.due(Instant::now()) {
                let device_core = core.clone();
                work.start(move || Completion::Battery(device_core.refresh_battery()));
            }
            if instance.take_open_request() {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if let Err(error) = open_window(&handle) {
                        log(&error);
                    }
                });
            }
            let generation = core.generation.load(Ordering::Relaxed);
            if title_generation != generation {
                (title_rules, preserve_client_profile) = core.auto_switch_options();
                title_generation = generation;
            }
            let current_window = platform::foreground_window_id();
            let client_focused = core.opening_client.load(Ordering::Relaxed)
                || platform::is_client_window(current_window)
                || app
                    .get_webview_window("main")
                    .is_some_and(|window| window.is_focused().unwrap_or(false));
            let hold_client = client_focused && preserve_client_profile;
            if hold_client {
                // Re-evaluate after editing even when returning to the same
                // external window and title. Battery polling is independent.
                window_id = usize::MAX;
                previous = None;
                retry_at = None;
            } else if window_id != current_window || Instant::now() >= path_at {
                process_path =
                    platform::process_path_for_window(current_window).unwrap_or_default();
                process = process_path.rsplit('\\').next().unwrap_or("").to_owned();
                window_id = current_window;
                path_at = Instant::now() + Duration::from_secs(1);
            }
            let title = if !client_focused && title_rules && platform::is_browser(&process) {
                platform::foreground_title()
            } else {
                String::new()
            };
            // Update the fallback timer on every sample, including returning
            // to the same bound window that needs no new device write.
            let target = if hold_client {
                None
            } else {
                core.auto_switch_target(&process, &process_path, &title, client_focused)
            };
            let target_ready = fallback.ready(target.as_deref(), Instant::now());
            if target != previous_target {
                previous = None;
                previous_target = target.clone();
            }
            let sample = auto_switch::ForegroundSample {
                process: process.clone(),
                title: title.clone(),
                revision: generation,
                window: current_window,
                path: process_path.clone(),
            };
            let phase = if retry_at.is_some() {
                "error"
            } else if !target_ready {
                "pending"
            } else {
                "switching"
            };
            if let Some(status) =
                core.update_binding_status(&process, &process_path, &title, client_focused, phase)
            {
                let _ = app.emit("binding-status", &status);
            }
            if !hold_client
                && !recovery.pending()
                && (!process.is_empty() || client_focused)
                && !work.busy()
                && target_ready
                && (previous.as_ref() != Some(&sample)
                    || retry_at.is_some_and(|at| Instant::now() >= at))
            {
                retry_at = None;
                let mut sample = sample;
                let device_core = core.clone();
                work.start(move || {
                    let (result, revision, current) = device_core.auto_switch_current(
                        current_window,
                        &sample.process,
                        &sample.path,
                        &sample.title,
                        client_focused,
                    );
                    sample.revision = revision;
                    Completion::Switch {
                        sample,
                        result,
                        current,
                    }
                });
            }
            // Full audits remain available for physical DPI/external changes,
            // but run only in an idle worker slot, after switching and battery.
            if !work.busy() && !recovery.pending() && Instant::now() >= connection_at {
                let device_core = core.clone();
                work.start(move || Completion::Connection(device_core.refresh_connection()));
            }
            if !work.busy() && !recovery.pending() && Instant::now() >= configuration_at {
                let device_core = core.clone();
                work.start(move || Completion::Configuration(device_core.refresh_configuration()));
            }
        }
    });
}
fn restore_normal_default(app_data: std::path::PathBuf) -> Result<serde_json::Value, String> {
    let core = Controller::new(app_data.join("settings.json"))?;
    let before = core.read();
    if !before.connected || before.keys.len() != 11 {
        return Err("MT760未连接或键位快照不完整，未应用默认配置".into());
    }
    let mut ui = core.load().ui.ok_or("配置尚未初始化")?;
    let profile = ui
        .profiles
        .iter_mut()
        .find(|profile| profile.id == "daily")
        .ok_or("默认配置不存在")?;
    let expected_performance = (
        Some(profile.dpi),
        Some(profile.polling),
        Some(profile.pointer_speed),
    );
    for (index, name) in NORMAL_MOUSE_KEYS.iter().enumerate() {
        if index != 3 {
            profile.keys[index] = (*name).into();
        }
    }
    ui.active_id = "daily".into();
    core.save_ui(ui, None)?;
    core.apply_profile("daily")?;
    let after = core.read();
    if !after.connected || after.keys.len() != 11 {
        return Err("默认配置已应用但读回失败".into());
    }
    for (index, (key, action)) in after.keys.iter().zip(NORMAL_MOUSE_KEYS).enumerate() {
        if index != 3 {
            let expected = actions::encode(action)?;
            if *key != expected {
                return Err(format!("默认配置键位 {index} 回读不一致"));
            }
        } else if *key != before.keys[index] {
            return Err("保留键位回读不一致".into());
        }
    }
    for (name, current, previous) in [
        ("DPI", after.dpi, expected_performance.0),
        ("报告率", after.polling, expected_performance.1),
        ("指针速度", after.pointer_speed, expected_performance.2),
        ("DPI档位", after.dpi_index, before.dpi_index),
    ] {
        if current != previous {
            return Err(format!("默认配置{name}回读不一致"));
        }
    }
    Ok(serde_json::json!({
        "status": "applied_and_verified",
        "activeId": "daily",
        "beforeKeys": before.keys,
        "afterKeys": after.keys,
        "dpi": after.dpi,
        "polling": after.polling,
        "pointerSpeed": after.pointer_speed,
        "defaultKeys": after.default_keys,
    }))
}

fn main() {
    if update_install::dispatch() {
        return;
    }
    if installation::dispatch() {
        return;
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|arg| arg == "--lock-hotkey-smoke") {
        hotkeys_smoke::run();
        return;
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|arg| arg == "--resource-probe") {
        resource_probe::run();
        return;
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|s| s == "--update-network-smoke") {
        let result = updater::network_probe();
        let _ = std::fs::create_dir_all("artifacts");
        let _ = std::fs::write("artifacts/update-network-results.json", serde_json::to_vec_pretty(&serde_json::json!({"ok":result.is_ok(),"result":result.as_ref().ok(),"error":result.as_ref().err()})).unwrap());
        return;
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|arg| arg == "--configuration-read-check") {
        let result = (|| -> Result<Vec<Snapshot>, String> {
            let _instance =
                platform::single_instance()?.ok_or("请从托盘退出运行中的客户端后再验证")?;
            let core = Controller::new(
                std::path::PathBuf::from("artifacts")
                    .join(format!("read-only-unused-{}.json", std::process::id())),
            )?;
            let mut samples = Vec::new();
            for _ in 0..3 {
                let snapshot = core.read();
                let valid = snapshot.connected
                    && snapshot.keys.len() == 11
                    && snapshot.dpi.is_some()
                    && snapshot.dpi_index.is_some_and(|index| index < 7)
                    && snapshot
                        .polling
                        .is_some_and(|rate| [125, 250, 500, 1000].contains(&rate));
                samples.push(snapshot);
                if !valid {
                    return Err(serde_json::to_string(&samples).unwrap());
                }
            }
            Ok(samples)
        })();
        let _ = std::fs::create_dir_all("artifacts");
        let _=std::fs::write("artifacts/configuration-read-check.json",serde_json::to_vec_pretty(
            &serde_json::json!({"ok":result.is_ok(),"samples":result.as_ref().ok(),"error":result.as_ref().err(),"deviceSettingsWritten":false})
        ).unwrap());
        return;
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|arg| arg == "--radio-report-smoke") {
        let mut samples = Vec::new();
        if let Some(device) = hid::open() {
            for (name, packet) in [
                ("init", protocol::init_packet()),
                ("info", protocol::device_info_packet()),
                ("battery", protocol::battery_packet()),
                ("keys0", protocol::read_packet(24, protocol::ADDR_KEYS)),
                ("keys1", protocol::read_packet(24, protocol::ADDR_KEYS + 24)),
                (
                    "dpi-index",
                    protocol::read_packet(8, protocol::ADDR_DPI_INDEX),
                ),
                ("battery-end", protocol::battery_packet()),
            ] {
                for attempt in 0..3 {
                    let (write, read, error, reply) = device.transact_raw(&packet);
                    samples.push(serde_json::json!({"name":name,"attempt":attempt,"write":write,"read":read,"error":error,"reply":reply}));
                    std::thread::sleep(Duration::from_millis(120));
                }
            }
        }
        let _ = std::fs::create_dir_all("artifacts");
        let _ = std::fs::write(
            "artifacts/radio-report-trace.json",
            serde_json::to_vec_pretty(&samples).unwrap(),
        );
        return;
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|arg| arg == "--taskbar-radio-smoke") {
        taskbar_lifecycle::run_radio();
        return;
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|arg| arg == "--taskbar-lifecycle-smoke") {
        taskbar_lifecycle::run();
        return;
    }
    if std::env::args().any(|argument| argument == "--bluetooth-battery") {
        let result = crate::battery::read();
        let _ = std::fs::create_dir_all("artifacts");
        let _ = std::fs::write(
            "artifacts/bluetooth-battery.json",
            serde_json::to_vec_pretty(
                &serde_json::json!({"battery":result.as_ref().ok(),"error":result.err()}),
            )
            .unwrap_or_default(),
        );
        return;
    }
    if std::env::args().any(|argument| argument == "--connection-info") {
        let result = serde_json::json!({ "evidence": connection::inspect(), "note": "只读检测活动MT760鼠标节点，未握手2.4G接收器或写设备设置" });
        let _ = std::fs::create_dir_all("artifacts");
        let _ = std::fs::write(
            "artifacts/connection-info.json",
            serde_json::to_vec_pretty(&result).unwrap_or_default(),
        );
        return;
    }
    if std::env::args().any(|argument| argument == "--catalog") {
        let result = applications::catalog()
            .and_then(|catalog| serde_json::to_string_pretty(&catalog).map_err(|e| e.to_string()));
        let _ = std::fs::create_dir_all("artifacts");
        let _ = std::fs::write(
            "artifacts/application-catalog.json",
            result.unwrap_or_else(|error| format!("error: {error}")),
        );
        return;
    }
    if std::env::args().any(|argument| argument == "--dump") {
        let path = std::env::temp_dir().join("rapoo-dump.json");
        let text = match Controller::new(path) {
            Ok(core) => {
                let snapshot = core.read();
                serde_json::to_string_pretty(&snapshot).unwrap_or_default()
            }
            Err(error) => format!("error: {error}"),
        };
        let _ = std::fs::write(std::env::temp_dir().join("rapoo-dump.txt"), text);
        return;
    }

    let arguments: Vec<_> = std::env::args().collect();
    if arguments.iter().any(|arg| arg == "--probe") {
        let core = Controller::new(std::env::temp_dir().join("rapoo-probe-state.json")).unwrap();
        let snapshot = core.read();
        let _ = std::fs::write(
            std::env::temp_dir().join("rapoo-probe.json"),
            serde_json::to_string_pretty(&snapshot).unwrap(),
        );
        return;
    }
    if arguments.iter().any(|arg| arg == "--diagnose") {
        let _ = std::fs::write(
            std::env::temp_dir().join("rapoo-diagnose.txt"),
            hid::diagnose(),
        );
        return;
    }
    let restore_default = arguments
        .iter()
        .any(|arg| arg == "--restore-default-profile");
    if !restore_default {
        match installation::forward_to_installed() {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => log(&format!("统一启动入口未完成：{error}")),
        }
    }
    let instance = match platform::single_instance() {
        Ok(Some(instance)) => Arc::new(instance),
        Ok(None) => {
            if restore_default {
                let result = serde_json::json!({
                    "status": "skipped_existing_instance",
                    "message": "旧客户端仍占用单实例锁，未触碰鼠标；请先从托盘退出后重试。",
                });
                let _ = std::fs::write(
                    std::env::temp_dir().join("rapoo-default-apply.json"),
                    serde_json::to_vec_pretty(&result).unwrap_or_default(),
                );
            }
            return;
        }
        Err(error) => {
            log(&error);
            return;
        }
    };
    if restore_default {
        let result = std::env::var_os("APPDATA")
            .map(std::path::PathBuf::from)
            .ok_or_else(|| "APPDATA目录不存在".to_string())
            .and_then(|directory| restore_normal_default(directory.join("com.rapoo.control")))
            .unwrap_or_else(|error| serde_json::json!({"status":"error","message":error}));
        let _ = std::fs::write(
            std::env::temp_dir().join("rapoo-default-apply.json"),
            serde_json::to_vec_pretty(&result).unwrap_or_default(),
        );
        return;
    }
    log(concat!("boot v", env!("CARGO_PKG_VERSION")));
    if !installation::ensure_runtime() {
        return;
    }
    let background_start = arguments.iter().any(|arg| arg == "--background");
    let result = tauri::Builder::default()
        .setup(move |app| {
            let path = app.path().app_data_dir()?.join("settings.json");
            let core = Arc::new(Controller::new(path).map_err(std::io::Error::other)?);
            app.manage(core.clone());
            if installation::status().is_ok_and(|status| status.installed) {
                let result = (|| -> Result<(), String> {
                    let enabled = core
                        .saved
                        .lock()
                        .map_err(|_| "配置状态锁不可用")?
                        .ui
                        .as_ref()
                        .is_some_and(|ui| ui.settings.start_at_login);
                    platform::autostart(enabled)?;
                    installation::refresh_metadata()
                })();
                if let Err(error) = result {
                    log(&format!("启动入口修复未完成：{error}"));
                }
            }
            app.manage(Arc::new(cursor_skins::Downloads::default()));
            app.manage(Arc::new(cursor_previews::PreviewCache::default()));
            app.manage(Arc::new(updater::Updater::default()));
            let telemetry = polling_rate::Store::new();
            let _ = core.telemetry.set(telemetry.clone());
            telemetry.restore(core.telemetry_records());
            app.manage(telemetry.clone());
            let telemetry_service = polling_input::start(polling_rate::Service::start(
                telemetry,
                app.handle().clone(),
            ));
            app.manage(telemetry_service);
            tray(app)?;
            let hotkey_app = app.handle().clone();
            if let Err(error) = hotkeys::start(
                app.path().app_data_dir()?.join("global-hotkeys.json"),
                move || toggle_profile_lock(&hotkey_app),
            ) {
                log(&format!("全局快捷键启动失败：{error}"));
            }
            let display_core = core.clone();
            let display_app = app.handle().clone();
            taskbar::start(
                move || display_core.taskbar_battery(),
                move |error| {
                    let message = format!("任务栏电量显示未完成：{error}");
                    log(&message);
                    let _ = display_app.emit("native-error", message);
                },
            )
            .map_err(std::io::Error::other)?;
            let notice_core = core.clone();
            if let Err(error) = switch_popup::start(move || notice_core.take_switch_notice()) {
                log(&format!("配置提示启动失败：{error}"));
            }
            background(app.handle().clone(), core, instance.clone());
            if !background_start {
                open_window(app.handle()).map_err(std::io::Error::other)?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                hotkeys::capture(false);
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let core = window.state::<Arc<Controller>>();
                if let Err(error) = close_window(window.app_handle(), &core) {
                    log(&error);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            installation_status,
            installation_action,
            lock_hotkey_status,
            set_lock_hotkey,
            lock_hotkey_capture,
            load_state,
            initialize_state,
            apply_profile,
            save_state,
            read_snapshot,
            polling_rate_snapshot,
            set_dpi,
            set_profile_preference,
            set_polling,
            set_pointer_speed,
            list_processes,
            list_applications,
            list_game_executables,
            choose_program_files,
            updater::update_status,
            updater::check_updates,
            updater::download_update,
            updater::cancel_update,
            updater::install_update,
            updater::open_project_link,
            cursor_skins::cursor_skin_status,
            cursor_previews::cursor_skin_preview,
            cursor_skins::download_cursor_skin,
            cursor_skins::cancel_cursor_skin,
            cursor_skins::open_cursor_skin_folder,
            cursor_skins::open_cursor_skin_link,
            cursor_skins::enable_cursor_skin,
            cursor_skins::disable_cursor_skin,
            cursor_skins::delete_cursor_skin,
            cursor_skins::import_cursor_skin,
            cursor_skins::open_cursor_collection,
            window_action
        ])
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|app, event| {
            if let tauri::RunEvent::Ready = event {
                if let Err(error) = update_install::confirm_startup() {
                    log(&format!("更新启动确认失败：{error}"));
                }
            }
            if let tauri::RunEvent::Exit = event {
                app.state::<PollingService>().stop();
                if let Err(error) = app.state::<Arc<Controller>>().flush_telemetry() {
                    log(&format!("回报率记录保存失败：{error}"));
                }
                hotkeys::stop();
                switch_popup::stop();
                taskbar::stop();
            }
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        }),
        Err(error) => log(&format!("startup error: {error}")),
    }
}
