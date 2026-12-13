//! The look shared by the performance bar and the side panel.

use crate::color::{mix, to_u32};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Background {
    #[default]
    Black,
    Graphite,
    Navy,
    /// A dark shade of the theme colour.
    Theme,
    /// Nothing behind the numbers.
    Transparent,
}

/// The colour a window treats as see-through. Equal red and blue, so it reads
/// the same in either byte order.
pub const KEY: u32 = 0x01_0001;

impl Background {
    pub const ALL: [Background; 5] = [
        Background::Black,
        Background::Graphite,
        Background::Navy,
        Background::Theme,
        Background::Transparent,
    ];

    fn key(self) -> &'static str {
        match self {
            Background::Black => "black",
            Background::Graphite => "graphite",
            Background::Navy => "navy",
            Background::Theme => "theme",
            Background::Transparent => "transparent",
        }
    }

    /// 0xRRGGBB, given the theme's accent colour.
    pub fn rgb(self, accent: u32) -> u32 {
        match self {
            Background::Black => 0x0C_0C0E,
            Background::Graphite => 0x1C_1C1E,
            Background::Navy => 0x0E_172A,
            Background::Theme => to_u32(mix(0x0C_0C0E, accent, 0.2)),
            Background::Transparent => KEY,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Border {
    None,
    /// One accent line along an edge.
    #[default]
    Line,
    /// A thin grey frame.
    Frame,
    /// A frame in the theme colour.
    Accent,
}

impl Border {
    pub const ALL: [Border; 4] = [Border::None, Border::Line, Border::Frame, Border::Accent];

    fn key(self) -> &'static str {
        match self {
            Border::None => "none",
            Border::Line => "line",
            Border::Frame => "frame",
            Border::Accent => "accent",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Opacity {
    Low,
    #[default]
    Medium,
    Full,
}

impl Opacity {
    pub const ALL: [Opacity; 3] = [Opacity::Low, Opacity::Medium, Opacity::Full];

    fn key(self) -> &'static str {
        match self {
            Opacity::Low => "60",
            Opacity::Medium => "85",
            Opacity::Full => "100",
        }
    }

    /// Window alpha, 255 = solid.
    pub fn alpha(self) -> u8 {
        match self {
            Opacity::Low => 153,
            Opacity::Medium => 217,
            Opacity::Full => 255,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Look {
    pub background: Background,
    pub border: Border,
    pub opacity: Opacity,
}

fn find<T: Copy>(all: &[T], key: fn(T) -> &'static str, value: &str) -> Option<T> {
    all.iter().copied().find(|&item| key(item) == value)
}

impl Look {
    pub fn with_background(self, background: Background) -> Look {
        Look { background, ..self }
    }

    pub fn with_border(self, border: Border) -> Look {
        Look { border, ..self }
    }

    pub fn with_opacity(self, opacity: Opacity) -> Look {
        Look { opacity, ..self }
    }

    /// Config lines, their keys starting with `prefix`.
    pub fn to_text(self, prefix: &str) -> String {
        format!(
            "{prefix}_background={}\n{prefix}_border={}\n{prefix}_opacity={}\n",
            self.background.key(),
            self.border.key(),
            self.opacity.key(),
        )
    }

    /// The look after one config line, `name` being the key without its prefix.
    pub fn apply(self, name: &str, value: &str) -> Look {
        match name {
            "background" => self.with_background(
                find(&Background::ALL, Background::key, value).unwrap_or(self.background),
            ),
            "border" => {
                self.with_border(find(&Border::ALL, Border::key, value).unwrap_or(self.border))
            }
            "opacity" => {
                self.with_opacity(find(&Opacity::ALL, Opacity::key, value).unwrap_or(self.opacity))
            }
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_look_reads_back() {
        let look = Look::default()
            .with_background(Background::Navy)
            .with_border(Border::Accent)
            .with_opacity(Opacity::Low);
        let read = look
            .to_text("x")
            .lines()
            .filter_map(|line| line.strip_prefix("x_")?.split_once('='))
            .fold(Look::default(), |look, (k, v)| look.apply(k, v));
        assert_eq!(read, look);
    }

    #[test]
    fn only_transparent_uses_the_key_colour() {
        for background in Background::ALL {
            let keyed = background.rgb(0x01_0001) == KEY;
            assert_eq!(keyed, background == Background::Transparent);
        }
    }

    #[test]
    fn theme_background_is_dark() {
        let rgb = Background::Theme.rgb(0xFF_FFFF);
        assert!(rgb > Background::Black.rgb(0) && rgb < 0x60_6060);
    }
}
