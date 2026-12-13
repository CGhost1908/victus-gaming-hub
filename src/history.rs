//! Fixed-size history of readings for the small graphs.

pub const HISTORY_LEN: usize = 60;

#[derive(Clone, Copy, Debug)]
pub struct History {
    values: [f32; HISTORY_LEN],
    /// Index of the oldest value once full.
    next: usize,
    len: usize,
}

impl Default for History {
    fn default() -> Self {
        History {
            values: [0.0; HISTORY_LEN],
            next: 0,
            len: 0,
        }
    }
}

impl History {
    pub fn push(&mut self, value: f32) {
        self.values[self.next] = value;
        self.next = (self.next + 1) % HISTORY_LEN;
        self.len = (self.len + 1).min(HISTORY_LEN);
    }

    /// Values from oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = f32> + '_ {
        let start = (self.next + HISTORY_LEN - self.len) % HISTORY_LEN;
        (0..self.len).map(move |i| self.values[(start + i) % HISTORY_LEN])
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_order_before_and_after_wrapping() {
        let mut history = History::default();
        history.push(1.0);
        history.push(2.0);
        assert_eq!(history.iter().collect::<Vec<_>>(), vec![1.0, 2.0]);
        for value in 0..HISTORY_LEN {
            history.push(value as f32 + 10.0);
        }
        let values: Vec<_> = history.iter().collect();
        assert_eq!(values.len(), HISTORY_LEN);
        assert_eq!(values[0], 10.0);
        assert_eq!(values[HISTORY_LEN - 1], (HISTORY_LEN + 9) as f32);
    }

    #[test]
    fn starts_empty() {
        assert!(History::default().is_empty());
        assert_eq!(History::default().iter().count(), 0);
    }
}
