use crate::{
    actions,
    controller::{Controller, NORMAL_MOUSE_KEYS},
};
use std::io::Write;

pub(crate) fn log(message: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("rapoo-control.log"))
    {
        let _ = writeln!(file, "{message}");
    }
}
pub(crate) fn log_background(message: &str) {
    log(message);
}
pub(crate) fn restore_normal_default(
    app_data: std::path::PathBuf,
) -> Result<serde_json::Value, String> {
    let core = Controller::new(app_data.join("settings.json"))?;
    let before = core.read();
    if !before.connected || before.keys.len() != 11 {
        return Err("MT760未连接或键位快照不完整，未应用默认配置".into());
    }
    let mut ui = core.load().ui.ok_or("配置尚未初始化")?;
    let profile = ui
        .profiles
        .iter_mut()
        .find(|profile| profile.id == "daily")
        .ok_or("默认配置不存在")?;
    let expected_performance = (
        Some(profile.dpi),
        Some(profile.polling),
        Some(profile.pointer_speed),
    );
    for (index, name) in NORMAL_MOUSE_KEYS.iter().enumerate() {
        if index != 3 {
            profile.keys[index] = (*name).into();
        }
    }
    ui.active_id = "daily".into();
    core.save_ui(ui, None)?;
    core.apply_profile("daily")?;
    let after = core.read();
    if !after.connected || after.keys.len() != 11 {
        return Err("默认配置已应用但读回失败".into());
    }
    for (index, (key, action)) in after.keys.iter().zip(NORMAL_MOUSE_KEYS).enumerate() {
        if index != 3 {
            let expected = actions::encode(action)?;
            if *key != expected {
                return Err(format!("默认配置键位 {index} 回读不一致"));
            }
        } else if *key != before.keys[index] {
            return Err("保留键位回读不一致".into());
        }
    }
    for (name, current, previous) in [
        ("DPI", after.dpi, expected_performance.0),
        ("报告率", after.polling, expected_performance.1),
        ("指针速度", after.pointer_speed, expected_performance.2),
        ("DPI档位", after.dpi_index, before.dpi_index),
    ] {
        if current != previous {
            return Err(format!("默认配置{name}回读不一致"));
        }
    }
    Ok(serde_json::json!({
        "status": "applied_and_verified",
        "activeId": "daily",
        "beforeKeys": before.keys,
        "afterKeys": after.keys,
        "dpi": after.dpi,
        "polling": after.polling,
        "pointerSpeed": after.pointer_speed,
        "defaultKeys": after.default_keys,
    }))
}
