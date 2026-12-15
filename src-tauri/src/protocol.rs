pub const REPORT_SIZE: usize = 32;

const REPORT_ID: u8 = 0xBA;
const GROUP: u8 = 0xA5;
const CMD_READ: u8 = 0xA4;
const CMD_WRITE: u8 = 0xA5;
const CMD_BATTERY: u8 = 0xAA;

pub const ADDR_KEYS: u32 = 0x600;
pub const ADDR_DPI_TABLE: u32 = 0x638;
pub const ADDR_DPI_INDEX: u32 = 0x648;
pub const ADDR_POLLING: u32 = 0x630;

pub const DPI_LIMIT_MIN: u32 = 800;
pub const DPI_LIMIT_MAX: u32 = 4000;
pub const DPI_STEP: u32 = 50;

pub fn read_packet(len: u8, address: u32) -> [u8; REPORT_SIZE] {
    assert!(matches!(len, 8 | 16 | 24), "read length must be 8/16/24");
    let mut packet = [0u8; REPORT_SIZE];
    packet[0] = REPORT_ID;
    packet[1] = GROUP;
    packet[2] = CMD_READ;
    packet[3] = len;
    packet[4..8].copy_from_slice(&address.to_le_bytes());
    packet
}

pub fn write_packet(address: u32, data: &[u8]) -> [u8; REPORT_SIZE] {
    assert!(!data.is_empty() && data.len() <= 24, "invalid write length");
    let mut packet = [0u8; REPORT_SIZE];
    packet[0] = REPORT_ID;
    packet[1] = GROUP;
    packet[2] = CMD_WRITE;
    packet[3] = data.len() as u8;
    packet[4..8].copy_from_slice(&address.to_le_bytes());
    packet[8..8 + data.len()].copy_from_slice(data);
    packet
}

pub fn init_packet() -> [u8; REPORT_SIZE] {
    let mut packet = [0u8; REPORT_SIZE];
    packet[0] = REPORT_ID;
    packet[1] = 0xB0;
    packet
}

pub fn device_info_packet() -> [u8; REPORT_SIZE] {
    let mut packet = [0u8; REPORT_SIZE];
    packet[0] = REPORT_ID;
    packet[1] = 0xA3;
    packet[2] = 0xA4;
    packet[3] = 0x18;
    packet[4] = 0x20;
    packet
}

/// MT760 vendor collection; based on the publicly reproduced Windows/Linux
/// handoff: https://phreer.github.io/2024/08/11/mouse-switcher-rapoo.html
/// No broadcast, unpair, or release command is accepted here.
pub fn receiver_channel_packet(channel: u8) -> Option<[u8; REPORT_SIZE]> {
    if !(1..=4).contains(&channel) {
        return None;
    }
    let mut packet = [0u8; REPORT_SIZE];
    packet[..3].copy_from_slice(&[REPORT_ID, GROUP, 0xAE]);
    packet[7] = channel;
    Some(packet)
}

pub fn battery_packet() -> [u8; REPORT_SIZE] {
    let mut packet = [0u8; REPORT_SIZE];
    packet[0] = REPORT_ID;
    packet[1] = GROUP;
    packet[2] = CMD_BATTERY;
    packet
}

/// Battery response is status=1, echoed length=1, then percentage. Reject a
/// valid response to a previous command instead of treating its payload as %.
pub fn battery_percent(reply: &[u8; REPORT_SIZE]) -> Option<u8> {
    (reply[0] == 1 && reply[1] == 1 && reply[2] <= 100).then_some(reply[2])
}

pub fn payload(reply: &[u8; REPORT_SIZE]) -> &[u8] {
    // Config replies echo status at 0 and a 3-byte header, data starts at 4.
    &reply[4..]
}

pub fn device_info_reply(reply: &[u8; REPORT_SIZE]) -> bool {
    reply[..4] == [1, 24, 32, 0]
}

pub fn configuration_reply(reply: &[u8; REPORT_SIZE]) -> bool {
    reply[..4] == [1, 0, 0, 0]
}

/// The current DPI index is payload byte 0 of the index read block.
/// Subsequent bytes are separate device state, not the high bits of an index.
pub fn dpi_index(data: &[u8]) -> Option<u32> {
    if data.len() != 8 {
        return None;
    }
    (data[0] < 7).then_some(u32::from(data[0]))
}

pub fn dpi_state(data: &[u8]) -> Option<(Vec<u8>, u32)> {
    if data.len() != 24 {
        return None;
    }
    let offset = (ADDR_DPI_INDEX - ADDR_DPI_TABLE) as usize;
    Some((data[..offset].to_vec(), dpi_index(&data[offset..])?))
}

/// Configuration reports do not echo their address. Interleave each requested
/// read with a distinct device-info response, then require two equal payloads.
/// Never treat two success statuses for different commands as confirmation.
pub fn stable_read(
    address: u32,
    len: u8,
    mut exchange: impl FnMut(&[u8; REPORT_SIZE], bool) -> Option<[u8; REPORT_SIZE]>,
) -> Option<Vec<u8>> {
    let mut previous = None;
    for _ in 0..4 {
        let marker = exchange(&device_info_packet(), true)?;
        if !device_info_reply(&marker) {
            return None;
        }
        let report = exchange(&read_packet(len, address), false)?;
        if !configuration_reply(&report) {
            return None;
        }
        let current = payload(&report)[..usize::from(len)].to_vec();
        if previous.as_ref() == Some(&current) {
            return Some(current);
        }
        previous = Some(current);
    }
    None
}

pub fn polling_code(rate: u32) -> Option<u8> {
    match rate {
        1000 => Some(0x01),
        500 => Some(0x02),
        250 => Some(0x04),
        125 => Some(0x08),
        _ => None,
    }
}

pub fn polling_rate(code: u8) -> u32 {
    match code & 0x0F {
        0x01 => 1000,
        0x02 => 500,
        0x04 => 250,
        0x08 => 125,
        _ => 0,
    }
}

/// Device stores DPI as value / 50.
pub fn dpi_to_device(dpi: u32) -> u16 {
    (dpi / DPI_STEP) as u16
}

pub fn device_to_dpi(raw: u16) -> u32 {
    raw as u32 * DPI_STEP
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_encoding_matches_capture() {
        assert_eq!(
            &read_packet(24, ADDR_KEYS)[..8],
            &[0xba, 0xa5, 0xa4, 24, 0, 6, 0, 0]
        );
        assert_eq!(
            &write_packet(0x614, &[1, 0, 29, 0])[..12],
            &[0xba, 0xa5, 0xa5, 4, 0x14, 6, 0, 0, 1, 0, 29, 0]
        );
        let mut reply = [0; 32];
        reply[0] = 1;
        reply[1] = 1;
        reply[2] = 80;
        reply[4] = 29;
        assert_eq!(battery_percent(&reply), Some(80));
        assert_eq!(payload(&reply)[0], 29);
        reply[1] = 0;
        assert_eq!(battery_percent(&reply), None);
        reply[1] = 1;
        reply[2] = 101;
        assert_eq!(battery_percent(&reply), None);
    }
    #[test]
    fn configuration_reads_use_distinct_markers_and_require_stable_payloads() {
        let mut calls = 0;
        let result = stable_read(ADDR_DPI_INDEX, 8, |packet, marker| {
            calls += 1;
            if marker {
                assert_eq!(*packet, device_info_packet());
                let mut reply = [0; REPORT_SIZE];
                reply[..4].copy_from_slice(&[1, 24, 32, 0]);
                Some(reply)
            } else {
                assert_eq!(*packet, read_packet(8, ADDR_DPI_INDEX));
                let mut reply = [0; REPORT_SIZE];
                reply[0] = 1;
                reply[4] = if calls == 2 { 99 } else { 2 };
                Some(reply)
            }
        })
        .unwrap();
        assert_eq!(result[0], 2);
        assert_eq!(calls, 6);
        assert!(stable_read(ADDR_DPI_INDEX, 8, |_, _| Some([1; REPORT_SIZE])).is_none());
    }
    #[test]
    fn unstable_configuration_is_rejected_instead_of_used_as_a_write_baseline() {
        let mut value = 0;
        assert!(stable_read(ADDR_KEYS, 24, |_, marker| {
            let mut reply = [0; REPORT_SIZE];
            reply[0] = 1;
            if marker {
                reply[1] = 24;
                reply[2] = 32;
            } else {
                value += 1;
                reply[4] = value;
            }
            Some(reply)
        })
        .is_none());
    }
    #[test]
    fn configuration_reads_reject_other_successful_commands_and_missing_markers() {
        let mut configuration_requests = 0;
        assert!(stable_read(ADDR_KEYS, 24, |_, marker| {
            if !marker {
                configuration_requests += 1;
            }
            let mut reply = [0; REPORT_SIZE];
            reply[0] = 1;
            Some(reply) // A stale configuration response cannot satisfy the marker.
        })
        .is_none());
        assert_eq!(configuration_requests, 0);
        for header in [[1, 1, 81, 0], [1, 24, 32, 0], [2, 0, 0, 0]] {
            assert!(stable_read(ADDR_DPI_INDEX, 8, |_, marker| {
                let mut reply = [0; REPORT_SIZE];
                reply[..4].copy_from_slice(if marker { &[1, 24, 32, 0] } else { &header });
                Some(reply)
            })
            .is_none());
        }
    }
    #[test]
    fn dpi_index_uses_vendor_byte_field_and_preserves_neighboring_state() {
        let observed = [3, 0, 2, 3, 16, 0, 20, 0];
        assert_eq!(dpi_index(&observed), Some(3));
        assert_eq!(dpi_index(&[5, 0, 0, 0, 0, 0, 0, 0]), Some(5));
        assert_eq!(dpi_index(&[7, 0, 0, 0, 0, 0, 0, 0]), None);
        assert_eq!(dpi_index(&[]), None);
        assert_eq!(dpi_index(&[3]), None);
    }
    #[test]
    fn receiver_handoff_only_encodes_explicit_supported_channels() {
        for channel in 1..=4 {
            let actual = receiver_channel_packet(channel).unwrap();
            let mut expected = [0; 32];
            expected[..8].copy_from_slice(&[0xba, 0xa5, 0xae, 0, 0, 0, 0, channel]);
            assert_eq!(actual, expected);
        }
        for invalid in [0, 5, u8::MAX] {
            assert!(receiver_channel_packet(invalid).is_none());
        }
    }

    #[test]
    fn combined_dpi_read_includes_index_without_a_second_device_command() {
        let mut data = [0; 24];
        data[..2].copy_from_slice(&16u16.to_le_bytes());
        data[14..16].copy_from_slice(&[6, 0]);
        data[16..].copy_from_slice(&[3, 0, 2, 3, 16, 0, 20, 0]);
        let (table, index) = dpi_state(&data).unwrap();
        assert_eq!(table, data[..16]);
        assert_eq!(index, 3);
        data[16] = 7;
        assert!(dpi_state(&data).is_none());
        assert!(dpi_state(&data[..16]).is_none());
    }
    #[test]
    fn polling_and_dpi_roundtrip() {
        for rate in [125, 250, 500, 1000] {
            assert_eq!(polling_rate(polling_code(rate).unwrap()), rate);
        }
        assert_eq!(device_to_dpi(dpi_to_device(2450)), 2450);
    }
}
