//! Read-only transport identification. A receiver's presence alone is not a link.
use serde::Serialize;
use std::{collections::HashSet, mem::size_of};
use windows::{
    core::PCWSTR,
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::*,
            HumanInterfaceDevice::{HidD_GetProductString, GUID_DEVINTERFACE_HID},
        },
        Foundation::CloseHandle,
        Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
            OPEN_EXISTING,
        },
        UI::Input::*,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Connection {
    Radio,
    Bluetooth,
    Wired,
}

#[derive(Default, Serialize)]
pub struct Evidence {
    pub raw_mice: Vec<String>,
    pub candidates: Vec<Candidate>,
    pub connection: Option<Connection>,
    #[serde(skip)]
    pub bluetooth_node: Option<u32>,
}
#[derive(Serialize)]
pub struct Candidate {
    path: String,
    identity: String,
    lineage: String,
    active: bool,
    mode: Option<Connection>,
}

fn decode(buffer: &[u16]) -> String {
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len())])
}
fn identity_is_mt760(identity: &str) -> bool {
    identity
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part == "mt760")
}
fn mouse_collection(path: &str) -> String {
    // RawInput uses GUID_DEVINTERFACE_MOUSE; SetupDi uses GUID_DEVINTERFACE_HID.
    // Match the same collection/instance, not the interface class suffix.
    let path = path.to_ascii_lowercase();
    path.rsplit_once("#{")
        .map_or(path.as_str(), |(instance, _)| instance)
        .to_owned()
}
fn classify(identity: &str, lineage: &str) -> Option<Connection> {
    let path = lineage.to_ascii_lowercase();
    // This mouse's saved Bluetooth Device Information/HID services report
    // USB vendor source 02, VID 24AE, PID 3412 and the generic Rapoo BT Mouse
    // name rather than MT760. Do not broaden this to all Rapoo Bluetooth mice.
    let known_bt = path
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '&' && c != '_')
        .any(|part| part.contains("vid&0224ae_pid&3412_") || part.ends_with("vid&0224ae_pid&3412"));
    if known_bt && (path.contains("bthle") || path.contains("bthenum")) {
        return Some(Connection::Bluetooth);
    }
    if !identity_is_mt760(identity) {
        return None;
    }
    if path.contains("bthle") || path.contains("bthenum") {
        Some(Connection::Bluetooth)
    } else if path.contains("vid_24ae&pid_1870") {
        None
    }
    // Receiver is not wired.
    else if path.contains("usb\\") {
        Some(Connection::Wired)
    } else {
        None
    }
}
unsafe fn raw_mice() -> HashSet<String> {
    let mut count = 0;
    if GetRawInputDeviceList(None, &mut count, size_of::<RAWINPUTDEVICELIST>() as u32) == u32::MAX
        || count > 512
    {
        return HashSet::new();
    }
    let mut entries = vec![RAWINPUTDEVICELIST::default(); count as usize];
    let read = GetRawInputDeviceList(
        Some(entries.as_mut_ptr()),
        &mut count,
        size_of::<RAWINPUTDEVICELIST>() as u32,
    );
    if read == u32::MAX {
        return HashSet::new();
    }
    entries.truncate((read as usize).min(entries.len()));
    entries
        .iter()
        .filter(|entry| entry.dwType == RIM_TYPEMOUSE)
        .filter_map(|entry| {
            let mut name = vec![0u16; 2048];
            let mut length = name.len() as u32;
            let result = GetRawInputDeviceInfoW(
                Some(entry.hDevice),
                RIDI_DEVICENAME,
                Some(name.as_mut_ptr().cast()),
                &mut length,
            );
            if result == u32::MAX {
                None
            } else {
                Some(decode(&name))
            }
        })
        .collect()
}

pub fn detect(radio_replied: bool) -> Option<Connection> {
    // A verified MT760 handshake/read is stronger than dormant PnP endpoints.
    if radio_replied {
        return Some(Connection::Radio);
    }
    probe(false).connection
}

pub fn inspect() -> Evidence {
    probe(true)
}
pub fn bluetooth_node() -> Option<u32> {
    probe(false).bluetooth_node
}
fn probe(diagnostics: bool) -> Evidence {
    unsafe {
        let raw = raw_mice();
        let active: HashSet<_> = raw.iter().map(|path| mouse_collection(path)).collect();
        let mut evidence = Evidence {
            raw_mice: raw.into_iter().collect(),
            ..Evidence::default()
        };
        if active.is_empty() && !diagnostics {
            return evidence;
        }
        let guid = GUID_DEVINTERFACE_HID;
        let Ok(info) = SetupDiGetClassDevsW(
            Some(&guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) else {
            return evidence;
        };
        let mut result = None;
        for index in 0..512 {
            let mut interface = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(info, None, &guid, index, &mut interface).is_err() {
                break;
            }
            let mut required = 0;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                info,
                &interface,
                None,
                0,
                Some(&mut required),
                None,
            );
            if required == 0 || required > 32768 {
                continue;
            }
            // u64 storage keeps the native detail structure properly aligned.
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
                info,
                &interface,
                Some(detail),
                required,
                None,
                Some(&mut device),
            )
            .is_err()
            {
                continue;
            }
            let units = (required as usize - 4) / 2;
            let path = decode(std::slice::from_raw_parts(
                (*detail).DevicePath.as_ptr(),
                units,
            ));
            let is_active = active.contains(&mouse_collection(&path));
            if !is_active && !diagnostics {
                continue;
            }
            let mut identity = String::new();
            let mut lineage = path.clone();
            if let Ok(handle) = CreateFileW(
                PCWSTR((*detail).DevicePath.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            ) {
                let mut product = [0u16; 256];
                if HidD_GetProductString(
                    handle,
                    product.as_mut_ptr().cast(),
                    (product.len() * 2) as u32,
                ) {
                    identity.push_str(&decode(&product));
                }
                let _ = CloseHandle(handle);
            }
            let mut node = device.DevInst;
            let mut bluetooth_node = None;
            for _ in 0..10 {
                let mut id = [0u16; 512];
                if CM_Get_Device_IDW(node, &mut id, 0) == CR_SUCCESS {
                    if decode(&id).to_ascii_lowercase().starts_with("bthle\\dev_") {
                        bluetooth_node = Some(node);
                    }
                    lineage.push(' ');
                    lineage.push_str(&decode(&id));
                }
                for property in [CM_DRP_DEVICEDESC, CM_DRP_FRIENDLYNAME] {
                    let mut name = [0u16; 512];
                    let mut bytes = (name.len() * 2) as u32;
                    if CM_Get_DevNode_Registry_PropertyW(
                        node,
                        property,
                        None,
                        Some(name.as_mut_ptr().cast()),
                        &mut bytes,
                        0,
                    ) == CR_SUCCESS
                    {
                        identity.push(' ');
                        identity.push_str(&decode(&name));
                    }
                }
                let mut parent = 0;
                if CM_Get_Parent(&mut parent, node, 0) != CR_SUCCESS {
                    break;
                }
                node = parent;
            }
            let mode = classify(&identity, &lineage);
            evidence.candidates.push(Candidate {
                path,
                identity,
                lineage,
                active: is_active,
                mode,
            });
            if !is_active {
                continue;
            }
            if mode == Some(Connection::Wired) {
                result = mode;
                break;
            }
            if mode.is_some() {
                result = mode;
                evidence.bluetooth_node = bluetooth_node;
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(info);
        evidence.connection = result;
        evidence
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_mouse_and_hid_interfaces_match_without_merging_other_collections() {
        let mouse =
            r"\\?\HID#VID_24AE&PID_1234&COL01#1&ABCD&0#{378de44c-56ef-11d1-bc8c-00a0c91405dd}";
        let hid =
            r"\\?\hid#vid_24ae&pid_1234&col01#1&abcd&0#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(mouse_collection(mouse), mouse_collection(hid));
        assert_ne!(
            mouse_collection(mouse),
            mouse_collection(&hid.replace("col01", "col02"))
        );
        assert_ne!(
            mouse_collection(mouse),
            mouse_collection(&hid.replace("abcd", "dcba"))
        );
    }
    #[test]
    fn bluetooth_hardware_identity_supports_generic_windows_name() {
        let path = r"HID\{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&0224AE_PID&3412_REV&0001 BTHLEDEVICE\...";
        assert_eq!(
            classify("Rapoo BT Mouse", path),
            Some(Connection::Bluetooth)
        );
        assert_eq!(
            classify("Rapoo BT Mouse", &path.replace("3412", "34120")),
            None
        );
        assert_eq!(
            classify("Rapoo BT Mouse", &path.replace("0224AE", "0237D7")),
            None
        );
        assert_eq!(classify("Rapoo BT Mouse", "BTHLEDEVICE\\other"), None);
    }
    #[test]
    fn transport_requires_the_exact_model_and_never_calls_a_receiver_wired() {
        assert_eq!(
            classify("Rapoo MT760", "BTHLEDEVICE\\...").unwrap(),
            Connection::Bluetooth
        );
        assert_eq!(
            classify("MT760", "HID\\... USB\\VID_24AE&PID_1234").unwrap(),
            Connection::Wired
        );
        assert_eq!(classify("MT760", "USB\\VID_24AE&PID_1870"), None);
        assert_eq!(classify("Other mouse", "BTHENUM\\..."), None);
        assert_eq!(classify("MT760X", "USB\\..."), None);
        assert_eq!(classify("MT760", "ROOT\\..."), None);
        assert_eq!(detect(true), Some(Connection::Radio));
    }
}
