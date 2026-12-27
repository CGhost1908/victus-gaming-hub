//! What the user can ask for, and the text key that names each thing.

use victushub::config::{FanControl, OmenKey, Switch, Theme};
use victushub::hudstyle::HudStyle;
use victushub::panelstyle::PanelStyle;
use victushub::phonestyle::PhoneStyle;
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
    Phone,
    Settings,
}

impl Screen {
    pub const ALL: [Screen; 8] = [
        Screen::Panel,
        Screen::Hardware,
        Screen::Performance,
        Screen::Light,
        Screen::System,
        Screen::Overlay,
        Screen::Phone,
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
            Screen::Phone => Text::Phone,
            Screen::Settings => Text::Settings,
        }
    }
}

/// Which fans the curve on screen is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CurveFans {
    Both,
    Cpu,
    Gpu,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Screen(Screen),
    Mode(Mode),
    Fan(FanControl),
    /// One curve for both fans, or the curve of one of them.
    Curve(CurveFans),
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
    /// Answer to the bar that offers the OMEN key to this app.
    OmenHubChoice(bool),
    /// Takes unused memory back from every program.
    CleanMemory,
    /// Asks for a second click, then uninstalls OMEN Gaming Hub.
    RemoveOmenHub,
    Autostart(bool),
    /// Lets phones on the same network in, or locks them all out.
    Phone(bool),
    /// What the phone page shows and allows.
    PhoneStyle(PhoneStyle),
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
        OmenKey::OmenHub => Text::OmenOther,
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
        Switch::AutoFans => Text::AutoFansSwitch,
        Switch::BlockOmenHub => Text::BlockOmenHubSwitch,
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
