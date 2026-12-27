//! CPU load, memory, network, disk, battery and NVIDIA GPU readings.

use windows::Win32::Foundation::{FILETIME, FreeLibrary, HMODULE};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::{HSTRING, PCSTR, s, w};

use crate::readings::{GpuReading, Power};

type Device = *mut std::ffi::c_void;

const CLOCK_GRAPHICS: u32 = 0;
const NAME_LEN: usize = 96;

#[repr(C)]
struct Utilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default)]
struct Memory {
    total: u64,
    free: u64,
    used: u64,
}

/// NVML session. Holding one keeps the GPU awake, so drop it when idle.
pub struct Gpu {
    library: HMODULE,
    device: Device,
    pub name: String,
    temperature: unsafe extern "C" fn(Device, u32, *mut u32) -> u32,
    utilization: unsafe extern "C" fn(Device, *mut Utilization) -> u32,
    power: Option<unsafe extern "C" fn(Device, *mut u32) -> u32>,
    clock: Option<unsafe extern "C" fn(Device, u32, *mut u32) -> u32>,
    memory: Option<unsafe extern "C" fn(Device, *mut Memory) -> u32>,
    shutdown: unsafe extern "C" fn() -> u32,
}

unsafe fn symbol<T: Copy>(library: HMODULE, name: PCSTR) -> Option<T> {
    let address = GetProcAddress(library, name)?;
    Some(std::mem::transmute_copy(&address))
}

impl Gpu {
    pub fn open() -> Option<Gpu> {
        unsafe {
            let library =
                LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let required = (|| {
                Some((
                    symbol::<unsafe extern "C" fn() -> u32>(library, s!("nvmlInit_v2"))?,
                    symbol::<unsafe extern "C" fn(u32, *mut Device) -> u32>(
                        library,
                        s!("nvmlDeviceGetHandleByIndex_v2"),
                    )?,
                    symbol(library, s!("nvmlDeviceGetTemperature"))?,
                    symbol(library, s!("nvmlDeviceGetUtilizationRates"))?,
                    symbol(library, s!("nvmlShutdown"))?,
                ))
            })();
            let Some((init, by_index, temperature, utilization, shutdown)) = required else {
                let _ = FreeLibrary(library);
                return None;
            };
            if init() != 0 {
                let _ = FreeLibrary(library);
                return None;
            }
            // From here on, dropping `gpu` shuts NVML down.
            let mut gpu = Gpu {
                library,
                device: std::ptr::null_mut(),
                name: String::new(),
                temperature,
                utilization,
                power: symbol(library, s!("nvmlDeviceGetPowerUsage")),
                clock: symbol(library, s!("nvmlDeviceGetClockInfo")),
                memory: symbol(library, s!("nvmlDeviceGetMemoryInfo")),
                shutdown,
            };
            if by_index(0, &mut gpu.device) != 0 {
                return None;
            }
            gpu.name = gpu.read_name(library).unwrap_or_default();
            Some(gpu)
        }
    }

    unsafe fn read_name(&self, library: HMODULE) -> Option<String> {
        let get: unsafe extern "C" fn(Device, *mut u8, u32) -> u32 =
            symbol(library, s!("nvmlDeviceGetName"))?;
        let mut buffer = [0u8; NAME_LEN];
        if get(self.device, buffer.as_mut_ptr(), NAME_LEN as u32) != 0 {
            return None;
        }
        let len = buffer.iter().position(|&b| b == 0).unwrap_or(NAME_LEN);
        Some(String::from_utf8_lossy(&buffer[..len]).into_owned())
    }

    pub fn read(&self) -> Option<GpuReading> {
        let mut temp = 0;
        let mut load = Utilization { gpu: 0, memory: 0 };
        // SAFETY: NVML writes only into the locals passed to it.
        unsafe {
            if (self.temperature)(self.device, 0, &mut temp) != 0
                || (self.utilization)(self.device, &mut load) != 0
            {
                return None;
            }
            let watts = self.power.and_then(|get| {
                let mut milliwatts = 0;
                (get(self.device, &mut milliwatts) == 0).then(|| milliwatts as f32 / 1000.0)
            });
            let clock_mhz = self.clock.and_then(|get| {
                let mut mhz = 0;
                (get(self.device, CLOCK_GRAPHICS, &mut mhz) == 0).then_some(mhz)
            });
            let vram = self.memory.and_then(|get| {
                let mut memory = Memory::default();
                (get(self.device, &mut memory) == 0).then_some((memory.used, memory.total))
            });
            Some(GpuReading {
                temp,
                load: load.gpu,
                watts,
                clock_mhz,
                vram,
            })
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // Nothing useful to do if NVML fails to shut down.
        unsafe {
            (self.shutdown)();
            let _ = FreeLibrary(self.library);
        }
    }
}

/// (idle, total) processor time since boot.
pub fn cpu_times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // On failure all stay zero, which reads as 0 % load.
    let _ = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (ticks(idle), ticks(kernel) + ticks(user))
}

pub fn cpu_load(before: (u64, u64), now: (u64, u64)) -> u32 {
    let total = now.1.saturating_sub(before.1);
    let idle = now.0.saturating_sub(before.0);
    (total.saturating_sub(idle) * 100)
        .checked_div(total)
        .unwrap_or(0) as u32
}

/// (used, total) physical memory in bytes.
pub fn memory() -> (u64, u64) {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
        return (0, 0);
    }
    (
        status.ullTotalPhys - status.ullAvailPhys,
        status.ullTotalPhys,
    )
}

/// (received, sent) bytes since boot over physical adapters that are up.
pub fn network_bytes() -> (u64, u64) {
    const HARDWARE_INTERFACE: u8 = 1;
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return (0, 0);
        }
        // SAFETY: GetIfTable2 returned a table of NumEntries rows; freed below.
        let rows =
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let totals = rows
            .iter()
            .filter(|row| {
                row.OperStatus == IfOperStatusUp
                    && row.InterfaceAndOperStatusFlags._bitfield & HARDWARE_INTERFACE != 0
            })
            .fold((0u64, 0u64), |(down, up), row| {
                (down + row.InOctets, up + row.OutOctets)
            });
        FreeMibTable(table.cast());
        totals
    }
}

/// (free, total) bytes of the system drive.
pub fn disk_space() -> Option<(u64, u64)> {
    let (mut free, mut total) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(w!("C:\\"), Some(&mut free), Some(&mut total), None) }.ok()?;
    Some((free, total))
}

pub fn power() -> Power {
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
        return Power {
            on_ac: true,
            percent: None,
        };
    }
    Power {
        // 0 = battery, 1 = mains, 255 = unknown (desktops report mains).
        on_ac: status.ACLineStatus != 0,
        percent: (status.BatteryLifePercent <= 100).then_some(status.BatteryLifePercent),
    }
}

/// A string under `HKLM\HARDWARE\DESCRIPTION\System`.
pub fn hardware_text(subkey: &str, value: &str) -> Option<String> {
    machine_text(&format!(r"HARDWARE\DESCRIPTION\System{subkey}"), value)
}

/// Such as "25H2, build 26200".
pub fn windows_version() -> Option<String> {
    let text = |value| machine_text(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", value);
    let build = text("CurrentBuild")?;
    Some(format!(
        "{}, build {build}",
        text("DisplayVersion").unwrap_or_default()
    ))
}

/// A text value below HKEY_LOCAL_MACHINE.
fn machine_text(key: &str, value: &str) -> Option<String> {
    let key = HSTRING::from(key);
    let name = HSTRING::from(value);
    let mut buffer = [0u16; 128];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: the buffer and its byte size describe the same local array.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    status.ok().ok()?;
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]).trim().to_string())
}
