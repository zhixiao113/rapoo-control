//! Restoration only for an explicitly opt-in experiment from older local builds.
use super::*;
use std::io::Write;
use std::path::Path;

const BLOCK: u32 = protocol::ADDR_POLLING;
const DIY: u32 = BLOCK + 4;
// Ctrl+Alt+Shift+F11: vendor keyboard-combination function, HID modifiers and usage.
const CHORD: [u8; 4] = [2, 0, 7, 0x44];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    receiver: String,
    original: [u8; 4],
    channel: u8,
    armed: bool,
}

fn load(path: &Path) -> Result<Option<Backup>, String> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("无法打开底键备份：{error}")),
    };
    use std::io::Read;
    let mut input = Vec::new();
    file.take(8193)
        .read_to_end(&mut input)
        .map_err(|e| e.to_string())?;
    if input.len() > 8192 {
        return Err("底键备份过大，不会覆盖或发送指令".into());
    }
    let backup: Backup =
        serde_json::from_slice(&input).map_err(|_| "底键备份无法解析，不会覆盖")?;
    if backup.receiver.is_empty()
        || backup.receiver.len() > 2000
        || backup.original == CHORD
        || protocol::receiver_channel_packet(backup.channel).is_none()
    {
        return Err("底键备份无效，不会操作鼠标".into());
    }
    Ok(Some(backup))
}

fn persist(path: &Path, backup: &Backup) -> Result<(), String> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = (|| {
        fs::create_dir_all(path.parent().ok_or("底键备份目录无效")?).map_err(|e| e.to_string())?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec(backup).map_err(|e| e.to_string())?)
            .and_then(|()| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        fs::rename(&temp, path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn read_diy(device: &hid::Device) -> Result<[u8; 4], String> {
    match hardware::read_block(device, BLOCK, 8)?.get(4..8) {
        Some(bytes) => bytes.try_into().map_err(|_| "底键读回长度不符".into()),
        None => Err("底键读回长度不符".into()),
    }
}

fn write_diy(device: &hid::Device, value: [u8; 4]) -> Result<(), String> {
    let before = hardware::read_block(device, BLOCK, 8)?;
    hardware::write_block(device, DIY, &value)?;
    let after = hardware::read_block(device, BLOCK, 8)?;
    if after[..4] != before[..4] || after[4..8] != value {
        return Err("底键回读不一致，或旁边的配置发生了变化".into());
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Restore {
    WriteOriginal,
    AlreadyOriginal,
}

fn restoration(backup: &Backup, receiver: &str, current: [u8; 4]) -> Result<Restore, String> {
    if !backup.receiver.eq_ignore_ascii_case(receiver) {
        return Err("请把原接收器插回备份时的 USB 口，再恢复底键".into());
    }
    if current == CHORD {
        Ok(Restore::WriteOriginal)
    } else if current == backup.original {
        Ok(Restore::AlreadyOriginal)
    } else {
        Err("底键已被其他软件改动，不会覆盖；原始备份仍保留".into())
    }
}

fn source() -> Result<hid::Device, String> {
    if crate::connection::detect(false).is_some() {
        return Err("请使用本机 2.4G 接收器，不支持蓝牙或有线模式".into());
    }
    let device = hid::open_single_for_handoff().ok_or("本机未找到唯一可操作的 2.4G 接收器")?;
    hardware::read_dpi_index(&device)
        .map_err(|_| "鼠标没有确认连接本机；若已切到手机，请拔一下手机的 B 接收器")?;
    Ok(device)
}

impl Controller {
    fn diy_path(&self) -> PathBuf {
        self.path.with_file_name("diy-handoff-backup.json")
    }

    pub(crate) fn legacy_binding_pending(&self) -> Result<bool, String> {
        Ok(load(&self.diy_path())?.is_some())
    }

    pub(crate) fn restore_legacy_binding(&self) -> Result<(), String> {
        let _io = self.io.try_lock().map_err(|_| "设备正忙，请稍后重试")?;
        if self.updating.load(Ordering::SeqCst) {
            return Err("应用正在更新，本次没有修改底键".into());
        }
        let path = self.diy_path();
        let Some(mut backup) = load(&path)? else {
            return Ok(());
        };
        // Turn dispatch off durably even when the mouse is still on the phone.
        if backup.armed {
            backup.armed = false;
            persist(&path, &backup)?;
        }
        let device = source()?;
        if restoration(&backup, device.identity(), read_diy(&device)?)? == Restore::WriteOriginal {
            write_diy(&device, backup.original)?;
        }
        fs::remove_file(path).map_err(|e| format!("底键已恢复，清理备份失败：{e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_only_our_chord_or_verified_unchanged_value_on_original_receiver() {
        let b = Backup {
            receiver: "source".into(),
            original: [1, 2, 3, 4],
            channel: 2,
            armed: true,
        };
        assert_eq!(
            restoration(&b, "source", CHORD).unwrap(),
            Restore::WriteOriginal
        );
        assert_eq!(
            restoration(&b, "SOURCE", b.original).unwrap(),
            Restore::AlreadyOriginal
        );
        assert!(restoration(&b, "source", [0; 4]).is_err());
        assert!(restoration(&b, "other", CHORD).is_err());
    }

    #[test]
    fn durable_backup_round_trip_and_pending_flag_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("rapoo-diy-test-{}", std::process::id()));
        let path = dir.join("diy.json");
        assert!(load(&path).unwrap().is_none());
        let mut b = Backup {
            receiver: "source".into(),
            original: [4, 3, 2, 1],
            channel: 2,
            armed: false,
        };
        persist(&path, &b).unwrap();
        assert!(!load(&path).unwrap().unwrap().armed);
        b.armed = true;
        persist(&path, &b).unwrap();
        let got = load(&path).unwrap().unwrap();
        assert!(got.armed);
        assert_eq!(got.original, b.original);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
