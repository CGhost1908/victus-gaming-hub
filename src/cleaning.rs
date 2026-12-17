//! What the button that frees memory shows while it works and afterwards.

use std::time::{Duration, Instant};

/// The spinner stays at least this long, or the click would seem ignored.
pub const SHORTEST: Duration = Duration::from_millis(900);
/// How long the number takes to run down to the new one.
const COUNT_DOWN: Duration = Duration::from_millis(600);
/// How long the result stays on the button. Windows writes the memory out
/// first, so the win keeps growing for about this long.
const SHOW_RESULT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cleaning {
    #[default]
    Idle,
    Running {
        since: Instant,
    },
    /// Bytes in use before and after.
    Done {
        before: u64,
        after: u64,
        at: Instant,
    },
}

impl Cleaning {
    /// Whether a click starts a cleaning: not while one runs or its result shows.
    pub fn can_start(self, now: Instant) -> bool {
        self.at(now) == Cleaning::Idle
    }

    /// The same state, or `Idle` once the result has been shown for long enough.
    pub fn at(self, now: Instant) -> Cleaning {
        match self {
            Cleaning::Done { at, .. } if now.duration_since(at) >= SHOW_RESULT => Cleaning::Idle,
            other => other,
        }
    }

    /// Takes a newer reading into the result, which only ever grows.
    pub fn with_reading(self, used: u64) -> Cleaning {
        match self {
            Cleaning::Done { before, after, at } => Cleaning::Done {
                before,
                after: after.min(used),
                at,
            },
            other => other,
        }
    }

    /// Where the spinner points, in degrees, while it runs.
    pub fn angle(self, now: Instant) -> Option<f32> {
        match self {
            Cleaning::Running { since } => {
                Some(now.duration_since(since).as_secs_f32() * 400.0 % 360.0)
            }
            _ => None,
        }
    }

    /// What was won, once it is done.
    pub fn freed(self) -> Option<u64> {
        match self {
            Cleaning::Done { before, after, .. } => Some(before.saturating_sub(after)),
            _ => None,
        }
    }

    /// The bytes in use to show: they run down from the old number to `used`.
    pub fn shown(self, used: u64, now: Instant) -> u64 {
        let Cleaning::Done { before, at, .. } = self else {
            return used;
        };
        let part = now.duration_since(at).as_secs_f64() / COUNT_DOWN.as_secs_f64();
        let left = (1.0 - part.min(1.0)).powi(2);
        used + (before.saturating_sub(used) as f64 * left) as u64
    }
}

/// "+1.3 GB", "+420 MB", or a plain word when nothing much was won.
pub fn freed_text(bytes: u64) -> String {
    const MIB: u64 = 1 << 20;
    match bytes / MIB {
        0..50 => "Clean".into(),
        mib @ 50..1000 => format!("+{mib} MB"),
        mib => format!("+{:.1} GB", mib as f64 / 1024.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1 << 20;
    const GIB: u64 = 1 << 30;

    #[test]
    fn the_number_runs_down_and_the_result_leaves() {
        let at = Instant::now();
        let done = Cleaning::Done {
            before: 12 * GIB,
            after: 10 * GIB,
            at,
        };
        assert_eq!(done.freed(), Some(2 * GIB));
        assert_eq!(done.shown(10 * GIB, at), 12 * GIB);
        let halfway = done.shown(10 * GIB, at + COUNT_DOWN / 2);
        assert!(halfway > 10 * GIB && halfway < 12 * GIB);
        assert_eq!(done.shown(10 * GIB, at + COUNT_DOWN), 10 * GIB);
        assert_eq!(done.at(at + COUNT_DOWN), done);
        assert_eq!(done.at(at + SHOW_RESULT), Cleaning::Idle);
    }

    #[test]
    fn the_result_grows_while_memory_is_still_written_out() {
        let done = Cleaning::Done {
            before: 12 * GIB,
            after: 11 * GIB,
            at: Instant::now(),
        };
        assert_eq!(done.with_reading(10 * GIB).freed(), Some(2 * GIB));
        assert_eq!(done.with_reading(12 * GIB).freed(), Some(GIB));
        assert_eq!(Cleaning::Idle.with_reading(GIB), Cleaning::Idle);
    }

    #[test]
    fn clicks_count_only_once_the_result_is_gone() {
        let now = Instant::now();
        let done = Cleaning::Done {
            before: 2 * GIB,
            after: GIB,
            at: now,
        };
        assert!(Cleaning::Idle.can_start(now));
        assert!(!Cleaning::Running { since: now }.can_start(now));
        assert!(!done.can_start(now + SHOW_RESULT / 2));
        assert!(done.can_start(now + SHOW_RESULT));
    }

    #[test]
    fn more_memory_in_use_afterwards_is_not_a_win() {
        let at = Instant::now();
        let done = Cleaning::Done {
            before: 10 * GIB,
            after: 11 * GIB,
            at,
        };
        assert_eq!(done.freed(), Some(0));
        assert_eq!(done.shown(11 * GIB, at), 11 * GIB);
    }

    #[test]
    fn the_win_is_written_in_a_fitting_unit() {
        assert_eq!(freed_text(0), "Clean");
        assert_eq!(freed_text(420 * MIB), "+420 MB");
        assert_eq!(freed_text(1331 * MIB), "+1.3 GB");
    }
}
