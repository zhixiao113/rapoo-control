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

pub fn battery_packet() -> [u8; REPORT_SIZE] {
    let mut packet = [0u8; REPORT_SIZE];
    packet[0] = REPORT_ID;
    packet[1] = GROUP;
    packet[2] = CMD_BATTERY;
    packet
}

/// Battery percentage starts at index 2: status, echoed length, then value.
pub fn battery_percent(reply: &[u8; REPORT_SIZE]) -> u8 {
    reply[2]
}

pub fn payload(reply: &[u8; REPORT_SIZE]) -> &[u8] {
    // Config replies echo status at 0 and a 3-byte header, data starts at 4.
    &reply[4..]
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
        assert_eq!(battery_percent(&reply), 80);
        assert_eq!(payload(&reply)[0], 29);
    }
    #[test]
    fn polling_and_dpi_roundtrip() {
        for rate in [125, 250, 500, 1000] {
            assert_eq!(polling_rate(polling_code(rate).unwrap()), rate);
        }
        assert_eq!(device_to_dpi(dpi_to_device(2450)), 2450);
    }
}
