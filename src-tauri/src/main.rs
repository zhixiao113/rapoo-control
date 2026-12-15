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
mod background;
mod commands;
mod diagnostics;
mod protocol;
#[cfg(debug_assertions)]
mod resource_probe;
mod switch_notice;
mod switch_popup;
mod taskbar;
#[cfg(debug_assertions)]
mod taskbar_lifecycle;
mod tray;
mod update_install;
mod updater;
mod window;

use background::background;
use controller::Controller;
use diagnostics::{log, log_background, restore_normal_default};
use std::sync::Arc;
use tauri::{Emitter, Manager};
use tray::{toggle_profile_lock, tray};
use window::{close_window, open_window};
#[cfg(debug_assertions)]
use {
    controller::{Snapshot, NORMAL_MOUSE_KEYS},
    std::time::Duration,
    tray::LockControl,
    window::open_lifecycle_window,
};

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
            commands::installation_status,
            commands::installation_action,
            commands::lock_hotkey_status,
            commands::set_lock_hotkey,
            commands::lock_hotkey_capture,
            commands::load_state,
            commands::initialize_state,
            commands::apply_profile,
            commands::save_state,
            commands::read_snapshot,
            commands::switch_to_other_receiver,
            commands::legacy_binding_pending,
            commands::restore_legacy_binding,
            commands::check_local_receiver,
            commands::polling_rate_snapshot,
            commands::set_dpi,
            commands::set_profile_preference,
            commands::set_polling,
            commands::set_pointer_speed,
            commands::list_processes,
            commands::list_applications,
            commands::list_game_executables,
            commands::choose_program_files,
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
            commands::window_action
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
