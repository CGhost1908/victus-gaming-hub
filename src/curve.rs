//! Custom fan curve. Levels are in hundreds of RPM, temperatures in Celsius.

pub const TEMPERATURES: [u32; 5] = [50, 60, 70, 80, 90];
pub const LEVEL_MIN: u8 = 18;
/// The GPU slows itself down here, so the fans run at full speed.
const GPU_LIMIT: u32 = 87;
/// The same for the CPU, which works at up to 100. From the end of the curve
/// on the speed climbs to the maximum instead of jumping there.
const CPU_LIMIT: u32 = 96;
/// Without a CPU temperature (PawnIO missing) a busy CPU is treated as at
/// least this warm; callers pass a load of 0 when they have the real value.
const BUSY_CPU_LOAD: u32 = 60;
const BUSY_CPU_TEMP: u32 = 80;

/// The latest temperatures in Celsius; `None` for a sensor that did not answer.
#[derive(Clone, Copy, Default, Debug)]
pub struct Temps {
    pub cpu: Option<u32>,
    pub gpu: Option<u32>,
    pub chassis: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Curve {
    pub levels: [u8; 5],
}

impl Default for Curve {
    fn default() -> Self {
        Curve {
            levels: [20, 26, 35, 45, 55],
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
        let temp = if cpu_load >= BUSY_CPU_LOAD {
            temp.max(BUSY_CPU_TEMP)
        } else {
            temp
        };
        let level = self.interpolate(temp).min(max);
        let end = TEMPERATURES[TEMPERATURES.len() - 1];
        let beyond = temp.clamp(end, CPU_LIMIT) - end;
        level + (u32::from(max - level) * beyond / (CPU_LIMIT - end)) as u8
    }
}

/// What the app's automatic fans follow. The CPU of a Victus 16 idles at about
/// 73 in Performance mode, where the fans should stay quiet; the GPU slows
/// itself down at about 87, so it gets air earlier.
const AUTO_CPU: Curve = Curve {
    levels: [20, 25, 31, 42, 50],
};
const AUTO_GPU: Curve = Curve {
    levels: [20, 25, 38, 50, 55],
};

/// Levels for automatic fans: both as fast as the needier chip asks.
pub fn auto_levels(temps: Temps, cpu_load: u32, max: u8) -> Option<[u8; 2]> {
    let levels = fan_levels(AUTO_CPU, Some(AUTO_GPU), temps, cpu_load, max)?;
    // A silent chip is judged by the other one's temperature and says nothing.
    let known = [temps.cpu.or(temps.chassis), temps.gpu];
    let level = (0..2).filter(|&i| known[i].is_some()).map(|i| levels[i]);
    Some([level.max()?; 2])
}

/// Levels for the CPU and the GPU fan; `None` without any temperature. Without
/// `gpu_curve` both follow `curve` at the hottest chip, with it each fan
/// follows its own chip. One set of heat pipes cools both chips, so when either
/// overheats both fans run at full speed.
pub fn fan_levels(
    curve: Curve,
    gpu_curve: Option<Curve>,
    temps: Temps,
    cpu_load: u32,
    max: u8,
) -> Option<[u8; 2]> {
    // The load only stands in for a CPU temperature, and so does the chassis
    // sensor, which is slow and often far too high.
    let load = if temps.cpu.is_some() { 0 } else { cpu_load };
    let cpu = temps.cpu.or(temps.chassis);
    let hottest = cpu.into_iter().chain(temps.gpu).max()?;
    let too_hot =
        temps.gpu.is_some_and(|gpu| gpu >= GPU_LIMIT) || cpu.is_some_and(|cpu| cpu >= CPU_LIMIT);
    match gpu_curve {
        _ if too_hot => Some([max; 2]),
        Some(gpu_curve) => Some([
            curve.level(cpu.unwrap_or(hottest), load, max),
            gpu_curve.level(temps.gpu.unwrap_or(hottest), 0, max),
        ]),
        None => Some([curve.level(hottest, load, max); 2]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_between_points_and_clamps_the_ends() {
        let curve = Curve::default();
        assert_eq!(curve.level(30, 0, 55), 20);
        assert_eq!(curve.level(65, 0, 55), 30);
        assert_eq!(curve.level(80, 0, 55), 45);
    }

    #[test]
    fn overheating_uses_the_maximum() {
        let soft = Curve {
            levels: [18, 23, 28, 34, 45],
        };
        assert_eq!(soft.level(90, 0, 57), 45);
        assert_eq!(soft.level(93, 0, 57), 51);
        assert_eq!(soft.level(96, 0, 57), 57);
        assert_eq!(soft.level(120, 0, 57), 57);
    }

    #[test]
    fn busy_cpu_raises_the_floor() {
        assert_eq!(Curve::default().level(45, 90, 55), 45);
    }

    fn temps(cpu: u32, gpu: u32) -> Temps {
        Temps {
            cpu: Some(cpu),
            gpu: Some(gpu),
            chassis: Some(95),
        }
    }

    const FLAT: Curve = Curve { levels: [22; 5] };

    #[test]
    fn one_curve_follows_the_hottest_chip() {
        let curve = Curve::default();
        let levels = |cpu, gpu| fan_levels(curve, None, temps(cpu, gpu), 90, 55);
        assert_eq!(levels(80, 50), Some([45, 45]));
        assert_eq!(levels(50, 80), Some([45, 45]));
    }

    #[test]
    fn with_two_curves_each_fan_follows_its_own_chip() {
        let curve = Curve::default();
        let levels = |cpu, gpu| fan_levels(curve, Some(FLAT), temps(cpu, gpu), 0, 55);
        assert_eq!(levels(80, 50), Some([45, 22]));
        assert_eq!(levels(50, 80), Some([20, 22]));
    }

    #[test]
    fn either_chip_overheating_puts_both_fans_at_the_maximum() {
        for hot in [temps(96, 50), temps(50, 87)] {
            assert_eq!(fan_levels(FLAT, Some(FLAT), hot, 0, 55), Some([55, 55]));
        }
    }

    #[test]
    fn automatic_fans_are_quiet_at_rest_and_strong_in_a_game() {
        let level = |cpu, gpu| auto_levels(temps(cpu, gpu), 0, 58).unwrap()[0];
        assert!(level(73, 66) <= 34);
        assert!(level(75, 72) >= 40);
        assert!(level(82, 60) > level(75, 60));
        assert!(level(83, 66) <= 48);
        assert_eq!(level(96, 60), 58);
        assert_eq!(level(60, 87), 58);
    }

    #[test]
    fn automatic_fans_use_the_chips_they_can_read() {
        let one = |cpu, gpu| {
            let temps = Temps {
                cpu,
                gpu,
                chassis: None,
            };
            auto_levels(temps, 0, 58)
        };
        assert_eq!(one(Some(70), None), Some([31, 31]));
        assert_eq!(one(None, Some(70)), Some([38, 38]));
        assert_eq!(one(None, None), None);
    }

    #[test]
    fn missing_sensors_are_made_up_for() {
        let curve = Curve::default();
        let levels = |temps, load| fan_levels(curve, Some(curve), temps, load, 55);
        assert_eq!(levels(Temps::default(), 0), None);
        let no_gpu = Temps {
            gpu: None,
            ..temps(70, 0)
        };
        assert_eq!(levels(no_gpu, 0), Some([35, 35]));
        let no_cpu = Temps {
            cpu: None,
            gpu: Some(50),
            chassis: Some(50),
        };
        assert_eq!(levels(no_cpu, 90), Some([45, 20]));
    }

    #[test]
    fn moving_a_point_keeps_the_curve_rising() {
        let curve = Curve {
            levels: [18, 23, 28, 34, 45],
        };
        assert_eq!(curve.with_point(1, 40, 55).levels, [18, 40, 40, 40, 45]);
        assert_eq!(curve.with_point(3, 20, 55).levels, [18, 20, 20, 20, 45]);
        assert_eq!(curve.with_point(0, 0, 55).levels[0], LEVEL_MIN);
    }
}
