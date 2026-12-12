use crate::{
    auto_switch, battery_status, connection,
    controller::{Controller, Snapshot, UiState},
    cursor_skins, log, platform, updater,
    window::open_window,
};
use std::{
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager};

pub(crate) fn background(
    app: tauri::AppHandle,
    core: Arc<Controller>,
    instance: Arc<platform::AppInstance>,
) {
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
