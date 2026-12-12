use crate::{controller::Controller, hotkeys};
use std::sync::{atomic::Ordering, Arc};
use tauri::Manager;

pub(crate) fn open_window(app: &tauri::AppHandle) -> Result<(), String> {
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
pub(crate) fn open_lifecycle_window(app: &tauri::AppHandle) -> Result<(), String> {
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
pub(crate) fn close_window(app: &tauri::AppHandle, core: &Controller) -> Result<(), String> {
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
