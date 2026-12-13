//! "Start with Windows": a logon task, because a Run-key entry cannot start an
//! elevated app without asking. The task only ever points into Program Files.

#[cfg(not(feature = "store"))]
use std::path::PathBuf;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Interface, Result};

use victushub::brand::TASK_NAME;
#[cfg(feature = "store")]
use victushub::package;

#[cfg(not(feature = "store"))]
const FOLDER: &str = "VictusHub";
#[cfg(not(feature = "store"))]
const EXE_NAME: &str = "victushub.exe";

#[cfg(not(feature = "store"))]
/// Where the auto-started copy lives: a folder only administrators can write.
pub fn installed_exe() -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from)
        .join(FOLDER)
        .join(EXE_NAME)
}

/// What the logon task runs: the copy in Program Files.
#[cfg(not(feature = "store"))]
fn action() -> std::io::Result<(String, String)> {
    let exe = install_copy()?;
    Ok((exe.to_string_lossy().into_owned(), "--tray".to_string()))
}

/// What the logon task runs: the installed package, wherever it is by then.
#[cfg(feature = "store")]
fn action() -> std::io::Result<(String, String)> {
    let exe = std::env::current_exe()?;
    let package = exe
        .parent()
        .and_then(|folder| folder.file_name()?.to_str())
        .and_then(package::name_from_folder)
        .ok_or_else(|| std::io::Error::other("not running from a package"))?;
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    Ok((
        format!(r"{system}\System32\conhost.exe"),
        package::logon_arguments(package, TASK_NAME),
    ))
}

/// Puts a copy of this exe in Program Files unless it already runs from there.
#[cfg(not(feature = "store"))]
fn install_copy() -> std::io::Result<PathBuf> {
    let target = installed_exe();
    let current = std::env::current_exe()?;
    if current != target {
        if let Some(folder) = target.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::copy(current, &target)?;
    }
    Ok(target)
}

/// The scheduler and its root folder; COM is already set up on this thread.
fn root() -> Result<(ITaskService, ITaskFolder)> {
    // SAFETY: plain COM calls; empty variants mean "this machine, this user".
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        service.Connect(&none, &none, &none, &none)?;
        let folder = service.GetFolder(&BSTR::from("\\"))?;
        Ok((service, folder))
    }
}

pub fn is_enabled() -> bool {
    // SAFETY: the name outlives the call.
    root().is_ok_and(|(_, folder)| unsafe { folder.GetTask(&BSTR::from(TASK_NAME)).is_ok() })
}

pub fn disable() -> Result<()> {
    let (_, folder) = root()?;
    // SAFETY: the name outlives the call.
    unsafe { folder.DeleteTask(&BSTR::from(TASK_NAME), 0) }
}

/// Runs the logon task now, so the app starts as it would after a restart.
#[cfg(not(feature = "store"))]
pub fn start() -> Result<()> {
    let (_, folder) = root()?;
    // SAFETY: the name outlives the call; the empty variant passes no arguments.
    unsafe {
        folder
            .GetTask(&BSTR::from(TASK_NAME))?
            .Run(&VARIANT::default())?;
    }
    Ok(())
}

pub fn enable() -> Result<()> {
    let (program, arguments) =
        action().map_err(|error| windows::core::Error::new(E_FAIL, error.to_string()))?;
    let user = format!(
        "{}\\{}",
        std::env::var("USERDOMAIN").unwrap_or_default(),
        std::env::var("USERNAME").unwrap_or_default()
    );
    let (service, folder) = root()?;
    // SAFETY: COM calls on objects owned by this function.
    unsafe {
        let task = service.NewTask(0)?;

        let principal = task.Principal()?;
        principal.SetUserId(&BSTR::from(user.as_str()))?;
        principal.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)?;
        principal.SetRunLevel(TASK_RUNLEVEL_HIGHEST)?;

        // The defaults would skip the start on battery and end it after 3 days.
        let settings = task.Settings()?;
        settings.SetDisallowStartIfOnBatteries(false.into())?;
        settings.SetStopIfGoingOnBatteries(false.into())?;
        settings.SetExecutionTimeLimit(&BSTR::from("PT0S"))?;

        let trigger: ILogonTrigger = task.Triggers()?.Create(TASK_TRIGGER_LOGON)?.cast()?;
        trigger.SetUserId(&BSTR::from(user.as_str()))?;

        let exec: IExecAction = task.Actions()?.Create(TASK_ACTION_EXEC)?.cast()?;
        exec.SetPath(&BSTR::from(program.as_str()))?;
        exec.SetArguments(&BSTR::from(arguments.as_str()))?;

        let none = VARIANT::default();
        folder.RegisterTaskDefinition(
            &BSTR::from(TASK_NAME),
            &task,
            TASK_CREATE_OR_UPDATE.0,
            &none,
            &none,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &none,
        )?;
    }
    Ok(())
}
