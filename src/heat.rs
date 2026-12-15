//! When the automatic fans need help: full speed on a hot machine, with a gap
//! before handing back so that they do not flap.

/// The latest temperatures in Celsius; `None` for a sensor that did not answer.
#[derive(Clone, Copy, Default, Debug)]
pub struct Temps {
    pub cpu: Option<u32>,
    pub gpu: Option<u32>,
    pub chassis: Option<u32>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct HeatGuard {
    /// Hot samples in a row, so that a short spike does not start the fans.
    hot_samples: u8,
    /// The fans should be at full speed.
    pub active: bool,
}

/// CPU, GPU, chassis. The GPU slows itself down at about 87.
const HOT: [u32; 3] = [95, 85, 85];
const COOL: [u32; 3] = [80, 72, 70];
const HOT_SAMPLES: u8 = 2;

impl HeatGuard {
    pub fn next(self, temps: Temps) -> HeatGuard {
        // The chassis sensor is slow and reads high long after the chips have
        // cooled, so it only stands in for a missing CPU sensor.
        let chassis = temps.chassis.filter(|_| temps.cpu.is_none());
        let all = [temps.cpu, temps.gpu, chassis];
        let hot = all
            .iter()
            .zip(HOT)
            .any(|(t, limit)| t.is_some_and(|t| t >= limit));
        // Without any reading there is no telling, so nothing counts as cool.
        let cool = all.iter().any(Option::is_some)
            && all
                .iter()
                .zip(COOL)
                .all(|(t, limit)| t.is_none_or(|t| t <= limit));
        let hot_samples = if hot {
            (self.hot_samples + 1).min(HOT_SAMPLES)
        } else {
            0
        };
        let active = if self.active {
            !cool
        } else {
            hot_samples == HOT_SAMPLES
        };
        HeatGuard {
            hot_samples,
            active,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temps(cpu: u32, gpu: u32, chassis: u32) -> Temps {
        Temps {
            cpu: Some(cpu),
            gpu: Some(gpu),
            chassis: Some(chassis),
        }
    }

    fn after(samples: &[Temps]) -> HeatGuard {
        samples
            .iter()
            .fold(HeatGuard::default(), |guard, &sample| guard.next(sample))
    }

    #[test]
    fn starts_only_when_heat_lasts() {
        let hot = temps(70, 86, 50);
        assert!(!after(&[hot]).active);
        assert!(after(&[hot, hot]).active);
        assert!(!after(&[hot, temps(70, 70, 50), hot]).active);
    }

    #[test]
    fn any_hot_sensor_is_enough() {
        for hot in [temps(95, 50, 40), temps(50, 85, 40)] {
            assert!(after(&[hot, hot]).active, "{hot:?}");
        }
    }

    #[test]
    fn the_chassis_sensor_counts_only_without_a_cpu_sensor() {
        let slow = temps(60, 60, 101);
        assert!(!after(&[slow, slow]).active);
        let blind = Temps { cpu: None, ..slow };
        assert!(after(&[blind, blind]).active);
    }

    #[test]
    fn stays_on_until_everything_has_cooled() {
        let hot = temps(96, 70, 50);
        assert!(after(&[hot, hot, temps(85, 60, 50)]).active);
        assert!(after(&[hot, hot, temps(70, 75, 50)]).active);
        assert!(!after(&[hot, hot, temps(80, 72, 70)]).active);
    }

    #[test]
    fn no_reading_never_slows_the_fans() {
        let hot = temps(96, 70, 50);
        assert!(after(&[hot, hot, Temps::default()]).active);
        assert!(!after(&[Temps::default(), Temps::default()]).active);
    }
}
