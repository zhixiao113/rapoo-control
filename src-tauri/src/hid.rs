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
    HidD_SetOutputReport, HidP_GetCaps, GUID_DEVINTERFACE_HID, HIDD_ATTRIBUTES, HIDP_CAPS,
    PHIDP_PREPARSED_DATA,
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
const RESPONSE_POLLS: usize = 2;
const RESPONSE_POLL_MS: u64 = 20;

fn exchange_matching(
    mut send: impl FnMut() -> bool,
    mut receive: impl FnMut() -> Option<[u8; REPORT_SIZE]>,
    matches: impl Fn(&[u8; REPORT_SIZE]) -> bool,
    mut wait: impl FnMut(Duration),
) -> Option<[u8; REPORT_SIZE]> {
    for attempt in 0..RETRIES {
        if send() {
            // A busy/old report is polled again without resending the command.
            // Keep the old 40ms response budget. Use the 20ms cadence verified
            // on this receiver; 4ms polling produced unstable input reports.
            for _ in 0..RESPONSE_POLLS {
                wait(Duration::from_millis(RESPONSE_POLL_MS));
                if let Some(reply) = receive() {
                    if matches(&reply) {
                        return Some(reply);
                    }
                }
            }
        }
        wait(Duration::from_millis(40 * (attempt as u64 + 1)));
    }
    None
}
/// HidP_GetCaps returns HIDP_STATUS_SUCCESS (0x00110000), not STATUS_SUCCESS.
const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;

pub struct Device {
    handle: HANDLE,
    identity: String,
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
    pub(crate) fn identity(&self) -> &str {
        &self.identity
    }
    /// The HID input-report API may return a previous successful report after
    /// a new command is written. Let callers require a command-specific header
    /// before accepting it; stale/mismatched reports are retried like busy.
    pub fn transact_matching(
        &self,
        packet: &[u8; REPORT_SIZE],
        matches: impl Fn(&[u8; REPORT_SIZE]) -> bool,
    ) -> Option<[u8; REPORT_SIZE]> {
        exchange_matching(
            || self.send(packet),
            || self.receive().0,
            matches,
            std::thread::sleep,
        )
    }

    /// Dispatch one output report. A successful Windows transfer is not
    /// evidence that the destination received mouse input.
    pub(crate) fn send_output_once(&self, packet: &[u8; REPORT_SIZE]) -> bool {
        unsafe { HidD_SetOutputReport(self.handle, packet.as_ptr().cast(), REPORT_SIZE as u32) }
    }

    fn send(&self, packet: &[u8; REPORT_SIZE]) -> bool {
        unsafe {
            let mut written = 0u32;
            WriteFile(
                self.handle,
                Some(packet.as_slice()),
                Some(&mut written),
                None,
            )
            .is_ok()
                && written == REPORT_SIZE as u32
        }
    }
    fn receive(&self) -> (Option<[u8; REPORT_SIZE]>, u32) {
        unsafe {
            let mut reply = [0u8; REPORT_SIZE];
            reply[0] = 0xBA;
            let ok = HidD_GetInputReport(
                self.handle,
                reply.as_mut_ptr() as *mut c_void,
                REPORT_SIZE as u32,
            );
            (ok.then_some(reply), GetLastError().0)
        }
    }

    /// Raw diagnostic transaction: reports write/read status, last error and full buffer.
    #[cfg(debug_assertions)]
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
    enumerate(false)
}

pub(crate) fn open_single_for_handoff() -> Option<Device> {
    enumerate(true)
}

fn enumerate(require_single: bool) -> Option<Device> {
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
                if require_single && found.is_some() {
                    // More than one writable receiver on this PC; never choose by enumeration order.
                    found = None;
                    break;
                }
                found = Some(device);
                if !require_single {
                    break;
                }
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

    // Only the exact vendor configuration collection is reopened exclusively.
    // Never contend for another mouse collection or accept concurrent writers
    // from the vendor driver/a second client during a settings transaction.
    let _ = CloseHandle(handle);
    let handle = CreateFileW(
        path,
        GENERIC_READ.0 | GENERIC_WRITE.0,
        windows::Win32::Storage::FileSystem::FILE_SHARE_MODE(0),
        None,
        OPEN_EXISTING,
        FILE_FLAGS_AND_ATTRIBUTES(0),
        None,
    )
    .ok()?;
    Some(Device {
        handle,
        identity: wide_to_string(path.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn ready_reports_do_not_pay_a_fixed_forty_millisecond_delay() {
        let elapsed = Cell::new(Duration::ZERO);
        let mut reply = [0; REPORT_SIZE];
        reply[0] = 1;
        reply[1] = 1;
        reply[2] = 81;
        let result = exchange_matching(
            || true,
            || Some(reply),
            |r| crate::protocol::battery_percent(r).is_some(),
            |delay| elapsed.set(elapsed.get() + delay),
        );
        assert!(result.is_some());
        assert!(elapsed.get() <= Duration::from_millis(20));
    }
    #[test]
    fn stale_reports_are_polled_without_replaying_a_successful_write() {
        let sends = Cell::new(0);
        let reads = Cell::new(0);
        let elapsed = Cell::new(Duration::ZERO);
        let mut fresh = [0; REPORT_SIZE];
        fresh[..4].copy_from_slice(&[1, 24, 32, 0]);
        let result = exchange_matching(
            || {
                sends.set(sends.get() + 1);
                true
            },
            || {
                reads.set(reads.get() + 1);
                if reads.get() < 2 {
                    Some([0; REPORT_SIZE])
                } else {
                    Some(fresh)
                }
            },
            crate::protocol::device_info_reply,
            |delay| elapsed.set(elapsed.get() + delay),
        );
        assert_eq!(result, Some(fresh));
        assert_eq!(sends.get(), 1);
        assert!(elapsed.get() <= Duration::from_millis(40));
    }
    #[test]
    fn missing_or_wrong_command_responses_exhaust_a_bounded_retry_budget() {
        for reply in [None, Some([1; REPORT_SIZE])] {
            let sends = Cell::new(0);
            let elapsed = Cell::new(Duration::ZERO);
            assert!(exchange_matching(
                || {
                    sends.set(sends.get() + 1);
                    true
                },
                || reply,
                crate::protocol::device_info_reply,
                |delay| elapsed.set(elapsed.get() + delay)
            )
            .is_none());
            assert_eq!(sends.get(), 6);
            assert!(elapsed.get() <= Duration::from_millis(1080));
        }
    }
}
