//! The running programs, and handles to them.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

/// A handle that is closed when dropped.
pub struct Owned(pub HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the handle is owned here and closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Id and file name of every running program whose name `wanted` accepts,
/// without opening any.
pub fn programs(wanted: impl Fn(&str) -> bool) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: the entry carries its size and outlives the calls.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Owned) else {
            return found;
        };
        let mut more = Process32FirstW(snapshot.0, &mut entry).is_ok();
        while more {
            let name = &entry.szExeFile;
            let length = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            let name = String::from_utf16_lossy(&name[..length]);
            if wanted(&name) {
                found.push((entry.th32ProcessID, name));
            }
            more = Process32NextW(snapshot.0, &mut entry).is_ok();
        }
    }
    found
}
