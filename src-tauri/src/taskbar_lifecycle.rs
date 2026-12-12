//! Explicit debug-only lifecycle checks. No UI commands, settings writes or
//! cursor-scheme operations are registered. run_radio adds read-only HID polls.
use std::{
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};
use tauri::Manager;

fn gui<T: Send + 'static>(
    app: &tauri::AppHandle,
    work: impl FnOnce(&tauri::AppHandle) -> T + Send + 'static,
) -> Result<T, String> {
    let (send, receive) = mpsc::sync_channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = send.send(work(&handle));
    })
    .map_err(|e| e.to_string())?;
    receive
        .recv_timeout(Duration::from_secs(8))
        .map_err(|e| format!("GUI dispatch failed: {e}"))
}

pub fn run_radio() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let core = Arc::new(crate::Controller::new(
                std::path::PathBuf::from("artifacts").join(format!(
                    "taskbar-radio-unused-settings-{}.json", std::process::id()
                )),
            ).map_err(std::io::Error::other)?);
            let display_core = core.clone();
            crate::taskbar::start(move || display_core.taskbar_battery(), |_| {})?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut samples = Vec::new();
                let result = (|| -> Result<(), String> {
                    // Keep this explicit background-mode probe WebView-free;
                    // WebView2 can be owned by the user's active client.
                    for cycle in 0..4 {
                        let before = gui(&handle, |_| crate::taskbar::lifecycle_probe())?;
                        let snapshot = core.read();
                        let battery = snapshot.battery.ok_or_else(|| format!(
                            "no real radio battery: {}", snapshot.message
                        ))?;
                        if snapshot.connection != Some(crate::connection::Connection::Radio) {
                            return Err("test requires a confirmed 2.4G link".into());
                        }
                        std::thread::sleep(Duration::from_millis(1700));
                        let after = gui(&handle, |app| serde_json::json!({
                            "webviewGone": app.get_webview_window("main").is_none(),
                            "indicator": crate::taskbar::lifecycle_probe(),
                        }))?;
                        let indicator_available = after["indicator"]["alive"] == true;
                        let indicator_matches = !indicator_available || (
                            after["indicator"]["visible"] == true
                            && after["indicator"]["battery"].as_u64() == Some(u64::from(battery))
                        );
                        let valid = after["webviewGone"] == true
                            && indicator_matches
                            && after["indicator"]["ticks"].as_u64() > before["ticks"].as_u64();
                        samples.push(serde_json::json!({
                            "cycle": cycle, "indicatorAvailable": indicator_available,
                            "before": before, "snapshot": snapshot, "after": after,
                        }));
                        if !valid { return Err("background battery read or WebView lifecycle check failed".into()); }
                    }
                    Ok(())
                })();
                let _ = std::fs::create_dir_all("artifacts");
                let _ = std::fs::write("artifacts/taskbar-radio-lifecycle.json", serde_json::to_vec_pretty(
                    &serde_json::json!({
                        "ok":result.is_ok(), "error":result.err(),
                        "indicatorRendered":samples.iter().any(|sample| sample["indicatorAvailable"] == true),
                        "samples":samples
                    })
                ).unwrap());
                let _ = gui(&handle, |_| crate::taskbar::stop());
                handle.exit(0);
            });
            Ok(())
        })
        .build(tauri::generate_context!()).unwrap();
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
        }
    });
}
pub fn run() {
    let app = tauri::Builder::default().setup(|app| {
        let core = Arc::new(crate::Controller::new(
            std::path::PathBuf::from("artifacts").join(format!("taskbar-fixture-unused-{}.json", std::process::id()))
        ).map_err(std::io::Error::other)?);
        core.taskbar_fixture_sample(Some(81));
        let display_core = core.clone();
        let desired = Arc::new(AtomicU8::new(1));
        let timer_source = desired.clone();
        crate::taskbar::start(move || match timer_source.load(Ordering::Relaxed) { 0 => Some((false, None)), 1 => display_core.taskbar_battery(), _ => None }, |_| {})?;
        let handle = app.handle().clone();
        std::thread::spawn(move || {
            let mut samples = Vec::new();
            let result = (|| -> Result<(), String> {
                for cycle in 0..3 {
                    let before = gui(&handle, |app| {
                        crate::open_lifecycle_window(app)?;
                        Ok::<_, String>(crate::taskbar::lifecycle_probe())
                    })??;
                    if before["alive"] != true || before["visible"] != true { return Err(format!("indicator missing before close: {before}")); }
                    gui(&handle, |app| app.get_webview_window("main").unwrap().destroy().map_err(|e| e.to_string()))??;
                    core.taskbar_fixture_sample(None);
                    std::thread::sleep(Duration::from_millis(1700));
                    let after = gui(&handle, |app| {
                        let before_refresh = crate::taskbar::lifecycle_probe();
                        serde_json::json!({"webviewGone":app.get_webview_window("main").is_none(),"afterClose":before_refresh})
                    })?;
                    let valid = after["webviewGone"] == true && after["afterClose"]["alive"] == true && after["afterClose"]["visible"] == true && after["afterClose"]["battery"] == 81 && after["afterClose"]["ticks"].as_u64() > before["ticks"].as_u64();
                    samples.push(serde_json::json!({"cycle":cycle,"before":before,"after":after}));
                    if !valid { return Err("indicator disappeared after WebView release".into()); }
                }
                desired.store(2, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(1700));
                let busy = gui(&handle, |_| crate::taskbar::lifecycle_probe())?;
                if busy["alive"] != true || busy["visible"] != true { return Err("busy cache must preserve the visible indicator".into()); }
                desired.store(0, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(1200));
                let disabled = gui(&handle, |_| crate::taskbar::lifecycle_probe())?;
                if disabled["alive"] != false { return Err("disabling must destroy the indicator".into()); }
                desired.store(1, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(1200));
                let restored = gui(&handle, |_| crate::taskbar::lifecycle_probe())?;
                if restored["alive"] != true || restored["visible"] != true || restored["battery"] != 81 { return Err("re-enabling without a WebView must recreate the percentage indicator".into()); }
                samples.push(serde_json::json!({"busyCache":busy,"disabled":disabled,"restored":restored}));
                Ok(())
            })();
            let _ = std::fs::create_dir_all("artifacts");
            let _ = std::fs::write("artifacts/taskbar-lifecycle.json", serde_json::to_vec_pretty(&serde_json::json!({"ok":result.is_ok(),"error":result.err(),"samples":samples})).unwrap());
            let _ = gui(&handle, |_| crate::taskbar::stop());
            handle.exit(0);
        });
        Ok(())
    }).build(tauri::generate_context!()).unwrap();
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
        }
    });
}
