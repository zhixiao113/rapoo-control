use std::mem::size_of;
use std::time::Duration;

use core::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetInputReport, HidD_GetPreparsedData,
    HidP_GetCaps, GUID_DEVINTERFACE_HID, HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{CloseHandle, GetLastError, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, WriteFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};

const VENDOR_ID: u16 = 0x24AE;
const PRODUCT_ID: u16 = 0x1870;
const CONFIG_USAGE_PAGE: u16 = 0xFF00;
const CONFIG_USAGE: u16 = 0x000E;
const REPORT_SIZE: usize = 32;
const RETRIES: usize = 6;
/// HidP_GetCaps returns HIDP_STATUS_SUCCESS (0x00110000), not STATUS_SUCCESS.
const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;

pub struct Device {
    handle: HANDLE,
}

unsafe impl Send for Device {}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

impl Device {
    /// Writes one command report and waits for a successful input report.
    /// The device can answer 0x02 (busy), so the command is resent.
    pub fn transact(&self, packet: &[u8; REPORT_SIZE]) -> Option<[u8; REPORT_SIZE]> {
        for attempt in 0..RETRIES {
            let (write_ok, read_ok, _, reply) = self.transact_raw(packet);
            if write_ok && read_ok && reply[0] == 0x01 {
                return Some(reply);
            }
            std::thread::sleep(Duration::from_millis(40 * (attempt as u64 + 1)));
        }
        None
    }

    /// Raw diagnostic transaction: reports write/read status, last error and full buffer.
    pub fn transact_raw(&self, packet: &[u8; REPORT_SIZE]) -> (bool, bool, u32, [u8; REPORT_SIZE]) {
        unsafe {
            let mut written = 0u32;
            let write_ok = WriteFile(
                self.handle,
                Some(packet.as_slice()),
                Some(&mut written as *mut u32),
                None,
            )
            .is_ok()
                && written == REPORT_SIZE as u32;
            let write_error = GetLastError().0;
            // Give the device time to prepare the input report.
            std::thread::sleep(Duration::from_millis(40));
            let mut reply = [0u8; REPORT_SIZE];
            reply[0] = 0xBA;
            let read_ok = HidD_GetInputReport(
                self.handle,
                reply.as_mut_ptr() as *mut c_void,
                REPORT_SIZE as u32,
            );
            let read_error = GetLastError().0;
            (write_ok, read_ok, write_error.max(read_error), reply)
        }
    }
}

fn wide_to_string(pointer: *const u16) -> String {
    let mut length = 0usize;
    unsafe {
        while *pointer.add(length) != 0 {
            length += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length))
    }
}

fn short_name(path: &str) -> String {
    let parts: Vec<&str> = path.split('#').collect();
    if parts.len() >= 3 {
        format!("{}#{}", parts[1], parts[2])
    } else {
        path.to_string()
    }
}

pub fn diagnose() -> String {
    let mut out = String::new();
    unsafe {
        let guid = GUID_DEVINTERFACE_HID;
        let info = match SetupDiGetClassDevsW(
            Some(&guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) {
            Ok(value) => value,
            Err(error) => return format!("SetupDiGetClassDevsW failed: {error}\n"),
        };

        let mut index = 0u32;
        loop {
            let mut interface = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(info, None, &guid, index, &mut interface).is_err() {
                break;
            }
            index += 1;

            let mut required = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                info,
                &interface,
                None,
                0,
                Some(&mut required),
                None,
            );
            if required == 0 {
                continue;
            }
            let mut buffer = vec![0u8; required as usize];
            let detail = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                info,
                &interface,
                Some(detail),
                required,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path = wide_to_string((*detail).DevicePath.as_ptr());
            let short = short_name(&path);
            match open_handle(PCWSTR((*detail).DevicePath.as_ptr())) {
                None => out.push_str(&format!("{short}  open failed\n")),
                Some(handle) => {
                    let mut attributes = HIDD_ATTRIBUTES {
                        Size: size_of::<HIDD_ATTRIBUTES>() as u32,
                        ..Default::default()
                    };
                    let got = HidD_GetAttributes(handle, &mut attributes);
                    let mut preparsed = PHIDP_PREPARSED_DATA::default();
                    let mut usage_page = 0u16;
                    let mut usage = 0u16;
                    let mut in_len = 0u16;
                    let mut out_len = 0u16;
                    let mut caps_ok = false;
                    if HidD_GetPreparsedData(handle, &mut preparsed) {
                        let mut caps = HIDP_CAPS::default();
                        let status = HidP_GetCaps(preparsed, &mut caps);
                        if status.0 == HIDP_STATUS_SUCCESS {
                            usage_page = caps.UsagePage;
                            usage = caps.Usage;
                            in_len = caps.InputReportByteLength;
                            out_len = caps.OutputReportByteLength;
                            caps_ok = true;
                        }
                        let _ = HidD_FreePreparsedData(preparsed);
                    }
                    out.push_str(&format!(
                        "{short}  attrs={got} vid={:04X} pid={:04X} caps={caps_ok} page={usage_page:04X} usage={usage:04X} in={in_len} out={out_len}\n",
                        attributes.VendorID, attributes.ProductID
                    ));
                    let _ = CloseHandle(handle);
                }
            }
        }

        let _ = SetupDiDestroyDeviceInfoList(info);
    }
    out
}

unsafe fn open_handle(path: PCWSTR) -> Option<HANDLE> {
    CreateFileW(
        path,
        GENERIC_READ.0 | GENERIC_WRITE.0,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        None,
        OPEN_EXISTING,
        FILE_FLAGS_AND_ATTRIBUTES(0),
        None,
    )
    .ok()
}

pub fn open() -> Option<Device> {
    unsafe {
        let guid = GUID_DEVINTERFACE_HID;
        let info = SetupDiGetClassDevsW(
            Some(&guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;

        let mut found = None;
        let mut index = 0u32;
        loop {
            let mut interface = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(info, None, &guid, index, &mut interface).is_err() {
                break;
            }
            index += 1;
            if let Some(device) = open_interface(info, &interface) {
                found = Some(device);
                break;
            }
        }

        let _ = SetupDiDestroyDeviceInfoList(info);
        found
    }
}

unsafe fn open_interface(info: HDEVINFO, interface: &SP_DEVICE_INTERFACE_DATA) -> Option<Device> {
    let mut required = 0u32;
    let _ = SetupDiGetDeviceInterfaceDetailW(info, interface, None, 0, Some(&mut required), None);
    if required == 0 {
        return None;
    }

    let mut buffer = vec![0u8; required as usize];
    let detail = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
    (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
    if SetupDiGetDeviceInterfaceDetailW(info, interface, Some(detail), required, None, None)
        .is_err()
    {
        return None;
    }

    open_path(PCWSTR((*detail).DevicePath.as_ptr()))
}

unsafe fn open_path(path: PCWSTR) -> Option<Device> {
    let handle = open_handle(path)?;

    let mut attributes = HIDD_ATTRIBUTES {
        Size: size_of::<HIDD_ATTRIBUTES>() as u32,
        ..Default::default()
    };
    if !HidD_GetAttributes(handle, &mut attributes)
        || attributes.VendorID != VENDOR_ID
        || attributes.ProductID != PRODUCT_ID
    {
        let _ = CloseHandle(handle);
        return None;
    }

    let mut preparsed = PHIDP_PREPARSED_DATA::default();
    if !HidD_GetPreparsedData(handle, &mut preparsed) {
        let _ = CloseHandle(handle);
        return None;
    }
    let mut caps = HIDP_CAPS::default();
    let status = HidP_GetCaps(preparsed, &mut caps);
    let _ = HidD_FreePreparsedData(preparsed);
    if status.0 != HIDP_STATUS_SUCCESS {
        let _ = CloseHandle(handle);
        return None;
    }

    if caps.UsagePage != CONFIG_USAGE_PAGE
        || caps.Usage != CONFIG_USAGE
        || caps.InputReportByteLength != REPORT_SIZE as u16
        || caps.OutputReportByteLength != REPORT_SIZE as u16
    {
        let _ = CloseHandle(handle);
        return None;
    }

    Some(Device { handle })
}
