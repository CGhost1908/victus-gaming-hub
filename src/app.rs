//! Application state: what the user picked and what the hardware reports.

use std::path::PathBuf;

use windows::core::Result;

use std::process::Child;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

use victushub::cleaning::Cleaning;
use victushub::config::{Config, FanControl, Switch, fan_key, mode_key};
use victushub::curve::{LEVEL_MIN, Temps, auto_levels, fan_levels};
use victushub::omen::Removal;
use victushub::protocol::{FAN_LEVEL_CEILING, Mode};
use victushub::smooth::Steady;
use victushub::stall::{StallWatch, WARM_CPU};
use victushub::text::{Text, fill};
use victushub::web::Access;

use victushub::color::hue_to_rgb;

use crate::autostart;
use crate::bios::Bios;
use crate::cleaner::{self, Outcome};
pub use crate::command::{Command, Screen};
use crate::command::{CurveFans, fan_text, mode_text, switch_text, theme_text};
use crate::fans::{Fans, Order};
use crate::feedback::{self, Found};
use crate::monitor::CurveSensors;
use crate::phone;
use crate::readings::{CpuDriver, Snapshot};
use crate::sensors;
use crate::system_hooks;

/// Used when the BIOS fan table cannot be read.
const DEFAULT_FAN_MAX: u8 = 55;
/// Fan ticks come every 3 s; settings are refreshed every 90 s, before the
/// BIOS drops manual fan levels (about 2 minutes).
const REAPPLY_EVERY: u32 = 30;
/// Assumed when handing the fans back without a CPU or GPU temperature.
const HANDOVER_TEMP: u32 = 70;
/// Ticks to watch the fans after handing them back: 2.5 minutes, a little
/// longer than the BIOS takes.
const HANDOVER_TICKS: u8 = 50;
/// Lowest level left behind on exit, as nobody watches the heat until the BIOS
/// takes over.
const UNWATCHED_LEVEL: u8 = 30;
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
    /// Whether a phone can connect, and where.
    pub phone: Access,
    /// The Overlay screen shows the side panel's options.
    pub panel_tab: bool,
    /// Whether the driver behind the processor's own readings works.
    pub cpu_driver: CpuDriver,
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
    /// The speeds the app holds by temperature; `None` before the first one.
    speeds: Option<[Steady; 2]>,
    /// The app ran the fans by temperature at the last tick.
    was_driving: bool,
    /// The curve on screen is the GPU fan's own.
    pub gpu_curve_shown: bool,
    /// The bar asks whether the OMEN key should open this app.
    pub offers_omen_key: bool,
    /// A listener of OMEN Gaming Hub was ended since the start.
    pub(crate) took_omen_key: bool,
    /// That listener sets its own mode and fans when it starts, so ours have
    /// to be sent again.
    pub(crate) overridden: bool,
    pub cleaning: Cleaning,
    cleaned: Option<Receiver<Outcome>>,
    pub omen_installed: bool,
    pub omen_removal: Removal,
    /// The program that removes OMEN Gaming Hub, until it is done.
    pub(crate) removing: Option<Child>,
    fans: Fans,
    stall: StallWatch,
    /// Ticks left until the BIOS has surely taken the fans back.
    handover: u8,
}

/// Colour wheel degrees per rainbow step.
const HUE_STEP: f32 = 5.0;

fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    base.join("VictusHub").join("config.txt")
}

fn driver_hint(driver: &CpuDriver) -> &'static str {
    match driver {
        CpuDriver::Ready => "",
        CpuDriver::NotInstalled => Text::NoPawnIo.get(),
        CpuDriver::Failed(_) => Text::PawnIoFailed.get(),
    }
}

impl App {
    pub fn new() -> Result<App> {
        let bios = Bios::connect()?;
        let path = config_path();
        // A missing file just means first start.
        let config = std::fs::read_to_string(&path)
            .map(|text| Config::parse(&text))
            .unwrap_or_default();
        // A choice this laptop cannot follow, saved on another one.
        let levels_only = matches!(config.fan, FanControl::Curve | FanControl::Manual);
        let config = if levels_only && !bios.has_fan_levels() {
            Config {
                fan: FanControl::Auto,
                ..config
            }
        } else {
            config
        };
        let fan_max = bios
            .fan_max_level()
            .unwrap_or(DEFAULT_FAN_MAX)
            .min(FAN_LEVEL_CEILING);
        let mut sensors = CurveSensors::new();
        let cpu_driver = sensors.cpu_driver();
        let hint = driver_hint(&cpu_driver);
        let mut app = App {
            ask_mode: config.mode.is_none(),
            cpu_driver,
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
            phone: Access::default(),
            panel_tab: false,
            hue: 0.0,
            color_table: None,
            on_battery: false,
            ticks: 0,
            speeds: None,
            was_driving: false,
            gpu_curve_shown: false,
            offers_omen_key: false,
            took_omen_key: false,
            overridden: false,
            cleaning: Cleaning::default(),
            cleaned: None,
            omen_installed: false,
            omen_removal: Removal::default(),
            removing: None,
            fans: Fans::default(),
            stall: StallWatch::default(),
            handover: 0,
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
        self.check_omen_hub();
    }

    pub(crate) fn save(&mut self) {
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

    fn set_mode(&mut self, mode: Mode) -> Result<()> {
        // A mode switch can reset the fans.
        self.fans.forget();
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
                self.ask_mode = false;
                self.config = Config {
                    mode: Some(mode),
                    ..self.config
                };
                // A mode switch can reset the fans, so put the choice back.
                self.reapply_fan()?;
                mode_text(mode).get().into()
            }
            Command::Fan(FanControl::Curve | FanControl::Manual) if !self.bios.has_fan_levels() => {
                Text::NoFanLevels.get().into()
            }
            Command::Fan(fan) => {
                let before = self.config.fan;
                self.config = Config { fan, ..self.config };
                self.speeds = None;
                match fan {
                    FanControl::Auto if before == FanControl::Auto => {}
                    FanControl::Auto if !self.drives() => self.release_fans()?,
                    _ => self.reapply_fan()?,
                }
                match fan {
                    FanControl::Auto if self.drives() => Text::FanIsAuto,
                    FanControl::Auto => Text::FanIsBios,
                    FanControl::Max => Text::FanIsMax,
                    FanControl::Curve => Text::FanIsCurve,
                    FanControl::Manual => Text::FanIsManual,
                }
                .get()
                .into()
            }
            Command::Curve(fans) => {
                self.gpu_curve_shown = fans == CurveFans::Gpu;
                self.config = self.config.with_split_curves(fans != CurveFans::Both);
                String::new()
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
            Command::Phone(on) => {
                // The tray opens or closes the port. A new key each time.
                self.config.phone_key = if on { Some(phone::new_key()?) } else { None };
                if on { Text::PhoneOn } else { Text::PhoneNowOff }
                    .get()
                    .into()
            }
            Command::PhoneStyle(style) => {
                self.config.phone = style;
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
                    cpu_driver: &self.cpu_driver,
                    fan_levels: self.bios.has_fan_levels().then_some(self.fan_max),
                    settings: format!(
                        "mode {}, fans {}",
                        self.config.mode.map_or("none", mode_key),
                        fan_key(self.config.fan)
                    ),
                    omen_hub: self.omen_installed,
                    keyboard_color: self.color.is_some(),
                    backlight: self.backlight.is_some(),
                    graphics: self.graphics.is_some(),
                };
                let folder = self.path.parent().unwrap_or(&self.path);
                feedback::open(&found, folder)?;
                Text::FeedbackOpened.get().into()
            }
            Command::OmenHubChoice(this_app) => {
                self.config = self.config.with_omen_key_answer(this_app);
                self.offers_omen_key = false;
                String::new()
            }
            Command::CleanMemory => {
                self.clean_memory();
                String::new()
            }
            Command::RemoveOmenHub => {
                self.remove_omen_hub()?;
                String::new()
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
        if !self.bios.has_fan_levels() {
            return Ok(Text::NoFanLevels.get().into());
        }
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
            // The next tick takes the fans over or hands them back.
            Switch::AutoFans => {}
            Switch::BlockOmenHub => self.apply_omen_block(on),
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

    /// Whether the app sets the fans by temperature. Automatic ones only on the
    /// charger: reading the GPU keeps it awake, which would drain the battery.
    fn drives(&self) -> bool {
        if !self.bios.has_fan_levels() {
            return false;
        }
        match self.config.fan {
            FanControl::Curve => true,
            FanControl::Auto => self.config.is_on(Switch::AutoFans) && !self.on_battery,
            FanControl::Max | FanControl::Manual => false,
        }
    }

    /// Sends the chosen fan setting again, whatever was sent before.
    fn reapply_fan(&mut self) -> Result<()> {
        self.fans.forget();
        match self.config.fan {
            FanControl::Max => self.fans.send(&self.bios, Order::Max),
            FanControl::Manual => {
                let max = self.fan_max.max(LEVEL_MIN);
                let levels = self.config.manual.map(|level| level.clamp(LEVEL_MIN, max));
                self.send_levels(levels)
            }
            FanControl::Auto | FanControl::Curve if self.drives() => match self.speeds {
                Some(speeds) => self.send_levels(speeds.map(|speed| speed.level)),
                None => self.step_fans(),
            },
            // The BIOS is in charge.
            FanControl::Auto | FanControl::Curve => Ok(()),
        }
    }

    fn send_levels(&mut self, levels: [u8; 2]) -> Result<()> {
        self.fans.send(&self.bios, Order::Levels(levels))
    }

    /// What the chosen fan setting asks for at these readings.
    fn wanted_levels(&self, temps: Temps, load: u32) -> Option<[u8; 2]> {
        let config = self.config;
        if config.fan != FanControl::Curve {
            return auto_levels(temps, load, self.fan_max);
        }
        let gpu_curve = config.split_curves.then(|| config.fan_curve(true));
        fan_levels(config.curve, gpu_curve, temps, load, self.fan_max)
    }

    /// The speed the fans run at now, as levels the app could send.
    fn present_levels(&self) -> Option<[u8; 2]> {
        let (cpu, gpu) = self.bios.fan_rpm().ok()?;
        let max = self.fan_max.max(LEVEL_MIN);
        let level = |rpm: u32| u8::try_from(rpm / 100).map_or(max, |l| l.clamp(LEVEL_MIN, max));
        Some([cpu, gpu].map(level))
    }

    /// One step of the fans towards what the temperatures ask for.
    fn step_fans(&mut self) -> Result<()> {
        let (temps, load) = self.sensors.read(&self.bios);
        let Some(wanted) = self.wanted_levels(temps, load) else {
            // Blind: send nothing, and the BIOS takes the fans back by itself.
            return Ok(());
        };
        let speeds: [Steady; 2] = match self.speeds {
            Some(speeds) => std::array::from_fn(|i| speeds[i].next(wanted[i], self.fan_max)),
            None => {
                let present = self.present_levels().unwrap_or(wanted);
                std::array::from_fn(|i| Steady::start(present[i], wanted[i]))
            }
        };
        self.speeds = Some(speeds);
        self.send_levels(speeds.map(|speed| speed.level))
    }

    /// Hands the fans back to the BIOS. No command does that at once: switching
    /// max off leaves them at full speed and level 0 stops them. Both end when
    /// the BIOS's two minute countdown runs out, so a level that suits the
    /// temperature is held until then. (Measured on a Victus 16.)
    fn release_fans(&mut self) -> Result<()> {
        self.release_fans_above(LEVEL_MIN)
    }

    /// The same, no slower than `lowest`.
    fn release_fans_above(&mut self, lowest: u8) -> Result<()> {
        if !self.bios.has_fan_levels() {
            // Max off hands these fans straight back.
            self.speeds = None;
            self.fans.forget();
            return self.bios.set_max_fan(false);
        }
        let temps = self.sensors.temps(&self.bios);
        let assumed = Temps {
            cpu: Some(HANDOVER_TEMP),
            ..Temps::default()
        };
        // The chassis sensor reads high long after the chips have cooled.
        let known = Temps {
            chassis: None,
            ..temps
        };
        let levels = auto_levels(known, 0, self.fan_max)
            .or_else(|| auto_levels(assumed, 0, self.fan_max))
            .unwrap_or([LEVEL_MIN; 2]);
        self.speeds = None;
        self.handover = HANDOVER_TICKS;
        self.fans.forget();
        // Reading the GPU may have opened it only for this.
        self.release_gpu();
        let lowest = lowest.min(self.fan_max);
        self.send_levels(levels.map(|level| level.max(lowest)))
    }

    /// Runs the fans by temperature, or hands them back once that ends.
    fn control_fans(&mut self) -> Result<()> {
        let drives = self.drives();
        let ended = self.was_driving && !drives && self.config.fan == FanControl::Auto;
        self.was_driving = drives;
        if drives {
            self.handover = 0;
            self.step_fans()
        } else if ended && self.handover == 0 {
            self.release_fans()
        } else {
            Ok(())
        }
    }

    /// Gets the fans going again when they stand still although they should
    /// turn: the app set a speed, or the CPU is warm.
    fn watch_fans(&mut self) -> Result<()> {
        let by_app = self.config.fan != FanControl::Auto || self.drives();
        self.handover = self.handover.saturating_sub(1);
        let expected = by_app
            || self.handover > 0
            || self.sensors.cpu_temp().is_some_and(|temp| temp >= WARM_CPU);
        let rpm = if self.stall.wants_reading(expected) {
            self.bios.fan_rpm().ok()
        } else {
            Some((0, 0))
        };
        let forced = self.stall.should_force();
        self.stall = self.stall.next(rpm, expected);
        if self.stall.should_force() {
            self.fans.forget();
            return self.fans.send(&self.bios, Order::Max);
        }
        // Also once full speed got them going, to return to the right speed.
        if !forced && !self.stall.should_retry() {
            return Ok(());
        }
        if by_app {
            self.reapply_fan()
        } else {
            self.release_fans()
        }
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

    fn clean_memory(&mut self) {
        if !self.cleaning.can_start(Instant::now()) {
            return;
        }
        self.cleaned = Some(cleaner::start());
        self.cleaning = Cleaning::Running {
            since: Instant::now(),
        };
    }

    /// Follows a cleaning; false once there is nothing left to animate.
    pub fn follow_cleaning(&mut self) -> bool {
        let now = Instant::now();
        if let Some(receiver) = &self.cleaned {
            let outcome = receiver.try_recv();
            if outcome == Err(TryRecvError::Empty) {
                return true;
            }
            self.cleaned = None;
            self.cleaning = match outcome {
                Ok((before, after)) => {
                    // At once, not only with the next reading.
                    self.monitor.readings.memory.0 = after;
                    Cleaning::Done {
                        before,
                        after,
                        at: now,
                    }
                }
                Err(_) => Cleaning::Idle,
            };
        }
        let used = self.monitor.readings.memory.0;
        self.cleaning = self.cleaning.with_reading(used).at(now);
        self.cleaning != Cleaning::Idle
    }

    /// Background upkeep, every 3 seconds.
    pub fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        // The hint and the button go once PawnIO has been installed.
        if self.cpu_driver != CpuDriver::Ready {
            let state = self.sensors.cpu_driver();
            if self.message == driver_hint(&self.cpu_driver) {
                self.message = driver_hint(&state).into();
            }
            self.cpu_driver = state;
        }
        self.check_power();
        self.check_omen_hub();
        self.follow_omen_removal();
        let mut result = self.control_fans();
        let overridden = std::mem::take(&mut self.overridden);
        if overridden || self.ticks.is_multiple_of(REAPPLY_EVERY) {
            // Balanced lasts by itself unless something else has set a mode.
            let mode = self.effective_mode();
            if let Some(mode) = mode.filter(|m| overridden || *m != Mode::Balanced) {
                result = result.and(self.bios.set_mode(mode));
            }
            result = result.and(self.reapply_fan());
        }
        result = result.and(self.watch_fans());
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
        if !self.drives() {
            self.sensors.release_gpu();
        }
    }

    /// Moves one point of the curve on screen.
    pub fn drag_curve(&mut self, index: usize, level: u8) {
        let gpu = self.gpu_curve_shown;
        let curve = self.config.fan_curve(gpu);
        let moved = curve.with_point(index, level, self.fan_max);
        self.config = self.config.with_fan_curve(gpu, moved);
    }

    /// Stores a dragged curve; applies it at once when the curve is active.
    pub fn commit_curve(&mut self) {
        if self.config.fan == FanControl::Curve
            && let Err(error) = self.step_fans()
        {
            self.message = self.error_text(&error);
        }
        self.save();
    }

    /// Hands the fans back to the BIOS before exiting.
    pub fn shutdown(&mut self) {
        system_hooks::lock_windows_key(false);
        // Also while the BIOS is still about to take over from an earlier choice.
        let ours = self.config.fan != FanControl::Auto || self.drives() || self.handover > 0;
        if ours && self.release_fans_above(UNWATCHED_LEVEL).is_err() {
            // Failing twice, the BIOS still takes the fans back after ~2 min.
            let _ = self.release_fans_above(UNWATCHED_LEVEL);
        }
    }
}
