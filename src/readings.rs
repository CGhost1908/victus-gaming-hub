//! Plain values read from the hardware, as the window shows them.

use victushub::history::History;

#[derive(Clone, Default)]
pub struct CpuReading {
    pub package: Option<u32>,
    /// One value per logical processor; empty unless asked for.
    pub cores: Vec<u32>,
    pub clock_mhz: Option<u32>,
    pub watts: Option<f64>,
}

#[derive(Clone, Copy, Default)]
pub struct GpuReading {
    pub temp: u32,
    pub load: u32,
    pub watts: Option<f32>,
    pub clock_mhz: Option<u32>,
    /// (used, total) bytes.
    pub vram: Option<(u64, u64)>,
}

#[derive(Clone, Copy, Default)]
pub struct Power {
    pub on_ac: bool,
    pub percent: Option<u8>,
}

#[derive(Clone, Default)]
pub struct Battery {
    /// mW; positive while charging, negative while discharging.
    pub rate: Option<i64>,
    /// mWh.
    pub full: Option<i64>,
    pub design: Option<i64>,
}

impl Battery {
    pub fn health(&self) -> Option<u32> {
        let (full, design) = (self.full?, self.design?);
        (design > 0).then(|| (full * 100 / design).clamp(0, 100) as u32)
    }
}

#[derive(Clone, Default)]
pub struct Readings {
    pub cpu_load: u32,
    pub cpu: CpuReading,
    /// BIOS chassis sensor.
    pub sensor: Option<u32>,
    pub gpu: Option<GpuReading>,
    pub memory: (u64, u64),
    /// (CPU fan, GPU fan) RPM.
    pub rpm: Option<(u32, u32)>,
    /// (down, up) bytes per second.
    pub network: Option<(u64, u64)>,
    pub disk: Option<(u64, u64)>,
    pub power: Power,
    pub battery: Battery,
    pub adapter: Option<u8>,
}

#[derive(Clone, Copy, Default)]
pub struct Histories {
    pub cpu_temp: History,
    pub gpu_temp: History,
    pub cpu_load: History,
    pub gpu_load: History,
}

#[derive(Clone, Default)]
pub struct Info {
    pub model: String,
    pub cpu: String,
    pub gpu: String,
    pub bios: String,
    /// Product code of the mainboard, such as 8BBE.
    pub board: String,
}

/// One sample, handed from the sampling thread to the window.
#[derive(Clone, Default)]
pub struct Snapshot {
    pub readings: Readings,
    pub history: Histories,
    pub info: Info,
}

/// Whether the PawnIO driver gives the processor's own readings.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CpuDriver {
    Ready,
    NotInstalled,
    /// Installed, but it did not work here; the step and its error.
    Failed(String),
}

impl CpuDriver {
    /// For the device report.
    pub fn report(&self) -> String {
        match self {
            CpuDriver::Ready => "working".into(),
            CpuDriver::NotInstalled => "not installed".into(),
            CpuDriver::Failed(why) => format!("installed, failed: {why}"),
        }
    }
}
