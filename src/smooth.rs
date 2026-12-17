//! Keeps the fans steady. A processor jumps by 10 to 20 degrees for a second
//! at a time, and fans that follow every jump are heard starting and stopping.

/// Largest change per sample, in hundreds of RPM, so the sound never jumps.
const STEP: u8 = 3;
/// Smaller differences than these are not worth a change.
const SLACK_UP: u8 = 3;
const SLACK_DOWN: u8 = 5;
/// Samples in a row that must ask for less before the fans slow down.
const CALM_SAMPLES: u8 = 7;
/// The first speed rests on a single reading, so it is checked again sooner.
const FIRST_CALM_SAMPLES: u8 = 3;

/// The last readings of one sensor.
#[derive(Clone, Copy, Debug)]
pub struct Recent<const N: usize> {
    values: [Option<u32>; N],
}

impl<const N: usize> Default for Recent<N> {
    fn default() -> Self {
        Recent { values: [None; N] }
    }
}

impl<const N: usize> Recent<N> {
    pub fn with(self, value: Option<u32>) -> Recent<N> {
        let mut values = self.values;
        values.rotate_right(1);
        values[0] = value;
        Recent { values }
    }

    /// The middle reading, which a short jump does not move; the lower of two,
    /// so a jump does not count while there are few. `None` when the sensor did
    /// not answer last time.
    pub fn median(self) -> Option<u32> {
        self.values[0]?;
        let mut known: Vec<u32> = self.values.into_iter().flatten().collect();
        known.sort_unstable();
        known.get((known.len() - 1) / 2).copied()
    }

    /// The average reading, `None` like the median.
    pub fn mean(self) -> Option<u32> {
        self.values[0]?;
        let known = self.values.into_iter().flatten();
        let count = known.clone().count() as u32;
        Some(known.sum::<u32>() / count)
    }
}

/// A processor's temperature without its jumps, and slow enough for a fan. It
/// swings by 10 degrees within seconds, which no fan speed can prevent.
#[derive(Clone, Copy, Default, Debug)]
pub struct Trend {
    readings: Recent<5>,
    medians: Recent<7>,
}

impl Trend {
    pub fn with(self, value: Option<u32>) -> Trend {
        let readings = self.readings.with(value);
        Trend {
            readings,
            medians: self.medians.with(readings.median()),
        }
    }

    pub fn value(self) -> Option<u32> {
        self.medians.mean()
    }
}

/// A fan speed without sudden changes. It moves in small steps, up as soon as
/// heat lasts and down once 20 seconds in a row need less.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Steady {
    /// Level to send now, in hundreds of RPM.
    pub level: u8,
    /// Where the level is heading.
    target: u8,
    /// Samples in a row that asked for clearly less.
    calm: u8,
    /// The most that any of those asked for.
    peak: u8,
}

impl Steady {
    fn hold(level: u8) -> Steady {
        Steady {
            level,
            target: level,
            calm: 0,
            peak: 0,
        }
    }

    /// Sets off from the speed the fans run at now towards `wanted`, which is a
    /// single reading and may have been a short jump.
    pub fn start(current: u8, wanted: u8) -> Steady {
        Steady {
            level: current,
            calm: CALM_SAMPLES - FIRST_CALM_SAMPLES,
            ..Steady::hold(wanted)
        }
        .glide()
    }

    /// State after a sample that asks for `wanted`.
    pub fn next(self, wanted: u8, max: u8) -> Steady {
        self.aim(wanted, max).glide()
    }

    fn aim(self, wanted: u8, max: u8) -> Steady {
        let aimed = |target| Steady {
            level: self.level,
            ..Steady::hold(target)
        };
        // Full speed is asked for when it matters, however small the gap.
        let rises = wanted >= self.target.saturating_add(SLACK_UP) || wanted >= max;
        if rises && wanted > self.target {
            return aimed(wanted);
        }
        if wanted.saturating_add(SLACK_DOWN) > self.target {
            return aimed(self.target);
        }
        let (calm, peak) = (self.calm + 1, self.peak.max(wanted));
        if calm < CALM_SAMPLES {
            return Steady { calm, peak, ..self };
        }
        // Careful at first, but with no second wait while much less is enough.
        Steady {
            calm: CALM_SAMPLES - 1,
            ..aimed(peak)
        }
    }

    fn glide(self) -> Steady {
        let lowest = self.level.saturating_sub(STEP);
        let highest = self.level.saturating_add(STEP);
        Steady {
            level: self.target.clamp(lowest, highest),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::{Curve, Temps, auto_levels, fan_levels};

    fn median(values: &[Option<u32>]) -> Option<u32> {
        values
            .iter()
            .fold(Recent::<5>::default(), |recent, &value| recent.with(value))
            .median()
    }

    #[test]
    fn short_jumps_do_not_count_but_lasting_heat_does() {
        assert_eq!(median(&[73, 73, 92, 73, 87].map(Some)), Some(73));
        assert_eq!(median(&[73, 73, 90, 91, 92].map(Some)), Some(90));
        assert_eq!(median(&[Some(80)]), Some(80));
        assert_eq!(median(&[Some(76), Some(92)]), Some(76));
    }

    #[test]
    fn a_silent_sensor_has_no_value() {
        assert_eq!(median(&[]), None);
        assert_eq!(median(&[Some(80), None]), None);
        assert_eq!(median(&[Some(80), None, Some(82)]), Some(80));
    }

    const MAX: u8 = 58;

    fn run(from: Steady, wanted: &[u8]) -> Vec<u8> {
        wanted
            .iter()
            .scan(from, |steady, &wanted| {
                *steady = steady.next(wanted, MAX);
                Some(steady.level)
            })
            .collect()
    }

    #[test]
    fn tiny_differences_change_nothing() {
        let levels = run(Steady::hold(35), &[37, 31, 35, 34].repeat(30));
        assert!(levels.iter().all(|&level| level == 35), "{levels:?}");
    }

    #[test]
    fn rises_at_once_but_never_jumps() {
        assert_eq!(run(Steady::hold(30), &[38; 4]), [33, 36, 38, 38]);
        assert_eq!(run(Steady::hold(57), &[MAX; 2]), [MAX, MAX]);
        let levels = run(Steady::hold(20), &[MAX; 20]);
        assert!(levels.windows(2).all(|pair| pair[1] - pair[0] <= STEP));
        assert_eq!(levels[12], MAX);
    }

    #[test]
    fn falls_in_one_glide_once_calm() {
        let levels = run(Steady::hold(40), &[30; 40]);
        assert_eq!(levels[..10], [40, 40, 40, 40, 40, 40, 37, 34, 31, 30]);
        assert!(levels[10..].iter().all(|&level| level == 30));
    }

    #[test]
    fn heat_that_comes_and_goes_does_not_move_the_fans() {
        // Warm, then cool for 12 seconds, again and again.
        let swings = [[50; 4], [30; 4]].concat().repeat(20);
        let levels = run(Steady::hold(50), &swings);
        assert!(levels.iter().all(|&level| level == 50), "{levels:?}");
    }

    #[test]
    fn a_new_choice_sets_off_from_the_present_speed() {
        assert_eq!(Steady::start(MAX, 30).level, MAX - STEP);
        assert_eq!(Steady::start(20, MAX).level, 20 + STEP);
        assert_eq!(Steady::start(30, 30).level, 30);
    }

    #[test]
    fn a_first_reading_on_a_jump_is_corrected_soon() {
        let levels = run(Steady::start(30, MAX), &[30; 30]);
        assert!(*levels.iter().max().unwrap() <= 30 + 3 * STEP);
        assert_eq!(levels[29], 30);
    }

    /// Processor temperatures of a Victus 16 on a quiet desktop, one a second.
    const RECORDED: [u32; 60] = [
        76, 73, 87, 92, 77, 74, 73, 73, 74, 75, 77, 76, 73, 73, 73, 78, 73, 73, 73, 78, 73, 85, 73,
        87, 73, 73, 71, 73, 83, 72, 71, 73, 74, 75, 82, 85, 73, 72, 73, 74, 73, 74, 75, 72, 82, 73,
        74, 73, 72, 75, 73, 73, 74, 78, 74, 72, 75, 74, 84, 75,
    ];

    /// The same laptop on a busier day, when its processor kept crossing the
    /// point where the fans used to jump to full speed.
    const RECORDED_WARM: [u32; 180] = [
        89, 89, 86, 89, 86, 86, 91, 91, 90, 90, 90, 89, 85, 89, 85, 85, 85, 87, 87, 87, 86, 86, 86,
        86, 86, 85, 85, 83, 83, 83, 83, 87, 87, 86, 86, 86, 84, 86, 83, 81, 81, 81, 81, 81, 84, 87,
        87, 84, 84, 83, 82, 82, 82, 82, 82, 80, 79, 79, 79, 79, 85, 86, 86, 86, 85, 82, 81, 81, 81,
        81, 81, 82, 82, 87, 91, 91, 91, 91, 90, 84, 84, 84, 84, 84, 85, 85, 86, 85, 85, 85, 85, 85,
        81, 83, 87, 83, 81, 78, 78, 78, 78, 82, 85, 93, 95, 95, 93, 90, 85, 85, 76, 75, 75, 75, 75,
        79, 79, 86, 85, 85, 79, 85, 83, 83, 79, 79, 79, 79, 79, 82, 82, 83, 83, 82, 81, 81, 81, 79,
        79, 79, 79, 79, 83, 81, 84, 84, 81, 81, 81, 81, 81, 83, 83, 85, 85, 85, 85, 84, 83, 83, 84,
        83, 78, 78, 79, 79, 79, 82, 82, 83, 83, 83, 82, 82, 82, 82, 82, 82, 85, 86,
    ];

    /// Levels over the recording played `times` in a row, with the GPU at rest.
    fn replay(
        log: &[u32],
        times: usize,
        offset: usize,
        wanted: impl Fn(Temps) -> Option<[u8; 2]>,
    ) -> Vec<u8> {
        let wanted: Vec<u8> = log
            .repeat(times)
            .iter()
            .skip(offset)
            .step_by(3)
            .scan(Trend::default(), |trend, &temp| {
                *trend = trend.with(Some(temp));
                let temps = Temps {
                    cpu: trend.value(),
                    gpu: Some(66),
                    chassis: None,
                };
                wanted(temps).map(|levels| levels[0])
            })
            .collect();
        run(Steady::start(wanted[0], wanted[0]), &wanted[1..])
    }

    /// How often the fans turn from speeding up to slowing down or back.
    fn reversals(levels: &[u8]) -> usize {
        let moves: Vec<bool> = levels
            .windows(2)
            .filter(|pair| pair[0] != pair[1])
            .map(|pair| pair[1] > pair[0])
            .collect();
        moves.windows(2).filter(|pair| pair[0] != pair[1]).count()
    }

    #[test]
    fn the_fans_do_not_hunt_on_recorded_temperatures() {
        let soft = Curve {
            levels: [18, 23, 28, 34, 45],
        };
        for offset in 0..3 {
            for (log, times) in [(&RECORDED[..], 5), (&RECORDED_WARM[..], 2)] {
                let runs = [
                    replay(log, times, offset, |temps| auto_levels(temps, 0, MAX)),
                    replay(log, times, offset, |temps| {
                        fan_levels(soft, None, temps, 0, MAX)
                    }),
                ];
                for levels in runs {
                    let settled = &levels[12..];
                    let spread = settled.iter().max().unwrap() - settled.iter().min().unwrap();
                    assert!(spread <= 8, "offset {offset}: {levels:?}");
                    assert!(reversals(settled) <= 2, "offset {offset}: {levels:?}");
                }
            }
        }
    }

    #[test]
    fn the_fans_calm_down_in_one_go_after_a_heavy_load() {
        // Measured: at the end of a load the processor drops 35 degrees at once.
        let log = [[97; 60], [55; 60], [55; 60]].concat();
        let cool = |temps: Temps| {
            let temps = Temps { gpu: None, ..temps };
            auto_levels(temps, 0, MAX)
        };
        let levels = replay(&log, 1, 0, cool);
        assert_eq!(levels[18], MAX);
        // Quiet a minute after the load, and never faster on the way there.
        assert!(levels[40] <= 27, "{levels:?}");
        let after = &levels[20..];
        assert!(after.windows(2).all(|pair| pair[1] <= pair[0]));
        let pauses = after
            .windows(2)
            .skip_while(|pair| pair[0] == MAX)
            .take_while(|pair| pair[1] > 27)
            .filter(|pair| pair[0] == pair[1]);
        assert_eq!(pauses.count(), 0, "{levels:?}");
    }

    #[test]
    fn lasting_heat_reaches_full_speed_within_a_minute() {
        let log = [[60; 60], [97; 60]].concat();
        let levels = replay(&log, 1, 0, |temps| auto_levels(temps, 0, MAX));
        assert!(levels[18] < 35);
        assert_eq!(levels.last(), Some(&MAX), "{levels:?}");
    }
}
