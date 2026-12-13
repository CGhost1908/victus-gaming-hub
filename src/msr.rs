//! Decoding of Intel model-specific registers read through PawnIO.

pub const TEMPERATURE_TARGET: u32 = 0x1A2;
pub const THERM_STATUS: u32 = 0x19C;
pub const PACKAGE_THERM_STATUS: u32 = 0x1B1;
pub const PERF_STATUS: u32 = 0x198;
pub const RAPL_POWER_UNIT: u32 = 0x606;
pub const PACKAGE_ENERGY: u32 = 0x611;

/// TjMax in Celsius; 100 if the register holds nothing usable.
pub fn tj_max(temperature_target: u64) -> u32 {
    match ((temperature_target >> 16) & 0xFF) as u32 {
        0 => 100,
        value => value,
    }
}

/// Temperature from a (package) thermal status register, if its reading is valid.
pub fn temperature(tj_max: u32, status: u64) -> Option<u32> {
    let valid = status & (1 << 31) != 0;
    let below_tj_max = ((status >> 16) & 0x7F) as u32;
    valid.then(|| tj_max.saturating_sub(below_tj_max))
}

/// Current core clock in MHz.
pub fn clock_mhz(perf_status: u64) -> u32 {
    ((perf_status >> 8) & 0xFF) as u32 * 100
}

/// Joules per energy counter step.
pub fn energy_unit(power_unit: u64) -> f64 {
    0.5f64.powi(((power_unit >> 8) & 0x1F) as i32)
}

/// Average watts between two readings of the 32-bit energy counter.
pub fn watts(before: u64, after: u64, unit: f64, seconds: f64) -> Option<f64> {
    if seconds <= 0.0 {
        return None;
    }
    let steps = (after as u32).wrapping_sub(before as u32);
    Some(f64::from(steps) * unit / seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_values_read_on_this_laptop() {
        let tj = tj_max(0x8364_0000);
        assert_eq!(tj, 100);
        assert_eq!(temperature(tj, 0x881d_0a82), Some(71));
        assert_eq!(temperature(tj, 0x881f_2a82), Some(69));
        assert_eq!(clock_mhz(0x2115_0000_2600), 3800);
        assert_eq!(energy_unit(0xa0e03), 0.5f64.powi(14));
    }

    #[test]
    fn invalid_reading_is_ignored() {
        assert_eq!(temperature(100, 0x001d_0000), None);
        assert_eq!(tj_max(0), 100);
    }

    #[test]
    fn energy_counter_wraps() {
        let unit = 1.0;
        assert_eq!(watts(0xFFFF_FFF0, 0x10, unit, 1.0), Some(32.0));
        assert_eq!(watts(100, 160, unit, 2.0), Some(30.0));
        assert_eq!(watts(1, 2, unit, 0.0), None);
    }
}
