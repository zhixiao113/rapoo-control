//! Standard BLE Battery Service; read only, scoped to the active MT760 node.
use std::mem::{size_of, size_of_val};
use windows::{
    core::{GUID, PCWSTR},
    Win32::{
        Devices::{Bluetooth::*, DeviceAndDriverInstallation::*},
        Foundation::{CloseHandle, GENERIC_READ, HANDLE},
        Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
            OPEN_EXISTING,
        },
    },
};

const BATTERY_SERVICE: GUID = GUID::from_u128(0x0000180f_0000_1000_8000_00805f9b34fb);
const BATTERY_LEVEL: GUID = GUID::from_u128(0x00002a19_0000_1000_8000_00805f9b34fb);
struct DeviceSet(HDEVINFO);
impl Drop for DeviceSet {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}
struct Service(HANDLE);
impl Drop for Service {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn percent(bytes: &[u8]) -> Option<u8> {
    match bytes {
        [value] if *value <= 100 => Some(*value),
        _ => None,
    }
}
fn battery_uuid(uuid: BTH_LE_UUID) -> bool {
    // SAFETY: The discriminant selects the initialized union member returned
    // by Windows; the characteristic structure is never modified.
    unsafe {
        if uuid.IsShortUuid {
            uuid.Value.ShortUuid == 0x2a19
        } else {
            uuid.Value.LongUuid == BATTERY_LEVEL
        }
    }
}
unsafe fn belongs_to(mut node: u32, target: u32) -> bool {
    for _ in 0..12 {
        if node == target {
            return true;
        }
        let mut parent = 0;
        if CM_Get_Parent(&mut parent, node, 0) != CR_SUCCESS {
            return false;
        }
        node = parent;
    }
    false
}
unsafe fn read_service(handle: HANDLE) -> Result<u8, String> {
    // SAFETY: The handle belongs to a live Battery Service. Buffer counts are
    // bounded and all returned counts and the variable-length value are checked.
    let mut count = 0;
    let _ =
        BluetoothGATTGetCharacteristics(handle, None, None, &mut count, BLUETOOTH_GATT_FLAG_NONE);
    if count == 0 || count > 64 {
        return Err("蓝牙电池服务未提供可读电量".into());
    }
    let mut characteristics = vec![BTH_LE_GATT_CHARACTERISTIC::default(); count as usize];
    BluetoothGATTGetCharacteristics(
        handle,
        None,
        Some(&mut characteristics),
        &mut count,
        BLUETOOTH_GATT_FLAG_NONE,
    )
    .map_err(|e| e.to_string())?;
    if count as usize > characteristics.len() {
        return Err("蓝牙电量特征数量无效".into());
    }
    for characteristic in &characteristics[..count as usize] {
        if !characteristic.IsReadable || !battery_uuid(characteristic.CharacteristicUuid) {
            continue;
        }
        let mut storage = [0u64; 8];
        let value = storage
            .as_mut_ptr()
            .cast::<BTH_LE_GATT_CHARACTERISTIC_VALUE>();
        let mut required = 0;
        BluetoothGATTGetCharacteristicValue(
            handle,
            characteristic,
            size_of_val(&storage) as u32,
            Some(value),
            Some(&mut required),
            BLUETOOTH_GATT_FLAG_FORCE_READ_FROM_DEVICE,
        )
        .map_err(|e| e.to_string())?;
        if required as usize > size_of_val(&storage) || (*value).DataSize != 1 {
            return Err("蓝牙电量长度无效".into());
        }
        return percent(&(*value).Data).ok_or_else(|| "蓝牙电量超出百分比范围".into());
    }
    Err("未找到标准蓝牙电量特征 2A19".into())
}

pub fn read() -> Result<u8, String> {
    let target = crate::connection::bluetooth_node().ok_or("未检测到活动 MT760 蓝牙连接")?;
    let mut last_error = "未找到此鼠标的蓝牙电池服务".to_owned();
    // Windows exposes services via the generic service interface and may also
    // register their UUID directly. Both must belong to the same active mouse.
    for guid in [
        GUID_BLUETOOTH_GATT_SERVICE_DEVICE_INTERFACE,
        BATTERY_SERVICE,
    ] {
        // SAFETY: All setup handles have RAII ownership; detail buffers use
        // native alignment and bounded byte lengths. No characteristic is written.
        unsafe {
            let Ok(info) = SetupDiGetClassDevsW(
                Some(&guid),
                PCWSTR::null(),
                None,
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            ) else {
                continue;
            };
            let info = DeviceSet(info);
            for index in 0..512 {
                let mut interface = SP_DEVICE_INTERFACE_DATA {
                    cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                    ..Default::default()
                };
                if SetupDiEnumDeviceInterfaces(info.0, None, &guid, index, &mut interface).is_err()
                {
                    break;
                }
                let mut required = 0;
                let _ = SetupDiGetDeviceInterfaceDetailW(
                    info.0,
                    &interface,
                    None,
                    0,
                    Some(&mut required),
                    None,
                );
                if !(8..=32768).contains(&required) {
                    continue;
                }
                let mut storage = vec![0u64; (required as usize).div_ceil(8)];
                let detail = storage
                    .as_mut_ptr()
                    .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
                (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                let mut device = SP_DEVINFO_DATA {
                    cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                    ..Default::default()
                };
                if SetupDiGetDeviceInterfaceDetailW(
                    info.0,
                    &interface,
                    Some(detail),
                    required,
                    None,
                    Some(&mut device),
                )
                .is_err()
                    || !belongs_to(device.DevInst, target)
                {
                    continue;
                }
                let mut id = [0u16; 512];
                if CM_Get_Device_IDW(device.DevInst, &mut id, 0) != CR_SUCCESS {
                    continue;
                }
                let end = id.iter().position(|c| *c == 0).unwrap_or(id.len());
                if !String::from_utf16_lossy(&id[..end])
                    .to_ascii_lowercase()
                    .contains("{0000180f-")
                {
                    continue;
                }
                let handle = match CreateFileW(
                    PCWSTR((*detail).DevicePath.as_ptr()),
                    GENERIC_READ.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                ) {
                    Ok(handle) => Service(handle),
                    Err(e) => {
                        last_error = e.to_string();
                        continue;
                    }
                };
                match read_service(handle.0) {
                    Ok(value) => return Ok(value),
                    Err(error) => last_error = error,
                }
            }
        }
    }
    Err(last_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standard_battery_level_requires_one_valid_percentage_byte() {
        assert_eq!(percent(&[0]), Some(0));
        assert_eq!(percent(&[82]), Some(82));
        assert_eq!(percent(&[100]), Some(100));
        assert_eq!(percent(&[101]), None);
        assert_eq!(percent(&[255]), None);
        assert_eq!(percent(&[]), None);
        assert_eq!(percent(&[82, 0]), None);
        let uuid = BTH_LE_UUID {
            IsShortUuid: true,
            Value: BTH_LE_UUID_0 { ShortUuid: 0x2a19 },
        };
        assert!(battery_uuid(uuid));
        let uuid = BTH_LE_UUID {
            IsShortUuid: false,
            Value: BTH_LE_UUID_0 {
                LongUuid: BATTERY_LEVEL,
            },
        };
        assert!(battery_uuid(uuid));
        let uuid = BTH_LE_UUID {
            IsShortUuid: true,
            Value: BTH_LE_UUID_0 { ShortUuid: 0x2a00 },
        };
        assert!(!battery_uuid(uuid));
    }
}
