//! Settings stored as `key=value` lines. Unknown or broken lines are ignored.

use crate::curve::{Curve, LEVEL_MIN};
use crate::hudstyle::HudStyle;
use crate::panelstyle::PanelStyle;
use crate::protocol::{FAN_LEVEL_CEILING, Mode};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Theme {
    Blue,
    #[default]
    Fire,
    Neon,
    Green,
}

impl Theme {
    pub const ALL: [Theme; 4] = [Theme::Blue, Theme::Fire, Theme::Neon, Theme::Green];

    pub fn key(self) -> &'static str {
        ["blue", "fire", "neon", "green"][self as usize]
    }

    /// Main and second colour as 0xRRGGBB.
    pub fn colors(self) -> (u32, u32) {
        match self {
            Theme::Blue => (0x38BDF8, 0x2563EB),
            Theme::Fire => (0xF0283C, 0xFF8A3D),
            Theme::Neon => (0xA855F7, 0xEC4899),
            Theme::Green => (0x4ADE80, 0x10B981),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FanControl {
    #[default]
    Auto,
    Max,
    Curve,
    /// Fixed level per fan, set on the hardware screen.
    Manual,
}

/// On/off settings, shown as switches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Switch {
    /// Swallow the Windows keys while gaming.
    WinKeyLock,
    /// Follow the performance mode with the Windows power mode.
    PowerSync,
    /// Use Eco while on battery.
    BatteryEco,
    /// Turn the keyboard light off while on battery.
    BatteryLightOff,
    /// The Alt + X panel over games.
    Overlay,
    /// The performance bar in the top corner.
    Hud,
    /// The icon beside the clock; the app runs with or without it.
    TrayIcon,
    /// Run automatic fans at full speed while the machine is too hot.
    HeatGuard,
}

impl Switch {
    pub const ALL: [Switch; 8] = [
        Switch::WinKeyLock,
        Switch::PowerSync,
        Switch::BatteryEco,
        Switch::BatteryLightOff,
        Switch::Overlay,
        Switch::Hud,
        Switch::TrayIcon,
        Switch::HeatGuard,
    ];

    fn key(self) -> &'static str {
        match self {
            Switch::WinKeyLock => "winkey_lock",
            Switch::PowerSync => "power_sync",
            Switch::BatteryEco => "battery_eco",
            Switch::BatteryLightOff => "battery_light_off",
            Switch::Overlay => "overlay",
            Switch::Hud => "hud",
            Switch::TrayIcon => "tray_icon",
            Switch::HeatGuard => "heat_guard",
        }
    }

    fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

/// What the OMEN key does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OmenKey {
    #[default]
    OpenHub,
    CycleMode,
    MaxFan,
    Nothing,
}

impl OmenKey {
    pub const ALL: [OmenKey; 4] = [
        OmenKey::OpenHub,
        OmenKey::CycleMode,
        OmenKey::MaxFan,
        OmenKey::Nothing,
    ];
}

/// The mode after `mode` when stepping through them with one key.
pub fn next_mode(mode: Option<Mode>) -> Mode {
    match mode {
        Some(Mode::Eco) => Mode::Balanced,
        Some(Mode::Balanced) => Mode::Performance,
        Some(Mode::Performance) | None => Mode::Eco,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Config {
    pub theme: Theme,
    pub mode: Option<Mode>,
    pub fan: FanControl,
    pub curve: Curve,
    /// Manual levels for [CPU fan, GPU fan], in hundreds of RPM.
    pub manual: [u8; 2],
    /// Bit set of `Switch`es; read and change it with `is_on` and `with`.
    pub switches: u8,
    pub omen_key: OmenKey,
    /// The keyboard light cycles through all colours.
    pub rainbow: bool,
    /// How the performance bar looks.
    pub hud: HudStyle,
    /// How the Alt + X side panel looks.
    pub panel: PanelStyle,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: Theme::default(),
            // A first start must not change what the BIOS is set to: no mode,
            // automatic fans and no battery rules until the user chooses them.
            mode: None,
            fan: FanControl::default(),
            curve: Curve::default(),
            manual: [30, 25],
            switches: Switch::PowerSync.bit()
                | Switch::Overlay.bit()
                | Switch::Hud.bit()
                | Switch::TrayIcon.bit(),
            omen_key: OmenKey::default(),
            rainbow: false,
            hud: HudStyle::default(),
            panel: PanelStyle::default(),
        }
    }
}

const MODES: [(&str, Mode); 3] = [
    ("eco", Mode::Eco),
    ("balanced", Mode::Balanced),
    ("performance", Mode::Performance),
];
const OMEN_KEYS: [(&str, OmenKey); 4] = [
    ("hub", OmenKey::OpenHub),
    ("mode", OmenKey::CycleMode),
    ("fan", OmenKey::MaxFan),
    ("none", OmenKey::Nothing),
];
const FANS: [(&str, FanControl); 4] = [
    ("auto", FanControl::Auto),
    ("max", FanControl::Max),
    ("curve", FanControl::Curve),
    ("manual", FanControl::Manual),
];

fn valid_level(level: u8) -> bool {
    (LEVEL_MIN..=FAN_LEVEL_CEILING).contains(&level)
}

fn parse_manual(value: &str) -> Option<[u8; 2]> {
    let (cpu, gpu) = value.split_once(',')?;
    let levels = [cpu.trim().parse().ok()?, gpu.trim().parse().ok()?];
    levels
        .iter()
        .all(|&level| valid_level(level))
        .then_some(levels)
}

fn lookup<T: Copy>(table: &[(&str, T)], name: &str) -> Option<T> {
    table
        .iter()
        .find(|(key, _)| *key == name)
        .map(|&(_, value)| value)
}

fn name_of<T: PartialEq>(table: &[(&'static str, T)], value: T) -> Option<&'static str> {
    table
        .iter()
        .find(|(_, item)| *item == value)
        .map(|&(key, _)| key)
}

fn parse_curve(value: &str) -> Option<Curve> {
    let levels: Vec<u8> = value
        .split(',')
        .map(|part| part.trim().parse().ok())
        .collect::<Option<_>>()?;
    let levels: [u8; 5] = levels.try_into().ok()?;
    let valid = levels.windows(2).all(|pair| pair[0] <= pair[1])
        && levels.iter().all(|&level| valid_level(level));
    valid.then_some(Curve { levels })
}

impl Config {
    pub fn is_on(self, switch: Switch) -> bool {
        self.switches & switch.bit() != 0
    }

    pub fn with(self, switch: Switch, on: bool) -> Config {
        let switches = if on {
            self.switches | switch.bit()
        } else {
            self.switches & !switch.bit()
        };
        Config { switches, ..self }
    }

    fn apply(self, key: &str, value: &str) -> Config {
        if let Some(switch) = Switch::ALL.into_iter().find(|s| s.key() == key) {
            return match value {
                "on" => self.with(switch, true),
                "off" => self.with(switch, false),
                _ => self,
            };
        }
        match key {
            "theme" => Config {
                theme: Theme::ALL
                    .into_iter()
                    .find(|t| t.key() == value)
                    .unwrap_or(self.theme),
                ..self
            },
            "mode" => Config {
                // "none" means leave the mode alone; a broken value changes nothing.
                mode: if value == "none" {
                    None
                } else {
                    lookup(&MODES, value).or(self.mode)
                },
                ..self
            },
            "fan" => Config {
                fan: lookup(&FANS, value).unwrap_or(self.fan),
                ..self
            },
            "omen_key" => Config {
                omen_key: lookup(&OMEN_KEYS, value).unwrap_or(self.omen_key),
                ..self
            },
            "rainbow" => Config {
                rainbow: value == "on",
                ..self
            },
            "curve" => Config {
                curve: parse_curve(value).unwrap_or(self.curve),
                ..self
            },
            "manual" => Config {
                manual: parse_manual(value).unwrap_or(self.manual),
                ..self
            },
            _ => Config {
                hud: self.hud.apply(key, value),
                panel: self.panel.apply(key, value),
                ..self
            },
        }
    }

    pub fn parse(text: &str) -> Config {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .fold(Config::default(), |config, (key, value)| {
                config.apply(key.trim(), value.trim())
            })
    }

    pub fn to_text(self) -> String {
        let [a, b, c, d, e] = self.curve.levels;
        let [cpu, gpu] = self.manual;
        let mut text = format!(
            "theme={}\nmode={}\nfan={}\ncurve={a},{b},{c},{d},{e}\nmanual={cpu},{gpu}\n",
            self.theme.key(),
            self.mode
                .and_then(|mode| name_of(&MODES, mode))
                .unwrap_or("none"),
            name_of(&FANS, self.fan).unwrap_or("auto"),
        );
        if let Some(name) = name_of(&OMEN_KEYS, self.omen_key) {
            text.push_str(&format!("omen_key={name}\n"));
        }
        let rainbow = if self.rainbow { "on" } else { "off" };
        text.push_str(&format!("rainbow={rainbow}\n"));
        text.push_str(&self.hud.to_text());
        text.push_str(&self.panel.to_text());
        for switch in Switch::ALL {
            let state = if self.is_on(switch) { "on" } else { "off" };
            text.push_str(&format!("{}={state}\n", switch.key()));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_start_leaves_the_hardware_alone() {
        let config = Config::default();
        assert_eq!(config.mode, None);
        assert_eq!(config.fan, FanControl::Auto);
        assert!(!config.rainbow);
        let writes = [
            Switch::HeatGuard,
            Switch::BatteryEco,
            Switch::BatteryLightOff,
            Switch::WinKeyLock,
        ];
        assert!(writes.into_iter().all(|switch| !config.is_on(switch)));
    }

    #[test]
    fn rainbow_is_saved_and_off_by_default() {
        assert!(!Config::default().rainbow);
        let on = Config {
            rainbow: true,
            ..Config::default()
        };
        assert_eq!(Config::parse(&on.to_text()), on);
    }

    #[test]
    fn omen_key_choice_survives_a_round_trip() {
        for omen_key in OmenKey::ALL {
            let config = Config {
                omen_key,
                ..Config::default()
            };
            assert_eq!(Config::parse(&config.to_text()), config);
        }
    }

    #[test]
    fn one_key_steps_through_every_mode() {
        assert_eq!(next_mode(Some(Mode::Eco)), Mode::Balanced);
        assert_eq!(next_mode(Some(Mode::Balanced)), Mode::Performance);
        assert_eq!(next_mode(Some(Mode::Performance)), Mode::Eco);
    }

    #[test]
    fn saved_settings_load_back() {
        let config = Config {
            theme: Theme::Neon,
            mode: Some(Mode::Performance),
            fan: FanControl::Manual,
            curve: Curve {
                levels: [20, 25, 30, 40, 50],
            },
            manual: [24, 40],
            ..Config::default()
        }
        .with(Switch::WinKeyLock, true)
        .with(Switch::PowerSync, false);
        assert_eq!(Config::parse(&config.to_text()), config);
    }

    #[test]
    fn broken_or_unsafe_values_fall_back_to_defaults() {
        let text = "theme=pink\nmode=turbo\ncurve=50,40,30,20,10\ncurve=1,2\nmanual=5,99\nwinkey_lock=maybe\nnoise";
        assert_eq!(Config::parse(text), Config::default());
    }

    #[test]
    fn switches_are_independent() {
        let config = Config::default().with(Switch::BatteryEco, true);
        assert!(config.is_on(Switch::BatteryEco));
        assert!(config.is_on(Switch::PowerSync));
        assert!(!config.is_on(Switch::WinKeyLock));
        assert!(
            !config
                .with(Switch::BatteryEco, false)
                .is_on(Switch::BatteryEco)
        );
    }
}
