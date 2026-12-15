//! What the user can ask for, and the text key that names each thing.

use victushub::config::{FanControl, OmenKey, Switch, Theme};
use victushub::hudstyle::HudStyle;
use victushub::panelstyle::PanelStyle;
use victushub::protocol::Mode;
use victushub::text::Text;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Screen {
    #[default]
    Panel,
    Hardware,
    Performance,
    Light,
    System,
    Overlay,
    Settings,
}

impl Screen {
    pub const ALL: [Screen; 7] = [
        Screen::Panel,
        Screen::Hardware,
        Screen::Performance,
        Screen::Light,
        Screen::System,
        Screen::Overlay,
        Screen::Settings,
    ];

    pub fn text(self) -> Text {
        match self {
            Screen::Panel => Text::Panel,
            Screen::Hardware => Text::Hardware,
            Screen::Performance => Text::Performance,
            Screen::Light => Text::KeyboardLight,
            Screen::System => Text::System,
            Screen::Overlay => Text::Overlay,
            Screen::Settings => Text::Settings,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Screen(Screen),
    Mode(Mode),
    Fan(FanControl),
    Theme(Theme),
    Graphics(u8),
    Backlight(bool),
    Color([u8; 3]),
    /// Cycle the keyboard light through all colours.
    Rainbow,
    /// 0 = CPU fan, 1 = GPU fan.
    SelectFan(usize),
    FanStep(usize, i8),
    Switch(Switch, bool),
    OmenKey(OmenKey),
    Autostart(bool),
    /// A new look for the performance bar.
    Hud(HudStyle),
    /// A new look for the side panel.
    Panel(PanelStyle),
    /// The Overlay screen's tab: true shows the side panel's options.
    OverlayTab(bool),
    /// Handled by the overlay window itself.
    OpenApp,
    CloseOverlay,
    /// Open the filled-in device report in the browser.
    Feedback,
    /// Opens the PawnIO website; the user installs the driver themselves.
    GetPawnIo,
}

pub fn mode_text(mode: Mode) -> Text {
    match mode {
        Mode::Eco => Text::Eco,
        Mode::Balanced => Text::Balanced,
        Mode::Performance => Text::Performance,
    }
}

pub fn fan_text(fan: usize) -> Text {
    [Text::CpuFan, Text::GpuFan][fan.min(1)]
}

pub fn omen_key_text(action: OmenKey) -> Text {
    match action {
        OmenKey::OpenHub => Text::OmenOpen,
        OmenKey::CycleMode => Text::OmenCycle,
        OmenKey::MaxFan => Text::MaxFanToggle,
        OmenKey::Nothing => Text::OmenNothing,
    }
}

pub fn theme_text(theme: Theme) -> Text {
    match theme {
        Theme::Blue => Text::ThemeBlue,
        Theme::Fire => Text::ThemeFire,
        Theme::Neon => Text::ThemeNeon,
        Theme::Green => Text::ThemeGreen,
    }
}

pub fn switch_text(switch: Switch) -> Text {
    match switch {
        Switch::WinKeyLock => Text::WinKeyLock,
        Switch::PowerSync => Text::PowerSync,
        Switch::BatteryEco => Text::BatteryEco,
        Switch::BatteryLightOff => Text::BatteryLight,
        Switch::Overlay => Text::OverlaySwitch,
        Switch::Hud => Text::HudSwitch,
        Switch::TrayIcon => Text::TraySwitch,
        Switch::HeatGuard => Text::HeatGuardSwitch,
    }
}

pub fn adapter_text(status: u8) -> Text {
    match status {
        1 => Text::AdapterOk,
        2 => Text::AdapterLow,
        3 => Text::AdapterBattery,
        4 => Text::AdapterFault,
        _ => Text::Unknown,
    }
}
