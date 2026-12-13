//! CPU temperature, clock and package power through the PawnIO driver.
//!
//! PawnIO (signed, open source) runs small sandboxed modules in the kernel.
//! The embedded `IntelMSR.bin` module (PawnIO.Modules, LGPL-2.1) only allows
//! reading a fixed list of harmless model-specific registers.

use std::time::Instant;

use windows::Win32::Foundation::{FreeLibrary, HANDLE, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::{
    GetActiveProcessorCount, GetCurrentThread, SetThreadAffinityMask,
};
use windows::core::{HRESULT, HSTRING, PCSTR, s, w};

use victushub::msr;

use crate::readings::CpuReading;

const MODULE: &[u8] = include_bytes!("../assets/IntelMSR.bin");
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

pub struct CpuSensor {
    library: HMODULE,
    handle: HANDLE,
    execute: Execute,
    close: Close,
    tj_max: u32,
    energy_unit: f64,
    last_energy: Option<(u64, Instant)>,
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
    /// None when PawnIO is not installed or the CPU is not Intel.
    pub fn open() -> Option<CpuSensor> {
        let path = HSTRING::from(format!(
            r"{}\PawnIOLib.dll",
            install_dir().trim_end_matches('\\')
        ));
        unsafe {
            let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
            let library = LoadLibraryExW(&path, None, flags).ok()?;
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
                return None;
            };
            let mut handle = HANDLE::default();
            if open(&mut handle).is_err() {
                let _ = FreeLibrary(library);
                return None;
            }
            let mut sensor = CpuSensor {
                library,
                handle,
                execute,
                close,
                tj_max: 100,
                energy_unit: 0.0,
                last_energy: None,
            };
            // Dropping `sensor` on failure closes the handle and the library.
            if load(handle, MODULE.as_ptr(), MODULE.len()).is_err() {
                return None;
            }
            sensor.tj_max = msr::tj_max(sensor.read(msr::TEMPERATURE_TARGET)?);
            sensor.energy_unit = sensor
                .read(msr::RAPL_POWER_UNIT)
                .map_or(0.0, msr::energy_unit);
            Some(sensor)
        }
    }

    /// One register on the processor this thread runs on.
    fn read(&self, register: u32) -> Option<u64> {
        let input = [u64::from(register)];
        let mut output = [0u64];
        let mut returned = 0;
        // SAFETY: input and output arrays outlive the call and match the counts.
        let status = unsafe {
            (self.execute)(
                self.handle,
                s!("ioctl_read_msr"),
                input.as_ptr(),
                1,
                output.as_mut_ptr(),
                1,
                &mut returned,
            )
        };
        (status.is_ok() && returned == 1).then_some(output[0])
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
            let _ = (self.close)(self.handle);
            let _ = FreeLibrary(self.library);
        }
    }
}
