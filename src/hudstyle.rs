//! How the user wants the performance bar: contents, place, size, opacity.

/// The readings the bar can show, in the order it shows them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HudItem {
    Fps,
    Cpu,
    Gpu,
    Ram,
    Fan,
}

impl HudItem {
    pub const ALL: [HudItem; 5] = [
        HudItem::Fps,
        HudItem::Cpu,
        HudItem::Gpu,
        HudItem::Ram,
        HudItem::Fan,
    ];

    fn key(self) -> &'static str {
        match self {
            HudItem::Fps => "fps",
            HudItem::Cpu => "cpu",
            HudItem::Gpu => "gpu",
            HudItem::Ram => "ram",
            HudItem::Fan => "fan",
        }
    }

    fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

/// Where on the main display the bar sits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HudPosition {
    TopLeft,
    TopCentre,
    #[default]
    TopRight,
    BottomLeft,
    BottomCentre,
    BottomRight,
}

impl HudPosition {
    pub const ALL: [HudPosition; 6] = [
        HudPosition::TopLeft,
        HudPosition::TopCentre,
        HudPosition::TopRight,
        HudPosition::BottomLeft,
        HudPosition::BottomCentre,
        HudPosition::BottomRight,
    ];

    fn key(self) -> &'static str {
        match self {
            HudPosition::TopLeft => "top_left",
            HudPosition::TopCentre => "top_centre",
            HudPosition::TopRight => "top_right",
            HudPosition::BottomLeft => "bottom_left",
            HudPosition::BottomCentre => "bottom_centre",
            HudPosition::BottomRight => "bottom_right",
        }
    }

    /// Top left corner of a bar of `size` inside `area` (left, top, right, bottom).
    pub fn origin(self, area: (i32, i32, i32, i32), size: (i32, i32)) -> (i32, i32) {
        let (left, top, right, bottom) = area;
        let x = match self {
            HudPosition::TopLeft | HudPosition::BottomLeft => left,
            HudPosition::TopCentre | HudPosition::BottomCentre => (left + right - size.0) / 2,
            HudPosition::TopRight | HudPosition::BottomRight => right - size.0,
        };
        let y = match self {
            HudPosition::TopLeft | HudPosition::TopCentre | HudPosition::TopRight => top,
            _ => bottom - size.1,
        };
        (x, y)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HudSize {
    Small,
    #[default]
    Normal,
    Large,
}

impl HudSize {
    pub const ALL: [HudSize; 3] = [HudSize::Small, HudSize::Normal, HudSize::Large];

    fn key(self) -> &'static str {
        match self {
            HudSize::Small => "small",
            HudSize::Normal => "normal",
            HudSize::Large => "large",
        }
    }

    /// Multiplier on the display's own scale.
    pub fn factor(self) -> f32 {
        match self {
            HudSize::Small => 0.85,
            HudSize::Normal => 1.0,
            HudSize::Large => 1.3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HudOpacity {
    Low,
    #[default]
    Medium,
    Full,
}

impl HudOpacity {
    pub const ALL: [HudOpacity; 3] = [HudOpacity::Low, HudOpacity::Medium, HudOpacity::Full];

    fn key(self) -> &'static str {
        match self {
            HudOpacity::Low => "60",
            HudOpacity::Medium => "85",
            HudOpacity::Full => "100",
        }
    }

    /// Window alpha, 255 = solid.
    pub fn alpha(self) -> u8 {
        match self {
            HudOpacity::Low => 153,
            HudOpacity::Medium => 217,
            HudOpacity::Full => 255,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HudStyle {
    /// Bit set of the shown `HudItem`s; never empty.
    items: u8,
    pub position: HudPosition,
    pub size: HudSize,
    pub opacity: HudOpacity,
}

impl Default for HudStyle {
    fn default() -> Self {
        HudStyle {
            items: HudItem::ALL.iter().fold(0, |bits, item| bits | item.bit()),
            position: HudPosition::default(),
            size: HudSize::default(),
            opacity: HudOpacity::default(),
        }
    }
}

impl HudStyle {
    pub fn shows(self, item: HudItem) -> bool {
        self.items & item.bit() != 0
    }

    /// Shows or hides `item`; the last one shown cannot be hidden.
    pub fn toggled(self, item: HudItem) -> HudStyle {
        let items = self.items ^ item.bit();
        if items == 0 {
            self
        } else {
            HudStyle { items, ..self }
        }
    }

    pub fn placed(self, position: HudPosition) -> HudStyle {
        HudStyle { position, ..self }
    }

    pub fn sized(self, size: HudSize) -> HudStyle {
        HudStyle { size, ..self }
    }

    pub fn faded(self, opacity: HudOpacity) -> HudStyle {
        HudStyle { opacity, ..self }
    }

    /// Lines for the config file.
    pub fn to_text(self) -> String {
        let items: Vec<&str> = HudItem::ALL
            .into_iter()
            .filter(|&item| self.shows(item))
            .map(HudItem::key)
            .collect();
        format!(
            "hud_items={}\nhud_position={}\nhud_size={}\nhud_opacity={}\n",
            items.join(","),
            self.position.key(),
            self.size.key(),
            self.opacity.key(),
        )
    }

    /// The style after one config line; unknown keys and values change nothing.
    pub fn apply(self, key: &str, value: &str) -> HudStyle {
        match key {
            "hud_items" => {
                let items = HudItem::ALL
                    .into_iter()
                    .filter(|item| value.split(',').any(|name| name.trim() == item.key()))
                    .fold(0, |bits, item| bits | item.bit());
                if items == 0 {
                    self
                } else {
                    HudStyle { items, ..self }
                }
            }
            "hud_position" => HudStyle {
                position: HudPosition::ALL
                    .into_iter()
                    .find(|p| p.key() == value)
                    .unwrap_or(self.position),
                ..self
            },
            "hud_size" => HudStyle {
                size: HudSize::ALL
                    .into_iter()
                    .find(|s| s.key() == value)
                    .unwrap_or(self.size),
                ..self
            },
            "hud_opacity" => HudStyle {
                opacity: HudOpacity::ALL
                    .into_iter()
                    .find(|o| o.key() == value)
                    .unwrap_or(self.opacity),
                ..self
            },
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> HudStyle {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .fold(HudStyle::default(), |style, (k, v)| style.apply(k, v))
    }

    #[test]
    fn saved_style_reads_back() {
        let style = HudStyle {
            position: HudPosition::BottomCentre,
            size: HudSize::Large,
            opacity: HudOpacity::Full,
            ..HudStyle::default().toggled(HudItem::Ram)
        };
        assert_eq!(parse(&style.to_text()), style);
    }

    #[test]
    fn last_item_stays_shown() {
        let only_fps = parse("hud_items=fps");
        assert_eq!(only_fps.toggled(HudItem::Fps), only_fps);
        assert_eq!(parse("hud_items=nonsense"), HudStyle::default());
    }

    #[test]
    fn bar_sits_in_the_chosen_corner() {
        let area = (0, 0, 1920, 1080);
        let size = (500, 30);
        assert_eq!(HudPosition::TopRight.origin(area, size), (1420, 0));
        assert_eq!(HudPosition::BottomLeft.origin(area, size), (0, 1050));
        assert_eq!(HudPosition::TopCentre.origin(area, size), (710, 0));
    }
}
