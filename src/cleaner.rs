//! Takes back the memory programs hold but do not use, from all of them at
//! once. What they need again comes back by itself.

use std::ffi::c_void;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, SE_INCREASE_QUOTA_NAME, SE_PRIVILEGE_ENABLED,
    SE_PROF_SINGLE_PROCESS_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
};
use windows::Win32::System::Memory::SetSystemFileCacheSize;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;

use victushub::cleaning::SHORTEST;

use crate::processes::Owned;
use crate::sensors;

/// A first result; the next readings add what Windows still has to write out.
const SETTLE: Duration = Duration::from_millis(600);

/// Kinds of `NtSetSystemInformation`, and the command for the first one.
const MEMORY_LIST: i32 = 80;
const COMBINE_MEMORY: i32 = 130;
const EMPTY_WORKING_SETS: i32 = 2;

/// What `COMBINE_MEMORY` takes; all zero asks for the whole of memory.
#[repr(C)]
#[derive(Default)]
struct Combine {
    handle: usize,
    pages_combined: usize,
    flags: u32,
}

/// Bytes in use before and after a cleaning.
pub type Outcome = (u64, u64);

/// Cleans on its own thread, as it takes a moment. The channel closes without
/// an outcome if Windows refuses.
pub fn start() -> Receiver<Outcome> {
    let (sender, receiver) = channel();
    thread::spawn(move || {
        let started = Instant::now();
        let before = sensors::memory().0;
        if !empty_programs() {
            return;
        }
        // Extras: without them the result is only a little smaller.
        empty_file_cache();
        combine_equal_pages();
        thread::sleep(SETTLE.max(SHORTEST.saturating_sub(started.elapsed())));
        // Nobody listens any more if the app is closing.
        let _ = sender.send((before, sensors::memory().0));
    });
    receiver
}

/// Hands `value` to Windows; false if it refuses.
fn set_system<T>(kind: i32, value: &mut T) -> bool {
    windows::core::link!("ntdll.dll" "system" fn NtSetSystemInformation(kind: i32, value: *mut c_void, size: u32) -> i32);
    // SAFETY: the value outlives the call and its size is stated.
    unsafe { NtSetSystemInformation(kind, (&raw mut *value).cast(), size_of::<T>() as u32) >= 0 }
}

fn empty_programs() -> bool {
    let mut command = EMPTY_WORKING_SETS;
    enable(SE_PROF_SINGLE_PROCESS_NAME).is_ok() && set_system(MEMORY_LIST, &mut command)
}

/// Keeps one copy of memory pages with the same content.
fn combine_equal_pages() -> bool {
    set_system(COMBINE_MEMORY, &mut Combine::default())
}

fn empty_file_cache() -> bool {
    // SAFETY: a plain call; both sizes at their maximum mean "empty it".
    enable(SE_INCREASE_QUOTA_NAME).is_ok()
        && unsafe { SetSystemFileCacheSize(usize::MAX, usize::MAX, 0) }.is_ok()
}

/// Administrators have these rights, but they are off until asked for.
fn enable(right: PCWSTR) -> windows::core::Result<()> {
    let mut wanted = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        ..Default::default()
    };
    wanted.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
    let mut token = HANDLE::default();
    // SAFETY: every pointer is to a local that outlives the calls; the token
    // gets an owner.
    unsafe {
        LookupPrivilegeValueW(None, right, &mut wanted.Privileges[0].Luid)?;
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut token)?;
        let token = Owned(token);
        AdjustTokenPrivileges(token.0, false, Some(&wanted), 0, None, None)
    }
}
