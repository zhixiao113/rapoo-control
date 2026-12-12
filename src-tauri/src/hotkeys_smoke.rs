//! Isolated native integration: exercise the shared tray/hotkey controller path
//! without production settings, keyboard injection, WebViews or device IO.
use crate::{
    controller::{Controller, UiState},
    resource_probe::gui,
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::Manager;
pub fn run() {
    let folder = std::env::current_dir()
        .unwrap()
        .join("artifacts")
        .join(format!("lock-hotkey-smoke-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let report = folder.clone();
    let mut context = tauri::generate_context!();
    context.config_mut().identifier = format!("com.rapoo.lock-smoke.p{}", std::process::id());
    let app=tauri::Builder::default().setup(move|app| {
        let core=Arc::new(Controller::new(folder.join("unused-profile-settings.json")).map_err(std::io::Error::other)?);
        let ui:UiState=serde_json::from_value(serde_json::json!({
            "version":3,"activeId":"daily","dpi":3200,"polling":250,"pointerSpeed":10,
            "settings":{"releaseWindow":true,"startAtLogin":false,"autoSwitch":true},
            "profiles":[{"id":"daily","name":"默认配置","image":"","processes":[],"keys":crate::NORMAL_MOUSE_KEYS,"dpi":3200,"polling":250,"pointerSpeed":10},
                {"id":"game","name":"游戏配置","image":"","processes":["game.exe"],"keys":crate::NORMAL_MOUSE_KEYS,"dpi":3200,"polling":250,"pointerSpeed":10}]
        })).unwrap();
        core.saved.lock().unwrap().ui=Some(ui);
        app.manage(core.clone());
        let menu=tauri::menu::CheckMenuItem::with_id(app,"profile-lock-fixture","lock",true,false,None::<&str>)?;
        app.manage(crate::LockControl { menu,pending:Arc::new(AtomicBool::new(false)) });
        let handle=app.handle().clone();let callback=handle.clone();
        crate::hotkeys::start(folder.join("global-hotkeys.json"),move||crate::toggle_profile_lock(&callback)).map_err(std::io::Error::other)?;
        let mut registered=false;
        for key in ["Ctrl+Alt+Shift+F11","Ctrl+Alt+Shift+F10","Ctrl+Alt+Shift+F9"] {
            if crate::hotkeys::set(Some(key.into()),0).is_ok() { registered=true; break; }
        }
        if !registered { return Err(std::io::Error::other("fixture hotkeys are all occupied").into()); }
        std::thread::spawn(move || {
            let result=(||->Result<(),String> {
                gui(&handle,|_| { crate::hotkeys::smoke_dispatch()?; crate::hotkeys::smoke_dispatch() })?;
                std::thread::sleep(Duration::from_millis(500));
                gui(&handle,|app| {
                    let core=app.state::<Arc<Controller>>();let control=app.state::<crate::LockControl>();
                    if !core.view().profile_locked || !control.menu.is_checked().map_err(|e|e.to_string())? || control.pending.load(Ordering::SeqCst) {
                        return Err("hotkey did not synchronize lock/menu or duplicate dispatch toggled twice".into());
                    }
                    if core.auto_switch_target("game.exe","","",false).as_deref()!=Some("daily") { return Err("locked target escaped".into()); }
                    // Exercise the exact entry used by the tray to unlock.
                    crate::toggle_profile_lock(app); Ok(())
                })?;
                std::thread::sleep(Duration::from_millis(500));
                gui(&handle,|app| {
                    let core=app.state::<Arc<Controller>>();let control=app.state::<crate::LockControl>();
                    if core.view().profile_locked || control.menu.is_checked().map_err(|e|e.to_string())? { return Err("tray entry did not unlock the hotkey state".into()); }
                    if core.auto_switch_target("game.exe","","",false).as_deref()!=Some("game") { return Err("unlock did not restore matching".into()); }
                    crate::hotkeys::smoke_dispatch()
                })?;
                std::thread::sleep(Duration::from_millis(500));
                gui(&handle,|app| {
                    let core=app.state::<Arc<Controller>>();
                    if !core.view().profile_locked || app.get_webview_window("main").is_some() { return Err("background hotkey did not remain active without WebView".into()); }
                    if core.generation.load(Ordering::Relaxed)!=3 { return Err("toggle revision count mismatch".into()); }
                    Ok(())
                })?;
                if folder.join("unused-profile-settings.json").exists() { return Err("runtime lock wrote profile settings".into()); }
                Ok(())
            })();
            let _=std::fs::write(folder.join("result.json"),serde_json::to_vec_pretty(&serde_json::json!({"ok":result.is_ok(),"error":result.err(),"realHardwareWritten":false,"productionSettingsAccess":false,"keyboardInjected":false,"webviewCreated":false})).unwrap());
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
        if matches!(event, tauri::RunEvent::Exit) {
            crate::hotkeys::stop();
        }
    });
    println!("{}", report.display());
}
