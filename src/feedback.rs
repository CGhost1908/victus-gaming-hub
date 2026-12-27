//! Opens the filled-in device report in the user's browser.

use std::path::{Path, PathBuf};

use victushub::report::Device;
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

use crate::install;
use crate::readings::{CpuDriver, Info, Readings};
use crate::sensors::windows_version;

/// What the app found on this laptop.
pub struct Found<'a> {
    pub info: &'a Info,
    pub readings: &'a Readings,
    pub cpu_driver: &'a CpuDriver,
    /// The top fan level where the BIOS takes levels.
    pub fan_levels: Option<u8>,
    pub settings: String,
    pub omen_hub: bool,
    pub keyboard_color: bool,
    pub backlight: bool,
    pub graphics: bool,
}

impl Found<'_> {
    fn fans(&self) -> String {
        let kind = self.fan_levels.map_or_else(
            || "Auto and Max only".into(),
            |top| format!("levels up to {top}"),
        );
        match self.readings.rpm {
            Some((cpu, gpu)) => format!("{kind}, now {cpu} / {gpu} RPM"),
            None => kind,
        }
    }

    fn device(&self) -> Device {
        Device {
            version: env!("CARGO_PKG_VERSION").into(),
            model: self.info.model.clone(),
            board: self.info.board.clone(),
            bios: self.info.bios.clone(),
            cpu: self.info.cpu.clone(),
            gpu: self.info.gpu.clone(),
            setup: install::source(),
            windows: windows_version().unwrap_or_default(),
            fans: self.fans(),
            settings: self.settings.clone(),
            omen_hub: self.omen_hub,
            pawnio: self.cpu_driver.report(),
            works: vec![
                (
                    "CPU temperature (PawnIO)",
                    self.readings.cpu.package.is_some(),
                ),
                ("Fan speed", self.readings.rpm.is_some()),
                ("GPU readings", self.readings.gpu.is_some()),
                ("Keyboard colour", self.keyboard_color),
                ("Keyboard light on/off", self.backlight),
                ("Graphics mode", self.graphics),
            ],
        }
    }
}

pub fn windows_folder() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
}

fn failed(error: std::io::Error) -> Error {
    Error::new(E_FAIL, error.to_string())
}

/// Opens a page in the user's browser, through Explorer so that it does not
/// run as administrator.
pub fn website(url: &str) -> Result<()> {
    std::process::Command::new(windows_folder().join("explorer.exe"))
        .arg(url)
        .spawn()
        .map_err(failed)?;
    Ok(())
}

/// Writes a shortcut into `folder` and lets Explorer open it. Explorer runs
/// without administrator rights, so the browser does not inherit ours.
pub fn open(found: &Found, folder: &Path) -> Result<()> {
    let shortcut = folder.join("feedback.url");
    let text = format!("[InternetShortcut]\r\nURL={}\r\n", found.device().url());
    std::fs::create_dir_all(folder).map_err(failed)?;
    std::fs::write(&shortcut, text).map_err(failed)?;
    std::process::Command::new(windows_folder().join("explorer.exe"))
        .arg(shortcut)
        .spawn()
        .map_err(failed)?;
    Ok(())
}
