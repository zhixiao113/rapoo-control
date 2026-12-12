//! MT760 HID transfer helpers: device open, block read/write, and the
//! snapshot/apply/verify/restore cycle used when a profile is written.
use super::*;

pub fn open_device() -> Result<hid::Device, String> {
    let device =
        hid::open().ok_or("未检测到可独占的 MT760 配置通道，请确认 2.4G 连接并退出其他驱动")?;
    device
        .transact_matching(&protocol::init_packet(), |reply| {
            protocol::configuration_reply(reply) && reply[4..8] == [1, 0, 0, 0]
        })
        .ok_or("设备初始化无应答，可能正被原厂驱动占用")?;
    std::thread::sleep(Duration::from_millis(80));
    device
        .transact_matching(&protocol::device_info_packet(), protocol::device_info_reply)
        .ok_or("设备握手失败，请先退出原厂驱动")?;
    Ok(device)
}
pub(super) fn read_block(device: &hid::Device, address: u32, len: u8) -> Result<Vec<u8>, String> {
    protocol::stable_read(address, len, |packet, marker| {
        device.transact_matching(packet, |reply| {
            if marker {
                protocol::device_info_reply(reply)
            } else {
                protocol::configuration_reply(reply)
            }
        })
    })
    .ok_or_else(|| format!("读取 0x{address:X} 未取得稳定回包，请退出其他驱动后重试"))
}
pub(super) fn read_dpi_index(device: &hid::Device) -> Result<u32, String> {
    let data = read_block(device, protocol::ADDR_DPI_INDEX, 8)?;
    protocol::dpi_index(&data).ok_or_else(|| format!("DPI档位回包无效：{data:02X?}"))
}
pub(super) fn read_dpi_state(device: &hid::Device) -> Result<(Vec<u8>, u32), String> {
    let data = read_block(device, protocol::ADDR_DPI_TABLE, 24)?;
    protocol::dpi_state(&data).ok_or_else(|| format!("DPI配置回包无效：{data:02X?}"))
}
pub(super) fn write_block(device: &hid::Device, address: u32, data: &[u8]) -> Result<(), String> {
    // A stale config-read reply must not be accepted as this write's ACK.
    device
        .transact_matching(&protocol::device_info_packet(), protocol::device_info_reply)
        .ok_or("写入前同步失败，未发送配置写入")?;
    device
        .transact_matching(
            &protocol::write_packet(address, data),
            protocol::configuration_reply,
        )
        .ok_or_else(|| format!("写入 0x{address:X} 失败/设备忙"))?;
    Ok(())
}
pub(super) fn write_verified(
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
pub(super) fn transaction<T: Copy>(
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
pub(super) fn read_keys(device: &hid::Device) -> Result<Vec<KeyState>, String> {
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
pub(super) fn key_bytes(key: KeyState) -> [u8; 4] {
    let f = key.func.to_le_bytes();
    let v = key.value.to_le_bytes();
    [f[0], f[1], v[0], v[1]]
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HardwareState {
    pub(super) keys: Vec<KeyState>,
    pub(super) dpi: Vec<u8>,
    pub(super) index: u32,
    pub(super) polling: Vec<u8>,
    pub(super) pointer_speed: u32,
}
pub(super) struct Transfer {
    pub(super) device: hid::Device,
    pub(super) before: HardwareState,
    pub(super) target: HardwareState,
}
pub(super) fn prepare_transfer(profile: &Profile) -> Result<Transfer, String> {
    let device = open_device()?;
    let (dpi, index) = read_dpi_state(&device)?;
    let before = HardwareState {
        keys: read_keys(&device)?,
        dpi,
        index,
        polling: read_block(&device, protocol::ADDR_POLLING, 8)?[..4].to_vec(),
        pointer_speed: platform::pointer_speed()?,
    };
    validate_hardware(&before)?;
    let target = target_hardware(&before, profile)?;
    Ok(Transfer {
        device,
        before,
        target,
    })
}
pub(super) fn target_hardware(
    before: &HardwareState,
    profile: &Profile,
) -> Result<HardwareState, String> {
    validate_hardware(before)?;
    if profile.keys.len() != 11 {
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
pub(super) fn validate_hardware(state: &HardwareState) -> Result<(), String> {
    if state.keys.len() != 11
        || state.dpi.len() != 16
        || state.polling.len() != 4
        || state.index >= 7
        || !(1..=20).contains(&state.pointer_speed)
        || protocol::polling_rate(state.polling[1]) == 0
        || {
            let offset = state.index as usize * 2;
            let dpi = protocol::device_to_dpi(u16::from_le_bytes([
                state.dpi[offset],
                state.dpi[offset + 1],
            ]));
            !(protocol::DPI_LIMIT_MIN..=protocol::DPI_LIMIT_MAX).contains(&dpi)
        }
    {
        return Err(format!(
            "设备配置回包无效（DPI档位={}），未写入，请退出其他驱动后重试",
            state.index
        ));
    }
    Ok(())
}
pub(super) fn apply_transfer(transfer: &Transfer) -> Result<(), String> {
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
        write_block(device, protocol::ADDR_DPI_TABLE, &target.dpi)?;
    }
    if before.polling != target.polling {
        write_block(device, protocol::ADDR_POLLING, &target.polling)?;
    }
    if before.pointer_speed != target.pointer_speed {
        platform::set_pointer_speed(target.pointer_speed)?;
    }
    verify_hardware(device, target)
}
pub(super) fn verify_hardware(device: &hid::Device, target: &HardwareState) -> Result<(), String> {
    if read_keys(device)? != target.keys {
        return Err("按键回读不一致".into());
    }
    let (dpi, index) = read_dpi_state(device)?;
    if dpi != target.dpi {
        return Err("DPI回读不一致".into());
    }
    if index != target.index {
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
#[cfg(test)]
pub(super) fn restore_hardware(before: &HardwareState) -> Result<(), String> {
    match open_device() {
        Ok(device) => restore_on_device(&device, before),
        Err(error) => match restore_pointer_speed(before.pointer_speed) {
            Ok(()) => Err(error),
            Err(pointer) => Err(format!("{error}；指针速度恢复失败：{pointer}")),
        },
    }
}
pub(super) fn restore_pointer_speed(value: u32) -> Result<(), String> {
    if platform::pointer_speed().is_ok_and(|current| current == value) {
        return Ok(());
    }
    platform::set_pointer_speed(value).map(|_| ())
}
pub(super) fn restore_on_device(
    device: &hid::Device,
    before: &HardwareState,
) -> Result<(), String> {
    let mut errors = Vec::new();
    {
        let current = read_keys(device).ok();
        for (index, key) in before.keys.iter().enumerate() {
            if current.as_ref().is_some_and(|keys| keys[index] == *key) {
                continue;
            }
            if let Err(error) = write_block(
                device,
                protocol::ADDR_KEYS + index as u32 * 4,
                &key_bytes(*key),
            ) {
                errors.push(error);
            }
        }
        if let Err(error) = write_verified(device, protocol::ADDR_DPI_TABLE, &before.dpi, 24) {
            errors.push(error);
        }
        if let Err(error) = write_verified(device, protocol::ADDR_POLLING, &before.polling, 8) {
            errors.push(error);
        }
        // The physical DPI index is never guessed or silently replaced.
        if let Err(error) = (|| {
            if read_keys(device)? != before.keys {
                return Err("按键恢复回读不一致".into());
            }
            if read_dpi_index(device)? != before.index {
                return Err("原DPI档位已改变，未擅自覆盖".into());
            }
            Ok::<(), String>(())
        })() {
            errors.push(error);
        }
    }
    if let Err(error) = restore_pointer_speed(before.pointer_speed) {
        errors.push(format!("指针速度恢复失败：{error}"));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("；"))
    }
}
