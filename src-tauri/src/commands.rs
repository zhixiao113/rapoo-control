use crate::{
    applications,
    controller::{Controller, Snapshot, StateView, UiState},
    hotkeys, installation, platform, polling_rate,
    window::{close_window, open_window},
};
use std::sync::{atomic::Ordering, Arc};
use tauri::Manager;

pub(crate) async fn task<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub(crate) async fn read_snapshot(
    core: tauri::State<'_, Arc<Controller>>,
) -> Result<Snapshot, String> {
    let core = core.inner().clone();
    task(move || core.read()).await
}
#[tauri::command]
pub(crate) async fn switch_to_other_receiver(
    core: tauri::State<'_, Arc<Controller>>,
) -> Result<(), String> {
    let core = core.inner().clone();
    task(move || core.switch_to_other_receiver()).await?
}
#[tauri::command]
pub(crate) async fn load_state(
    core: tauri::State<'_, Arc<Controller>>,
) -> Result<StateView, String> {
    let core = core.inner().clone();
    task(move || core.view()).await
}
#[tauri::command]
pub(crate) async fn installation_status() -> Result<installation::Status, String> {
    task(installation::status).await?
}
#[tauri::command]
pub(crate) async fn installation_action(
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
pub(crate) async fn initialize_state(
    core: tauri::State<'_, Arc<Controller>>,
    ui: UiState,
) -> Result<StateView, String> {
    let core = core.inner().clone();
    task(move || core.initialize(ui)).await?
}
#[tauri::command]
pub(crate) async fn apply_profile(
    core: tauri::State<'_, Arc<Controller>>,
    id: String,
) -> Result<StateView, String> {
    let core = core.inner().clone();
    task(move || core.apply_profile(&id)).await?
}
#[tauri::command]
pub(crate) async fn save_state(
    core: tauri::State<'_, Arc<Controller>>,
    ui: UiState,
    revision: Option<u64>,
) -> Result<StateView, String> {
    let core = core.inner().clone();
    task(move || core.save_ui(ui, revision)).await?
}
#[tauri::command]
pub(crate) async fn set_profile_preference(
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
pub(crate) async fn set_dpi(
    core: tauri::State<'_, Arc<Controller>>,
    dpi: u32,
) -> Result<u32, String> {
    let core = core.inner().clone();
    task(move || core.set_dpi(dpi)).await?
}
#[tauri::command]
pub(crate) async fn set_polling(
    core: tauri::State<'_, Arc<Controller>>,
    rate: u32,
) -> Result<u32, String> {
    let core = core.inner().clone();
    task(move || core.set_polling(rate)).await?
}
#[tauri::command]
pub(crate) async fn set_pointer_speed(
    core: tauri::State<'_, Arc<Controller>>,
    value: u32,
) -> Result<u32, String> {
    let core = core.inner().clone();
    task(move || core.set_pointer(value)).await?
}
#[tauri::command]
pub(crate) fn polling_rate_snapshot(
    monitor: tauri::State<'_, polling_rate::Store>,
) -> Result<polling_rate::Snapshot, String> {
    Ok(monitor.snapshot())
}
#[tauri::command]
pub(crate) async fn list_processes() -> Result<Vec<String>, String> {
    task(platform::processes).await?
}
#[tauri::command]
pub(crate) async fn list_applications() -> Result<applications::Catalog, String> {
    task(applications::catalog).await?
}
#[tauri::command]
pub(crate) async fn list_game_executables(
    path: String,
) -> Result<Vec<applications::Application>, String> {
    task(move || applications::game_executables(&path)).await?
}
#[tauri::command]
pub(crate) async fn choose_program_files(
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

#[tauri::command]
pub(crate) fn window_action(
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
pub(crate) async fn legacy_binding_pending(
    core: tauri::State<'_, Arc<Controller>>,
) -> Result<bool, String> {
    let core = core.inner().clone();
    task(move || core.legacy_binding_pending()).await?
}
#[tauri::command]
pub(crate) async fn restore_legacy_binding(
    core: tauri::State<'_, Arc<Controller>>,
) -> Result<(), String> {
    let core = core.inner().clone();
    task(move || core.restore_legacy_binding()).await?
}
#[tauri::command]
pub(crate) async fn check_local_receiver(
    core: tauri::State<'_, Arc<Controller>>,
) -> Result<bool, String> {
    let core = core.inner().clone();
    task(move || core.check_local_receiver()).await?
}

#[tauri::command]
pub(crate) async fn lock_hotkey_status(app: tauri::AppHandle) -> Result<hotkeys::Status, String> {
    hotkey_on_main(app, hotkeys::status).await
}
#[tauri::command]
pub(crate) async fn set_lock_hotkey(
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
pub(crate) async fn lock_hotkey_capture(app: tauri::AppHandle, active: bool) -> Result<(), String> {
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
