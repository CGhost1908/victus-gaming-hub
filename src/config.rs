//! Settings stored as `key=value` lines. Unknown or broken lines are ignored.

use crate::curve::{Curve, LEVEL_MIN};
use crate::hudstyle::HudStyle;
use crate::panelstyle::PanelStyle;
use crate::phonestyle::PhoneStyle;
use crate::protocol::{FAN_LEVEL_CEILING, Mode};
use crate::web::{Key, key_text, parse_key};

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
    /// The app, not the BIOS, runs the automatic fans.
    AutoFans,
    /// Keep OMEN Gaming Hub closed.
    BlockOmenHub,
}

impl Switch {
    pub const ALL: [Switch; 9] = [
        Switch::WinKeyLock,
        Switch::PowerSync,
        Switch::BatteryEco,
        Switch::BatteryLightOff,
        Switch::Overlay,
        Switch::Hud,
        Switch::TrayIcon,
        Switch::AutoFans,
        Switch::BlockOmenHub,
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
            Switch::AutoFans => "heat_guard",
            Switch::BlockOmenHub => "block_omen_hub",
        }
    }

    fn bit(self) -> u16 {
        1 << (self as u8)
    }
}

/// What the OMEN key does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OmenKey {
    /// Open OMEN Gaming Hub, as the key does without this app.
    #[default]
    OmenHub,
    OpenHub,
    CycleMode,
    MaxFan,
    Nothing,
}

impl OmenKey {
    pub const ALL: [OmenKey; 5] = [
        OmenKey::OpenHub,
        OmenKey::CycleMode,
        OmenKey::MaxFan,
        OmenKey::Nothing,
        OmenKey::OmenHub,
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
    /// For the CPU fan, or for both fans unless `split_curves`.
    pub curve: Curve,
    /// For the GPU fan while `split_curves`; `None` until first needed.
    pub gpu_curve: Option<Curve>,
    /// Each fan follows its own chip on its own curve.
    pub split_curves: bool,
    /// Manual levels for [CPU fan, GPU fan], in hundreds of RPM.
    pub manual: [u8; 2],
    /// Bit set of `Switch`es; read and change it with `is_on` and `with`.
    pub switches: u16,
    pub omen_key: OmenKey,
    /// The user has said whether the OMEN key opens this app.
    pub omen_hub_asked: bool,
    /// The keyboard light cycles through all colours.
    pub rainbow: bool,
    /// How the performance bar looks.
    pub hud: HudStyle,
    /// How the Alt + X side panel looks.
    pub panel: PanelStyle,
    /// What the phone page shows and allows.
    pub phone: PhoneStyle,
    /// Top left corner of the main window when it was last moved.
    pub window: Option<(i32, i32)>,
    /// Lets a phone in; there only while phone access is on.
    pub phone_key: Option<Key>,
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
            gpu_curve: None,
            split_curves: false,
            manual: [30, 25],
            switches: Switch::PowerSync.bit()
                | Switch::Overlay.bit()
                | Switch::Hud.bit()
                | Switch::TrayIcon.bit(),
            omen_hub_asked: false,
            omen_key: OmenKey::default(),
            rainbow: false,
            hud: HudStyle::default(),
            panel: PanelStyle::default(),
            phone: PhoneStyle::default(),
            window: None,
            phone_key: None,
        }
    }
}

const MODES: [(&str, Mode); 3] = [
    ("eco", Mode::Eco),
    ("balanced", Mode::Balanced),
    ("performance", Mode::Performance),
];
const OMEN_KEYS: [(&str, OmenKey); 5] = [
    ("omen", OmenKey::OmenHub),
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

pub fn mode_key(mode: Mode) -> &'static str {
    name_of(&MODES, mode).unwrap_or_default()
}

pub fn fan_key(fan: FanControl) -> &'static str {
    name_of(&FANS, fan).unwrap_or_default()
}

fn parse_point(value: &str) -> Option<(i32, i32)> {
    let (x, y) = value.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

fn curve_text(curve: Curve) -> String {
    curve.levels.map(|level| level.to_string()).join(",")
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

    /// The curve of the CPU fan, or of the GPU fan. A GPU curve nobody has set
    /// yet starts as a copy, so splitting them changes no speed by surprise.
    pub fn fan_curve(self, gpu: bool) -> Curve {
        if gpu {
            self.gpu_curve.unwrap_or(self.curve)
        } else {
            self.curve
        }
    }

    pub fn with_fan_curve(self, gpu: bool, curve: Curve) -> Config {
        if gpu {
            Config {
                gpu_curve: Some(curve),
                ..self
            }
        } else {
            Config { curve, ..self }
        }
    }

    /// One curve for both fans, or one each.
    pub fn with_split_curves(self, split: bool) -> Config {
        Config {
            split_curves: split,
            // Fixed now, or the GPU curve would go on following the other one.
            gpu_curve: if split {
                Some(self.fan_curve(true))
            } else {
                self.gpu_curve
            },
            ..self
        }
    }

    /// The answer to the offer: the OMEN key opens this app, or stays as it is.
    pub fn with_omen_key_answer(self, this_app: bool) -> Config {
        Config {
            omen_hub_asked: true,
            omen_key: if this_app {
                OmenKey::OpenHub
            } else {
                self.omen_key
            },
            ..self
        }
    }

    /// A blocked OMEN Gaming Hub cannot be what the OMEN key opens.
    pub fn with_omen_hub_blocked(self, blocked: bool) -> Config {
        let config = self.with(Switch::BlockOmenHub, blocked);
        if blocked && self.omen_key == OmenKey::OmenHub {
            config.with_omen_key_answer(true)
        } else {
            config
        }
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
            "omen_hub_asked" => Config {
                omen_hub_asked: value == "on",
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
            "gpu_curve" => Config {
                gpu_curve: parse_curve(value).or(self.gpu_curve),
                ..self
            },
            "split_curves" => Config {
                split_curves: value == "on",
                ..self
            },
            "window" => Config {
                window: parse_point(value).or(self.window),
                ..self
            },
            "phone_key" => Config {
                phone_key: parse_key(value),
                ..self
            },
            "manual" => Config {
                manual: parse_manual(value).unwrap_or(self.manual),
                ..self
            },
            _ => Config {
                hud: self.hud.apply(key, value),
                panel: self.panel.apply(key, value),
                phone: self.phone.apply(key, value),
                ..self
            },
        }
    }

    pub fn parse(text: &str) -> Config {
        let config = text
            .lines()
            .filter_map(|line| line.split_once('='))
            .fold(Config::default(), |config, (key, value)| {
                config.apply(key.trim(), value.trim())
            });
        // Up to 0.2.3 "hub" was what nobody had chosen, so it is the default.
        let is_old = !text.contains("omen_hub_asked=");
        if is_old && config.omen_key == OmenKey::OpenHub {
            return Config {
                omen_key: OmenKey::default(),
                ..config
            };
        }
        config
    }

    pub fn to_text(self) -> String {
        let [cpu, gpu] = self.manual;
        let mut text = format!(
            "theme={}\nmode={}\nfan={}\ncurve={}\nmanual={cpu},{gpu}\n",
            self.theme.key(),
            self.mode
                .and_then(|mode| name_of(&MODES, mode))
                .unwrap_or("none"),
            name_of(&FANS, self.fan).unwrap_or("auto"),
            curve_text(self.curve),
        );
        if let Some(curve) = self.gpu_curve {
            text.push_str(&format!("gpu_curve={}\n", curve_text(curve)));
        }
        let split = if self.split_curves { "on" } else { "off" };
        text.push_str(&format!("split_curves={split}\n"));
        if let Some(name) = name_of(&OMEN_KEYS, self.omen_key) {
            text.push_str(&format!("omen_key={name}\n"));
        }
        let asked = if self.omen_hub_asked { "on" } else { "off" };
        text.push_str(&format!("omen_hub_asked={asked}\n"));
        let rainbow = if self.rainbow { "on" } else { "off" };
        text.push_str(&format!("rainbow={rainbow}\n"));
        text.push_str(&self.hud.to_text());
        text.push_str(&self.panel.to_text());
        text.push_str(&self.phone.to_text());
        if let Some((x, y)) = self.window {
            text.push_str(&format!("window={x},{y}\n"));
        }
        if let Some(key) = self.phone_key {
            text.push_str(&format!("phone_key={}\n", key_text(key)));
        }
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
            Switch::AutoFans,
            Switch::BatteryEco,
            Switch::BatteryLightOff,
            Switch::WinKeyLock,
            Switch::BlockOmenHub,
        ];
        assert!(writes.into_iter().all(|switch| !config.is_on(switch)));
    }

    #[test]
    fn phone_access_is_saved_and_off_by_default() {
        assert_eq!(Config::default().phone_key, None);
        let on = Config {
            phone_key: Some([0xA5; 16]),
            ..Config::default()
        };
        assert_eq!(Config::parse(&on.to_text()), on);
        assert_eq!(Config::parse("phone_key=short").phone_key, None);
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
    fn the_omen_key_opens_omen_gaming_hub_until_the_user_chooses() {
        let first = Config::default();
        assert_eq!(first.omen_key, OmenKey::OmenHub);
        assert!(!first.omen_hub_asked);
        for (this_app, omen_key) in [(true, OmenKey::OpenHub), (false, OmenKey::OmenHub)] {
            let answered = first.with_omen_key_answer(this_app);
            assert_eq!(answered.omen_key, omen_key);
            assert!(answered.omen_hub_asked);
            assert_eq!(Config::parse(&answered.to_text()), answered);
        }
    }

    #[test]
    fn blocking_omen_gaming_hub_takes_only_the_key_that_opened_it() {
        let key_after = |omen_key| {
            let config = Config {
                omen_key,
                ..Config::default()
            };
            config.with_omen_hub_blocked(true).omen_key
        };
        assert_eq!(key_after(OmenKey::OmenHub), OmenKey::OpenHub);
        assert_eq!(key_after(OmenKey::MaxFan), OmenKey::MaxFan);
        let open = Config::default().with_omen_hub_blocked(false);
        assert_eq!(open, Config::default());
    }

    #[test]
    fn the_old_default_for_the_omen_key_is_not_taken_for_a_choice() {
        assert_eq!(Config::parse("omen_key=hub").omen_key, OmenKey::OmenHub);
        assert_eq!(Config::parse("omen_key=fan").omen_key, OmenKey::MaxFan);
        let chosen = Config::parse("omen_key=hub\nomen_hub_asked=off");
        assert_eq!(chosen.omen_key, OmenKey::OpenHub);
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
    fn the_gpu_fan_can_have_its_own_curve() {
        let levels = |levels| Curve { levels };
        let shared = Config {
            curve: levels([20, 25, 30, 40, 50]),
            ..Config::default()
        };
        // Splitting copies the curve; afterwards each one moves alone.
        let split = shared.with_split_curves(true);
        assert_eq!(split.fan_curve(true), shared.curve);
        let quiet = levels([18, 18, 20, 30, 40]);
        let config = split.with_fan_curve(true, quiet);
        assert_eq!(config.fan_curve(false), shared.curve);
        assert_eq!(config.fan_curve(true), quiet);
        assert_eq!(Config::parse(&config.to_text()), config);
        // Joining them keeps the GPU curve for later.
        let joined = config.with_split_curves(false);
        assert_eq!(joined.with_split_curves(true), config);
        assert_eq!(Config::parse(&joined.to_text()), joined);
    }

    #[test]
    fn broken_or_unsafe_values_fall_back_to_defaults() {
        let text = "theme=pink\nmode=turbo\ncurve=50,40,30,20,10\ncurve=1,2\ngpu_curve=9,9\nmanual=5,99\nwinkey_lock=maybe\nnoise";
        assert_eq!(Config::parse(text), Config::default());
    }

    #[test]
    fn window_position_is_saved_and_empty_by_default() {
        assert_eq!(Config::default().window, None);
        let moved = Config {
            window: Some((-1200, 40)),
            ..Config::default()
        };
        assert_eq!(Config::parse(&moved.to_text()), moved);
        assert_eq!(Config::parse("window=12").window, None);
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
