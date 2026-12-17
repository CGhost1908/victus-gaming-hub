//! Sends fan commands, but only those that change something.

use std::time::{Duration, Instant};

use windows::core::Result;

use crate::bios::Bios;

/// The BIOS takes the fans back about 2 minutes after the last command.
const KEEP_ALIVE: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Max,
    /// CPU and GPU fan, in hundreds of RPM.
    Levels([u8; 2]),
}

#[derive(Default)]
pub struct Fans {
    sent: Option<(Order, Instant)>,
}

impl Fans {
    /// Sends `order` unless the fans already follow it.
    pub fn send(&mut self, bios: &Bios, order: Order) -> Result<()> {
        let fresh = self
            .sent
            .is_some_and(|(last, at)| last == order && at.elapsed() < KEEP_ALIVE);
        if fresh {
            return Ok(());
        }
        // A command that fails halfway leaves the fans in an unknown state.
        self.sent = None;
        match order {
            Order::Max => bios.set_max_fan(true)?,
            Order::Levels(levels) => bios.set_fan_levels(levels)?,
        }
        self.sent = Some((order, Instant::now()));
        Ok(())
    }

    /// Something else may have changed the fans, so the next order is sent.
    pub fn forget(&mut self) {
        self.sent = None;
    }
}
