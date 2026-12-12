//! Explicit, ignored MT760 check. Uses a workspace-only settings file and
//! restores the complete hardware baseline, including on assertion panics.
use super::*;

struct RestoreGuard {
    baseline: HardwareState,
    armed: bool,
}
impl RestoreGuard {
    fn restore(&mut self) -> Result<(), String> {
        restore_hardware(&self.baseline)?;
        let device = open_device()?;
        verify_hardware(&device, &self.baseline)?;
        self.armed = false;
        Ok(())
    }
}
impl Drop for RestoreGuard {
    fn drop(&mut self) {
        if self.armed {
            if let Err(error) = self.restore() {
                eprintln!("HARDWARE RESTORE FAILED: {error}");
            }
        }
    }
}

fn assert_profile(core: &Controller, id: &str, expected: (u32, u32, u32), keys: &[KeyState]) {
    let snapshot = core.read();
    assert!(snapshot.connected, "{}", snapshot.message);
    assert_eq!(snapshot.keys, keys);
    assert_eq!(
        (snapshot.dpi, snapshot.polling, snapshot.pointer_speed),
        (Some(expected.0), Some(expected.1), Some(expected.2))
    );
    let view = core.view();
    assert_eq!(view.applied_id.as_deref(), Some(id));
    let ui = view.ui.unwrap();
    assert_eq!(ui.active_id, id);
    assert_eq!(ui.active().performance(), expected);
    assert_eq!((ui.dpi, ui.polling, ui.pointer_speed), expected);
}

#[test]
#[ignore = "Temporarily writes one side key and active DPI; requires RAPOO_HARDWARE_TEST=1 and all clients exited"]
fn native_side_key_and_dpi_roundtrip_restores_complete_baseline() {
    assert_eq!(std::env::var("RAPOO_HARDWARE_TEST").as_deref(), Ok("1"));
    let _instance = platform::single_instance()
        .unwrap()
        .expect("Exit the client first");
    let profile = Profile {
        id: "hardware-check".into(),
        name: "Hardware check".into(),
        image: String::new(),
        processes: vec![],
        application_names: Default::default(),
        application_paths: Default::default(),
        websites: vec![],
        keys: vec!["unknown".into(); 11],
        dpi: 1600,
        polling: 125,
        pointer_speed: 10,
    };
    let prepare_at = std::time::Instant::now();
    let mut transfer =
        prepare_transfer(&profile).expect("Invalid baseline; no test settings written");
    let prepare_ms = prepare_at.elapsed().as_millis();
    transfer.target = transfer.before.clone();
    transfer.target.keys[5] = actions::encode("F8").unwrap();
    let offset = transfer.before.index as usize * 2;
    let old_dpi = protocol::device_to_dpi(u16::from_le_bytes([
        transfer.before.dpi[offset],
        transfer.before.dpi[offset + 1],
    ]));
    let test_dpi = if old_dpi < protocol::DPI_LIMIT_MAX {
        old_dpi + 50
    } else {
        old_dpi - 50
    };
    transfer.target.dpi[offset..offset + 2]
        .copy_from_slice(&protocol::dpi_to_device(test_dpi).to_le_bytes());
    let mut restore = RestoreGuard {
        baseline: transfer.before.clone(),
        armed: true,
    };
    let apply_at = std::time::Instant::now();
    let mut apply_ms = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        apply_transfer(&transfer).unwrap();
        apply_ms = Some(apply_at.elapsed().as_millis());
        verify_hardware(&transfer.device, &transfer.target).unwrap();
    }));
    drop(transfer); // Release exclusive handle before the guard reopens it.
    let restore_at = std::time::Instant::now();
    let restored = restore.restore();
    let restore_ms = restore_at.elapsed().as_millis();
    let artifacts = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("artifacts");
    fs::create_dir_all(&artifacts).unwrap();
    fs::write(
        artifacts.join("native-key-dpi-roundtrip.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"passed":result.is_ok() && restored.is_ok(),"writeReadbackPassed":result.is_ok(),"deviceRestored":restored.is_ok(),
            "restoreError":restored.as_ref().err(),"testKey":"F8","testDpi":test_dpi,
            "baselineDpi":old_dpi,"userSettingsModified":false,"prepareMs":prepare_ms,"applyAndVerifyMs":apply_ms,"restoreMs":restore_ms}),
        )
        .unwrap(),
    )
    .unwrap();
    restored.expect("Complete baseline restore failed");
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

#[test]
#[ignore = "Writes real MT760 settings temporarily; requires RAPOO_HARDWARE_TEST=1 and all clients exited"]
fn native_profile_performance_roundtrip_and_persistence_rollback() {
    assert_eq!(std::env::var("RAPOO_HARDWARE_TEST").as_deref(), Ok("1"));
    let _instance = platform::single_instance()
        .expect("Single-instance check failed")
        .expect("Exit the running client before hardware verification");
    let artifacts = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("artifacts");
    fs::create_dir_all(&artifacts).unwrap();
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = artifacts.join(format!("native-profile-hardware-settings-{unique}.json"));
    let core = Controller::new(path.clone()).unwrap();
    let before = core.read();
    assert!(
        before.connected,
        "{}; no test values written",
        before.message
    );
    assert_eq!(before.keys.len(), 11);
    let base = Profile {
        id: "hardware-a".into(),
        name: "Hardware A".into(),
        image: String::new(),
        processes: vec![],
        application_names: Default::default(),
        application_paths: Default::default(),
        websites: vec![],
        keys: before.actions.clone(),
        dpi: before.dpi.unwrap(),
        polling: before.polling.unwrap(),
        pointer_speed: before.pointer_speed.unwrap(),
    };
    let transfer = prepare_transfer(&base).unwrap();
    let mut restore = RestoreGuard {
        baseline: transfer.before.clone(),
        armed: true,
    };
    drop(transfer);
    fs::write(
        artifacts.join("native-profile-hardware-before.json"),
        serde_json::to_vec_pretty(&before).unwrap(),
    )
    .unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut second = base.clone();
        second.id = "hardware-b".into();
        second.name = "Hardware B".into();
        second.processes = vec!["native-profile-test-b.exe".into()];
        second.dpi = 2450;
        second.polling = 1000;
        second.pointer_speed = 12;
        let ui = UiState {
            version: 3,
            active_id: base.id.clone(),
            dpi: base.dpi,
            polling: base.polling,
            pointer_speed: base.pointer_speed,
            settings: Settings {
                release_window: true,
                start_at_login: false,
                auto_switch: true,
                launcher_uses_default: false,
                switch_notification: true,
                low_battery_notification: true,
                low_battery_threshold: 20,
                preserve_client_profile: true,
                taskbar_battery: true,
                sidebar_collapsed: false,
                signal_notification: false,
                signal_threshold_percent: 80,
                signal_duration_seconds: 3,
            },
            profiles: vec![base, second],
        };
        core.initialize(ui).unwrap();
        for (field, value) in [("dpi", 1600), ("polling", 125), ("pointerSpeed", 7)] {
            let revision = core.view().revision;
            core.set_profile_preference("hardware-a", revision, field, value)
                .unwrap();
        }
        assert_profile(&core, "hardware-a", (1600, 125, 7), &before.keys);
        core.apply_profile("hardware-b").unwrap();
        assert_profile(&core, "hardware-b", (2450, 1000, 12), &before.keys);
        core.apply_profile("hardware-a").unwrap();
        assert_profile(&core, "hardware-a", (1600, 125, 7), &before.keys);
        assert!(core
            .auto_switch("native-profile-test-b.exe", "", false)
            .unwrap()
            .is_some());
        assert_profile(&core, "hardware-b", (2450, 1000, 12), &before.keys);

        // Change actual hardware out of band, then request the value already in
        // the profile. The command must reapply instead of reporting a no-op.
        platform::set_pointer_speed(8).unwrap();
        let revision = core.view().revision;
        core.set_profile_preference("hardware-b", revision, "pointerSpeed", 12)
            .unwrap();
        assert_profile(&core, "hardware-b", (2450, 1000, 12), &before.keys);

        // The next persist must fail after hardware apply. A directory cannot
        // be opened as the atomic temporary file; existing settings stay intact.
        let persisted = fs::read(&path).unwrap();
        let blocked_temp = path.with_extension("json.tmp");
        fs::create_dir(&blocked_temp).unwrap();
        let revision = core.view().revision;
        let error = core
            .set_profile_preference("hardware-b", revision, "dpi", 1700)
            .err()
            .expect("The injected persistence failure must reject the update");
        assert!(error.contains("已恢复原值"), "{error}");
        assert!(core.view().applied_id.is_none());
        assert_eq!(fs::read(&path).unwrap(), persisted);
        fs::remove_dir(&blocked_temp).unwrap();
        assert_profile(&core, "hardware-b", (2450, 1000, 12), &before.keys);
        assert_eq!(
            core.load().ui.unwrap().profiles[0].performance(),
            (1600, 125, 7)
        );
    }));
    let restored = restore.restore();
    let after = core.read();
    let passed = result.is_ok() && restored.is_ok();
    fs::write(
        artifacts.join("native-profile-hardware-results.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "passed": passed, "deviceRestored": restored.is_ok(), "restoreError": restored.err(),
            "settingsFile": path, "userSettingsModified": false,
            "checks": ["per-profile three-field update", "manual A/B/A switch", "foreground matching backend path", "same stored value re-applied", "real persistence failure rollback"],
            "snapshotAfterRestore": after,
        })).unwrap(),
    ).unwrap();
    assert!(
        !restore.armed,
        "Hardware restore failed; see artifacts/native-profile-hardware-results.json"
    );
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
    println!("Hardware profiles and real persistence rollback verified; complete baseline restored; user settings untouched.");
}
