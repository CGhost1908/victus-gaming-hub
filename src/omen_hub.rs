//! Takes the OMEN key from OMEN Gaming Hub while this app runs, by ending the
//! two programs that listen to it. Its window needs them, so they are left
//! alone for as long as it is open. A block ends all of its programs instead.
//! Nothing is disabled: HP starts them again at the next log-on, and this app
//! does so when it closes.

use std::os::windows::process::CommandExt;
use std::process::{Child, Stdio};

use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::Storage::Packaging::Appx::GetPackagesByPackageFamily;
use windows::Win32::System::Services::{
    CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW, SC_HANDLE,
    SC_MANAGER_CONNECT, SERVICE_CONTROL_STOP, SERVICE_START, SERVICE_STATUS, SERVICE_STOP,
    StartServiceW,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess,
};
use windows::core::{PCWSTR, PWSTR, Result, w};

use victushub::omen::{
    belongs, is_listener_task, is_overlay_task, is_window, listens, may_belong, may_listen,
};

use crate::autostart;
use crate::feedback::windows_folder;
use crate::processes::{Owned, programs};

/// The Store package of OMEN Gaming Hub, and the app inside it.
const FAMILY: PCWSTR = w!("AD2F1837.OMENCommandCenter_v10z8vjag6ke6");
const APP: &str =
    r"shell:AppsFolder\AD2F1837.OMENCommandCenter_v10z8vjag6ke6!AD2F1837.OMENCommandCenter";

/// "HP Omen HSA Service", which only OMEN Gaming Hub talks to.
const SERVICE: PCWSTR = w!("HPOmenCap");

struct OwnedService(SC_HANDLE);

impl Drop for OwnedService {
    fn drop(&mut self) {
        // SAFETY: the handle is owned here and closed once.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

fn path(process: &Owned) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: the buffer and its length outlive the call.
    unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
        .ok()?;
    }
    Some(String::from_utf16_lossy(buffer.get(..length as usize)?))
}

pub fn is_installed() -> bool {
    let (mut count, mut length) = (0, 0);
    // SAFETY: no buffers are given, so only the two counters are written.
    let result = unsafe { GetPackagesByPackageFamily(FAMILY, &mut count, None, &mut length, None) };
    // It asks for a buffer as soon as there is a package to name.
    result == ERROR_INSUFFICIENT_BUFFER && count > 0
}

/// Opens OMEN Gaming Hub through Explorer, which runs without administrator
/// rights. False if it is not installed or could not be opened.
pub fn open() -> bool {
    is_installed()
        && std::process::Command::new(windows_folder().join("explorer.exe"))
            .arg(APP)
            .spawn()
            .is_ok()
}

/// Ends those of the programs whose path `wanted` accepts; true if one was.
fn end(programs: Vec<(u32, String)>, wanted: impl Fn(&str) -> bool) -> bool {
    let mut ended = false;
    for (id, _) in programs {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE;
        // SAFETY: plain calls on a handle owned here. A process that has just
        // ended or refuses access is left alone, and tried again next time.
        unsafe {
            let Ok(process) = OpenProcess(access, false, id).map(Owned) else {
                continue;
            };
            if path(&process).is_some_and(|path| wanted(&path)) {
                ended |= TerminateProcess(process.0, 0).is_ok();
            }
        }
    }
    ended
}

/// Ends the listeners if the window is closed; true if there was one. They come
/// back with the window and at log-on, so this is repeated.
pub fn take_key() -> bool {
    let found = programs(|name| is_window(name) || may_listen(name));
    if found.iter().any(|(_, name)| is_window(name)) {
        return false;
    }
    end(found, listens)
}

/// Lets HP start its listeners again, as it does at log-on.
pub fn give_key_back() {
    // Failing only means that the key waits for the next log-on.
    let _ = autostart::run_tasks(is_listener_task);
}

fn open_service(access: u32) -> Result<OwnedService> {
    // SAFETY: constant names; both handles are closed by their owners.
    unsafe {
        let manager = OwnedService(OpenSCManagerW(None, None, SC_MANAGER_CONNECT)?);
        OpenServiceW(manager.0, SERVICE, access).map(OwnedService)
    }
}

/// Ends everything of OMEN Gaming Hub; true if any of it ran.
pub fn stop_all() -> bool {
    let ended = end(programs(may_belong), belongs);
    if let Ok(service) = open_service(SERVICE_STOP) {
        let mut status = SERVICE_STATUS::default();
        // SAFETY: the handle and the status outlive the call. Failing means it
        // is not running.
        let _ = unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut status) };
    }
    ended
}

/// Starts again what only the block had ended; the listeners are separate.
pub fn allow() {
    if let Ok(service) = open_service(SERVICE_START) {
        // SAFETY: the handle outlives the call. Failing means it runs already.
        let _ = unsafe { StartServiceW(service.0, None) };
    }
    // Failing only means that the overlay waits for the next log-on.
    let _ = autostart::run_tasks(is_overlay_task);
}

/// Starts the helpers that HP runs at log-on. They remove their own folders and
/// tasks once OMEN Gaming Hub is uninstalled.
pub fn start_helpers() {
    // Failing only means that they clean up at the next log-on.
    let _ = autostart::run_tasks(|name| is_listener_task(name) || is_overlay_task(name));
}

/// Starts removing the Store package for this user. It can be installed again
/// from the Microsoft Store.
pub fn remove() -> std::io::Result<Child> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SCRIPT: &str = "Get-AppxPackage AD2F1837.OMENCommandCenter | Remove-AppxPackage";
    let shell = windows_folder().join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    std::process::Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
}
