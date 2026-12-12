use crate::{commands::task, controller::Controller, log, window::open_window};
use std::sync::{atomic::Ordering, Arc};
use tauri::{Emitter, Manager};

pub(crate) struct LockControl {
    pub(crate) menu: tauri::menu::CheckMenuItem<tauri::Wry>,
    pub(crate) pending: Arc<std::sync::atomic::AtomicBool>,
}
pub(crate) fn toggle_profile_lock(app: &tauri::AppHandle) {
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
pub(crate) fn tray(app: &tauri::App) -> tauri::Result<()> {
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
