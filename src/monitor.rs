//! Everything the window shows, sampled every two seconds while it is open.

use std::time::Instant;
use victushub::heat::Temps;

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

/// The few sensors the fan curve needs, owned by the UI thread.
pub struct CurveSensors {
    cpu: Driver,
    gpu: Option<Gpu>,
    times: (u64, u64),
}

impl CurveSensors {
    pub fn new() -> CurveSensors {
        CurveSensors {
            cpu: Driver::new(),
            gpu: None,
            times: sensors::cpu_times(),
        }
    }

    /// Looks for the driver again if it was missing.
    pub fn has_cpu_sensor(&mut self) -> bool {
        self.cpu.sensor().is_some()
    }

    /// Every temperature that answers, each on its own.
    pub fn temps(&mut self, bios: &Bios) -> Temps {
        let cpu = self
            .cpu
            .sensor()
            .and_then(|sensor| sensor.sample(false).package);
        if self.gpu.is_none() {
            self.gpu = Gpu::open();
        }
        let gpu = self
            .gpu
            .as_ref()
            .and_then(Gpu::read)
            .map(|reading| reading.temp);
        let chassis = bios.sensor_temp().ok();
        Temps { cpu, gpu, chassis }
    }

    /// (temperature, load). The load is 0 when the real CPU temperature is
    /// known, so the curve does not guess from it.
    pub fn read(&mut self, bios: &Bios) -> Option<(u32, u32)> {
        let now = sensors::cpu_times();
        let load = sensors::cpu_load(self.times, now);
        self.times = now;
        let Temps { cpu, gpu, chassis } = self.temps(bios);
        let temp = [cpu, gpu, chassis].into_iter().flatten().max()?;
        Some((temp, if cpu.is_some() { 0 } else { load }))
    }

    /// Lets the GPU sleep; it is opened again when needed.
    pub fn release_gpu(&mut self) {
        self.gpu = None;
    }
}
