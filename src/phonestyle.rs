//! What the phone page shows and allows.

/// What can be left out; the processor and graphics gauges always stay.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Clock,
    Graphs,
    Fans,
    Memory,
    Network,
    Battery,
}

impl Part {
    pub const ALL: [Part; 6] = [
        Part::Clock,
        Part::Graphs,
        Part::Fans,
        Part::Memory,
        Part::Network,
        Part::Battery,
    ];

    fn key(self) -> &'static str {
        ["clock", "graphs", "fans", "memory", "network", "battery"][self as usize]
    }

    fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PhoneStyle {
    /// Bit set of the shown `Part`s.
    pub parts: u8,
    /// Seconds until the buttons slide away in display mode, one of `HIDE`.
    pub hide: u8,
    /// The phone may change the mode and the fans, not only watch.
    pub control: bool,
}

/// 0 keeps the buttons on screen.
pub const HIDE: [u8; 3] = [5, 15, 0];

impl Default for PhoneStyle {
    fn default() -> Self {
        PhoneStyle {
            parts: Part::ALL.iter().fold(0, |bits, part| bits | part.bit()),
            hide: HIDE[0],
            control: true,
        }
    }
}

impl PhoneStyle {
    pub fn shows(self, part: Part) -> bool {
        self.parts & part.bit() != 0
    }

    pub fn toggled(self, part: Part) -> PhoneStyle {
        PhoneStyle {
            parts: self.parts ^ part.bit(),
            ..self
        }
    }

    /// Names of the shown parts, separated by commas.
    pub fn parts_text(self) -> String {
        let shown = Part::ALL.into_iter().filter(|&part| self.shows(part));
        shown.map(Part::key).collect::<Vec<_>>().join(",")
    }

    pub fn to_text(self) -> String {
        format!(
            "phone_parts={}\nphone_hide={}\nphone_control={}\n",
            self.parts_text(),
            self.hide,
            if self.control { "on" } else { "off" },
        )
    }

    /// The style after one config line; unknown keys and values change nothing.
    pub fn apply(self, key: &str, value: &str) -> PhoneStyle {
        match key {
            "phone_parts" => PhoneStyle {
                parts: Part::ALL
                    .into_iter()
                    .filter(|part| value.split(',').any(|name| name.trim() == part.key()))
                    .fold(0, |bits, part| bits | part.bit()),
                ..self
            },
            "phone_hide" => PhoneStyle {
                hide: value
                    .parse()
                    .ok()
                    .filter(|seconds| HIDE.contains(seconds))
                    .unwrap_or(self.hide),
                ..self
            },
            // Anything unclear only takes rights away.
            "phone_control" => PhoneStyle {
                control: value == "on",
                ..self
            },
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> PhoneStyle {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .fold(PhoneStyle::default(), |style, (k, v)| style.apply(k, v))
    }

    #[test]
    fn saved_style_reads_back() {
        let some = PhoneStyle {
            hide: 0,
            control: false,
            ..PhoneStyle::default().toggled(Part::Clock)
        };
        let none = Part::ALL.into_iter().fold(some, PhoneStyle::toggled);
        for style in [PhoneStyle::default(), some, none.toggled(Part::Clock)] {
            assert_eq!(parse(&style.to_text()), style);
        }
        assert_eq!(some.parts_text(), "graphs,fans,memory,network,battery");
    }

    #[test]
    fn broken_values_are_safe() {
        assert_eq!(parse("phone_hide=7"), PhoneStyle::default());
        assert!(!parse("phone_control=maybe").control);
    }
}
