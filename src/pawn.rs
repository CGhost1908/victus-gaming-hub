//! CPU temperature, clock and package power through the PawnIO driver.
//!
//! PawnIO (signed, open source) runs small sandboxed modules in the kernel.
//! The embedded modules (PawnIO.Modules, LGPL-2.1) restrict what can be done:
//! `IntelMSR.bin` reads a fixed list of harmless model-specific registers, and
//! `AMDFamily17.bin` is used only to read the Ryzen temperature. The AMD path
//! follows the published formula but has not yet been run on an AMD laptop.

use std::path::Path;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, E_FAIL, FreeLibrary, HANDLE, HMODULE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::{
    CreateMutexW, GetActiveProcessorCount, GetCurrentThread, ReleaseMutex, SetThreadAffinityMask,
    WaitForSingleObject,
};
use windows::core::{HRESULT, HSTRING, PCSTR, s, w};

use victushub::{msr, smn};

use crate::readings::{CpuDriver, CpuReading};

const INTEL: &[u8] = include_bytes!("../assets/IntelMSR.bin");
const AMD: &[u8] = include_bytes!("../assets/AMDFamily17.bin");
/// How often a missing driver is looked for again.
const RETRY: Duration = Duration::from_secs(5);
/// How long to wait for another monitoring tool to finish with the PCI bus.
const PCI_WAIT_MS: u32 = 50;
const DEFAULT_DIR: &str = r"C:\Program Files\PawnIO";

type Open = unsafe extern "system" fn(*mut HANDLE) -> HRESULT;
type Load = unsafe extern "system" fn(HANDLE, *const u8, usize) -> HRESULT;
type Execute = unsafe extern "system" fn(
    HANDLE,
    PCSTR,
    *const u64,
    usize,
    *mut u64,
    usize,
    *mut usize,
) -> HRESULT;
type Close = unsafe extern "system" fn(HANDLE) -> HRESULT;

/// The sensor, looked for again while it is missing: PawnIO may be installed
/// while the app runs, which it always does.
pub struct Driver {
    /// The sensor, or why there is none.
    sensor: Result<CpuSensor, CpuDriver>,
    tried: Instant,
}

impl Driver {
    pub fn new() -> Driver {
        Driver {
            sensor: CpuSensor::open(),
            tried: Instant::now(),
        }
    }

    pub fn sensor(&mut self) -> Option<&mut CpuSensor> {
        if self.sensor.is_err() && self.tried.elapsed() >= RETRY {
            self.tried = Instant::now();
            self.sensor = CpuSensor::open();
        }
        self.sensor.as_mut().ok()
    }

    /// Looks for the driver again if it was missing.
    pub fn state(&mut self) -> CpuDriver {
        self.sensor();
        self.sensor
            .as_ref()
            .err()
            .cloned()
            .unwrap_or(CpuDriver::Ready)
    }
}

/// Which processor the loaded module reads.
enum Kind {
    Intel,
    /// The lock every tool takes around its use of the PCI configuration space.
    Amd(HANDLE),
}

pub struct CpuSensor {
    kind: Kind,
    library: HMODULE,
    handle: HANDLE,
    execute: Execute,
    close: Close,
    tj_max: u32,
    energy_unit: f64,
    last_energy: Option<(u64, Instant)>,
}

fn failed(step: &str, error: HRESULT) -> CpuDriver {
    CpuDriver::Failed(format!("{step} {:08X}", error.0))
}

unsafe fn symbol<T: Copy>(library: HMODULE, name: PCSTR) -> Option<T> {
    let address = GetProcAddress(library, name)?;
    Some(std::mem::transmute_copy(&address))
}

/// Install folder from the PawnIO uninstall entry, or its default.
fn install_dir() -> String {
    let mut buffer = [0u16; 260];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: the buffer and its byte size describe the same local array.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO"),
            w!("InstallLocation"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return DEFAULT_DIR.into();
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let dir = String::from_utf16_lossy(&buffer[..len]);
    if dir.is_empty() {
        DEFAULT_DIR.into()
    } else {
        dir
    }
}

impl CpuSensor {
    /// Fails when PawnIO is not installed or the CPU is neither an Intel nor a
    /// Ryzen. Each module refuses to load on the other vendor's processor.
    pub fn open() -> Result<CpuSensor, CpuDriver> {
        Self::intel().or_else(|intel| match (intel, Self::amd()) {
            (CpuDriver::Failed(intel), Err(CpuDriver::Failed(amd))) => {
                Err(CpuDriver::Failed(format!("Intel {intel}; AMD {amd}")))
            }
            (_, amd) => amd,
        })
    }

    fn intel() -> Result<CpuSensor, CpuDriver> {
        let mut sensor = Self::with_module(INTEL)?;
        sensor.tj_max = msr::tj_max(
            sensor
                .execute_one(s!("ioctl_read_msr"), msr::TEMPERATURE_TARGET)
                .map_err(|error| failed("read", error))?,
        );
        sensor.energy_unit = sensor
            .read(msr::RAPL_POWER_UNIT)
            .map_or(0.0, msr::energy_unit);
        Ok(sensor)
    }

    fn amd() -> Result<CpuSensor, CpuDriver> {
        let mut sensor = Self::with_module(AMD)?;
        // SAFETY: a constant name; the handle is closed when `sensor` drops.
        let lock = unsafe { CreateMutexW(None, false, w!("Global\\Access_PCI")) }
            .map_err(|error| failed("lock", error.code()))?;
        sensor.kind = Kind::Amd(lock);
        // A register that cannot be read or makes no sense means no sensor.
        let register = sensor
            .amd_register()
            .map_err(|error| failed("read", error))?;
        if smn::temperature(register).is_none() {
            return Err(CpuDriver::Failed(format!("value {register:08X}")));
        }
        Ok(sensor)
    }

    fn with_module(module: &[u8]) -> Result<CpuSensor, CpuDriver> {
        let path = format!(r"{}\PawnIOLib.dll", install_dir().trim_end_matches('\\'));
        unsafe {
            let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
            let library = LoadLibraryExW(&HSTRING::from(&path), None, flags).map_err(|error| {
                if Path::new(&path).exists() {
                    failed("library", error.code())
                } else {
                    CpuDriver::NotInstalled
                }
            })?;
            let functions = (|| {
                Some((
                    symbol::<Open>(library, s!("pawnio_open"))?,
                    symbol::<Load>(library, s!("pawnio_load"))?,
                    symbol::<Execute>(library, s!("pawnio_execute"))?,
                    symbol::<Close>(library, s!("pawnio_close"))?,
                ))
            })();
            let Some((open, load, execute, close)) = functions else {
                let _ = FreeLibrary(library);
                return Err(failed("library", E_FAIL));
            };
            let mut handle = HANDLE::default();
            let opened = open(&mut handle);
            if opened.is_err() {
                let _ = FreeLibrary(library);
                return Err(failed("open", opened));
            }
            let sensor = CpuSensor {
                kind: Kind::Intel,
                library,
                handle,
                execute,
                close,
                tj_max: 100,
                energy_unit: 0.0,
                last_energy: None,
            };
            // Dropping `sensor` on failure closes the handle and the library.
            let loaded = load(handle, module.as_ptr(), module.len());
            if loaded.is_err() {
                return Err(failed("module", loaded));
            }
            Ok(sensor)
        }
    }

    fn amd_temperature(&self) -> Option<u32> {
        self.amd_register().ok().and_then(smn::temperature)
    }

    fn amd_register(&self) -> Result<u64, HRESULT> {
        let Kind::Amd(lock) = self.kind else {
            return Err(E_FAIL);
        };
        // SAFETY: the handle lives as long as `self`; it is released below.
        let wait = unsafe { WaitForSingleObject(lock, PCI_WAIT_MS) };
        if wait != WAIT_OBJECT_0 && wait != WAIT_ABANDONED {
            return Err(HRESULT::from_components(1, 7, WAIT_TIMEOUT.0));
        }
        let value = self.execute_one(s!("ioctl_read_smn"), smn::CUR_TEMP);
        // SAFETY: this thread took the lock just above.
        unsafe {
            let _ = ReleaseMutex(lock);
        }
        value
    }

    /// One register on the processor this thread runs on.
    fn read(&self, register: u32) -> Option<u64> {
        self.execute_one(s!("ioctl_read_msr"), register).ok()
    }

    /// A module function taking one number and returning one.
    fn execute_one(&self, function: PCSTR, argument: u32) -> Result<u64, HRESULT> {
        let input = [u64::from(argument)];
        let mut output = [0u64];
        let mut returned = 0;
        // SAFETY: input and output arrays outlive the call and match the counts.
        let status = unsafe {
            (self.execute)(
                self.handle,
                function,
                input.as_ptr(),
                1,
                output.as_mut_ptr(),
                1,
                &mut returned,
            )
        };
        status.ok().map_err(|error| error.code())?;
        if returned == 1 {
            Ok(output[0])
        } else {
            Err(E_FAIL)
        }
    }

    /// Thermal readings of every logical processor, one by one.
    fn core_temperatures(&self) -> Vec<u32> {
        let count = unsafe { GetActiveProcessorCount(0) }.min(usize::BITS);
        let thread = unsafe { GetCurrentThread() };
        let mut temps = Vec::with_capacity(count as usize);
        let mut previous = 0;
        for cpu in 0..count {
            // SAFETY: pins the current thread; the old mask is restored below.
            let old = unsafe { SetThreadAffinityMask(thread, 1 << cpu) };
            if previous == 0 {
                previous = old;
            }
            let temp = self
                .read(msr::THERM_STATUS)
                .and_then(|status| msr::temperature(self.tj_max, status));
            temps.extend(temp);
        }
        if previous != 0 {
            unsafe { SetThreadAffinityMask(thread, previous) };
        }
        temps
    }

    /// `with_cores` also reads each core, which wakes them all; use it only
    /// while the window shows the values.
    pub fn sample(&mut self, with_cores: bool) -> CpuReading {
        if matches!(self.kind, Kind::Amd(_)) {
            return CpuReading {
                package: self.amd_temperature(),
                cores: Vec::new(),
                clock_mhz: None,
                watts: None,
            };
        }
        let package = self
            .read(msr::PACKAGE_THERM_STATUS)
            .and_then(|status| msr::temperature(self.tj_max, status));
        let now = Instant::now();
        let energy = self.read(msr::PACKAGE_ENERGY);
        let watts = match (self.last_energy, energy) {
            (Some((before, at)), Some(after)) => msr::watts(
                before,
                after,
                self.energy_unit,
                now.duration_since(at).as_secs_f64(),
            ),
            _ => None,
        };
        self.last_energy = energy.map(|value| (value, now));
        CpuReading {
            package,
            cores: if with_cores {
                self.core_temperatures()
            } else {
                Vec::new()
            },
            clock_mhz: self.read(msr::PERF_STATUS).map(msr::clock_mhz),
            watts: watts.filter(|w| *w < 500.0),
        }
    }
}

impl Drop for CpuSensor {
    fn drop(&mut self) {
        // Nothing useful to do if closing fails.
        unsafe {
            if let Kind::Amd(lock) = self.kind {
                let _ = CloseHandle(lock);
            }
            let _ = (self.close)(self.handle);
            let _ = FreeLibrary(self.library);
        }
    }
}
