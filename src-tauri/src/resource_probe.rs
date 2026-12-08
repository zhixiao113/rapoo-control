//! Explicit isolated resource probe. Never registers hardware, update or skin
//! operations and never reads production settings or its WebView profile.
use crate::controller::{Controller, Snapshot, StateView};
use std::{
    sync::{mpsc, Arc},
    time::Duration,
};
use tauri::Manager;
const MARKER: &str = "RAPOO_RESOURCE_PROBE_DEBUG_ONLY_V1";

#[tauri::command]
fn load_state(core: tauri::State<'_, Arc<Controller>>) -> StateView {
    core.view()
}
#[tauri::command]
fn read_snapshot(core: tauri::State<'_, Arc<Controller>>) -> Snapshot {
    core.snapshot.lock().unwrap().clone()
}
#[tauri::command]
fn cursor_skin_status() -> Vec<crate::cursor_skins::Download> {
    Vec::new()
}

pub(crate) fn gui<T: Send + 'static>(
    app: &tauri::AppHandle,
    work: impl FnOnce(&tauri::AppHandle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (send, receive) = mpsc::sync_channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = send.send(work(&handle));
    })
    .map_err(|e| e.to_string())?;
    receive
        .recv_timeout(Duration::from_secs(15))
        .map_err(|e| e.to_string())?
}

pub fn run() {
    let folder = std::env::current_dir()
        .unwrap()
        .join("artifacts")
        .join(format!("resource-probe-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut context = tauri::generate_context!();
    context.config_mut().identifier = format!("com.rapoo.resource-probe.p{}", std::process::id());
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![load_state, read_snapshot, cursor_skin_status])
        .setup(move |app| {
            let core = Arc::new(Controller::new(folder.join("unused-settings.json")).map_err(std::io::Error::other)?);
            let keys = crate::NORMAL_MOUSE_KEYS;
            let ui = serde_json::from_value(serde_json::json!({
                "version":3,"activeId":"daily","dpi":3200,"polling":250,"pointerSpeed":10,
                "settings":{"releaseWindow":true,"startAtLogin":false,"autoSwitch":true},
                "profiles":[{"id":"daily","name":"默认配置","image":"","processes":[],"keys":keys,"dpi":3200,"polling":250,"pointerSpeed":10}]
            })).unwrap();
            core.saved.lock().unwrap().ui = Some(ui);
            core.taskbar_fixture_sample(Some(81));
            *core.snapshot.lock().unwrap() = Snapshot { connected:true, connection:Some(crate::connection::Connection::Radio), battery:Some(81), message:"隔离资源测试".into(), default_keys: keys.iter().map(|s| s.to_string()).collect(), ..Default::default() };
            app.manage(core.clone());
            let display = core.clone();
            crate::taskbar::start(move || display.taskbar_battery(), |_| {})?;
            let notices = core.clone();
            crate::switch_popup::start(move || notices.take_switch_notice()).map_err(std::io::Error::other)?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut timer_samples = Vec::new();
                let result = (|| -> Result<(), String> {
                    std::fs::write(folder.join("phase.txt"), "background-initial").map_err(|e|e.to_string())?;
                    std::thread::sleep(Duration::from_secs(10));
                    for cycle in 0..4 {
                        std::fs::write(folder.join("phase.txt"), format!("open-{cycle}")).map_err(|e|e.to_string())?;
                        let profile = folder.join("webview");
                        gui(&handle, move |app| {
                            let page = ["profiles", "keys", "skins", "settings"][cycle];
                            let window = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App(format!("index.html?view={page}").into()))
                                .data_directory(profile).visible(false).inner_size(1180.,780.)
                                .build().map_err(|e|e.to_string())?;
                            window.set_position(tauri::PhysicalPosition::new(-30000, -30000)).map_err(|e|e.to_string())?;
                            // SAFETY: this GUI-thread closure owns a live Tauri
                            // window; showing it offscreen never takes focus.
                            unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(windows::Win32::Foundation::HWND(window.hwnd().map_err(|e|e.to_string())?.0), windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE); }
                            Ok(())
                        })?;
                        std::thread::sleep(Duration::from_secs(4));
                        gui(&handle, |app| {
                            let core = app.state::<Arc<Controller>>();
                            crate::close_window(app, &core)
                        })?;
                        std::fs::write(folder.join("phase.txt"), format!("closed-{cycle}")).map_err(|e|e.to_string())?;
                        std::thread::sleep(Duration::from_secs(12));
                        gui(&handle, |app| {
                            if app.get_webview_window("main").is_some() { return Err("WebView was not destroyed".into()); }
                            let probe=crate::taskbar::lifecycle_probe();
                            if probe["battery"] != 81 { return Err("battery cache lost after close".into()); }
                            Ok(())
                        })?;
                    }
                    std::fs::write(folder.join("phase.txt"), "background-final").map_err(|e|e.to_string())?;
                    let rounds = if std::env::args().any(|arg| arg == "--resource-probe-soak") { 10 } else { 1 };
                    for _ in 0..rounds {
                        let before = gui(&handle, |_| Ok(crate::taskbar::lifecycle_probe()))?;
                        // Synthetic data: verify native timers after WebView
                        // teardown without querying or writing the real mouse.
                        core.taskbar_fixture_sample(Some(81));
                        std::thread::sleep(Duration::from_secs(30));
                        let after = gui(&handle, |app| {
                            let indicator = crate::taskbar::lifecycle_probe();
                            if app.get_webview_window("main").is_some() || indicator["battery"] != 81 {
                                return Err("background lifecycle check failed".into());
                            }
                            Ok(indicator)
                        })?;
                        if after["ticks"].as_u64() <= before["ticks"].as_u64() {
                            return Err("native battery timer stopped after WebView release".into());
                        }
                        timer_samples.push(serde_json::json!({"before":before,"after":after}));
                    }
                    Ok(())
                })();
                let _ = std::fs::write(folder.join("result.json"), serde_json::to_vec_pretty(&serde_json::json!({"marker":MARKER,"ok":result.is_ok(),"error":result.err(),"hardwareAccess":false,"productionSettingsAccess":false,"cycles":4,"timerSamples":timer_samples})).unwrap());
                handle.exit(0);
            });
            Ok(())
        }).build(context).unwrap();
    app.run(|_, event| {
        if let tauri::RunEvent::ExitRequested {
            ref api,
            code: None,
            ..
        } = event
        {
            api.prevent_exit();
        }
        if let tauri::RunEvent::Exit = event {
            crate::taskbar::stop();
            crate::switch_popup::stop();
        }
    });
}
