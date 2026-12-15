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
    #[serde(default)]
    pub launcher_uses_default: bool,
    #[serde(default = "enabled_by_default")]
    pub switch_notification: bool,
    #[serde(default = "enabled_by_default")]
    pub low_battery_notification: bool,
    #[serde(default = "default_battery_threshold")]
    pub low_battery_threshold: u8,
    #[serde(default = "enabled_by_default")]
    pub preserve_client_profile: bool,
    #[serde(default = "enabled_by_default")]
    pub taskbar_battery: bool,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default)]
    pub signal_notification: bool,
    #[serde(default = "default_signal_threshold")]
    pub signal_threshold_percent: u8,
    #[serde(default = "default_signal_duration")]
    pub signal_duration_seconds: u8,
}
fn default_signal_threshold() -> u8 {
    80
}
fn default_signal_duration() -> u8 {
    3
}
fn enabled_by_default() -> bool {
    true
}
fn default_battery_threshold() -> u8 {
    20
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
    pub application_paths: std::collections::BTreeMap<String, Vec<String>>,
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
    #[cfg(test)]
    fn automatic_profile(
        &self,
        process: &str,
        title: &str,
        client_focused: bool,
    ) -> Option<&Profile> {
        self.automatic_profile_at_path(process, "", title, client_focused)
    }
    fn automatic_profile_at_path(
        &self,
        process: &str,
        path: &str,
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
        self.matching_profile_rule(process, path, title)
            .map(|(profile, _)| profile)
    }
    #[cfg(test)]
    fn matching_profile(&self, process: &str, title: &str) -> Option<&Profile> {
        self.matching_profile_rule(process, "", title)
            .map(|(profile, _)| profile)
    }
    fn matching_profile_rule(
        &self,
        process: &str,
        path: &str,
        title: &str,
    ) -> Option<(&Profile, String)> {
        let roots: Vec<_> = self
            .profiles
            .iter()
            .filter(|p| p.id != "daily")
            .flat_map(|p| p.processes.iter().cloned())
            .collect();
        self.matching_profile_with_ancestors(
            process,
            path,
            title,
            &platform::launcher_ancestors(&roots, path),
        )
    }
    fn matching_profile_with_ancestors(
        &self,
        process: &str,
        path: &str,
        title: &str,
        ancestors: &[crate::process_tree::Process],
    ) -> Option<(&Profile, String)> {
        if !self.settings.auto_switch {
            return None;
        }
        let process = crate::bindings::normalize_process(process).ok()?;
        // Keep launcher bindings intact for descendants. This policy changes
        // only the launcher foreground, before direct or inherited app rules.
        if self.settings.launcher_uses_default && crate::bindings::is_launcher(&process) {
            return self
                .profiles
                .iter()
                .find(|p| p.id == "daily")
                .map(|p| (p, "启动器使用默认配置".into()));
        }
        if crate::platform::is_browser(&process) {
            let title = title.to_lowercase();
            let mut best: Option<(&Profile, &str)> = None;
            for profile in &self.profiles {
                if profile.id == "daily" {
                    continue;
                }
                for keyword in &profile.websites {
                    let length = keyword.chars().count();
                    if title.contains(keyword)
                        && best
                            .as_ref()
                            .is_none_or(|(_, text)| length > text.chars().count())
                    {
                        best = Some((profile, keyword));
                    }
                }
            }
            if let Some((profile, keyword)) = best {
                return Some((profile, format!("网页标题：{keyword}")));
            }
        }
        let path = crate::bindings::normalize_path(path).ok();
        self.profiles
            .iter()
            .find(|p| {
                p.id != "daily"
                    && p.processes.contains(&process)
                    && p.application_paths
                        .get(&process)
                        .is_none_or(|paths| path.as_ref().is_some_and(|path| paths.contains(path)))
            })
            .map(|p| {
                (
                    p,
                    if p.application_paths.contains_key(&process) {
                        "程序路径"
                    } else {
                        "程序名称"
                    }
                    .into(),
                )
            })
            .or_else(|| {
                // Foreground application/title bindings always win. Only an
                // actual ancestor's explicit binding may supply inheritance.
                if platform::is_browser(&process) {
                    return None;
                }
                ancestors.iter().find_map(|ancestor| {
                    let name = ancestor.path.rsplit('\\').next()?;
                    if [
                        "explorer.exe",
                        "cmd.exe",
                        "powershell.exe",
                        "pwsh.exe",
                        "services.exe",
                        "svchost.exe",
                    ]
                    .contains(&name)
                        || platform::is_browser(name)
                    {
                        return None;
                    }
                    self.profiles
                        .iter()
                        .find(|p| {
                            p.id != "daily"
                                && p.processes.iter().any(|n| n == name)
                                && p.application_paths
                                    .get(name)
                                    .is_none_or(|paths| paths.contains(&ancestor.path))
                        })
                        .map(|p| {
                            (
                                p,
                                format!(
                                    "启动器子程序：{}",
                                    p.application_names
                                        .get(name)
                                        .map(String::as_str)
                                        .unwrap_or(name)
                                ),
                            )
                        })
                })
            })
            .or_else(|| {
                self.profiles
                    .iter()
                    .find(|p| p.id == "daily")
                    .map(|p| (p, "默认回退".into()))
            })
    }
    pub fn validate(&mut self) -> Result<(), String> {
        if !(50..=95).contains(&self.settings.signal_threshold_percent)
            || self.settings.signal_threshold_percent % 5 != 0
            || ![3, 5, 10].contains(&self.settings.signal_duration_seconds)
        {
            return Err("信号不稳提醒阈值或持续时间无效".into());
        }
        if !(5..=50).contains(&self.settings.low_battery_threshold)
            || self.settings.low_battery_threshold % 5 != 0
        {
            return Err("低电量提醒阈值需为 5–50%，步长 5%。".into());
        }
        if ![2, 3].contains(&self.version) || self.profiles.is_empty() || self.profiles.len() > 25 {
            return Err("配置数量或版本无效".into());
        }
        let mut ids = std::collections::HashSet::new();
        let mut owners: std::collections::HashMap<String, Vec<(String, Vec<String>)>> =
            std::collections::HashMap::new();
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
                    || !profile.application_names.is_empty()
                    || !profile.application_paths.is_empty())
            {
                return Err("默认配置不能绑定应用或网站，请新建配置后绑定。".into());
            }
            let mut seen = std::collections::HashSet::new();
            for process in &mut profile.processes {
                *process = crate::bindings::normalize_process(process)?;
                if !seen.insert(process.clone()) {
                    return Err("关联应用重复".into());
                }
            }
            let mut normalized_paths = std::collections::BTreeMap::new();
            for (process, paths) in std::mem::take(&mut profile.application_paths) {
                let process = crate::bindings::normalize_process(&process)?;
                if !profile.processes.contains(&process)
                    || paths.is_empty()
                    || paths.len() > 32
                    || normalized_paths.contains_key(&process)
                {
                    return Err("应用路径绑定无效".into());
                }
                let mut values = Vec::new();
                for path in paths {
                    let path = crate::bindings::normalize_path(&path)?;
                    if path.rsplit('\\').next() != Some(&process) || values.contains(&path) {
                        return Err("应用路径与程序文件名不一致或重复".into());
                    }
                    values.push(path);
                }
                normalized_paths.insert(process, values);
            }
            profile.application_paths = normalized_paths;
            if profile
                .processes
                .iter()
                .map(|name| profile.application_paths.get(name).map_or(1, Vec::len))
                .sum::<usize>()
                > 32
            {
                return Err("每份配置最多关联32个应用程序".into());
            }
            for process in &profile.processes {
                let paths = profile
                    .application_paths
                    .get(process)
                    .cloned()
                    .unwrap_or_default();
                let scopes = owners.entry(process.clone()).or_default();
                if let Some((owner, _)) = scopes
                    .iter()
                    .find(|(_, other)| crate::bindings::scopes_overlap(&paths, other))
                {
                    return Err(format!("{process} 已由「{owner}」使用"));
                }
                scopes.push((profile.name.clone(), paths));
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
    #[serde(default)]
    pub signal_anomalies: Vec<crate::polling_rate::Anomaly>,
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
    pub binding_status: Option<BindingStatus>,
    pub profile_locked: bool,
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BindingStatus {
    pub sequence: u64,
    pub application: String,
    pub path: String,
    pub profile_id: String,
    pub profile_name: String,
    pub rule: String,
    pub phase: String,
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
// Query the independent battery command before configuration reads. A failed
// key/DPI read does not negate a successful battery reply from this radio link.
fn radio_snapshot(
    read_battery: impl FnOnce() -> Option<u8>,
    read_configuration: impl FnOnce() -> Result<Snapshot, String>,
) -> Snapshot {
    let battery = read_battery().filter(|value| *value <= 100);
    let mut snapshot = read_configuration().unwrap_or_else(|error| Snapshot {
        message: error,
        ..Snapshot::default()
    });
    snapshot.connection = Some(crate::connection::Connection::Radio);
    snapshot.battery = battery;
    snapshot
}
pub struct Controller {
    pub io: Mutex<()>,
    pub saved: Mutex<Persisted>,
    pub snapshot: Mutex<Snapshot>,
    pub generation: AtomicU64,
    pub opening_client: AtomicBool,
    pub updating: AtomicBool,
    profile_locked: AtomicBool,
    binding: Mutex<Option<BindingStatus>>,
    notices: Mutex<crate::switch_notice::Queue>,
    low_battery: Mutex<crate::low_battery::Reminder>,
    battery_display: Mutex<crate::battery_status::DisplayCache>,
    pub telemetry: std::sync::OnceLock<crate::polling_rate::Store>,
    signal_pending: AtomicBool,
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
                        application_paths: Default::default(),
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
                default.application_paths.clear();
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
            updating: AtomicBool::new(false),
            profile_locked: AtomicBool::new(false),
            binding: Mutex::new(None),
            notices: Mutex::new(Default::default()),
            low_battery: Mutex::new(Default::default()),
            battery_display: Mutex::new(Default::default()),
            telemetry: std::sync::OnceLock::new(),
            signal_pending: AtomicBool::new(false),
            path,
        })
    }
    fn persist(&self, saved: &Persisted) -> Result<(), String> {
        use std::io::Write;
        let mut saved = saved.clone();
        if let Some(telemetry) = self.telemetry.get() {
            saved.signal_anomalies = telemetry.anomalies();
        }
        fs::create_dir_all(self.path.parent().ok_or("配置目录无效")?).map_err(|e| e.to_string())?;
        let temp = self.path.with_extension("json.tmp");
        let mut file = fs::File::create(&temp).map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?)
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
            binding_status: self.binding.lock().unwrap().clone(),
            profile_locked: self.profile_locked.load(Ordering::Relaxed),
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
        if self.updating.load(Ordering::SeqCst) {
            return Err("正在安装更新，请稍候".into());
        }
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
        self.read_locked()
    }
    pub fn check_local_receiver(&self) -> Result<bool, String> {
        let _io = self.io.try_lock().map_err(|_| "设备正忙，请稍后再点本机")?;
        if crate::connection::detect(false).is_some() {
            return Ok(false);
        }
        Ok(hid::open_single_for_handoff()
            .is_some_and(|device| hardware::read_dpi_index(&device).is_ok()))
    }
    pub fn switch_to_other_receiver(&self) -> Result<(), String> {
        // This release uses the already-paired second receiver only.
        let packet = protocol::receiver_channel_packet(2).ok_or("备用接收器不可用")?;
        let _io = self.io.try_lock().map_err(|_| "设备正忙，本次没有发送")?;
        if self.updating.load(Ordering::SeqCst) {
            return Err("应用正在更新，本次没有发送".into());
        }
        if crate::connection::detect(false).is_some() {
            return Err("检测到蓝牙或有线连接，本次没有发送；请用本机 2.4G".into());
        }
        let device = hid::open_single_for_handoff().ok_or("未找到唯一可操作的本机 2.4G 接收器")?;
        // Read-only preflight against this specific handle, never the cached UI
        // state or the receiver's mere presence. No DPI/profile writes are made.
        hardware::read_dpi_index(&device)
            .map_err(|_| "没有确认鼠标当前连着本机接收器，本次没有发送")?;
        if !device.send_output_once(&packet) {
            return Err("Windows 未确认发送；请先查看目标光标，不会自动重试".into());
        }
        Ok(())
    }
    pub fn refresh_configuration(&self) -> Option<Snapshot> {
        let _io = self.io.try_lock().ok()?;
        Some(self.read_locked())
    }
    pub fn recover_after_wake(&self) -> Option<Snapshot> {
        let _io = self.io.try_lock().ok()?;
        if self.updating.load(Ordering::SeqCst) {
            return None;
        }
        self.battery_display.lock().unwrap().clear();
        self.invalidate_applied("设备连接或电源状态发生变化");
        // Read first, then the ordinary foreground worker reconciles the latest
        // target (or the manually locked profile). Never persist a stale cache.
        Some(self.read_locked())
    }
    fn read_locked(&self) -> Snapshot {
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
    /// Periodic battery work never reads keys/DPI and yields to settings IO.
    pub fn refresh_battery(&self) -> Option<Snapshot> {
        let _io = self.io.try_lock().ok()?;
        let passive = crate::connection::detect(false);
        let (connection, battery, message) =
            if passive == Some(crate::connection::Connection::Bluetooth) {
                let result = crate::battery::read();
                let message = result
                    .as_ref()
                    .err()
                    .map(|error| format!("蓝牙电量暂不可用：{error}"));
                (passive, result.ok(), message)
            } else {
                match open_device() {
                    Ok(device) => {
                        let battery = device
                            .transact_matching(&protocol::battery_packet(), |reply| {
                                protocol::battery_percent(reply).is_some()
                            })
                            .and_then(|reply| protocol::battery_percent(&reply));
                        (Some(crate::connection::Connection::Radio), battery, None)
                    }
                    Err(error) => (passive, None, Some(error)),
                }
            };
        Some(self.record_battery(connection, battery, message))
    }
    fn record_battery(
        &self,
        connection: Option<crate::connection::Connection>,
        battery: Option<u8>,
        message: Option<String>,
    ) -> Snapshot {
        let previous = self.snapshot.lock().unwrap().clone();
        let mut snapshot = if previous.connection == connection {
            previous
        } else {
            if self.saved.lock().unwrap().applied_id.take().is_some() {
                self.generation.fetch_add(1, Ordering::Relaxed);
            }
            Snapshot {
                connection,
                ..Snapshot::default()
            }
        };
        snapshot.battery = battery.filter(|percent| *percent <= 100);
        if !snapshot.connected {
            snapshot.message = message.unwrap_or_else(|| {
                transport_message(connection)
                    .unwrap_or("等待核验鼠标配置")
                    .into()
            });
        }
        self.update_snapshot(snapshot)
    }
    fn update_snapshot(&self, mut snapshot: Snapshot) -> Snapshot {
        self.battery_display.lock().unwrap().observe(
            snapshot.connection,
            snapshot.battery,
            std::time::Instant::now(),
        );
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
        Ok(radio_snapshot(
            || {
                device
                    .transact_matching(&protocol::battery_packet(), |reply| {
                        protocol::battery_percent(reply).is_some()
                    })
                    .and_then(|reply| protocol::battery_percent(&reply))
            },
            || self.read_configuration(&device),
        ))
    }
    fn read_configuration(&self, device: &hid::Device) -> Result<Snapshot, String> {
        let keys = read_keys(device)?;
        let (dpi, index) = read_dpi_state(device)?;
        let table: Vec<u32> = dpi[..14]
            .chunks_exact(2)
            .map(|v| protocol::device_to_dpi(u16::from_le_bytes([v[0], v[1]])))
            .collect();
        let polling = read_block(device, protocol::ADDR_POLLING, 8)?;
        let pointer_speed = platform::pointer_speed()?;
        validate_hardware(&HardwareState {
            keys: keys.clone(),
            dpi: dpi[..16].to_vec(),
            index,
            polling: polling[..4].to_vec(),
            pointer_speed,
        })?;
        Ok(Snapshot {
            connected: true,
            connection: crate::connection::detect(true),
            dpi: table.get(index as usize).copied(),
            dpi_table: table,
            dpi_index: Some(index),
            polling: Some(protocol::polling_rate(polling[1])),
            pointer_speed: Some(pointer_speed),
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
        if self.updating.load(Ordering::SeqCst) {
            return Err("正在安装更新，请稍候".into());
        }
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
        let switching = previous
            .ui
            .as_ref()
            .is_some_and(|old| old.active_id != ui.active_id);
        let enabled = previous
            .ui
            .as_ref()
            .is_some_and(|old| old.settings.switch_notification);
        let name = ui.active().name.clone();
        let id = ui.active_id.clone();
        let result = self.commit_ui_locked(&mut ui, force);
        // commit includes device readback and atomic persistence. Preference
        // edits, same-profile reapplications and initial loads are silent.
        if switching && enabled {
            self.notices.lock().unwrap().record(
                &id,
                &name,
                result.as_ref().err().map(String::as_str),
                std::time::Instant::now(),
            );
        }
        result.map(|()| ui)
    }
    pub fn telemetry_records(&self) -> Vec<crate::polling_rate::Anomaly> {
        self.saved.lock().unwrap().signal_anomalies.clone()
    }
    pub fn flush_telemetry(&self) -> Result<(), String> {
        let mut saved = self.saved.lock().map_err(|error| error.to_string())?;
        if let Some(telemetry) = self.telemetry.get() {
            saved.signal_anomalies = telemetry.anomalies();
        }
        self.persist(&saved)
    }
    pub fn persist_telemetry_records(
        &self,
        records: Vec<crate::polling_rate::Anomaly>,
    ) -> Result<(), String> {
        let mut saved = self.saved.lock().map_err(|error| error.to_string())?;
        saved.signal_anomalies = records;
        self.persist(&saved)
    }
    /// (connected, pollingHz, alertEnabled, thresholdPercent, durationSeconds)
    pub fn telemetry_policy(&self) -> (bool, u32, bool, u8, u8) {
        let connected = self.snapshot.lock().unwrap().connected;
        let saved = self.saved.lock().unwrap();
        let ui = saved.ui.as_ref();
        let polling = ui.map_or(1000, |ui| ui.polling);
        let alert = ui.is_some_and(|ui| ui.settings.signal_notification);
        let threshold = ui.map_or(80, |ui| ui.settings.signal_threshold_percent);
        let duration = ui.map_or(3, |ui| ui.settings.signal_duration_seconds);
        (connected, polling, alert, threshold, duration)
    }
    pub fn push_signal_notice(&self) {
        self.signal_pending.store(true, Ordering::Relaxed);
    }
    /// GUI timer reads cached state only, without waiting for device IO.
    pub fn take_switch_notice(
        &self,
    ) -> Option<(
        crate::switch_notice::Policy,
        Option<crate::switch_notice::Notice>,
    )> {
        let saved = self.saved.try_lock().ok()?;
        let settings = saved.ui.as_ref().map(|ui| &ui.settings);
        let snapshot = self.snapshot.try_lock().ok()?;
        let percent = snapshot.connection.and(snapshot.battery);
        let switches = settings.is_some_and(|s| s.switch_notification);
        let battery = settings.is_some_and(|s| s.low_battery_notification);
        let signal_enabled = settings.is_some_and(|s| s.signal_notification);
        let threshold = settings.map_or(20, |s| s.low_battery_threshold);
        // Acquire all cache locks before consuming either notification.
        let mut notices = self.notices.try_lock().ok()?;
        let mut reminder = self.low_battery.try_lock().ok()?;
        let notice = reminder
            .observe(battery, threshold, percent)
            .map(crate::switch_notice::Notice::battery);
        let signal = if notice.is_none() && self.signal_pending.load(Ordering::Relaxed) {
            self.signal_pending.store(false, Ordering::Relaxed);
            Some(crate::switch_notice::Notice::signal())
        } else {
            None
        };
        let policy = crate::switch_notice::Policy {
            switches,
            battery: battery && percent.is_some(),
            signal: signal_enabled,
            active_id: saved.ui.as_ref().map(|ui| ui.active_id.clone()),
        };
        Some((policy, notice.or(signal).or_else(|| notices.take(switches))))
    }
    fn commit_ui_locked(&self, ui: &mut UiState, force: bool) -> Result<(), String> {
        if self.updating.load(Ordering::SeqCst) {
            return Err("正在安装更新，请稍候".into());
        }
        let previous = self.load();
        let old = previous.ui.as_ref();
        validate_default_profile(ui, old)?;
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
                .zip(&ui.active().keys)
                .map(|(key, requested)| actions::decode_for_profile(*key, requested))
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
                    if let Err(error) = restore_on_device(&transfer.device, &transfer.before) {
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
        Ok(())
    }
    fn invalidate_applied(&self, error: &str) {
        self.saved.lock().unwrap().applied_id = None;
        let revision = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let mut snapshot = self.snapshot.lock().unwrap();
        snapshot.connected = false;
        // Only configuration confirmation failed. The separately observed
        // connection/battery remain until the next transport/battery read.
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
    pub fn taskbar_battery(&self) -> Option<(bool, Option<u8>)> {
        // The native timer must never wait behind device/persistence work.
        // Keep the previous displayed value when either cached state is busy.
        let saved = self.saved.try_lock().ok()?;
        let enabled = saved
            .ui
            .as_ref()
            .is_none_or(|ui| ui.settings.taskbar_battery);
        let cache = self.battery_display.try_lock().ok()?;
        Some((enabled, cache.value(std::time::Instant::now())))
    }
    /// Synthetic reads for the isolated debug lifecycle runner only. It never
    /// opens the production settings file or sends a packet to the mouse.
    #[cfg(debug_assertions)]
    pub(crate) fn taskbar_fixture_sample(&self, percent: Option<u8>) {
        self.record_battery(Some(crate::connection::Connection::Radio), percent, None);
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
        self.battery_display.lock().unwrap().clear();
        self.saved.lock().unwrap().applied_id = None;
        let revision = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let mut snapshot = self.snapshot.lock().unwrap();
        snapshot.revision = revision;
        Some(snapshot.clone())
    }
    pub fn auto_switch_target(
        &self,
        process: &str,
        path: &str,
        title: &str,
        client_focused: bool,
    ) -> Option<String> {
        let saved = self.saved.lock().unwrap();
        let ui = saved.ui.as_ref()?;
        if self.profile_locked.load(Ordering::Relaxed) {
            return ui.settings.auto_switch.then(|| ui.active_id.clone());
        }
        ui.automatic_profile_at_path(process, path, title, client_focused)
            .map(|p| p.id.clone())
    }
    /// Runtime only; serialize with device transactions so an already queued
    /// auto-switch cannot replace the profile after the lock is acknowledged.
    pub fn toggle_profile_lock(&self) -> Result<StateView, String> {
        let _io = self.io.lock().unwrap();
        if self.updating.load(Ordering::SeqCst) {
            return Err("正在安装更新，请稍候".into());
        }
        if self.saved.lock().unwrap().ui.is_none() {
            return Err("请先打开设置完成初始化".into());
        }
        self.profile_locked.fetch_xor(true, Ordering::Relaxed);
        let revision = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        self.snapshot.lock().unwrap().revision = revision;
        Ok(self.view_locked())
    }
    pub fn update_binding_status(
        &self,
        process: &str,
        path: &str,
        title: &str,
        client_focused: bool,
        phase: &str,
    ) -> Option<BindingStatus> {
        let available = {
            let snapshot = self.snapshot.lock().unwrap();
            snapshot.connected && snapshot.connection == Some(crate::connection::Connection::Radio)
        };
        let saved = self.saved.lock().unwrap();
        let ui = saved.ui.as_ref()?;
        let locked = self.profile_locked.load(Ordering::Relaxed);
        let held = client_focused && ui.settings.preserve_client_profile && ui.settings.auto_switch;
        let (profile, rule) = if locked {
            (ui.active(), "托盘临时锁定".into())
        } else if !ui.settings.auto_switch {
            (ui.active(), "自动切换已关闭".into())
        } else if held {
            (ui.active(), "客户端保留当前配置".into())
        } else if client_focused {
            (
                ui.profiles.iter().find(|p| p.id == "daily")?,
                "客户端回退".into(),
            )
        } else if process.is_empty() {
            (ui.active(), "无法读取前台应用".into())
        } else {
            ui.matching_profile_rule(process, path, title)?
        };
        let mut previous = self.binding.lock().unwrap();
        let mut status = BindingStatus {
            sequence: previous.as_ref().map_or(0, |s| s.sequence),
            application: profile
                .application_names
                .get(process)
                .cloned()
                .unwrap_or_else(|| process.into()),
            path: path.into(),
            profile_id: profile.id.clone(),
            profile_name: profile.name.clone(),
            rule,
            phase: if locked {
                "locked"
            } else if !ui.settings.auto_switch {
                "disabled"
            } else if !available {
                "unavailable"
            } else if held {
                "held"
            } else if process.is_empty() && !client_focused {
                "unknown"
            } else if saved.applied_id.as_deref() == Some(&profile.id) {
                "active"
            } else {
                phase
            }
            .into(),
        };
        // Preserve the last observed external app while the editor owns focus.
        // The phase and profile still reflect the current settings and channel.
        if held {
            status.application = previous
                .as_ref()
                .map(|s| s.application.clone())
                .unwrap_or_default();
            status.path = previous
                .as_ref()
                .map(|s| s.path.clone())
                .unwrap_or_default();
        }
        if previous.as_ref() == Some(&status) {
            None
        } else {
            status.sequence += 1;
            *previous = Some(status.clone());
            Some(status)
        }
    }
    #[cfg(test)]
    pub fn auto_switch(
        &self,
        process: &str,
        title: &str,
        client_focused: bool,
    ) -> Result<Option<UiState>, String> {
        let _io = self.io.lock().unwrap();
        self.auto_switch_checked(process, "", title, client_focused, || true)
    }
    pub fn auto_switch_current(
        &self,
        window: usize,
        process: &str,
        path: &str,
        title: &str,
        client_focused: bool,
    ) -> (Result<Option<UiState>, String>, u64, bool) {
        let _io = self.io.lock().unwrap();
        let is_current = || {
            platform::foreground_window_id() == window
                && platform::process_path_for_window(window).as_deref() == Some(path)
                && (title.is_empty() || platform::foreground_title() == title)
        };
        let initially_current = is_current();
        let result = self.auto_switch_checked(process, path, title, client_focused, is_current);
        let current = initially_current && is_current();
        (result, self.generation.load(Ordering::Relaxed), current)
    }
    fn auto_switch_checked(
        &self,
        process: &str,
        path: &str,
        title: &str,
        client_focused: bool,
        is_current: impl Fn() -> bool,
    ) -> Result<Option<UiState>, String> {
        if !is_current() {
            return Ok(None);
        }
        if transport_message(self.snapshot.lock().unwrap().connection).is_some() {
            return Ok(None);
        }
        // Recheck after waiting for in-flight settings operations. Focus may
        // have returned to the editor since the background sample was taken.
        let client_focused = client_focused
            || self.opening_client.load(Ordering::Relaxed)
            || platform::is_client_window(platform::foreground_window_id());
        // Idle foreground checks must not clone every profile cover. Borrow
        // the saved state until a real transaction is known to be necessary.
        let (mut ui, target) = {
            let saved = self.saved.lock().unwrap();
            let Some(ui) = saved.ui.as_ref() else {
                return Ok(None);
            };
            let profile = if self.profile_locked.load(Ordering::Relaxed) {
                // Reconnect still reapplies this same profile when unconfirmed.
                ui.settings.auto_switch.then(|| ui.active())
            } else {
                ui.automatic_profile_at_path(process, path, title, client_focused)
            };
            let Some(profile) = profile else {
                return Ok(None);
            };
            if profile.id == ui.active_id && saved.applied_id.as_ref() == Some(&ui.active_id) {
                return Ok(None);
            }
            (ui.clone(), profile.id.clone())
        };
        // Process ancestry collection may span a focus change. Recheck after
        // resolving the rule, immediately before forming a device transaction.
        if !is_current() {
            return Ok(None);
        }
        ui.active_id = target;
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
mod hardware;
mod legacy_binding;
pub use hardware::open_device;
use hardware::*;

#[cfg(test)]
mod hardware_tests;

#[cfg(test)]
mod tests;
