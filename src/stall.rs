//! Notices fans that should be turning but are not.

/// From this CPU temperature on the fans should turn, whoever drives them.
pub const WARM_CPU: u32 = 75;
/// Below this in RPM a fan counts as standing.
const STANDING_RPM: u32 = 500;
/// Samples come every 3 seconds. Fans starting from rest need a moment.
const RETRY_SAMPLES: u8 = 2;
const FORCE_SAMPLES: u8 = 4;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct StallWatch {
    /// A fan has been seen turning, so the speed reading works on this laptop.
    proven: bool,
    /// Samples in a row with both fans standing.
    standing: u8,
}

impl StallWatch {
    /// State after one more reading: (CPU, GPU) RPM, `None` if unreadable.
    /// `expected` tells whether the fans should turn now.
    pub fn next(self, rpm: Option<(u32, u32)>, expected: bool) -> StallWatch {
        let Some((cpu, gpu)) = rpm else {
            return self;
        };
        // Some laptops have one fan and report the other as 0.
        let turning = cpu.max(gpu) >= STANDING_RPM;
        StallWatch {
            proven: self.proven || turning,
            standing: if turning || !expected {
                0
            } else {
                self.standing.saturating_add(1)
            },
        }
    }

    /// Whether a reading is worth a BIOS call.
    pub fn wants_reading(self, expected: bool) -> bool {
        expected || !self.proven
    }

    /// The last command did not take; send it again.
    pub fn should_retry(self) -> bool {
        self.proven && self.standing >= RETRY_SAMPLES
    }

    /// Sending it again did not help either, so try the command for full speed.
    pub fn should_force(self) -> bool {
        self.proven && self.standing >= FORCE_SAMPLES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TURNING: Option<(u32, u32)> = Some((3000, 2900));
    const STANDING: Option<(u32, u32)> = Some((0, 0));

    fn after(readings: &[(Option<(u32, u32)>, bool)]) -> StallWatch {
        readings
            .iter()
            .fold(StallWatch::default(), |watch, &(rpm, expected)| {
                watch.next(rpm, expected)
            })
    }

    #[test]
    fn retries_first_and_forces_later() {
        let one = after(&[(TURNING, true), (STANDING, true)]);
        assert!(!one.should_retry());
        let two = one.next(STANDING, true);
        assert!(two.should_retry() && !two.should_force());
        assert!(two.next(STANDING, true).next(STANDING, true).should_force());
    }

    #[test]
    fn turning_again_clears_it() {
        let stalled = after(&[(TURNING, true), (STANDING, true), (STANDING, true)]);
        assert!(!stalled.next(TURNING, true).should_retry());
    }

    #[test]
    fn fans_may_rest_when_nothing_needs_them() {
        let resting = after(&[(TURNING, true), (STANDING, false), (STANDING, false)]);
        assert!(!resting.should_retry());
        assert!(!resting.wants_reading(false));
    }

    #[test]
    fn a_laptop_that_always_reports_zero_is_left_alone() {
        let watch = after(&[(STANDING, true); 10]);
        assert!(!watch.should_retry() && !watch.should_force());
    }

    #[test]
    fn a_single_fan_is_enough() {
        let watch = after(&[(Some((3000, 0)), true); 10]);
        assert!(!watch.should_retry());
    }

    #[test]
    fn a_failed_reading_changes_nothing() {
        let one = after(&[(TURNING, true), (STANDING, true)]);
        assert_eq!(one.next(None, true), one);
    }
}
