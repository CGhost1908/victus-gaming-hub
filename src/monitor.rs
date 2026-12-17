//! Everything the window shows, sampled every two seconds while it is open.

use std::time::{Duration, Instant};
use victushub::curve::Temps;
use victushub::smooth::{Recent, Trend};

use crate::bios::Bios;
use crate::pawn::Driver;
use crate::readings::{Battery, Histories, Info, Readings, Snapshot};
use crate::sensors::{self, Gpu};

pub struct Monitor {
    gpu: Option<Gpu>,
    cpu: Driver,
    sample_times: (u64, u64),
    network: Option<((u64, u64), Instant)>,
    pub readings: Readings,
    pub history: Histories,
    pub info: Info,
}

fn rate(before: u64, after: u64, seconds: f64) -> u64 {
    (after.saturating_sub(before) as f64 / seconds.max(0.001)) as u64
}

impl Monitor {
    pub fn new(bios: &Bios) -> Monitor {
        let text = |key: &str, value: &str| sensors::hardware_text(key, value).unwrap_or_default();
        let info = Info {
            model: text(r"\BIOS", "SystemProductName"),
            cpu: text(r"\CentralProcessor\0", "ProcessorNameString"),
            gpu: String::new(),
            bios: text(r"\BIOS", "BIOSVersion"),
            board: text(r"\BIOS", "BaseBoardProduct"),
        };
        let battery = Battery {
            rate: None,
            full: bios.wmi_number("BatteryFullChargedCapacity", "FullChargedCapacity"),
            design: bios.wmi_number("BatteryStaticData", "DesignedCapacity"),
        };
        Monitor {
            gpu: None,
            cpu: Driver::new(),
            sample_times: sensors::cpu_times(),
            network: None,
            readings: Readings {
                battery,
                power: sensors::power(),
                ..Readings::default()
            },
            history: Histories::default(),
            info,
        }
    }

    fn gpu(&mut self) -> Option<&Gpu> {
        if self.gpu.is_none() {
            self.gpu = Gpu::open();
            if let Some(gpu) = &self.gpu {
                self.info.gpu = gpu.name.clone();
            }
        }
        self.gpu.as_ref()
    }

    fn network_rate(&mut self) -> Option<(u64, u64)> {
        let now = (sensors::network_bytes(), Instant::now());
        let previous = self.network.replace(now)?;
        let seconds = now.1.duration_since(previous.1).as_secs_f64();
        Some((
            rate(previous.0.0, now.0.0, seconds),
            rate(previous.0.1, now.0.1, seconds),
        ))
    }

    /// Battery charge (+) or discharge (-) rate in mW.
    fn battery_rate(bios: &Bios) -> Option<i64> {
        let charge = bios.wmi_number("BatteryStatus", "ChargeRate").unwrap_or(0);
        let discharge = bios.wmi_number("BatteryStatus", "DischargeRate");
        match (charge, discharge) {
            (c, _) if c > 0 => Some(c),
            (_, Some(d)) => Some(-d),
            _ => None,
        }
    }

    pub fn sample(&mut self, bios: &Bios) {
        let now = sensors::cpu_times();
        let cpu_load = sensors::cpu_load(self.sample_times, now);
        self.sample_times = now;
        let cpu = self
            .cpu
            .sensor()
            .map(|sensor| sensor.sample(true))
            .unwrap_or_default();
        let gpu = self.gpu().and_then(Gpu::read);
        let readings = Readings {
            cpu_load,
            cpu,
            sensor: bios.sensor_temp().ok(),
            gpu,
            memory: sensors::memory(),
            rpm: bios.fan_rpm().ok(),
            network: self.network_rate(),
            disk: sensors::disk_space(),
            power: sensors::power(),
            battery: Battery {
                rate: Self::battery_rate(bios),
                ..self.readings.battery.clone()
            },
            adapter: bios.adapter_status().ok(),
        };
        let history = &mut self.history;
        if let Some(temp) = readings.cpu.package.or(readings.sensor) {
            history.cpu_temp.push(temp as f32);
        }
        history.cpu_load.push(cpu_load as f32);
        if let Some(gpu) = readings.gpu {
            history.gpu_temp.push(gpu.temp as f32);
            history.gpu_load.push(gpu.load as f32);
        }
        self.readings = readings;
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            readings: self.readings.clone(),
            history: self.history,
            info: self.info.clone(),
        }
    }
}

/// Older readings say nothing about the present.
const STALE: Duration = Duration::from_secs(10);

/// The few sensors the fan curve needs, owned by the UI thread.
pub struct CurveSensors {
    cpu: Driver,
    gpu: Option<Gpu>,
    times: (u64, u64),
    /// The latest readings, to see past short jumps.
    cpu_trend: Trend,
    gpu_recent: Recent<5>,
    chassis_recent: Recent<5>,
    load: Recent<5>,
    last: Instant,
}

impl CurveSensors {
    pub fn new() -> CurveSensors {
        CurveSensors {
            cpu: Driver::new(),
            gpu: None,
            times: sensors::cpu_times(),
            cpu_trend: Trend::default(),
            gpu_recent: Recent::default(),
            chassis_recent: Recent::default(),
            load: Recent::default(),
            last: Instant::now(),
        }
    }

    /// Looks for the driver again if it was missing.
    pub fn has_cpu_sensor(&mut self) -> bool {
        self.cpu.sensor().is_some()
    }

    /// Every temperature that answers, each on its own and without its short
    /// jumps.
    pub fn temps(&mut self, bios: &Bios) -> Temps {
        let cpu = self.cpu_temp();
        if self.gpu.is_none() {
            self.gpu = Gpu::open();
        }
        let gpu = self
            .gpu
            .as_ref()
            .and_then(Gpu::read)
            .map(|reading| reading.temp);
        let chassis = bios.sensor_temp().ok();
        if self.last.elapsed() > STALE {
            self.cpu_trend = Trend::default();
            self.gpu_recent = Recent::default();
            self.chassis_recent = Recent::default();
        }
        self.last = Instant::now();
        self.cpu_trend = self.cpu_trend.with(cpu);
        self.gpu_recent = self.gpu_recent.with(gpu);
        self.chassis_recent = self.chassis_recent.with(chassis);
        Temps {
            cpu: self.cpu_trend.value(),
            gpu: self.gpu_recent.median(),
            chassis: self.chassis_recent.median(),
        }
    }

    /// The CPU temperature alone, which leaves a sleeping GPU asleep.
    pub fn cpu_temp(&mut self) -> Option<u32> {
        self.cpu.sensor()?.sample(false).package
    }

    /// What a fan curve works from: the temperatures and the CPU load.
    pub fn read(&mut self, bios: &Bios) -> (Temps, u32) {
        let now = sensors::cpu_times();
        let load = sensors::cpu_load(self.times, now);
        self.times = now;
        self.load = self.load.with(Some(load));
        let load = self.load.median().unwrap_or(load);
        (self.temps(bios), load)
    }

    /// Lets the GPU sleep; it is opened again when needed.
    pub fn release_gpu(&mut self) {
        self.gpu = None;
    }
}
