//! HP BIOS WMI byte layouts, checked against HP.Omen.Core.Model.Device
//! (PerformanceControlHelper) and the Linux `hp-wmi` driver (board 8BBE).

pub const CMD_GAMING: u32 = 0x20008;
pub const TYPE_SET_FAN_MODE: u32 = 0x1A;
pub const TYPE_GET_GPU: u32 = 0x21;
pub const TYPE_SET_GPU: u32 = 0x22;
pub const TYPE_GET_MAX_FAN: u32 = 0x26;
pub const TYPE_SET_MAX_FAN: u32 = 0x27;
pub const TYPE_DESIGN_DATA: u32 = 0x28;
pub const TYPE_GET_FAN_LEVEL: u32 = 0x2D;
pub const TYPE_SET_FAN_LEVEL: u32 = 0x2E;
pub const TYPE_FAN_COUNT: u32 = 0x10;
pub const TYPE_FAN_TABLE: u32 = 0x2F;
pub const TYPE_SENSOR: u32 = 0x23;
/// One fan's speed in RPM, on the older boards below.
pub const TYPE_FAN_SPEED: u32 = 0x11;

/// Victus 16-d and 16-e boards. Their BIOS has no fan levels: only max fan
/// on or off, and the speed is read per fan (see Linux `hp-wmi`).
const OLDER_BOARDS: [&str; 4] = ["88EE", "88F8", "8A25", "8A26"];

pub fn is_older_board(board: &str) -> bool {
    OLDER_BOARDS.contains(&board.trim().to_ascii_uppercase().as_str())
}

/// RPM from a `TYPE_FAN_SPEED` reply: bytes 2 and 3, high byte first.
pub fn fan_speed_rpm(data: &[u8]) -> Option<u32> {
    match data.get(2..4) {
        Some(&[high, low]) => Some(u32::from(u16::from_be_bytes([high, low]))),
        _ => None,
    }
}

pub const CMD_BIOS_READ: u32 = 0x1;
pub const CMD_BIOS_WRITE: u32 = 0x2;
pub const TYPE_GRAPHICS_MODE: u32 = 0x52;

pub const CMD_KEYBOARD: u32 = 0x20009;
pub const TYPE_GET_COLORS: u32 = 0x2;
pub const TYPE_SET_COLORS: u32 = 0x3;
pub const TYPE_GET_BACKLIGHT: u32 = 0x4;
pub const TYPE_SET_BACKLIGHT: u32 = 0x5;
pub const BACKLIGHT_ON: u8 = 0xE4;
pub const BACKLIGHT_OFF: u8 = 0x64;

/// Highest fan level (hundreds of RPM) ever sent, whatever the table says.
pub const FAN_LEVEL_CEILING: u8 = 58;

/// Highest CPU fan level in the BIOS table: `[fans, entries, (cpu, gpu, dB)...]`.
pub fn fan_table_max(table: &[u8]) -> Option<u8> {
    let entries = usize::from(*table.get(1)?);
    table
        .get(2..)?
        .as_chunks::<3>()
        .0
        .iter()
        .take(entries)
        .map(|entry| entry[0])
        .max()
        .filter(|&level| level > 0)
        .map(|level| level.min(FAN_LEVEL_CEILING))
}

pub const TYPE_ADAPTER: u32 = 0x0F;

/// Entries in the colour table. This laptop's keyboard is single-zone, so all
/// of them are written with the same colour.
pub const ZONES: usize = 4;
const ZONES_START: usize = 25;
const ZONES_END: usize = ZONES_START + ZONES * 3;

/// The four zone colours of the 128-byte colour table.
pub fn zone_colors(table: &[u8]) -> Option<[[u8; 3]; ZONES]> {
    let bytes = table.get(ZONES_START..ZONES_END)?;
    Some(std::array::from_fn(|zone| {
        [bytes[zone * 3], bytes[zone * 3 + 1], bytes[zone * 3 + 2]]
    }))
}

/// Copy of the colour table with new zone colours; everything else is kept.
pub fn with_zone_colors(table: &[u8], colors: [[u8; 3]; ZONES]) -> Option<Vec<u8>> {
    if table.len() < ZONES_END {
        return None;
    }
    let mut updated = table.to_vec();
    for (zone, rgb) in colors.iter().enumerate() {
        let at = ZONES_START + zone * 3;
        updated[at..at + 3].copy_from_slice(rgb);
    }
    Some(updated)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Eco,
    Balanced,
    Performance,
}

/// `policy` is byte 3 of the BIOS design data: 0 = legacy values, 1 = OMEN V1.
pub fn fan_mode_payload(mode: Mode, policy: u8) -> [u8; 4] {
    let value = match (policy, mode) {
        (1, Mode::Performance) => 0x31,
        (1, _) => 0x30,
        (_, Mode::Performance) => 0x01,
        (_, _) => 0x00,
    };
    [0xFF, value, 0, 0]
}

/// [custom TGP, PPAB, D-state, GPU slowdown temperature]. The temperature is
/// passed through from the current BIOS value so it is never changed.
pub fn gpu_payload(mode: Mode, slowdown_temp: u8) -> [u8; 4] {
    let (ctgp, ppab) = match mode {
        Mode::Eco => (0, 0),
        Mode::Balanced => (0, 1),
        Mode::Performance => (1, 1),
    };
    [ctgp, ppab, 1, slowdown_temp]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_older_boards() {
        assert!(is_older_board("8A25"));
        assert!(is_older_board(" 8a26 "));
        assert!(!is_older_board("8BBE"));
        assert!(!is_older_board(""));
    }

    #[test]
    fn reads_fan_speed_replies() {
        // A reply seen on board 8A25: 2013 RPM.
        assert_eq!(fan_speed_rpm(&[45, 0x3C, 0x07, 0xDD, 0, 0]), Some(2013));
        assert_eq!(fan_speed_rpm(&[45, 0x3C, 0x07]), None);
    }

    #[test]
    fn legacy_policy_uses_zero_and_one() {
        assert_eq!(fan_mode_payload(Mode::Eco, 0), [0xFF, 0, 0, 0]);
        assert_eq!(fan_mode_payload(Mode::Balanced, 0), [0xFF, 0, 0, 0]);
        assert_eq!(fan_mode_payload(Mode::Performance, 0), [0xFF, 1, 0, 0]);
    }

    #[test]
    fn v1_policy_uses_omen_values() {
        assert_eq!(fan_mode_payload(Mode::Balanced, 1), [0xFF, 0x30, 0, 0]);
        assert_eq!(fan_mode_payload(Mode::Performance, 1), [0xFF, 0x31, 0, 0]);
    }

    #[test]
    fn fan_table_max_reads_only_listed_entries() {
        assert_eq!(
            fan_table_max(&[2, 2, 0, 0, 15, 40, 43, 30, 99, 99, 99]),
            Some(40)
        );
        assert_eq!(
            fan_table_max(&[2, 1, 200, 200, 30]),
            Some(FAN_LEVEL_CEILING)
        );
        assert_eq!(fan_table_max(&[2]), None);
    }

    #[test]
    fn zone_colors_round_trip_and_keep_other_bytes() {
        let mut table = vec![7u8; 128];
        table[25..37].copy_from_slice(&[255, 255, 255, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
        let zones = zone_colors(&table).unwrap();
        assert_eq!(
            zones,
            [[255, 255, 255], [0, 255, 0], [0, 0, 255], [255, 255, 255]]
        );
        let updated = with_zone_colors(&table, [[1, 2, 3]; ZONES]).unwrap();
        assert_eq!(&updated[25..37], &[1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3]);
        assert_eq!((updated[24], updated[37], updated.len()), (7, 7, 128));
        assert_eq!(with_zone_colors(&[0; 10], [[0; 3]; ZONES]), None);
        assert_eq!(zone_colors(&[0; 10]), None);
    }

    #[test]
    fn gpu_payload_keeps_slowdown_temperature() {
        assert_eq!(gpu_payload(Mode::Eco, 87), [0, 0, 1, 87]);
        assert_eq!(gpu_payload(Mode::Balanced, 75), [0, 1, 1, 75]);
        assert_eq!(gpu_payload(Mode::Performance, 87), [1, 1, 1, 87]);
    }
}
