//! `--install` and `--uninstall`: a silent setup that package managers such as
//! winget can run. It shows nothing; the exit code says how it went.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{Error, HSTRING, Interface, PCWSTR, Result, w};

use crate::autostart;

const UNINSTALL_KEY: PCWSTR =
    w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VictusGamingHub");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn failed(error: std::io::Error) -> Error {
    Error::new(E_FAIL, error.to_string())
}

fn folder(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| PathBuf::from(fallback), PathBuf::from)
}

fn shortcut_path() -> PathBuf {
    folder("ProgramData", r"C:\ProgramData")
        .join(r"Microsoft\Windows\Start Menu\Programs\Victus Gaming Hub.lnk")
}

fn system(program: &str) -> Command {
    let path = folder("SystemRoot", r"C:\Windows")
        .join("System32")
        .join(program);
    let mut command = Command::new(path);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// Ends every running copy but this one, which may bear the same file name.
fn stop_others() {
    let this = format!("PID ne {}", std::process::id());
    // Fails when none is running, which is fine.
    let _ = system("taskkill.exe")
        .args(["/F", "/FI", "IMAGENAME eq victushub.exe", "/FI", &this])
        .status();
}

fn shortcut(exe: &Path) -> Result<()> {
    let link_path = HSTRING::from(shortcut_path().as_os_str());
    // SAFETY: COM calls on an object owned here; the strings outlive them.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        link.cast::<IPersistFile>()?.Save(&link_path, true)
    }
}

/// The entry under "Installed apps", which is also how winget finds the app.
fn register(exe: &Path) -> Result<()> {
    let exe = exe.display().to_string();
    let values = [
        (w!("DisplayName"), "Victus Gaming Hub".to_string()),
        (w!("DisplayVersion"), env!("CARGO_PKG_VERSION").to_string()),
        (w!("Publisher"), "CGhost1908".to_string()),
        (w!("DisplayIcon"), exe.clone()),
        (w!("UninstallString"), format!("\"{exe}\" --uninstall")),
        (w!("QuietUninstallString"), format!("\"{exe}\" --uninstall")),
    ];
    let mut key = HKEY::default();
    // SAFETY: the key is opened here, written with buffers that carry their
    // own length, and closed before returning.
    unsafe {
        RegCreateKeyW(HKEY_LOCAL_MACHINE, UNINSTALL_KEY, &mut key).ok()?;
        let mut result = Ok(());
        for (name, value) in values {
            let wide: Vec<u8> = value
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            result = result.and(RegSetValueExW(key, name, None, REG_SZ, Some(&wide)).ok());
        }
        let _ = RegCloseKey(key);
        result
    }
}

/// How the app got onto this laptop, by what each way leaves behind.
pub fn source() -> String {
    let installed = autostart::installed_exe();
    if !std::env::current_exe().is_ok_and(|exe| exe == installed) {
        return "not installed, exe run directly".into();
    }
    let mut key = HKEY::default();
    // SAFETY: a constant key, closed at once when it opened.
    let registered = unsafe {
        let opened = RegOpenKeyW(HKEY_LOCAL_MACHINE, UNINSTALL_KEY, &mut key).is_ok();
        if opened {
            let _ = RegCloseKey(key);
        }
        opened
    };
    let ways = [
        (registered, "winget or --install"),
        // Only install.ps1 puts its own icon file beside the exe.
        (
            installed.with_file_name("logo.ico").exists(),
            "install script",
        ),
    ];
    let found: Vec<&str> = ways
        .iter()
        .filter_map(|&(left, way)| left.then_some(way))
        .collect();
    if found.is_empty() {
        "exe, then Start with Windows".into()
    } else {
        found.join(" and ")
    }
}

fn com() -> Result<()> {
    // SAFETY: once, on the only thread, before any COM object is made.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }
}

pub fn install() -> Result<()> {
    com()?;
    stop_others();
    // Copies this exe to Program Files and registers the logon task.
    autostart::enable()?;
    let exe = autostart::installed_exe();
    shortcut(&exe)?;
    register(&exe)?;
    autostart::start()
}

pub fn uninstall() -> Result<()> {
    com()?;
    stop_others();
    // Absent when the user turned "Start with Windows" off.
    let _ = autostart::disable();
    let _ = std::fs::remove_file(shortcut_path());
    // SAFETY: a constant key below HKLM; missing is fine.
    let _ = unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, UNINSTALL_KEY) };
    let installed = autostart::installed_exe();
    let Some(target) = installed.parent() else {
        return Ok(());
    };
    // This exe is inside that folder, so it is removed after we have exited.
    system("cmd.exe")
        .current_dir(folder("SystemRoot", r"C:\Windows"))
        .raw_arg(format!(
            "/c ping -n 4 127.0.0.1 >nul & rmdir /s /q \"{}\"",
            target.display()
        ))
        .spawn()
        .map_err(failed)?;
    Ok(())
}
