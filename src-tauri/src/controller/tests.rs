use super::*;
/// Explicit synthetic benchmark: only the already-applied path is used,
/// so this never opens HID, persists settings or changes pointer speed.
#[test]
#[ignore = "explicit resource benchmark, no hardware"]
fn resource_benchmark_applied_profile() {
    use std::time::Instant;
    let core = Controller::new(std::env::temp_dir().join(format!(
        "rapoo-resource-benchmark-{}.json",
        std::process::id()
    )))
    .unwrap();
    let mut ui = fixture();
    ui.active_id = "a".into();
    ui.settings.auto_switch = false;
    for index in 0..23 {
        let mut profile = ui.profiles[0].clone();
        profile.id = format!("cover-{index}");
        profile.image = format!("data:image/png;base64,{}", "A".repeat(179960));
        profile.processes.clear();
        ui.profiles.push(profile);
    }
    core.saved.lock().unwrap().ui = Some(ui);
    core.saved.lock().unwrap().applied_id = Some("a".into());
    core.snapshot.lock().unwrap().connection = Some(crate::connection::Connection::Radio);
    let iterations = 1000;
    let start = Instant::now();
    for _ in 0..iterations {
        assert!(core
            .auto_switch_checked("", "", "", false, || true)
            .unwrap()
            .is_none());
    }
    let disabled = start.elapsed().as_secs_f64();
    core.saved
        .lock()
        .unwrap()
        .ui
        .as_mut()
        .unwrap()
        .settings
        .auto_switch = true;
    let start = Instant::now();
    for _ in 0..iterations {
        assert!(core
            .auto_switch_checked("code.exe", "", "", false, || true)
            .unwrap()
            .is_none());
    }
    let applied = start.elapsed().as_secs_f64();
    println!(
        "{}",
        serde_json::json!({"iterations":iterations, "coverBytes":23*179982, "disabledSeconds":disabled, "appliedSeconds":applied, "hardwareAccess":false})
    );
}
#[test]
fn low_battery_is_independent_from_switch_notifications_and_uses_only_valid_cached_readings() {
    let core = Controller::new(
        std::env::temp_dir().join(format!("rapoo-low-{}.json", std::process::id())),
    )
    .unwrap();
    let mut ui = fixture();
    ui.validate().unwrap();
    assert!(ui.settings.low_battery_notification);
    assert_eq!(ui.settings.low_battery_threshold, 20);
    ui.settings.switch_notification = false;
    core.saved.lock().unwrap().ui = Some(ui.clone());
    {
        let mut snapshot = core.snapshot.lock().unwrap();
        snapshot.connection = Some(crate::connection::Connection::Radio);
        snapshot.battery = Some(15);
        assert!(core.take_switch_notice().is_none()); // Never blocks the GUI.
    }
    let (policy, notice) = core.take_switch_notice().unwrap();
    assert!(!policy.switches && policy.battery);
    assert_eq!(notice.unwrap().kind, crate::switch_notice::Kind::Battery);
    assert!(core.take_switch_notice().unwrap().1.is_none());
    core.snapshot.lock().unwrap().connection = None;
    assert!(core.take_switch_notice().unwrap().1.is_none());
    core.snapshot.lock().unwrap().connection = Some(crate::connection::Connection::Bluetooth);
    assert!(core.take_switch_notice().unwrap().1.is_none());
    ui.settings.low_battery_threshold = 21;
    assert!(ui.validate().is_err());
}
#[test]
fn switch_notice_is_emitted_for_failed_switch_but_not_settings_edits_or_busy_cache() {
    let path = std::env::temp_dir().join(format!("rapoo-notices-{}.json", std::process::id()));
    let core = Controller::new(path.clone()).unwrap();
    let mut ui = fixture();
    ui.validate().unwrap();
    assert!(ui.settings.switch_notification); // Legacy settings migrate on.
    core.saved.lock().unwrap().ui = Some(ui.clone());
    core.snapshot.lock().unwrap().connection = Some(crate::connection::Connection::Bluetooth);
    let saved = core.saved.lock().unwrap();
    assert!(core.take_switch_notice().is_none());
    drop(saved);
    // A settings-only disk save never generates a configuration-switch OSD.
    core.save_ui_locked(ui.clone(), false).unwrap();
    assert!(core.take_switch_notice().unwrap().1.is_none());
    ui.active_id = "b".into();
    assert!(core.save_ui_locked(ui.clone(), true).is_err());
    let (enabled, notice) = core.take_switch_notice().unwrap();
    assert!(enabled.switches);
    let notice = notice.unwrap();
    assert!(notice.failed);
    assert!(notice.text.contains("2.4G"));
    assert_eq!(core.load().ui.unwrap().active_id, "a");
    core.saved
        .lock()
        .unwrap()
        .ui
        .as_mut()
        .unwrap()
        .settings
        .switch_notification = false;
    assert!(core.save_ui_locked(ui, true).is_err());
    let (policy, notice) = core.take_switch_notice().unwrap();
    assert!(!policy.switches);
    assert!(notice.is_none());
    let _ = fs::remove_file(path);
}

#[test]
fn launcher_default_mode_preserves_bindings_and_game_inheritance() {
    let mut ui = fixture();
    ui.profiles[0].processes = vec!["delta_force_launcher.exe".into()];
    ui.profiles[0].application_paths.insert(
        "delta_force_launcher.exe".into(),
        vec![r"e:\games\launcher\delta_force_launcher.exe".into()],
    );
    let mut daily = ui.profiles[1].clone();
    daily.id = "daily".into();
    daily.processes.clear();
    ui.profiles.push(daily);
    ui.validate().unwrap();
    assert!(!ui.settings.launcher_uses_default); // Legacy settings omit it.
    let bindings = serde_json::to_value(&ui.profiles).unwrap();
    let launcher_path = r"e:\games\launcher\delta_force_launcher.exe";
    let target = |ui: &UiState, process: &str, path: &str, ancestors: &[_]| {
        ui.matching_profile_with_ancestors(process, path, "", ancestors)
            .map(|(p, rule)| (p.id.clone(), rule))
    };
    assert_eq!(
        target(&ui, "delta_force_launcher.exe", launcher_path, &[])
            .unwrap()
            .0,
        "a"
    );
    ui.settings.launcher_uses_default = true;
    let result = target(&ui, "DELTA_FORCE_LAUNCHER.EXE", launcher_path, &[]).unwrap();
    assert_eq!(result, ("daily".into(), "启动器使用默认配置".into()));
    let ancestors = vec![crate::process_tree::Process {
        pid: 1,
        parent: 0,
        born: 1,
        path: launcher_path.into(),
    }];
    assert_eq!(
        target(&ui, "game.exe", r"e:\games\launcher\game.exe", &ancestors)
            .unwrap()
            .0,
        "a"
    );
    // A second launcher in the chain also stays on the default profile.
    assert_eq!(
        target(
            &ui,
            "child_launcher.exe",
            r"e:\child_launcher.exe",
            &ancestors
        )
        .unwrap()
        .0,
        "daily"
    );
    assert_eq!(
        target(&ui, "notepad.exe", r"c:\windows\notepad.exe", &[])
            .unwrap()
            .0,
        "daily"
    );
    assert_eq!(
        target(&ui, "chrome.exe", r"c:\apps\chrome.exe", &ancestors)
            .unwrap()
            .0,
        "daily"
    );
    assert_eq!(serde_json::to_value(&ui.profiles).unwrap(), bindings);
    let mut saved: UiState =
        serde_json::from_value(serde_json::to_value(&ui).unwrap()).unwrap();
    assert!(saved.settings.launcher_uses_default);
    saved.profiles[1].processes = vec!["game.exe".into()];
    assert_eq!(
        target(&saved, "game.exe", r"e:\games\game.exe", &ancestors)
            .unwrap()
            .0,
        "b"
    );
    saved.profiles[1].processes.push("notepad.exe".into());
    assert_eq!(
        target(&saved, "notepad.exe", r"c:\windows\notepad.exe", &[])
            .unwrap()
            .0,
        "b"
    );
    saved.settings.auto_switch = false;
    assert!(target(&saved, "delta_force_launcher.exe", launcher_path, &[]).is_none());
    ui.settings.launcher_uses_default = false;
    assert_eq!(
        target(&ui, "delta_force_launcher.exe", launcher_path, &[])
            .unwrap()
            .0,
        "a"
    );
    assert_eq!(
        target(&ui, "game.exe", r"e:\games\game.exe", &ancestors)
            .unwrap()
            .0,
        "a"
    );
}

#[test]
fn launcher_descendant_inherits_but_explicit_game_and_web_rules_win() {
    let mut ui = fixture();
    ui.profiles[0].processes = vec!["launcher.exe".into()];
    ui.profiles[0]
        .application_paths
        .insert("launcher.exe".into(), vec![r"e:\games\launcher.exe".into()]);
    let mut daily = ui.profiles[1].clone();
    daily.id = "daily".into();
    daily.processes.clear();
    ui.profiles.push(daily);
    ui.validate().unwrap();
    let ancestors = vec![crate::process_tree::Process {
        pid: 1,
        parent: 0,
        born: 1,
        path: r"e:\games\launcher.exe".into(),
    }];
    let (profile, rule) = ui
        .matching_profile_with_ancestors("game.exe", r"e:\games\bin\game.exe", "", &ancestors)
        .unwrap();
    assert_eq!(profile.id, "a");
    assert!(rule.starts_with("启动器子程序"));
    assert_eq!(
        ui.matching_profile_with_ancestors("notepad.exe", r"c:\windows\notepad.exe", "", &[])
            .unwrap()
            .0
            .id,
        "daily"
    );
    assert_eq!(
        ui.matching_profile_with_ancestors("chrome.exe", r"c:\apps\chrome.exe", "", &ancestors)
            .unwrap()
            .0
            .id,
        "daily"
    );
    ui.profiles[1].processes.push("game.exe".into());
    assert_eq!(
        ui.matching_profile_with_ancestors(
            "game.exe",
            r"e:\games\bin\game.exe",
            "",
            &ancestors
        )
        .unwrap()
        .0
        .id,
        "b"
    );
    let wrong = vec![crate::process_tree::Process {
        path: r"f:\other\launcher.exe".into(),
        ..ancestors[0].clone()
    }];
    assert_eq!(
        ui.matching_profile_with_ancestors(
            "othergame.exe",
            r"e:\games\othergame.exe",
            "",
            &wrong
        )
        .unwrap()
        .0
        .id,
        "daily"
    );
}
#[test]
fn exact_paths_separate_installations_and_preserve_roundtrip_preferences() {
    let mut ui = fixture();
    ui.profiles[0].processes = vec!["Game.EXE".into()];
    ui.profiles[1].processes = vec!["game.exe".into()];
    ui.profiles[0]
        .application_paths
        .insert("GAME.EXE".into(), vec![r"C:\Games\A\Game.exe".into()]);
    ui.profiles[1].application_paths.insert(
        "game.exe".into(),
        vec![r"D:\Games\B\Game.exe".into(), r"E:\Games\B\Game.exe".into()],
    );
    ui.validate().unwrap();
    ui.profiles[1].dpi = 1600;
    ui.profiles[1].polling = 1000;
    ui.profiles[1].pointer_speed = 11;
    for (path, expected) in [
        (r"c:/games/a/game.exe", "a"),
        (r"D:\Games\B\Game.exe", "b"),
        (r"E:\Games\B\Game.exe", "b"),
    ] {
        let (profile, rule) = ui.matching_profile_rule("GAME.EXE", path, "").unwrap();
        assert_eq!(profile.id, expected);
        assert_eq!(rule, "程序路径");
    }
    assert!(ui.matching_profile_rule("game.exe", "", "").is_none());
    assert!(ui
        .matching_profile_rule("game.exe", r"F:\Other\game.exe", "")
        .is_none());
    let mut restored: UiState =
        serde_json::from_slice(&serde_json::to_vec(&ui).unwrap()).unwrap();
    restored.validate().unwrap();
    assert_eq!(
        serde_json::to_value(&restored).unwrap(),
        serde_json::to_value(&ui).unwrap()
    );
    restored.profiles[1].application_paths.clear();
    assert!(restored.validate().unwrap_err().contains("已由"));
    let mut overlap = ui.clone();
    overlap.profiles[1]
        .application_paths
        .get_mut("game.exe")
        .unwrap()
        .push(r"c:\games\a\game.exe".into());
    assert!(overlap.validate().unwrap_err().contains("已由"));
    let mut malformed = ui;
    malformed.profiles[1]
        .application_paths
        .insert("game.exe".into(), vec![r"c:\games\other.exe".into()]);
    assert!(malformed.validate().is_err());
}
#[test]
fn binding_status_is_deduplicated_and_never_claims_unconfirmed_application() {
    let core = Controller::new(
        std::env::temp_dir().join(format!("rapoo-binding-status-{}.json", std::process::id())),
    )
    .unwrap();
    let mut ui = fixture();
    ui.validate().unwrap();
    core.saved.lock().unwrap().ui = Some(ui);
    let report = |focused| {
        core.update_binding_status("code.exe", r"c:\apps\code.exe", "", focused, "switching")
    };
    let first = report(false).unwrap();
    assert_eq!(first.phase, "unavailable");
    assert_eq!(first.sequence, 1);
    assert!(report(false).is_none());
    {
        let mut snapshot = core.snapshot.lock().unwrap();
        snapshot.connected = true;
        snapshot.connection = Some(crate::connection::Connection::Radio);
    }
    assert_eq!(report(false).unwrap().phase, "switching");
    core.saved.lock().unwrap().applied_id = Some("a".into());
    let active = report(false).unwrap();
    assert_eq!(active.phase, "active");
    assert!(active.sequence > first.sequence);
    assert_eq!(
        core.update_binding_status("", "", "", false, "pending")
            .unwrap()
            .phase,
        "unknown"
    );
    assert_eq!(report(false).unwrap().phase, "active");
    let held = report(true).unwrap();
    assert_eq!(held.phase, "held");
    assert_eq!(held.application, "code.exe");
    assert_eq!(held.profile_id, "a");
    core.snapshot.lock().unwrap().connection = Some(crate::connection::Connection::Bluetooth);
    assert_eq!(report(true).unwrap().phase, "unavailable");
    core.saved
        .lock()
        .unwrap()
        .ui
        .as_mut()
        .unwrap()
        .settings
        .auto_switch = false;
    assert_eq!(report(true).unwrap().phase, "disabled");
    assert_eq!(
        core.generation.load(Ordering::Relaxed),
        0,
        "status sampling must not mutate configuration revision"
    );
    assert!(
        !core.path.exists(),
        "observing matches must not persist user settings"
    );
}
#[test]
fn legacy_semicolon_executable_remains_valid_after_binding_upgrade() {
    let mut ui = fixture();
    ui.profiles[0].processes = vec!["Foo;Bar.EXE".into()];
    ui.validate().unwrap();
    assert_eq!(
        ui.matching_profile_rule("foo;bar.exe", "", "")
            .unwrap()
            .0
            .id,
        "a"
    );
}
fn fixture() -> UiState {
    serde_json::from_value(serde_json::json!({
        "version":2,"activeId":"a","dpi":2450,"polling":500,"pointerSpeed":7,
        "settings":{"releaseWindow":true,"startAtLogin":false,"autoSwitch":true},
        "profiles":[{"id":"a","name":"默认","image":"","processes":["Code.EXE"],"keys":vec!["raw:12:1";11]},
                    {"id":"b","name":"设计","image":"","processes":[],"keys":vec!["Z";11]}]
    })).unwrap()
}
#[test]
fn temporary_lock_blocks_queued_targets_without_persisting_and_resumes_after_unlock() {
    let path = std::env::temp_dir().join(format!("rapoo-lock-{}.json", std::process::id()));
    let core = Controller::new(path.clone()).unwrap();
    let mut ui = fixture();
    ui.profiles[1].processes = vec!["game.exe".into()];
    ui.validate().unwrap();
    core.saved.lock().unwrap().ui = Some(ui);
    core.saved.lock().unwrap().applied_id = Some("a".into());
    core.snapshot.lock().unwrap().connection = Some(crate::connection::Connection::Radio);
    core.persist(&core.load()).unwrap();
    let before = fs::read(&path).unwrap();
    assert!(core.toggle_profile_lock().unwrap().profile_locked);
    assert_eq!(
        core.auto_switch_target("game.exe", "", "", false)
            .as_deref(),
        Some("a")
    );
    assert!(core.auto_switch("game.exe", "", false).unwrap().is_none());
    assert_eq!(core.load().ui.unwrap().active_id, "a");
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(!Controller::new(path.clone()).unwrap().view().profile_locked);
    // Manual changes are allowed; the runtime lock follows the selected profile.
    core.saved.lock().unwrap().ui.as_mut().unwrap().active_id = "b".into();
    assert_eq!(
        core.auto_switch_target("code.exe", "", "", false)
            .as_deref(),
        Some("b")
    );
    assert!(!core.toggle_profile_lock().unwrap().profile_locked);
    assert_eq!(
        core.auto_switch_target("code.exe", "", "", false)
            .as_deref(),
        Some("a")
    );
    fs::remove_file(path).unwrap();
}
#[test]
fn website_rules_precede_browser_binding_and_survive_roundtrip() {
    let mut ui = fixture();
    ui.profiles[0].processes = vec!["chrome.exe".into()];
    ui.profiles[1].websites = vec![" YouTube ".into(), "在线文档".into()];
    ui.profiles[0]
        .application_names
        .insert("chrome.exe".into(), "Google Chrome".into());
    ui.validate().unwrap();
    assert_eq!(ui.profiles[1].websites[0], "youtube");
    assert_eq!(
        ui.matching_profile("chrome.exe", "YouTube - 视频")
            .unwrap()
            .id,
        "b"
    );
    assert_eq!(
        ui.matching_profile("chrome.exe", "新建标签页").unwrap().id,
        "a"
    );
    assert!(ui.matching_profile("notepad.exe", "YouTube").is_none());
    ui.profiles[0].websites = vec!["youtube music".into()];
    assert_eq!(
        ui.matching_profile("chrome.exe", "YouTube Music")
            .unwrap()
            .id,
        "a"
    );
    ui.profiles[0].websites.push("abc".into());
    ui.profiles[1].websites.push("😀😀".into());
    assert_eq!(
        ui.matching_profile("chrome.exe", "abc 😀😀").unwrap().id,
        "a"
    );
    let mut restored: UiState =
        serde_json::from_slice(&serde_json::to_vec(&ui).unwrap()).unwrap();
    restored.validate().unwrap();
    assert_eq!(
        restored.profiles[0].application_names["chrome.exe"],
        "Google Chrome"
    );
    restored.profiles[0].websites.push("YOUTUBE".into());
    assert!(restored.validate().unwrap_err().contains("已由"));
    ui.settings.auto_switch = false;
    assert!(ui.matching_profile("chrome.exe", "YouTube").is_none());
}
#[test]
fn unbound_foreground_returns_default_and_default_cannot_own_rules() {
    let mut ui = fixture();
    ui.profiles[0].id = "daily".into();
    ui.active_id = "b".into();
    ui.profiles[0].processes.clear();
    ui.profiles[1].processes = vec!["game.exe".into()];
    ui.profiles[1].websites = vec!["抖音".into()];
    ui.validate().unwrap();
    assert_eq!(ui.matching_profile("game.exe", "").unwrap().id, "b");
    assert_eq!(
        ui.matching_profile("chrome.exe", "抖音 - 记录美好生活")
            .unwrap()
            .id,
        "b"
    );
    assert_eq!(
        ui.matching_profile("chrome.exe", "新建标签页").unwrap().id,
        "daily"
    );
    assert_eq!(ui.matching_profile("explorer.exe", "").unwrap().id, "daily");
    ui.settings.auto_switch = false;
    assert!(ui.matching_profile("explorer.exe", "").is_none());
    ui.profiles[0].processes.push("cannot.exe".into());
    assert!(ui.validate().unwrap_err().contains("新建配置"));
    ui.profiles[0].processes.clear();
    ui.profiles[0].websites.push("不能绑定".into());
    assert!(ui.validate().unwrap_err().contains("新建配置"));
}
#[test]
fn legacy_default_rules_are_removed_on_load_without_changing_keys_or_performance() {
    let path =
        std::env::temp_dir().join(format!("rapoo-default-rules-{}.json", std::process::id()));
    let mut ui = fixture();
    ui.validate().unwrap();
    ui.profiles[0].id = "daily".into();
    ui.active_id = "daily".into();
    ui.profiles[0].keys = NORMAL_MOUSE_KEYS.iter().map(|s| (*s).into()).collect();
    ui.profiles[0].keys[5] = "Q".into();
    ui.profiles[0].websites = vec!["旧网站".into()];
    ui.profiles[0]
        .application_names
        .insert("code.exe".into(), "Code".into());
    let original_keys = ui.profiles[0].keys.clone();
    let performance = ui.profiles[0].performance();
    let bytes = serde_json::to_vec(&Persisted {
        action_codec: 1,
        ui: Some(ui),
        ..Default::default()
    })
    .unwrap();
    fs::write(&path, &bytes).unwrap();
    let loaded = Controller::new(path.clone()).unwrap().load().ui.unwrap();
    assert!(loaded.profiles[0].processes.is_empty());
    assert!(loaded.profiles[0].websites.is_empty());
    assert!(loaded.profiles[0].application_names.is_empty());
    assert_eq!(loaded.profiles[0].keys, original_keys);
    assert_eq!(loaded.profiles[0].performance(), performance);
    assert_eq!(
        fs::read(&path).unwrap(),
        bytes,
        "load leaves the original file unchanged until normal save"
    );
    let mut old = loaded.clone();
    old.profiles.remove(0);
    old.active_id = "b".into();
    while old.profiles.len() < 24 {
        let mut profile = old.profiles[0].clone();
        profile.id = format!("custom-{}", old.profiles.len());
        profile.processes.clear();
        profile.websites.clear();
        old.profiles.push(profile);
    }
    let bytes = serde_json::to_vec(&Persisted {
        action_codec: 1,
        ui: Some(old.clone()),
        ..Default::default()
    })
    .unwrap();
    fs::write(&path, &bytes).unwrap();
    let upgraded = Controller::new(path.clone()).unwrap().load().ui.unwrap();
    assert_eq!(upgraded.active_id, "b");
    assert_eq!(upgraded.profiles.len(), 25);
    assert_eq!(upgraded.profiles[0].id, "daily");
    assert_eq!(
        serde_json::to_value(&upgraded.profiles[1..]).unwrap(),
        serde_json::to_value(&old.profiles).unwrap()
    );
    let bytes = serde_json::to_vec(&Persisted {
        action_codec: 0,
        ui: Some(old),
        ..Default::default()
    })
    .unwrap();
    fs::write(&path, bytes).unwrap();
    let upgraded = Controller::new(path.clone()).unwrap().load().ui.unwrap();
    assert_eq!(&upgraded.profiles[0].keys[5..7], &["back", "forward"]);
    fs::remove_file(path).unwrap();
}
#[test]
fn client_focus_toggle_defaults_on_and_off_explicitly_returns_default() {
    let mut ui = fixture();
    ui.validate().unwrap();
    ui.profiles[0].id = "daily".into();
    ui.profiles[0].processes.clear();
    ui.active_id = "b".into();
    ui.profiles[1].processes = vec!["game.exe".into()];
    assert!(
        ui.settings.preserve_client_profile,
        "old settings default to preserving the client profile"
    );
    assert!(ui
        .automatic_profile("rapoo-control.exe", "", true)
        .is_none());
    assert!(ui
        .automatic_profile("msedgewebview2.exe", "", true)
        .is_none());
    assert_eq!(ui.automatic_profile("game.exe", "", false).unwrap().id, "b");
    assert_eq!(
        ui.automatic_profile("explorer.exe", "", false).unwrap().id,
        "daily"
    );
    ui.settings.preserve_client_profile = false;
    assert_eq!(
        ui.automatic_profile("rapoo-control.exe", "", true)
            .unwrap()
            .id,
        "daily"
    );
    assert_eq!(
        ui.automatic_profile("msedgewebview2.exe", "", true)
            .unwrap()
            .id,
        "daily"
    );
    let persisted: UiState = serde_json::from_slice(&serde_json::to_vec(&ui).unwrap()).unwrap();
    assert!(!persisted.settings.preserve_client_profile);
    ui.settings.auto_switch = false;
    assert!(ui
        .automatic_profile("rapoo-control.exe", "", true)
        .is_none());
}
#[test]
fn taskbar_percentage_survives_transient_battery_and_configuration_failures() {
    let core = Controller::new(
        std::env::temp_dir().join(format!("rapoo-taskbar-cache-{}.json", std::process::id())),
    )
    .unwrap();
    let radio = Some(crate::connection::Connection::Radio);
    core.record_battery(radio, Some(81), None);
    assert_eq!(core.taskbar_battery(), Some((true, Some(81))));
    core.record_battery(radio, None, Some("鼠标暂未响应".into()));
    assert_eq!(
        core.taskbar_battery(),
        Some((true, Some(81))),
        "one missing battery reply must not erase the independent taskbar reading"
    );
    core.update_snapshot(Snapshot {
        connection: radio,
        message: "配置核验失败".into(),
        ..Snapshot::default()
    });
    assert_eq!(core.taskbar_battery(), Some((true, Some(81))));
    core.record_battery(radio, Some(80), None);
    assert_eq!(core.taskbar_battery(), Some((true, Some(80))));
}
#[test]
fn battery_refresh_preserves_confirmed_config_and_yields_to_device_transactions() {
    let path =
        std::env::temp_dir().join(format!("rapoo-battery-only-{}.json", std::process::id()));
    let core = Controller::new(path).unwrap();
    let _io = core.io.lock().unwrap();
    assert!(core.refresh_battery().is_none()); // No PnP/HID work while busy.
    core.saved.lock().unwrap().applied_id = Some("daily".into());
    core.update_snapshot(Snapshot {
        connected: true,
        connection: Some(crate::connection::Connection::Radio),
        dpi: Some(1600),
        applied_id: Some("daily".into()),
        keys: vec![KeyState { func: 3, value: 1 }; 11],
        ..Snapshot::default()
    });
    let before = core.snapshot.lock().unwrap().clone();
    let refreshed = core.record_battery(before.connection, Some(81), None);
    assert_eq!(refreshed.dpi, before.dpi);
    assert_eq!(refreshed.keys, before.keys);
    assert_eq!(refreshed.applied_id, before.applied_id);
    assert_eq!(refreshed.revision, before.revision);
    assert!(refreshed.connected);
    assert_eq!(refreshed.battery, Some(81));
    let failed = core.record_battery(before.connection, None, None);
    assert_eq!(failed.battery, None);
    assert!(failed.connected);
    let disconnected = core.record_battery(None, None, Some("disconnected".into()));
    assert!(!disconnected.connected);
    assert!(disconnected.keys.is_empty());
    assert!(core.load().applied_id.is_none());
    assert!(disconnected.revision > refreshed.revision);
}
#[test]
fn obsolete_foreground_request_is_rejected_before_any_device_access() {
    let core = Controller::new(std::env::temp_dir().join(format!(
        "rapoo-stale-foreground-{}.json",
        std::process::id()
    )))
    .unwrap();
    assert!(core
        .auto_switch_checked("game.exe", "", "", false, || false)
        .unwrap()
        .is_none());
    assert_eq!(core.generation.load(Ordering::Relaxed), 0);
}
#[test]
fn foreground_changed_during_rule_resolution_never_reaches_hardware() {
    let core = Controller::new(
        std::env::temp_dir().join(format!("rapoo-resolve-race-{}.json", std::process::id())),
    )
    .unwrap();
    let mut ui = fixture();
    ui.validate().unwrap();
    core.saved.lock().unwrap().ui = Some(ui);
    let samples = std::cell::Cell::new(0);
    let before = core.generation.load(Ordering::Relaxed);
    let result = core.auto_switch_checked("code.exe", "", "", false, || {
        let n = samples.get();
        samples.set(n + 1);
        n == 0
    });
    assert!(result.unwrap().is_none());
    assert_eq!(samples.get(), 2);
    assert_eq!(core.generation.load(Ordering::Relaxed), before);
}
#[test]
fn taskbar_cached_lookup_skips_busy_state_without_waiting_or_reading_hardware() {
    let path =
        std::env::temp_dir().join(format!("rapoo-taskbar-cached-{}.json", std::process::id()));
    let core = Controller::new(path).unwrap();
    assert_eq!(core.taskbar_battery(), Some((true, None)));
    let saved = core.saved.lock().unwrap();
    assert_eq!(core.taskbar_battery(), None);
    drop(saved);
    let snapshot = core.snapshot.lock().unwrap();
    assert_eq!(
        core.taskbar_battery(),
        Some((true, None)),
        "configuration snapshot contention must not block the battery module"
    );
    drop(snapshot);
    let cache = core.battery_display.lock().unwrap();
    assert_eq!(core.taskbar_battery(), None);
    drop(cache);
    assert_eq!(core.taskbar_battery(), Some((true, None)));
}
#[test]
fn taskbar_option_defaults_on_and_only_displays_available_device_battery() {
    let path =
        std::env::temp_dir().join(format!("rapoo-battery-option-{}.json", std::process::id()));
    let core = Controller::new(path).unwrap();
    let mut ui = fixture();
    ui.validate().unwrap();
    assert!(ui.settings.taskbar_battery);
    core.saved.lock().unwrap().ui = Some(ui);
    assert_eq!(core.taskbar_battery(), Some((true, None)));
    core.record_battery(Some(crate::connection::Connection::Radio), Some(81), None);
    assert_eq!(core.taskbar_battery(), Some((true, Some(81))));
    let mut saved = core.load();
    saved.ui.as_mut().unwrap().settings.taskbar_battery = false;
    let restored: Persisted =
        serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
    assert!(!restored.ui.as_ref().unwrap().settings.taskbar_battery);
    *core.saved.lock().unwrap() = restored;
    assert_eq!(core.taskbar_battery(), Some((false, Some(81))));
    core.battery_display.lock().unwrap().clear();
    assert_eq!(core.taskbar_battery(), Some((false, None)));
}
#[test]
fn bluetooth_identification_does_not_claim_configuration_support_or_write_hardware() {
    let path = std::env::temp_dir().join(format!("rapoo-bt-mode-{}.json", std::process::id()));
    let core = Controller::new(path).unwrap();
    let mut ui = fixture();
    ui.validate().unwrap();
    core.saved.lock().unwrap().ui = Some(ui.clone());
    core.snapshot.lock().unwrap().connection = Some(crate::connection::Connection::Bluetooth);
    assert!(core
        .auto_switch("not-bound.exe", "", false)
        .unwrap()
        .is_none());
    let before = core.view();
    let error = core
        .apply_profile(&ui.active_id)
        .err()
        .expect("Bluetooth writes must be rejected");
    assert!(error.contains("蓝牙连接"));
    assert!(error.contains("2.4G"));
    assert_eq!(core.view().revision, before.revision);
    assert_eq!(
        core.view().connection,
        Some(crate::connection::Connection::Bluetooth)
    );
    assert_eq!(core.view().battery, None);
    let _transaction = core.io.lock().unwrap();
    assert!(
        core.refresh_connection().is_none(),
        "polling must skip an in-flight transaction"
    );
}
#[test]
fn radio_recovery_invalidates_foreground_cache_even_when_no_profile_is_applied() {
    let path = std::env::temp_dir().join(format!(
        "rapoo-transport-recovery-{}.json",
        std::process::id()
    ));
    let core = Controller::new(path).unwrap();
    let bluetooth = core.update_snapshot(Snapshot {
        connection: Some(crate::connection::Connection::Bluetooth),
        ..Snapshot::default()
    });
    assert_eq!(core.load().applied_id, None);
    let radio = core.update_snapshot(Snapshot {
        connected: true,
        connection: Some(crate::connection::Connection::Radio),
        ..Snapshot::default()
    });
    assert!(radio.revision > bluetooth.revision);
    assert_eq!(core.load().applied_id, None);
    let stable = core.update_snapshot(radio.clone());
    assert_eq!(stable.revision, radio.revision);
    let disconnected = core.update_snapshot(Snapshot::default());
    assert!(disconnected.revision > radio.revision);
    assert_eq!(disconnected.battery, None);
}
#[test]
fn bluetooth_battery_failure_clears_old_percentage_without_losing_connection_or_profiles() {
    let path =
        std::env::temp_dir().join(format!("rapoo-bt-battery-{}.json", std::process::id()));
    let core = Controller::new(path).unwrap();
    let ui = fixture();
    let original = serde_json::to_value(&ui).unwrap();
    core.saved.lock().unwrap().ui = Some(ui);
    core.update_snapshot(Snapshot {
        connection: Some(crate::connection::Connection::Bluetooth),
        battery: Some(82),
        ..Snapshot::default()
    });
    assert_eq!(core.taskbar_battery().unwrap().1, Some(82));
    assert_eq!(core.view().battery, Some(82));
    core.update_snapshot(Snapshot {
        connection: Some(crate::connection::Connection::Bluetooth),
        message: "电量暂不可用".into(),
        ..Snapshot::default()
    });
    assert_eq!(
        core.view().connection,
        Some(crate::connection::Connection::Bluetooth)
    );
    assert_eq!(core.taskbar_battery().unwrap().1, None);
    assert_eq!(core.view().battery, None);
    assert_eq!(core.view().applied_id, None);
    assert_eq!(
        serde_json::to_value(core.load().ui.unwrap()).unwrap(),
        original
    );
}
#[test]
fn native_validation_enforces_process_ownership_and_active_profile() {
    let mut ui = fixture();
    ui.validate().unwrap();
    assert_eq!(ui.profiles[0].processes[0], "code.exe");
    ui.profiles[1].processes.push("CODE.exe".into());
    assert!(ui.validate().is_err());
    let mut ui = fixture();
    ui.active_id = "missing".into();
    assert!(ui.validate().is_err());
}
#[test]
fn default_profile_blocks_protected_writes_and_keeps_side_keys_editable() {
    let mut old = fixture();
    old.profiles[0].id = "daily".into();
    old.active_id = "daily".into();
    old.profiles[0].keys = NORMAL_MOUSE_KEYS.iter().map(|key| (*key).into()).collect();
    let mut ui = old.clone();
    ui.profiles[0].keys[5] = "Q".into();
    ui.profiles[0].keys[6] = "Z".into();
    validate_default_profile(&ui, Some(&old)).unwrap();
    ui.profiles[0].name = "重命名".into();
    for index in [0, 1, 2, 3, 4, 7, 8, 9, 10] {
        let mut invalid = ui.clone();
        invalid.profiles[0].keys[index] = "disabled".into();
        assert!(validate_default_profile(&invalid, Some(&old))
            .unwrap_err()
            .contains("无法在默认配置更改"));
    }
    ui.profiles[0].keys[4] = "Q".into();
    ui.profiles[0].keys[9] = "scrollLeft".into();
    assert!(normalize_default_profile(&mut ui));
    assert_eq!(&ui.profiles[0].keys[5..7], &["Q", "Z"]);
    assert_eq!(ui.profiles[0].keys[4], "dpiCycle");
    assert_eq!(&ui.profiles[0].keys[9..], &["scrollUp", "scrollDown"]);
    assert_eq!(ui.profiles[1].keys, old.profiles[1].keys);
    let mut legacy_template = vec!["Q".into(); 11];
    legacy_template[3] = "raw:123:456".into();
    let template = normal_mouse_template(&legacy_template);
    assert_eq!(template[3], "raw:123:456");
    assert_eq!(
        &template[5..],
        &[
            "back",
            "forward",
            "scrollLeft",
            "scrollRight",
            "scrollUp",
            "scrollDown"
        ]
    );
}
#[test]
fn native_state_survives_atomic_replacement() {
    let path = std::env::temp_dir().join(format!(
        "rapoo-test-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let core = Controller::new(path.clone()).unwrap();
    let mut ui = fixture();
    ui.validate().unwrap();
    let mut saved = Persisted {
        action_codec: 1,
        ui: Some(ui),
        default_keys: vec!["raw:12:1".into(); 11],
        applied_id: None,
        signal_anomalies: Vec::new(),
    };
    core.persist(&saved).unwrap();
    saved.ui.as_mut().unwrap().active_mut().dpi = 3200;
    saved.ui.as_mut().unwrap().sync_active_preferences();
    core.persist(&saved).unwrap();
    let loaded = Controller::new(path.clone()).unwrap().load();
    assert_eq!(loaded.ui.unwrap().dpi, 3200);
    assert_eq!(loaded.default_keys.len(), 11);
    fs::remove_file(path).unwrap();
}
#[test]
fn persistence_failure_rolls_back_hardware_and_reports_restore_failure() {
    let hardware = std::cell::Cell::new(3200);
    let result = transaction(
        || {
            hardware.set(1600);
            Ok(1600)
        },
        |_| Err("disk full".into()),
        || {
            hardware.set(3200);
            Ok(())
        },
    );
    assert_eq!(hardware.get(), 3200);
    assert!(result.unwrap_err().contains("已恢复原值"));
    let result: Result<u32, _> = transaction(
        || Err("readback failed".into()),
        |_| Ok(()),
        || Err("device unplugged".into()),
    );
    assert!(result.unwrap_err().contains("状态不确定"));
}
#[test]
fn old_action_names_migrate_once_without_changing_wire_behavior() {
    let mut ui = fixture();
    ui.profiles[0].keys[0] = "back".into();
    ui.profiles[1].keys[1] = "forward".into();
    let mut saved = Persisted {
        ui: Some(ui),
        default_keys: vec!["back".into(), "forward".into(), "raw:11:1".into()],
        ..Persisted::default()
    };
    saved.migrate_actions().unwrap();
    assert_eq!(saved.default_keys, ["scrollUp", "scrollDown", "raw:11:1"]);
    let ui = saved.ui.as_ref().unwrap();
    assert_eq!(
        actions::encode(&ui.profiles[0].keys[0]).unwrap(),
        KeyState { func: 11, value: 1 }
    );
    assert_eq!(
        actions::encode(&ui.profiles[1].keys[1]).unwrap(),
        KeyState { func: 11, value: 2 }
    );
    assert_eq!((ui.dpi, ui.polling, ui.pointer_speed), (2450, 500, 7));
    saved.ui.as_mut().unwrap().profiles[0].keys[0] = "back".into();
    saved.migrate_actions().unwrap();
    assert_eq!(saved.ui.as_ref().unwrap().profiles[0].keys[0], "back");
    assert_eq!(
        actions::encode("back").unwrap(),
        KeyState { func: 3, value: 8 }
    );
    saved.action_codec = 2;
    assert!(saved.migrate_actions().is_err());
}
#[test]
fn legacy_performance_migrates_to_all_profiles_then_switches_independently() {
    let mut ui = fixture();
    ui.validate().unwrap();
    assert_eq!(ui.version, 3);
    assert!(ui
        .profiles
        .iter()
        .all(|profile| profile.performance() == (2450, 500, 7)));
    ui.profiles[1].dpi = 1600;
    ui.profiles[1].polling = 125;
    ui.profiles[1].pointer_speed = 12;
    ui.active_id = "b".into();
    ui.sync_active_preferences();
    assert_eq!((ui.dpi, ui.polling, ui.pointer_speed), (1600, 125, 12));
    assert_eq!(ui.profiles[0].performance(), (2450, 500, 7));
    let mut invalid = ui.clone();
    invalid.profiles[0].polling = 123;
    assert!(invalid.validate().is_err());
}
#[test]
fn profile_target_preserves_other_dpi_slots_metadata_and_unknown_keys() {
    let mut ui = fixture();
    ui.validate().unwrap();
    let mut dpi = Vec::new();
    for value in [16u16, 20, 24, 32, 48, 64, 80] {
        dpi.extend(value.to_le_bytes());
    }
    dpi.extend([0xab, 0xcd]);
    let before = HardwareState {
        keys: vec![
            KeyState {
                func: 222,
                value: 333
            };
            11
        ],
        dpi,
        index: 5,
        polling: vec![0xee, 4, 0xaa, 0xbb],
        pointer_speed: 12,
    };
    let mut profile = ui.active().clone();
    profile.keys = vec!["unknown".into(); 11];
    let target = target_hardware(&before, &profile).unwrap();
    assert_eq!(target.keys, before.keys);
    assert_eq!(&target.dpi[..10], &before.dpi[..10]);
    assert_eq!(&target.dpi[12..], &before.dpi[12..]);
    assert_eq!(u16::from_le_bytes([target.dpi[10], target.dpi[11]]), 49);
    assert_eq!(target.polling, vec![0xee, 2, 0xaa, 0xbb]);
    assert_eq!(target.pointer_speed, 7);
    assert_eq!(before.pointer_speed, 12);
    assert_eq!(before.polling[1], 4);
}
#[test]
fn invalid_device_baselines_are_rejected_before_forming_a_write_target() {
    let mut ui = fixture();
    ui.validate().unwrap();
    let mut dpi = vec![0xff; 16];
    dpi[..2].copy_from_slice(&protocol::dpi_to_device(1600).to_le_bytes());
    let baseline = HardwareState {
        keys: vec![KeyState { func: 3, value: 1 }; 11],
        dpi,
        index: 0,
        polling: vec![0, 4, 0, 0],
        pointer_speed: 10,
    };
    let target = target_hardware(&baseline, ui.active()).unwrap();
    assert_eq!(&target.dpi[2..], &baseline.dpi[2..]);
    for invalid in [
        HardwareState {
            index: 0x0302_0002,
            ..baseline.clone()
        },
        HardwareState {
            index: 7,
            ..baseline.clone()
        },
        HardwareState {
            dpi: vec![0; 16],
            ..baseline.clone()
        },
        HardwareState {
            dpi: vec![],
            ..baseline.clone()
        },
        HardwareState {
            keys: vec![],
            ..baseline.clone()
        },
        HardwareState {
            polling: vec![],
            ..baseline.clone()
        },
        HardwareState {
            polling: vec![0; 4],
            ..baseline.clone()
        },
        HardwareState {
            pointer_speed: 0,
            ..baseline
        },
    ] {
        assert!(target_hardware(&invalid, ui.active()).is_err());
    }
}
#[test]
fn partial_profile_failure_restores_keys_dpi_polling_pointer_together() {
    let baseline = ("old keys", 3200, 250, 12);
    for fail_at in 0..5 {
        let hardware = std::cell::RefCell::new(baseline);
        let result = transaction(
            || {
                hardware.borrow_mut().0 = "new keys";
                if fail_at == 0 {
                    return Err("key readback failed".into());
                }
                hardware.borrow_mut().1 = 1600;
                if fail_at == 1 {
                    return Err("dpi readback failed".into());
                }
                hardware.borrow_mut().2 = 1000;
                if fail_at == 2 {
                    return Err("polling readback failed".into());
                }
                hardware.borrow_mut().3 = 7;
                if fail_at == 3 {
                    return Err("pointer readback failed".into());
                }
                Ok(())
            },
            |_| Err("persist failed".into()),
            || {
                *hardware.borrow_mut() = baseline;
                Ok(())
            },
        );
        assert!(result.unwrap_err().contains("已恢复原值"));
        assert_eq!(*hardware.borrow(), baseline);
    }
}
#[test]
fn stale_or_other_profile_preference_request_never_reaches_hardware() {
    let path = std::env::temp_dir().join(format!(
        "rapoo-profile-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let core = Controller::new(path).unwrap();
    let mut ui = fixture();
    ui.validate().unwrap();
    core.saved.lock().unwrap().ui = Some(ui);
    assert!(core
        .set_profile_preference("b", 0, "dpi", 1600)
        .err()
        .unwrap()
        .contains("已切换"));
    assert!(core
        .set_profile_preference("a", 1, "dpi", 1600)
        .err()
        .unwrap()
        .contains("后台更新"));
    assert_eq!(core.load().ui.unwrap().active().dpi, 2450);
}
#[test]
fn radio_battery_survives_configuration_failure_without_a_webview() {
    let core = Controller::new(std::env::temp_dir().join(format!(
        "rapoo-background-battery-{}.json",
        std::process::id()
    )))
    .unwrap();
    let queried = std::cell::Cell::new(false);
    let snapshot = radio_snapshot(
        || {
            queried.set(true);
            Some(81)
        },
        || {
            assert!(
                queried.get(),
                "battery must be queried before key/DPI reads"
            );
            Err("读取 0x600 失败/设备忙".into())
        },
    );
    assert!(!snapshot.connected);
    assert!(snapshot.keys.is_empty());
    assert!(snapshot.message.contains("0x600"));
    core.update_snapshot(snapshot);
    assert_eq!(core.taskbar_battery(), Some((true, Some(81))));
    core.invalidate_applied("配置切换失败");
    assert_eq!(core.taskbar_battery(), Some((true, Some(81))));
    assert_eq!(core.view().applied_id, None);
    // Raw snapshots report unknown immediately. The separate taskbar cache
    // may retain a recent verified radio value for at most 90 seconds.
    core.update_snapshot(radio_snapshot(
        || None,
        || {
            Ok(Snapshot {
                connected: true,
                ..Snapshot::default()
            })
        },
    ));
    assert_eq!(core.view().battery, None);
    assert_eq!(core.taskbar_battery(), Some((true, Some(81))));
    core.update_snapshot(Snapshot::default());
    assert_eq!(core.view().connection, None);
    assert_eq!(core.taskbar_battery(), Some((true, Some(81))));
}
#[test]
fn radio_battery_rejects_invalid_percentage_without_claiming_config_success() {
    let snapshot = radio_snapshot(|| Some(101), || Err("配置读取失败".into()));
    assert_eq!(snapshot.battery, None);
    assert!(!snapshot.connected);
    assert_eq!(snapshot.applied_id, None);
}
#[test]
fn failed_transaction_invalidates_applied_confirmation_without_losing_settings() {
    let path = std::env::temp_dir().join(format!(
        "rapoo-cache-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let core = Controller::new(path).unwrap();
    let mut ui = fixture();
    ui.validate().unwrap();
    {
        let mut saved = core.saved.lock().unwrap();
        saved.ui = Some(ui);
        saved.applied_id = Some("a".into());
    }
    {
        let mut snapshot = core.snapshot.lock().unwrap();
        snapshot.connected = true;
        snapshot.applied_id = Some("a".into());
        snapshot.connection = Some(crate::connection::Connection::Radio);
        snapshot.battery = Some(81);
        snapshot.dpi = Some(2450);
    }
    core.record_battery(Some(crate::connection::Connection::Radio), Some(81), None);
    core.invalidate_applied("恢复失败");
    let view = core.view();
    assert_eq!(view.connection, Some(crate::connection::Connection::Radio));
    assert_eq!(view.battery, Some(81));
    assert_eq!(core.taskbar_battery().unwrap().1, Some(81));
    assert_eq!(core.load().applied_id, None);
    assert_eq!(
        core.load().ui.unwrap().active().performance(),
        (2450, 500, 7)
    );
    let snapshot = core.snapshot.lock().unwrap();
    assert!(!snapshot.connected);
    assert_eq!(snapshot.dpi, None);
    assert_eq!(snapshot.applied_id, None);
    assert!(snapshot.revision > 0);
    assert!(snapshot.message.contains("恢复失败"));
}
