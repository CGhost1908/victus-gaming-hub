//! How the user wants the Alt + X side panel: sections, side and look.

use crate::look::Look;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Gauges,
    Stats,
    Modes,
    Fans,
    Quick,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Section::Gauges,
        Section::Stats,
        Section::Modes,
        Section::Fans,
        Section::Quick,
    ];

    fn key(self) -> &'static str {
        match self {
            Section::Gauges => "gauges",
            Section::Stats => "stats",
            Section::Modes => "modes",
            Section::Fans => "fans",
            Section::Quick => "quick",
        }
    }

    fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Side {
    Left,
    #[default]
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PanelStyle {
    /// Bit set of the shown `Section`s; never empty.
    sections: u8,
    pub side: Side,
    pub look: Look,
}

impl Default for PanelStyle {
    fn default() -> Self {
        PanelStyle {
            // The quick switches are left out until asked for.
            sections: Section::ALL
                .iter()
                .filter(|&&s| s != Section::Quick)
                .fold(0, |bits, s| bits | s.bit()),
            side: Side::default(),
            look: Look::default().with_opacity(80),
        }
    }
}

impl PanelStyle {
    pub fn shows(self, section: Section) -> bool {
        self.sections & section.bit() != 0
    }

    /// Shows or hides `section`; the last one shown cannot be hidden.
    pub fn toggled(self, section: Section) -> PanelStyle {
        let sections = self.sections ^ section.bit();
        if sections == 0 {
            self
        } else {
            PanelStyle { sections, ..self }
        }
    }

    pub fn on_side(self, side: Side) -> PanelStyle {
        PanelStyle { side, ..self }
    }

    pub fn with_look(self, look: Look) -> PanelStyle {
        PanelStyle { look, ..self }
    }

    pub fn to_text(self) -> String {
        let sections: Vec<&str> = Section::ALL
            .into_iter()
            .filter(|&s| self.shows(s))
            .map(Section::key)
            .collect();
        let side = if self.side == Side::Left {
            "left"
        } else {
            "right"
        };
        format!(
            "panel_sections={}\npanel_side={side}\n{}",
            sections.join(","),
            self.look.to_text("panel"),
        )
    }

    /// The style after one config line; unknown keys and values change nothing.
    pub fn apply(self, key: &str, value: &str) -> PanelStyle {
        match key {
            "panel_sections" => {
                let sections = Section::ALL
                    .into_iter()
                    .filter(|s| value.split(',').any(|name| name.trim() == s.key()))
                    .fold(0, |bits, s| bits | s.bit());
                if sections == 0 {
                    self
                } else {
                    PanelStyle { sections, ..self }
                }
            }
            "panel_side" => match value {
                "left" => self.on_side(Side::Left),
                "right" => self.on_side(Side::Right),
                _ => self,
            },
            _ => key
                .strip_prefix("panel_")
                .map_or(self, |name| self.with_look(self.look.apply(name, value))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> PanelStyle {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .fold(PanelStyle::default(), |style, (k, v)| style.apply(k, v))
    }

    #[test]
    fn saved_style_reads_back() {
        let style = PanelStyle::default()
            .toggled(Section::Stats)
            .on_side(Side::Left);
        assert_eq!(parse(&style.to_text()), style);
    }

    #[test]
    fn last_section_stays_shown() {
        let only = parse("panel_sections=fans");
        assert_eq!(only.toggled(Section::Fans), only);
    }
}
