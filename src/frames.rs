//! Turns "a frame was presented" events into frames per second.

use std::collections::HashMap;
use std::time::Duration;

/// Frames since the last reading, per process and swap chain.
#[derive(Default)]
pub struct FrameCounter {
    frames: HashMap<(u32, u64), u32>,
}

impl FrameCounter {
    pub fn record(&mut self, process: u32, swap_chain: u64) {
        let count = self.frames.entry((process, swap_chain)).or_default();
        *count = count.saturating_add(1);
    }

    /// Rate of the busiest swap chain of `process` over `elapsed`, then starts
    /// over for everything. A game may keep small extra chains, so they are not
    /// added up. None when the process presented nothing.
    pub fn take(&mut self, process: u32, elapsed: Duration) -> Option<u32> {
        let busiest = self
            .frames
            .iter()
            .filter(|((owner, _), _)| *owner == process)
            .map(|(_, &count)| count)
            .max();
        self.frames.clear();
        let seconds = elapsed.as_secs_f64();
        busiest
            .filter(|_| seconds > 0.0)
            .map(|count| (f64::from(count) / seconds).round() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_is_frames_over_time() {
        let mut counter = FrameCounter::default();
        for _ in 0..72 {
            counter.record(10, 1);
        }
        assert_eq!(counter.take(10, Duration::from_millis(500)), Some(144));
    }

    #[test]
    fn only_the_busiest_chain_of_the_process_counts() {
        let mut counter = FrameCounter::default();
        for _ in 0..60 {
            counter.record(10, 1);
        }
        counter.record(10, 2);
        for _ in 0..200 {
            counter.record(11, 3);
        }
        assert_eq!(counter.take(10, Duration::from_secs(1)), Some(60));
    }

    #[test]
    fn a_reading_starts_over() {
        let mut counter = FrameCounter::default();
        counter.record(10, 1);
        assert_eq!(counter.take(10, Duration::from_secs(1)), Some(1));
        assert_eq!(counter.take(10, Duration::from_secs(1)), None);
    }
}
