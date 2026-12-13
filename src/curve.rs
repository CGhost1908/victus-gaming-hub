//! Custom fan curve. Levels are in hundreds of RPM, temperatures in Celsius.

pub const TEMPERATURES: [u32; 5] = [50, 60, 70, 80, 90];
pub const LEVEL_MIN: u8 = 18;
const EMERGENCY_TEMP: u32 = 87;
/// Without a CPU temperature (PawnIO missing) a busy CPU is treated as at
/// least this warm; callers pass a load of 0 when they have the real value.
const BUSY_CPU_LOAD: u32 = 60;
const BUSY_CPU_TEMP: u32 = 80;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Curve {
    pub levels: [u8; 5],
}

impl Default for Curve {
    fn default() -> Self {
        Curve {
            levels: [18, 23, 28, 34, 45],
        }
    }
}

impl Curve {
    /// New curve with one point moved; neighbours follow so it never falls.
    pub fn with_point(self, index: usize, level: u8, max: u8) -> Curve {
        let level = level.clamp(LEVEL_MIN, max.max(LEVEL_MIN));
        let levels = std::array::from_fn(|i| match i.cmp(&index) {
            std::cmp::Ordering::Less => self.levels[i].min(level),
            std::cmp::Ordering::Equal => level,
            std::cmp::Ordering::Greater => self.levels[i].max(level),
        });
        Curve { levels }
    }

    fn interpolate(self, temp: u32) -> u8 {
        let last = TEMPERATURES.len() - 1;
        if temp <= TEMPERATURES[0] {
            return self.levels[0];
        }
        if temp >= TEMPERATURES[last] {
            return self.levels[last];
        }
        let upper = TEMPERATURES.iter().position(|&t| t >= temp).unwrap_or(last);
        let (t0, t1) = (TEMPERATURES[upper - 1], TEMPERATURES[upper]);
        let (l0, l1) = (
            i32::from(self.levels[upper - 1]),
            i32::from(self.levels[upper]),
        );
        (l0 + (l1 - l0) * (temp - t0) as i32 / (t1 - t0) as i32) as u8
    }

    /// Level to send for the current readings.
    pub fn level(self, temp: u32, cpu_load: u32, max: u8) -> u8 {
        if temp >= EMERGENCY_TEMP {
            return max;
        }
        let temp = if cpu_load >= BUSY_CPU_LOAD {
            temp.max(BUSY_CPU_TEMP)
        } else {
            temp
        };
        self.interpolate(temp).min(max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_between_points_and_clamps_the_ends() {
        let curve = Curve::default();
        assert_eq!(curve.level(30, 0, 55), 18);
        assert_eq!(curve.level(65, 0, 55), 25);
        assert_eq!(curve.level(80, 0, 55), 34);
    }

    #[test]
    fn overheating_uses_the_maximum() {
        assert_eq!(Curve::default().level(87, 0, 55), 55);
    }

    #[test]
    fn busy_cpu_raises_the_floor() {
        assert_eq!(Curve::default().level(45, 90, 55), 34);
    }

    #[test]
    fn moving_a_point_keeps_the_curve_rising() {
        let curve = Curve::default();
        assert_eq!(curve.with_point(1, 40, 55).levels, [18, 40, 40, 40, 45]);
        assert_eq!(curve.with_point(3, 20, 55).levels, [18, 20, 20, 20, 45]);
        assert_eq!(curve.with_point(0, 0, 55).levels[0], LEVEL_MIN);
    }
}
