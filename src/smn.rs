//! Decoding of the AMD Ryzen (family 17h to 1Ah) temperature register, read
//! over the system management network through PawnIO. The formula is the one
//! Linux's `k10temp` and LibreHardwareMonitor use.

/// THM_TCON_CUR_TMP: the temperature the fan control goes by (Tctl).
pub const CUR_TEMP: u32 = 0x0005_9800;

/// Either of these says the reading starts at -49 degrees.
const RANGE_SEL: u32 = 0x8_0000;
const TJ_SEL: u32 = 0x3_0000;

/// Temperature in Celsius. None for a value no working processor reports, so
/// that the chassis sensor is used instead.
pub fn temperature(register: u64) -> Option<u32> {
    let register = register as u32;
    let shifted = register & RANGE_SEL != 0 || register & TJ_SEL == TJ_SEL;
    // Bits 31 to 21, in eighths of a degree.
    let degrees = (register >> 21) as f32 * 0.125 - if shifted { 49.0 } else { 0.0 };
    (degrees > 0.0 && degrees <= 125.0).then(|| degrees.round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A register holding `degrees` as the processor counts them.
    fn register(degrees: f32, flags: u32) -> u64 {
        u64::from(((degrees * 8.0) as u32) << 21 | flags)
    }

    #[test]
    fn reads_eighths_of_a_degree() {
        assert_eq!(temperature(register(45.0, 0)), Some(45));
        assert_eq!(temperature(register(61.625, 0)), Some(62));
    }

    #[test]
    fn takes_49_off_when_the_range_bit_is_set() {
        assert_eq!(temperature(register(94.0, RANGE_SEL)), Some(45));
    }

    #[test]
    fn takes_49_off_only_when_both_tj_bits_are_set() {
        assert_eq!(temperature(register(94.0, TJ_SEL)), Some(45));
        assert_eq!(temperature(register(94.0, 0x1_0000)), Some(94));
    }

    #[test]
    fn refuses_values_no_processor_reports() {
        assert_eq!(temperature(0), None);
        assert_eq!(temperature(register(40.0, RANGE_SEL)), None);
        assert_eq!(temperature(u64::from(u32::MAX)), None);
    }
}
