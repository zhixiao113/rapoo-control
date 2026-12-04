use crate::{
    actions::{self, KeyState},
    hid, platform, protocol,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::Duration,
};

pub const NORMAL_MOUSE_KEYS: [&str; 11] = [
    "left",
    "middle",
    "right",
    "7",
    "dpiCycle",
    "back",
    "forward",
    "scrollLeft",
    "scrollRight",
    "scrollUp",
    "scrollDown",
];

fn transport_message(connection: Option<crate::connection::Connection>) -> Option<&'static str> {
    match connection {
        Some(crate::connection::Connection::Bluetooth) => {
            Some("MT760 已通过蓝牙连接 · 按键和性能设置请切换至 2.4G 模式")
        }
        Some(crate::connection::Connection::Wired) => {
            Some("MT760 已通过有线连接 · 按键和性能设置请切换至 2.4G 模式")
        }
        _ => None,
    }
}

fn normalize_default_profile(ui: &mut UiState) -> bool {
    let Some(profile) = ui.profiles.iter_mut().find(|profile| profile.id == "daily") else {
        return false;
    };
    let mut changed = false;
    for (index, expected) in NORMAL_MOUSE_KEYS.iter().enumerate() {
        // Slot 3 has no exposed physical control; preserve its original wire value.
        if [3, 5, 6].contains(&index) {
            continue;
        }
        if profile.keys[index] != *expected {
            profile.keys[index] = (*expected).into();
            changed = true;
        }
    }
    changed
}

fn normal_mouse_template(reference: &[String]) -> Vec<String> {
    let mut keys: Vec<_> = NORMAL_MOUSE_KEYS.iter().map(|key| (*key).into()).collect();
    if let Some(reserved) = reference.get(3) {
        keys[3] = reserved.clone();
    }
    keys
}

fn validate_default_profile(ui: &UiState, previous: Option<&UiState>) -> Result<(), String> {
    let Some(profile) = ui.profiles.iter().find(|profile| profile.id == "daily") else {
        if previous.is_some_and(|ui| ui.profiles.iter().any(|p| p.id == "daily")) {
            return Err("默认配置不能删除".into());
        }
        return Ok(());
    };
    let old = previous.and_then(|ui| ui.profiles.iter().find(|profile| profile.id == "daily"));
    for (index, expected) in NORMAL_MOUSE_KEYS.iter().enumerate() {
        if [5, 6].contains(&index) {
            continue;
        }
        let expected = if index == 3 {
            old.map(|profile| profile.keys[index].as_str())
                .unwrap_or(expected)
        } else {
            expected
        };
        if actions::encode(&profile.keys[index])? != actions::encode(expected)? {
            return Err("无法在默认配置更改".into());
        }
    }
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub release_window: bool,
    pub start_at_login: bool,
    pub auto_switch: bool,
    #[serde(default = "enabled_by_default")]
    pub preserve_client_profile: bool,
    #[serde(default = "enabled_by_default")]
    pub taskbar_battery: bool,
}
fn enabled_by_default() -> bool {
    true
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub image: String,
    pub processes: Vec<String>,
    #[serde(default)]
    pub application_names: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub websites: Vec<String>,
    pub keys: Vec<String>,
    #[serde(default)]
    pub dpi: u32,
    #[serde(default)]
    pub polling: u32,
    #[serde(default)]
    pub pointer_speed: u32,
}
impl Profile {
    fn performance(&self) -> (u32, u32, u32) {
        (self.dpi, self.polling, self.pointer_speed)
    }
}
fn profile_matches_snapshot(profile: &Profile, snapshot: &Snapshot) -> bool {
    profile
        .keys
        .iter()
        .map(|key| actions::encode(key))
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .as_ref()
        == Some(&snapshot.keys)
        && snapshot.dpi == Some(profile.dpi)
        && snapshot.polling == Some(profile.polling)
        && snapshot.pointer_speed == Some(profile.pointer_speed)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    pub version: u32,
    pub active_id: String,
    pub dpi: u32,
    pub polling: u32,
    pub pointer_speed: u32,
    pub settings: Settings,
    pub profiles: Vec<Profile>,
}
impl UiState {
    fn automatic_profile(
        &self,
        process: &str,
        title: &str,
        client_focused: bool,
    ) -> Option<&Profile> {
        if !self.settings.auto_switch {
            return None;
        }
        if client_focused {
            return if self.settings.preserve_client_profile {
                None
            } else {
                self.profiles.iter().find(|p| p.id == "daily")
            };
        }
        if process.is_empty() {
            return None;
        }
        self.matching_profile(process, title)
    }
    fn matching_profile(&self, process: &str, title: &str) -> Option<&Profile> {
        if !self.settings.auto_switch {
            return None;
        }
        if crate::platform::is_browser(process) {
            let title = title.to_lowercase();
            let mut best: Option<(&Profile, usize)> = None;
            for profile in &self.profiles {
                if profile.id == "daily" {
                    continue;
                }
                for keyword in &profile.websites {
                    let length = keyword.chars().count();
                    if title.contains(keyword)
                        && best.as_ref().is_none_or(|(_, size)| length > *size)
                    {
                        best = Some((profile, length));
                    }
                }
            }
            if let Some((profile, _)) = best {
                return Some(profile);
            }
        }
        self.profiles
            .iter()
            .find(|p| p.id != "daily" && p.processes.iter().any(|name| name == process))
            .or_else(|| self.profiles.iter().find(|p| p.id == "daily"))
    }
    pub fn validate(&mut self) -> Result<(), String> {
        if ![2, 3].contains(&self.version) || self.profiles.is_empty() || self.profiles.len() > 25 {
            return Err("配置数量或版本无效".into());
        }
        let mut ids = std::collections::HashSet::new();
        let mut owners = std::collections::HashMap::new();
        let mut website_owners = std::collections::HashMap::new();
        for profile in &mut self.profiles {
            if self.version == 2 {
                profile.dpi = self.dpi;
                profile.polling = self.polling;
                profile.pointer_speed = self.pointer_speed;
            }
            if !(protocol::DPI_LIMIT_MIN..=protocol::DPI_LIMIT_MAX).contains(&profile.dpi)
                || profile.dpi % 50 != 0
                || ![125, 250, 500, 1000].contains(&profile.polling)
                || !(1..=20).contains(&profile.pointer_speed)
            {
                return Err("配置的DPI、报告率或指针速度无效".into());
            }
            if profile.id.is_empty()
                || profile.id.len() > 64
                || !profile
                    .id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
                || !ids.insert(profile.id.clone())
            {
                return Err("配置 ID 无效或重复".into());
            }
            profile.name = profile.name.trim().into();
            if profile.name.is_empty()
                || profile.name.chars().count() > 24
                || profile.keys.len() != 11
                || profile.keys.iter().any(|key| key.len() > 100)
            {
                return Err("配置名称或按键数量无效".into());
            }
            if profile.image.len() > 180000
                || (!profile.image.is_empty()
                    && ![
                        "data:image/jpeg;base64,",
                        "data:image/png;base64,",
                        "data:image/webp;base64,",
                    ]
                    .iter()
                    .any(|prefix| profile.image.starts_with(prefix)))
            {
                return Err("配置图片无效".into());
            }
            if profile.processes.len() > 32 {
                return Err("每份配置最多关联 32 个进程".into());
            }
            if profile.id == "daily"
                && (!profile.processes.is_empty()
                    || !profile.websites.is_empty()
                    || !profile.application_names.is_empty())
            {
                return Err("默认配置不能绑定应用或网站，请新建配置后绑定。".into());
            }
            for process in &mut profile.processes {
                *process = process.trim().to_lowercase();
                if !process.ends_with(".exe")
                    || process.len() > 200
                    || process.contains(['/', '\\', ':', '\0'])
                {
                    return Err("进程文件名无效".into());
                }
                if let Some(owner) = owners.insert(process.clone(), profile.name.clone()) {
                    return Err(format!("{process} 已由「{owner}」使用"));
                }
            }
            profile.application_names.retain(|process, name| {
                profile.processes.contains(process)
                    && !name.trim().is_empty()
                    && name.chars().count() <= 120
            });
            if profile.websites.len() > 32 {
                return Err("每份配置最多关联 32 个网页标题关键词".into());
            }
            for keyword in &mut profile.websites {
                *keyword = keyword.trim().to_lowercase();
                if keyword.is_empty()
                    || keyword.encode_utf16().count() > 80
                    || keyword.chars().any(char::is_control)
                {
                    return Err("网页标题关键词需为 1–80 个字符".into());
                }
                if let Some(owner) = website_owners.insert(keyword.clone(), profile.name.clone()) {
                    return Err(format!("网页关键词「{keyword}」已由「{owner}」使用"));
                }
            }
        }
        if !ids.contains(&self.active_id) {
            return Err("当前配置不存在".into());
        }
        self.version = 3;
        self.sync_active_preferences();
        Ok(())
    }
    fn sync_active_preferences(&mut self) {
        let selected = self.active();
        (self.dpi, self.polling, self.pointer_speed) =
            (selected.dpi, selected.polling, selected.pointer_speed);
    }
    pub fn active_mut(&mut self) -> &mut Profile {
        let id = self.active_id.clone();
        self.profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .expect("validated active profile")
    }
    pub fn active(&self) -> &Profile {
        self.profiles
            .iter()
            .find(|profile| profile.id == self.active_id)
            .expect("validated active profile")
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Persisted {
    #[serde(default)]
    pub action_codec: u32,
    pub ui: Option<UiState>,
    pub default_keys: Vec<String>,
    #[serde(default)]
    pub applied_id: Option<String>,
}
impl Persisted {
    fn migrate_actions(&mut self) -> Result<(), String> {
        if self.action_codec > 1 {
            return Err("配置由更新版本创建，请使用对应版本客户端".into());
        }
        if self.action_codec == 0 {
            // v0.3.1 mislabeled wheel wire values 11/1 and 11/2 as back/forward.
            // Rename stored actions so upgrading preserves their hardware behavior.
            let mut keys: Vec<_> = self.default_keys.iter_mut().collect();
            if let Some(ui) = &mut self.ui {
                keys.extend(
                    ui.profiles
                        .iter_mut()
                        .flat_map(|profile| profile.keys.iter_mut()),
                );
            }
            for action in keys {
                match action.as_str() {
                    "back" => *action = "scrollUp".into(),
                    "forward" => *action = "scrollDown".into(),
                    _ => {}
                }
            }
            self.action_codec = 1;
        }
        Ok(())
    }
}
#[derive(Clone, Serialize)]
pub struct StateView {
    pub ui: Option<UiState>,
    pub default_keys: Vec<String>,
    pub applied_id: Option<String>,
    pub revision: u64,
    pub connection: Option<crate::connection::Connection>,
    pub battery: Option<u8>,
}
#[derive(Clone, Serialize, Default)]
pub struct Snapshot {
    pub revision: u64,
    pub applied_id: Option<String>,
    pub connected: bool,
    pub connection: Option<crate::connection::Connection>,
    pub battery: Option<u8>,
    pub dpi: Option<u32>,
    pub dpi_table: Vec<u32>,
    pub dpi_index: Option<u32>,
    pub polling: Option<u32>,
    pub pointer_speed: Option<u32>,
    pub keys: Vec<KeyState>,
    pub actions: Vec<String>,
    pub default_keys: Vec<String>,
    pub message: String,
}
pub struct Controller {
    pub io: Mutex<()>,
    pub saved: Mutex<Persisted>,
    pub snapshot: Mutex<Snapshot>,
    pub generation: AtomicU64,
    pub opening_client: AtomicBool,
    path: PathBuf,
}
impl Controller {
    pub fn new(path: PathBuf) -> Result<Self, String> {
        let mut saved: Persisted = if path.exists() {
            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            if bytes.len() > 5 * 1024 * 1024 {
                return Err("配置文件过大".into());
            }
            serde_json::from_slice(&bytes)
                .map_err(|e| format!("配置文件损坏，请保留后检查：{e}"))?
        } else {
            Persisted::default()
        };
        // Migrate only the existing actions before constructing a new default.
        saved.migrate_actions()?;
        if let Some(ui) = &mut saved.ui {
            if !ui.profiles.iter().any(|profile| profile.id == "daily") {
                ui.profiles.insert(
                    0,
                    Profile {
                        id: "daily".into(),
                        name: "默认配置".into(),
                        image: String::new(),
                        processes: Vec::new(),
                        websites: Vec::new(),
                        application_names: Default::default(),
                        keys: normal_mouse_template(&saved.default_keys),
                        dpi: 3200,
                        polling: 250,
                        pointer_speed: 10,
                    },
                );
            }
            // Old defaults were allowed to own rules. The default is now the
            // unmatched foreground fallback; only remove its binding metadata.
            if let Some(default) = ui.profiles.iter_mut().find(|p| p.id == "daily") {
                default.processes.clear();
                default.websites.clear();
                default.application_names.clear();
            }
            ui.validate()?;
            for profile in &mut ui.profiles {
                if profile.id == "creative"
                    && ["设计工作", "设计+工作", "设计＋工作"].contains(&profile.name.as_str())
                {
                    profile.name = "游戏配置".into();
                }
            }
        }
        if saved.default_keys.len() == 11 {
            saved.default_keys = normal_mouse_template(&saved.default_keys);
        }
        if saved.ui.as_mut().is_some_and(normalize_default_profile) {
            saved.applied_id = None;
        }
        Ok(Self {
            io: Mutex::new(()),
            saved: Mutex::new(saved),
            snapshot: Mutex::new(Snapshot::default()),
            generation: AtomicU64::new(0),
            opening_client: AtomicBool::new(false),
            path,
        })
    }
    fn persist(&self, saved: &Persisted) -> Result<(), String> {
        use std::io::Write;
        fs::create_dir_all(self.path.parent().ok_or("配置目录无效")?).map_err(|e| e.to_string())?;
        let temp = self.path.with_extension("json.tmp");
        let mut file = fs::File::create(&temp).map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(saved).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        fs::rename(&temp, &self.path).map_err(|e| e.to_string())
    }
    pub fn load(&self) -> Persisted {
        self.saved.lock().unwrap().clone()
    }
    fn view_locked(&self) -> StateView {
        let saved = self.load();
        let snapshot = self.snapshot.lock().unwrap();
        StateView {
            ui: saved.ui,
            default_keys: saved.default_keys,
            applied_id: saved.applied_id,
            revision: self.generation.load(Ordering::Relaxed),
            connection: snapshot.connection,
            battery: snapshot.battery,
        }
    }
    pub fn view(&self) -> StateView {
        let _io = self.io.lock().unwrap();
        self.view_locked()
    }
    pub fn initialize(&self, mut ui: UiState) -> Result<StateView, String> {
        ui.validate()?;
        normalize_default_profile(&mut ui);
        let _io = self.io.lock().unwrap();
        let mut saved = self.load();
        if saved.ui.is_some() {
            return Ok(self.view_locked());
        }
        let snapshot = self.snapshot.lock().unwrap().clone();
        saved.applied_id = if snapshot.connected && profile_matches_snapshot(ui.active(), &snapshot)
        {
            Some(ui.active_id.clone())
        } else {
            None
        };
        saved.ui = Some(ui);
        let start = saved
            .ui
            .as_ref()
            .is_some_and(|ui| ui.settings.start_at_login);
        if start {
            platform::autostart(true)?;
        }
        if let Err(error) = self.persist(&saved) {
            let restored = if start {
                platform::autostart(false)
            } else {
                Ok(())
            };
            return Err(format!("{error}；启动项恢复结果：{restored:?}"));
        }
        *self.saved.lock().unwrap() = saved;
        self.generation.fetch_add(1, Ordering::Relaxed);
        Ok(self.view_locked())
    }
    pub fn read(&self) -> Snapshot {
        let _io = self.io.lock().unwrap();
        let mut radio_replied = false;
        let result =
            if crate::connection::detect(false) == Some(crate::connection::Connection::Bluetooth) {
                let battery = crate::battery::read();
                let message = match &battery {
                    Ok(_) => transport_message(Some(crate::connection::Connection::Bluetooth))
                        .unwrap()
                        .to_owned(),
                    Err(error) => format!("MT760 已通过蓝牙连接 · 电量暂不可用：{error}"),
                };
                Ok(Snapshot {
                    connection: Some(crate::connection::Connection::Bluetooth),
                    battery: battery.ok(),
                    pointer_speed: platform::pointer_speed().ok(),
                    message,
                    ..Snapshot::default()
                })
            } else {
                self.read_inner(&mut radio_replied)
            };
        let snapshot = match result {
            Ok(mut snapshot) => {
                let mut saved = self.saved.lock().unwrap();
                if snapshot.connected && saved.default_keys.len() != 11 {
                    saved.default_keys = normal_mouse_template(&snapshot.actions);
                }
                if let Some(ui) = &saved.ui {
                    let applied = if profile_matches_snapshot(ui.active(), &snapshot) {
                        Some(ui.active_id.clone())
                    } else {
                        None
                    };
                    if saved.applied_id != applied {
                        saved.applied_id = applied;
                        self.generation.fetch_add(1, Ordering::Relaxed);
                    }
                }
                snapshot.applied_id = saved.applied_id.clone();
                snapshot.default_keys = saved.default_keys.clone();
                snapshot
            }
            Err(error) => {
                if self.saved.lock().unwrap().applied_id.take().is_some() {
                    self.generation.fetch_add(1, Ordering::Relaxed);
                }
                let connection = crate::connection::detect(radio_replied);
                Snapshot {
                    pointer_speed: platform::pointer_speed().ok(),
                    connection,
                    message: transport_message(connection).unwrap_or(&error).into(),
                    ..Snapshot::default()
                }
            }
        };
        self.update_snapshot(snapshot)
    }
    fn update_snapshot(&self, mut snapshot: Snapshot) -> Snapshot {
        let mut previous = self.snapshot.lock().unwrap();
        // A transport recovery must re-evaluate the same foreground target,
        // even if both the old and new applied_id are already None.
        if previous.connection != snapshot.connection || previous.connected != snapshot.connected {
            self.generation.fetch_add(1, Ordering::Relaxed);
        }
        snapshot.revision = self.generation.load(Ordering::Relaxed);
        *previous = snapshot.clone();
        snapshot
    }
    fn read_inner(&self, radio_replied: &mut bool) -> Result<Snapshot, String> {
        let device = open_device()?;
        // Link identity is independent of successful configuration readback.
        *radio_replied = true;
        let keys = read_keys(&device)?;
        let dpi = read_block(&device, protocol::ADDR_DPI_TABLE, 24)?;
        let table: Vec<u32> = dpi[..14]
            .chunks_exact(2)
            .map(|v| protocol::device_to_dpi(u16::from_le_bytes([v[0], v[1]])))
            .collect();
        let index = read_block(&device, protocol::ADDR_DPI_INDEX, 8)?;
        let index = u32::from_le_bytes(index[..4].try_into().unwrap());
        let polling = read_block(&device, protocol::ADDR_POLLING, 8)?;
        let battery = device
            .transact(&protocol::battery_packet())
            .map(|reply| protocol::battery_percent(&reply))
            .filter(|value| *value <= 100);
        Ok(Snapshot {
            connected: true,
            connection: crate::connection::detect(true),
            battery,
            dpi: table.get(index as usize).copied(),
            dpi_table: table,
            dpi_index: Some(index),
            polling: Some(protocol::polling_rate(polling[1])),
            pointer_speed: platform::pointer_speed().ok(),
            actions: keys.iter().map(|key| actions::decode(*key)).collect(),
            keys,
            message: "MT760 已连接".into(),
            ..Snapshot::default()
        })
    }
    fn update_preference(
        &self,
        field: &str,
        value: u32,
        profile_id: Option<&str>,
        revision: Option<u64>,
    ) -> Result<StateView, String> {
        let _io = self.io.lock().unwrap();
        if revision.is_some_and(|r| r != self.generation.load(Ordering::Relaxed)) {
            return Err("配置已在后台更新，请重试保存".into());
        }
        let mut ui = self.load().ui.ok_or("请先初始化配置")?;
        if profile_id.is_some_and(|id| id != ui.active_id) {
            return Err("当前配置已切换，请重新设置".into());
        }
        let profile = ui.active_mut();
        match field {
            "dpi" => profile.dpi = value,
            "polling" => profile.polling = value,
            "pointerSpeed" => profile.pointer_speed = value,
            _ => return Err("设置项无效".into()),
        }
        ui.validate()?;
        self.save_ui_locked(ui, true)?;
        Ok(self.view_locked())
    }
    pub fn set_profile_preference(
        &self,
        profile_id: &str,
        revision: u64,
        field: &str,
        value: u32,
    ) -> Result<StateView, String> {
        self.update_preference(field, value, Some(profile_id), Some(revision))
    }
    pub fn set_dpi(&self, value: u32) -> Result<u32, String> {
        self.update_preference("dpi", value, None, None)?;
        Ok(value)
    }
    pub fn set_polling(&self, value: u32) -> Result<u32, String> {
        self.update_preference("polling", value, None, None)?;
        Ok(value)
    }
    pub fn set_pointer(&self, value: u32) -> Result<u32, String> {
        self.update_preference("pointerSpeed", value, None, None)?;
        Ok(value)
    }
    pub fn save_ui(&self, mut ui: UiState, revision: Option<u64>) -> Result<StateView, String> {
        if !ui.profiles.iter().any(|p| p.id == "daily") {
            return Err("默认配置不能删除".into());
        }
        ui.validate()?;
        let _io = self.io.lock().unwrap();
        if revision.is_some_and(|revision| revision != self.generation.load(Ordering::Relaxed)) {
            return Err("配置已在后台更新，请重试保存".into());
        }
        self.save_ui_locked(ui, false)?;
        Ok(self.view_locked())
    }
    fn save_ui_locked(&self, mut ui: UiState, force: bool) -> Result<UiState, String> {
        let previous = self.load();
        let old = previous.ui.as_ref();
        validate_default_profile(&ui, old)?;
        ui.sync_active_preferences();
        let changed = force
            || old.is_none_or(|old| {
                old.active_id != ui.active_id
                    || old.active().keys != ui.active().keys
                    || old.active().performance() != ui.active().performance()
            });
        let transfer = if changed {
            if let Some(message) = transport_message(self.snapshot.lock().unwrap().connection) {
                return Err(message.into());
            }
            match prepare_transfer(ui.active()) {
                Ok(transfer) => Some(transfer),
                Err(error) => {
                    self.invalidate_applied(&error);
                    return Err(error);
                }
            }
        } else {
            None
        };
        if let Some(transfer) = &transfer {
            ui.active_mut().keys = transfer
                .target
                .keys
                .iter()
                .map(|key| actions::decode(*key))
                .collect();
        }
        let mut next = previous.clone();
        next.ui = Some(ui.clone());
        if changed {
            next.applied_id = Some(ui.active_id.clone());
        }
        let old_start = old.is_some_and(|ui| ui.settings.start_at_login);
        let new_start = ui.settings.start_at_login;
        if let Err(error) = transaction(
            || {
                if let Some(transfer) = &transfer {
                    apply_transfer(transfer)?;
                }
                if old_start != new_start {
                    platform::autostart(new_start)?;
                }
                Ok(())
            },
            |_| self.persist(&next),
            || {
                let mut errors = Vec::new();
                if let Some(transfer) = &transfer {
                    if let Err(error) = restore_hardware(&transfer.before) {
                        errors.push(error);
                    }
                }
                if old_start != new_start {
                    if let Err(error) = platform::autostart(old_start) {
                        errors.push(format!("启动项恢复失败：{error}"));
                    }
                }
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join("；"))
                }
            },
        ) {
            self.invalidate_applied(&error);
            return Err(error);
        }
        *self.saved.lock().unwrap() = next;
        let revision = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some(transfer) = &transfer {
            let mut snapshot = self.snapshot.lock().unwrap();
            snapshot.connected = true;
            snapshot.connection = Some(crate::connection::Connection::Radio);
            snapshot.keys = transfer.target.keys.clone();
            snapshot.actions = snapshot
                .keys
                .iter()
                .map(|key| actions::decode(*key))
                .collect();
            snapshot.dpi = Some(ui.dpi);
            snapshot.polling = Some(ui.polling);
            snapshot.pointer_speed = Some(ui.pointer_speed);
            snapshot.dpi_table = transfer.target.dpi[..14]
                .chunks_exact(2)
                .map(|v| protocol::device_to_dpi(u16::from_le_bytes([v[0], v[1]])))
                .collect();
            snapshot.dpi_index = Some(transfer.target.index);
            snapshot.applied_id = Some(ui.active_id.clone());
            snapshot.revision = revision;
            snapshot.message = "MT760 已连接".into();
        }
        Ok(ui)
    }
    fn invalidate_applied(&self, error: &str) {
        self.saved.lock().unwrap().applied_id = None;
        let revision = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let mut snapshot = self.snapshot.lock().unwrap();
        snapshot.connected = false;
        snapshot.connection = None;
        snapshot.battery = None;
        snapshot.applied_id = None;
        snapshot.keys.clear();
        snapshot.actions.clear();
        snapshot.dpi_table.clear();
        snapshot.dpi = None;
        snapshot.polling = None;
        snapshot.pointer_speed = None;
        snapshot.dpi_index = None;
        snapshot.revision = revision;
        snapshot.message = format!("设置未完成，等待重新核验：{error}");
    }
    pub fn auto_switch_options(&self) -> (bool, bool) {
        self.saved
            .lock()
            .unwrap()
            .ui
            .as_ref()
            .map_or((false, true), |ui| {
                (
                    ui.settings.auto_switch && ui.profiles.iter().any(|p| !p.websites.is_empty()),
                    ui.settings.preserve_client_profile,
                )
            })
    }
    pub fn taskbar_battery(&self) -> (bool, Option<u8>) {
        let enabled = self
            .saved
            .lock()
            .unwrap()
            .ui
            .as_ref()
            .is_none_or(|ui| ui.settings.taskbar_battery);
        let snapshot = self.snapshot.lock().unwrap();
        (
            enabled,
            if snapshot.connection.is_some() {
                snapshot.battery
            } else {
                None
            },
        )
    }
    pub fn refresh_connection(&self) -> Option<Snapshot> {
        // A passive PnP check never sends configuration packets. Skip it while
        // an existing settings transaction owns the IO lock.
        let _io = self.io.try_lock().ok()?;
        let connection = crate::connection::detect(false);
        let mut snapshot = self.snapshot.lock().unwrap();
        let was_passive = transport_message(snapshot.connection).is_some();
        if connection == snapshot.connection || (connection.is_none() && !was_passive) {
            return None;
        }
        snapshot.connection = connection;
        snapshot.connected = false; // Configuration channel remains 2.4G-only.
        snapshot.battery = None;
        snapshot.applied_id = None;
        snapshot.message = transport_message(connection)
            .unwrap_or("MT760 未连接，请连接 2.4G 接收器或蓝牙")
            .into();
        // Release snapshot before acquiring saved; all writers hold IO first.
        drop(snapshot);
        self.saved.lock().unwrap().applied_id = None;
        let revision = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let mut snapshot = self.snapshot.lock().unwrap();
        snapshot.revision = revision;
        Some(snapshot.clone())
    }
    pub fn auto_switch_target(
        &self,
        process: &str,
        title: &str,
        client_focused: bool,
    ) -> Option<String> {
        self.saved
            .lock()
            .unwrap()
            .ui
            .as_ref()?
            .automatic_profile(process, title, client_focused)
            .map(|p| p.id.clone())
    }
    pub fn auto_switch(
        &self,
        process: &str,
        title: &str,
        client_focused: bool,
    ) -> Result<Option<UiState>, String> {
        let _io = self.io.lock().unwrap();
        if transport_message(self.snapshot.lock().unwrap().connection).is_some() {
            return Ok(None);
        }
        // Recheck after waiting for in-flight settings operations. Focus may
        // have returned to the editor since the background sample was taken.
        let client_focused = client_focused
            || self.opening_client.load(Ordering::Relaxed)
            || platform::is_client_window(platform::foreground_window_id());
        let saved = self.load();
        let Some(mut ui) = saved.ui else {
            return Ok(None);
        };
        let Some(profile) = ui.automatic_profile(process, title, client_focused) else {
            return Ok(None);
        };
        if profile.id == ui.active_id && saved.applied_id.as_ref() == Some(&ui.active_id) {
            return Ok(None);
        }
        ui.active_id = profile.id.clone();
        self.save_ui_locked(ui, true).map(Some)
    }
    pub fn apply_profile(&self, id: &str) -> Result<StateView, String> {
        let _io = self.io.lock().unwrap();
        let mut ui = self.load().ui.ok_or("请先初始化配置")?;
        if !ui.profiles.iter().any(|profile| profile.id == id) {
            return Err("配置不存在".into());
        }
        ui.active_id = id.into();
        self.save_ui_locked(ui, true)?;
        Ok(self.view_locked())
    }
}
pub fn open_device() -> Result<hid::Device, String> {
    let device = hid::open().ok_or("未检测到 MT760，请确认 2.4G 接收器连接")?;
    device
        .transact(&protocol::init_packet())
        .ok_or("设备初始化无应答，可能正被原厂驱动占用")?;
    std::thread::sleep(Duration::from_millis(80));
    device
        .transact(&protocol::device_info_packet())
        .ok_or("设备握手失败，请先退出原厂驱动")?;
    Ok(device)
}
fn read_block(device: &hid::Device, address: u32, len: u8) -> Result<Vec<u8>, String> {
    let reply = device
        .transact(&protocol::read_packet(len, address))
        .ok_or_else(|| format!("读取 0x{address:X} 失败/设备忙"))?;
    Ok(protocol::payload(&reply)[..len as usize].to_vec())
}
fn write_block(device: &hid::Device, address: u32, data: &[u8]) -> Result<(), String> {
    device
        .transact(&protocol::write_packet(address, data))
        .ok_or_else(|| format!("写入 0x{address:X} 失败/设备忙"))?;
    Ok(())
}
fn write_verified(
    device: &hid::Device,
    address: u32,
    data: &[u8],
    read_len: u8,
) -> Result<(), String> {
    write_block(device, address, data)?;
    if read_block(device, address, read_len)?[..data.len()] != *data {
        return Err(format!("0x{address:X} 回读不一致"));
    }
    Ok(())
}
fn transaction<T: Copy>(
    apply: impl FnOnce() -> Result<T, String>,
    persist: impl FnOnce(T) -> Result<(), String>,
    rollback: impl FnOnce() -> Result<(), String>,
) -> Result<T, String> {
    let result = apply().and_then(|value| {
        persist(value)?;
        Ok(value)
    });
    result.map_err(|error| match rollback() {
        Ok(()) => format!("{error}；已恢复原值"),
        Err(restored) => format!("{error}；恢复失败，设备状态不确定：{restored}"),
    })
}
fn read_keys(device: &hid::Device) -> Result<Vec<KeyState>, String> {
    let mut bytes = read_block(device, protocol::ADDR_KEYS, 24)?;
    bytes.extend_from_slice(&read_block(device, protocol::ADDR_KEYS + 24, 24)?[..20]);
    Ok(bytes
        .chunks_exact(4)
        .map(|v| KeyState {
            func: u16::from_le_bytes([v[0], v[1]]),
            value: u16::from_le_bytes([v[2], v[3]]),
        })
        .collect())
}
fn key_bytes(key: KeyState) -> [u8; 4] {
    let f = key.func.to_le_bytes();
    let v = key.value.to_le_bytes();
    [f[0], f[1], v[0], v[1]]
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct HardwareState {
    keys: Vec<KeyState>,
    dpi: Vec<u8>,
    index: u32,
    polling: Vec<u8>,
    pointer_speed: u32,
}
struct Transfer {
    device: hid::Device,
    before: HardwareState,
    target: HardwareState,
}
fn prepare_transfer(profile: &Profile) -> Result<Transfer, String> {
    let device = open_device()?;
    let before = HardwareState {
        keys: read_keys(&device)?,
        dpi: read_block(&device, protocol::ADDR_DPI_TABLE, 24)?[..16].to_vec(),
        index: u32::from_le_bytes(
            read_block(&device, protocol::ADDR_DPI_INDEX, 8)?[..4]
                .try_into()
                .unwrap(),
        ),
        polling: read_block(&device, protocol::ADDR_POLLING, 8)?[..4].to_vec(),
        pointer_speed: platform::pointer_speed()?,
    };
    let target = target_hardware(&before, profile)?;
    Ok(Transfer {
        device,
        before,
        target,
    })
}
fn target_hardware(before: &HardwareState, profile: &Profile) -> Result<HardwareState, String> {
    if before.index >= 7 || profile.keys.len() != 11 {
        return Err("设备档位或按键数量无效，未写入".into());
    }
    let mut target = before.clone();
    for (index, action) in profile.keys.iter().enumerate() {
        if let Ok(key) = actions::encode(action) {
            target.keys[index] = key;
        }
    }
    let offset = before.index as usize * 2;
    target.dpi[offset..offset + 2]
        .copy_from_slice(&protocol::dpi_to_device(profile.dpi).to_le_bytes());
    target.polling[1] = protocol::polling_code(profile.polling).ok_or("报告率无效")?;
    target.pointer_speed = profile.pointer_speed;
    Ok(target)
}
fn apply_transfer(transfer: &Transfer) -> Result<(), String> {
    let Transfer {
        device,
        before,
        target,
    } = transfer;
    for (index, key) in target.keys.iter().enumerate() {
        if before.keys[index] != *key {
            write_block(
                device,
                protocol::ADDR_KEYS + index as u32 * 4,
                &key_bytes(*key),
            )?;
        }
    }
    if before.dpi != target.dpi {
        write_verified(device, protocol::ADDR_DPI_TABLE, &target.dpi, 24)?;
    }
    if before.polling != target.polling {
        write_verified(device, protocol::ADDR_POLLING, &target.polling, 8)?;
    }
    if before.pointer_speed != target.pointer_speed {
        platform::set_pointer_speed(target.pointer_speed)?;
    }
    verify_hardware(device, target)
}
fn verify_hardware(device: &hid::Device, target: &HardwareState) -> Result<(), String> {
    if read_keys(device)? != target.keys {
        return Err("按键回读不一致".into());
    }
    if read_block(device, protocol::ADDR_DPI_TABLE, 24)?[..16] != target.dpi {
        return Err("DPI回读不一致".into());
    }
    if u32::from_le_bytes(
        read_block(device, protocol::ADDR_DPI_INDEX, 8)?[..4]
            .try_into()
            .unwrap(),
    ) != target.index
    {
        return Err("DPI档位在操作期间改变，请重试".into());
    }
    if read_block(device, protocol::ADDR_POLLING, 8)?[..4] != target.polling {
        return Err("报告率回读不一致".into());
    }
    if platform::pointer_speed()? != target.pointer_speed {
        return Err("Windows指针速度回读不一致".into());
    }
    Ok(())
}
fn restore_hardware(before: &HardwareState) -> Result<(), String> {
    let mut errors = Vec::new();
    match open_device() {
        Ok(device) => {
            let current = read_keys(&device).ok();
            for (index, key) in before.keys.iter().enumerate() {
                if current.as_ref().is_some_and(|keys| keys[index] == *key) {
                    continue;
                }
                if let Err(error) = write_block(
                    &device,
                    protocol::ADDR_KEYS + index as u32 * 4,
                    &key_bytes(*key),
                ) {
                    errors.push(error);
                }
            }
            if let Err(error) = write_verified(&device, protocol::ADDR_DPI_TABLE, &before.dpi, 24) {
                errors.push(error);
            }
            if let Err(error) = write_verified(&device, protocol::ADDR_POLLING, &before.polling, 8)
            {
                errors.push(error);
            }
            // The physical DPI index is never guessed or silently replaced.
            if let Err(error) = (|| {
                if read_keys(&device)? != before.keys {
                    return Err("按键恢复回读不一致".into());
                }
                if u32::from_le_bytes(
                    read_block(&device, protocol::ADDR_DPI_INDEX, 8)?[..4]
                        .try_into()
                        .unwrap(),
                ) != before.index
                {
                    return Err("原DPI档位已改变，未擅自覆盖".into());
                }
                Ok::<(), String>(())
            })() {
                errors.push(error);
            }
        }
        Err(error) => errors.push(format!("鼠标恢复失败：{error}")),
    }
    if let Err(error) = platform::set_pointer_speed(before.pointer_speed) {
        errors.push(format!("指针速度恢复失败：{error}"));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("；"))
    }
}

#[cfg(test)]
#[path = "controller_hardware_tests.rs"]
mod hardware_tests;

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> UiState {
        serde_json::from_value(serde_json::json!({
            "version":2,"activeId":"a","dpi":2450,"polling":500,"pointerSpeed":7,
            "settings":{"releaseWindow":true,"startAtLogin":false,"autoSwitch":true},
            "profiles":[{"id":"a","name":"默认","image":"","processes":["Code.EXE"],"keys":vec!["raw:12:1";11]},
                        {"id":"b","name":"设计","image":"","processes":[],"keys":vec!["Z";11]}]
        })).unwrap()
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
    fn taskbar_option_defaults_on_and_only_displays_available_device_battery() {
        let path =
            std::env::temp_dir().join(format!("rapoo-battery-option-{}.json", std::process::id()));
        let core = Controller::new(path).unwrap();
        let mut ui = fixture();
        ui.validate().unwrap();
        assert!(ui.settings.taskbar_battery);
        core.saved.lock().unwrap().ui = Some(ui);
        assert_eq!(core.taskbar_battery(), (true, None));
        {
            let mut s = core.snapshot.lock().unwrap();
            s.connection = Some(crate::connection::Connection::Radio);
            s.battery = Some(81);
        }
        assert_eq!(core.taskbar_battery(), (true, Some(81)));
        let mut saved = core.load();
        saved.ui.as_mut().unwrap().settings.taskbar_battery = false;
        let restored: Persisted =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert!(!restored.ui.as_ref().unwrap().settings.taskbar_battery);
        *core.saved.lock().unwrap() = restored;
        assert_eq!(core.taskbar_battery(), (false, Some(81)));
        core.snapshot.lock().unwrap().connection = None;
        assert_eq!(core.taskbar_battery(), (false, None));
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
        assert_eq!(core.taskbar_battery().1, Some(82));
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
        assert_eq!(core.taskbar_battery().1, None);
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
        core.invalidate_applied("恢复失败");
        let view = core.view();
        assert_eq!(view.connection, None);
        assert_eq!(view.battery, None);
        assert_eq!(core.taskbar_battery().1, None);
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
}
