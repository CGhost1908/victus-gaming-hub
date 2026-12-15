//! Application state: what the user picked and what the hardware reports.

use std::path::PathBuf;

use windows::core::Result;

use victushub::brand;
use victushub::config::{Config, FanControl, Switch};
use victushub::curve::LEVEL_MIN;
use victushub::heat::HeatGuard;
use victushub::protocol::{FAN_LEVEL_CEILING, Mode};
use victushub::text::{Text, fill};

use victushub::color::hue_to_rgb;

use crate::autostart;
use crate::bios::Bios;
pub use crate::command::{Command, Screen};
use crate::command::{fan_text, mode_text, switch_text, theme_text};
use crate::feedback::{self, Found};
use crate::monitor::CurveSensors;
use crate::readings::Snapshot;
use crate::sensors;
use crate::system_hooks;

/// Used when the BIOS fan table cannot be read.
const DEFAULT_FAN_MAX: u8 = 55;
/// Fan ticks come every 3 s; settings are refreshed every 90 s, before the
/// BIOS drops manual fan levels (about 2 minutes).
const REAPPLY_EVERY: u32 = 30;
/// Assumed when handing the fans back without a CPU or GPU temperature.
const HANDOVER_TEMP: u32 = 70;
/// One press of + or - on a fan, in hundreds of RPM.
const FAN_STEP: u8 = 2;

pub struct App {
    bios: Bios,
    pub config: Config,
    path: PathBuf,
    pub fan_max: u8,
    /// Latest sample from the sampling thread; empty until the window opens.
    pub monitor: Snapshot,
    sensors: CurveSensors,
    pub graphics: Option<u8>,
    pub backlight: Option<bool>,
    pub color: Option<[u8; 3]>,
    pub message: String,
    pub screen: Screen,
    pub selected_fan: usize,
    /// Whether the logon task exists.
    pub autostart: bool,
    /// The Overlay screen shows the side panel's options.
    pub panel_tab: bool,
    /// The driver behind the processor's own readings was not found.
    pub pawnio_missing: bool,
    /// No mode chosen yet: the window asks for one and shows nothing else.
    pub ask_mode: bool,
    /// The choice under the pointer while asking.
    pub hovered_mode: Option<Mode>,
    /// Where the rainbow effect is on the colour wheel, in degrees.
    hue: f32,
    /// Colour table reused by the rainbow effect.
    color_table: Option<Vec<u8>>,
    /// Battery overrides are active (Eco mode, light off).
    on_battery: bool,
    ticks: u32,
    /// Holds the automatic fans at full speed while the machine is too hot.
    heat: HeatGuard,
}

/// Colour wheel degrees per rainbow step.
const HUE_STEP: f32 = 5.0;

fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    base.join("VictusHub").join("config.txt")
}

impl App {
    pub fn new() -> Result<App> {
        // The first thing a computer that is not a Victus fails at.
        let bios = Bios::connect().map_err(|error| {
            let message = format!("{}\n\n{}", Text::NotSupported.get(), error.message());
            windows::core::Error::new(error.code(), message)
        })?;
        let path = config_path();
        // A missing file just means first start.
        let config = std::fs::read_to_string(&path)
            .map(|text| Config::parse(&text))
            .unwrap_or_default();
        let fan_max = bios
            .fan_max_level()
            .unwrap_or(DEFAULT_FAN_MAX)
            .min(FAN_LEVEL_CEILING);
        let mut sensors = CurveSensors::new();
        let hint = if sensors.has_cpu_sensor() {
            ""
        } else {
            Text::NoPawnIo.get()
        };
        let mut app = App {
            ask_mode: config.mode.is_none(),
            pawnio_missing: !sensors.has_cpu_sensor(),
            hovered_mode: None,
            graphics: bios.graphics_mode().ok(),
            backlight: bios.backlight_on().ok(),
            color: bios.keyboard_color().ok(),
            bios,
            config,
            path,
            fan_max,
            monitor: Snapshot::default(),
            sensors,
            message: hint.into(),
            screen: Screen::default(),
            selected_fan: 0,
            autostart: autostart::is_enabled(),
            panel_tab: false,
            hue: 0.0,
            color_table: None,
            on_battery: false,
            ticks: 0,
            heat: HeatGuard::default(),
        };
        app.restore_saved();
        Ok(app)
    }

    fn error_text(&self, error: &windows::core::Error) -> String {
        fill(Text::ErrorPrefix.get(), &[&error.message()])
    }

    fn restore_saved(&mut self) {
        system_hooks::lock_windows_key(self.config.is_on(Switch::WinKeyLock));
        let mode = self.effective_mode().map_or(Ok(()), |m| self.set_mode(m));
        if let Err(error) = mode.and_then(|()| self.reapply_fan()) {
            self.message = self.error_text(&error);
        }
        self.check_power();
    }

    fn save(&mut self) {
        let written = self
            .path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&self.path, self.config.to_text()));
        if let Err(error) = written {
            self.message = fill(Text::SaveFailed.get(), &[&error.to_string()]);
        }
    }

    /// The saved mode, or Eco while the battery rule is active.
    fn effective_mode(&self) -> Option<Mode> {
        if self.on_battery && self.config.is_on(Switch::BatteryEco) {
            Some(Mode::Eco)
        } else {
            self.config.mode
        }
    }

    fn set_mode(&self, mode: Mode) -> Result<()> {
        self.bios.set_mode(mode)?;
        if self.config.is_on(Switch::PowerSync) {
            // Only works on the Balanced power plan; the BIOS mode is set anyway.
            system_hooks::sync_power_mode(mode);
        }
        Ok(())
    }

    /// Runs a user command and returns the text to show.
    pub fn run(&mut self, command: Command) -> String {
        if let Command::Screen(screen) = command {
            self.screen = screen;
            return self.message.clone();
        }
        if let Command::OverlayTab(panel) = command {
            self.panel_tab = panel;
            return self.message.clone();
        }
        self.message = match self.apply(command) {
            Ok(text) => text,
            Err(error) => self.error_text(&error),
        };
        self.save();
        self.message.clone()
    }

    fn apply(&mut self, command: Command) -> Result<String> {
        Ok(match command {
            Command::Screen(_) | Command::OverlayTab(_) => String::new(),
            Command::Mode(mode) => {
                self.set_mode(mode)?;
                let first_answer = std::mem::replace(&mut self.ask_mode, false);
                self.config = Config {
                    mode: Some(mode),
                    ..self.config
                };
                // A mode switch can reset the fans, so put the choice back.
                self.reapply_fan()?;
                // The mode is chosen either way, so a failure is only reported.
                let failure = (first_answer && brand::AUTOSTART_ON_FIRST_START)
                    .then(autostart::enable)
                    .and_then(|enabled| {
                        self.autostart = enabled.is_ok();
                        enabled.err()
                    });
                match failure {
                    Some(error) => self.error_text(&error),
                    None => mode_text(mode).get().into(),
                }
            }
            Command::Fan(fan) => {
                let before = self.config.fan;
                let boosted = self.heat.active;
                self.config = Config { fan, ..self.config };
                // A new choice replaces whatever the guard was doing.
                self.heat = HeatGuard::default();
                match fan {
                    FanControl::Auto if before == FanControl::Auto && !boosted => {}
                    FanControl::Auto => self.release_fans()?,
                    _ => self.reapply_fan()?,
                }
                match fan {
                    FanControl::Auto => Text::FanIsAuto,
                    FanControl::Max => Text::FanIsMax,
                    FanControl::Curve => Text::FanIsCurve,
                    FanControl::Manual => Text::FanIsManual,
                }
                .get()
                .into()
            }
            Command::Theme(theme) => {
                self.config = Config {
                    theme,
                    ..self.config
                };
                fill(Text::ThemeChanged.get(), &[theme_text(theme).get()])
            }
            Command::Graphics(mode) => {
                self.bios.set_graphics_mode(mode)?;
                self.graphics = Some(mode);
                Text::GraphicsSaved.get().into()
            }
            Command::Backlight(on) => {
                self.bios.set_backlight(on)?;
                self.backlight = Some(on);
                if !on {
                    self.config.rainbow = false;
                }
                if on { Text::LightOn } else { Text::LightOff }.get().into()
            }
            Command::Color(rgb) => {
                self.config.rainbow = false;
                self.bios.set_keyboard_color(rgb)?;
                self.light_up()?;
                self.color = Some(rgb);
                Text::ColorChanged.get().into()
            }
            Command::Rainbow => {
                self.light_up()?;
                self.color_table = Some(self.bios.color_table()?);
                self.config.rainbow = true;
                Text::Rainbow.get().into()
            }
            Command::SelectFan(fan) => {
                self.selected_fan = fan.min(1);
                String::new()
            }
            Command::FanStep(fan, direction) => self.step_fan(fan.min(1), direction)?,
            Command::Switch(switch, on) => self.set_switch(switch, on)?,
            Command::Hud(style) => {
                self.config.hud = style;
                String::new()
            }
            Command::Panel(style) => {
                self.config.panel = style;
                String::new()
            }
            Command::Autostart(on) => {
                if on {
                    autostart::enable()?;
                } else {
                    autostart::disable()?;
                }
                self.autostart = on;
                String::new()
            }
            Command::OpenApp | Command::CloseOverlay => String::new(),
            Command::GetPawnIo => {
                feedback::website("https://pawnio.eu")?;
                String::new()
            }
            Command::Feedback => {
                let found = Found {
                    info: &self.monitor.info,
                    readings: &self.monitor.readings,
                    keyboard_color: self.color.is_some(),
                    backlight: self.backlight.is_some(),
                    graphics: self.graphics.is_some(),
                };
                let folder = self.path.parent().unwrap_or(&self.path);
                feedback::open(&found, folder)?;
                Text::FeedbackOpened.get().into()
            }
            Command::OmenKey(omen_key) => {
                self.config = Config {
                    omen_key,
                    ..self.config
                };
                String::new()
            }
        })
    }

    fn step_fan(&mut self, fan: usize, direction: i8) -> Result<String> {
        let mut manual = self.config.manual;
        if self.config.fan != FanControl::Manual {
            // Start from what the fans do now, so the first press is gentle.
            if let Some((cpu, gpu)) = self.monitor.readings.rpm {
                manual = [cpu, gpu].map(|rpm| (rpm / 100).min(255) as u8);
            }
        }
        let max = self.fan_max.max(LEVEL_MIN);
        let level = if direction >= 0 {
            manual[fan].saturating_add(FAN_STEP)
        } else {
            manual[fan].saturating_sub(FAN_STEP)
        };
        manual = std::array::from_fn(|i| {
            let value = if i == fan { level } else { manual[i] };
            value.clamp(LEVEL_MIN, max)
        });
        self.config = Config {
            fan: FanControl::Manual,
            manual,
            ..self.config
        };
        self.reapply_fan()?;
        let rpm = (u32::from(manual[fan]) * 100).to_string();
        Ok(fill(Text::FanTarget.get(), &[fan_text(fan).get(), &rpm]))
    }

    /// Turns the keyboard light on if the user had it off.
    fn light_up(&mut self) -> Result<()> {
        if self.backlight == Some(false) {
            self.bios.set_backlight(true)?;
            self.backlight = Some(true);
        }
        Ok(())
    }

    /// Moves the rainbow effect one step; true when the colour changed.
    pub fn rainbow_step(&mut self) -> bool {
        let dark = self.on_battery && self.config.is_on(Switch::BatteryLightOff);
        if !self.config.rainbow || self.backlight == Some(false) || dark {
            return false;
        }
        if self.color_table.is_none() {
            self.color_table = self.bios.color_table().ok();
        }
        let Some(table) = self.color_table.as_deref() else {
            return false;
        };
        self.hue = (self.hue + HUE_STEP) % 360.0;
        let rgb = hue_to_rgb(self.hue);
        match self.bios.write_color(table, rgb) {
            Ok(()) => {
                self.color = Some(rgb);
                true
            }
            Err(error) => {
                self.message = self.error_text(&error);
                false
            }
        }
    }

    fn set_switch(&mut self, switch: Switch, on: bool) -> Result<String> {
        self.config = self.config.with(switch, on);
        match switch {
            Switch::WinKeyLock => {
                if !system_hooks::lock_windows_key(on) {
                    self.config = self.config.with(switch, false);
                    return Ok(Text::WinKeyFailed.get().into());
                }
            }
            // The tray registers or releases the hotkey.
            Switch::Overlay | Switch::Hud | Switch::TrayIcon => {}
            // Turned on it acts at the next tick; turned off it lets go now.
            Switch::HeatGuard => {
                if !on && self.heat.active {
                    self.release_fans()?;
                }
                self.heat = HeatGuard::default();
            }
            Switch::PowerSync => {
                if on && let Some(mode) = self.effective_mode() {
                    system_hooks::sync_power_mode(mode);
                }
            }
            Switch::BatteryEco | Switch::BatteryLightOff => {
                // Apply or undo the rule now if already on battery.
                if self.on_battery {
                    self.on_battery = false;
                    self.check_power();
                }
            }
        }
        let state = if on { Text::SwitchOn } else { Text::SwitchOff };
        Ok(fill(state.get(), &[switch_text(switch).get()]))
    }

    fn reapply_fan(&mut self) -> Result<()> {
        match self.config.fan {
            // Sending the mode again would drop the guard's full speed.
            FanControl::Auto if self.heat.active => self.bios.set_max_fan(true),
            FanControl::Auto => Ok(()),
            FanControl::Max => self.bios.set_max_fan(true),
            FanControl::Curve => self.step_curve(),
            FanControl::Manual => {
                let max = self.fan_max.max(LEVEL_MIN);
                let levels = self.config.manual.map(|level| level.clamp(LEVEL_MIN, max));
                self.bios.set_fan_levels(levels)
            }
        }
    }

    fn step_curve(&mut self) -> Result<()> {
        let Some((temp, load)) = self.sensors.read(&self.bios) else {
            // Blind: send nothing, and the BIOS takes the fans back by itself.
            return Ok(());
        };
        let level = self.config.curve.level(temp, load, self.fan_max);
        self.bios.set_fan_levels([level, level])
    }

    /// Hands the fans back to the BIOS. No command does that at once: switching
    /// max off leaves them at full speed and level 0 stops them. Both end when
    /// the BIOS's two minute countdown runs out, so a level that suits the
    /// temperature is held until then. (Measured on a Victus 16.)
    fn release_fans(&mut self) -> Result<()> {
        let temps = self.sensors.temps(&self.bios);
        let hottest = [temps.cpu, temps.gpu].into_iter().flatten().max();
        let temp = hottest.unwrap_or(HANDOVER_TEMP);
        let level = self.config.curve.level(temp, 0, self.fan_max);
        self.bios.set_fan_levels([level, level])
    }

    /// Full speed for automatic fans on a hot machine. Only on the charger:
    /// reading the GPU keeps it awake, which would drain the battery.
    fn guard_heat(&mut self) -> Result<()> {
        let wanted = self.config.is_on(Switch::HeatGuard)
            && self.config.fan == FanControl::Auto
            && (!self.on_battery || self.heat.active);
        if !wanted {
            return Ok(());
        }
        let next = self.heat.next(self.sensors.temps(&self.bios));
        if next.active != self.heat.active {
            if next.active {
                self.bios.set_max_fan(true)?;
            } else {
                self.release_fans()?;
            }
            let text = if next.active {
                Text::HeatGuardOn
            } else {
                Text::HeatGuardOff
            };
            self.message = text.get().into();
        }
        self.heat = next;
        Ok(())
    }

    /// Applies or lifts the battery rules when the charger is plugged or pulled.
    fn check_power(&mut self) {
        let on_battery = !sensors::power().on_ac;
        if on_battery == self.on_battery {
            return;
        }
        self.on_battery = on_battery;
        let mut result = self.effective_mode().map_or(Ok(()), |m| self.set_mode(m));
        if self.config.is_on(Switch::BatteryLightOff) && self.backlight == Some(true) {
            // `backlight` keeps the user's choice; only the hardware is switched.
            result = result.and(self.bios.set_backlight(!on_battery));
        }
        self.message = match result {
            Ok(()) if on_battery => Text::ToBattery.get().into(),
            Ok(()) => Text::ToCharger.get().into(),
            Err(error) => self.error_text(&error),
        };
    }

    /// Background upkeep, every 3 seconds.
    pub fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        // The hint and the button go once PawnIO has been installed.
        if self.pawnio_missing && self.sensors.has_cpu_sensor() {
            self.pawnio_missing = false;
            if self.message == Text::NoPawnIo.get() {
                self.message.clear();
            }
        }
        self.check_power();
        let mut result = self.guard_heat();
        if self.config.fan == FanControl::Curve {
            result = result.and(self.step_curve());
        }
        if self.ticks.is_multiple_of(REAPPLY_EVERY) {
            if let Some(mode) = self.effective_mode().filter(|m| *m != Mode::Balanced) {
                result = result.and(self.bios.set_mode(mode));
            }
            result = result.and(self.reapply_fan());
        }
        if let Err(error) = result {
            self.message = self.error_text(&error);
        }
    }

    /// Takes a new sample from the sampling thread.
    pub fn update(&mut self, snapshot: Snapshot) {
        self.monitor = snapshot;
    }

    /// Lets the GPU sleep once nothing needs its temperature.
    pub fn release_gpu(&mut self) {
        if self.config.fan != FanControl::Curve && !self.config.is_on(Switch::HeatGuard) {
            self.sensors.release_gpu();
        }
    }

    /// Stores a dragged curve; applies it at once when the curve is active.
    pub fn commit_curve(&mut self) {
        if self.config.fan == FanControl::Curve
            && let Err(error) = self.step_curve()
        {
            self.message = self.error_text(&error);
        }
        self.save();
    }

    /// Hands the fans back to the BIOS before exiting.
    pub fn shutdown(&mut self) {
        system_hooks::lock_windows_key(false);
        if self.config.fan != FanControl::Auto || self.heat.active {
            // If this fails the BIOS takes the fans back by itself after ~2 min.
            let _ = self.release_fans();
        }
    }
}
