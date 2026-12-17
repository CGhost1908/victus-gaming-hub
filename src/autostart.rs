//! "Start with Windows": a logon task, because a Run-key entry cannot start an
//! elevated app without asking. The task only ever points into Program Files.

use std::path::PathBuf;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Interface, Result};

const TASK_NAME: &str = "VictusHub";
const EXE_NAME: &str = "victushub.exe";

/// Where the auto-started copy lives: a folder only administrators can write.
pub fn installed_exe() -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from)
        .join(TASK_NAME)
        .join(EXE_NAME)
}

/// Puts a copy of this exe in Program Files unless it already runs from there.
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

/// Runs every task in the root folder whose name `wanted` accepts.
pub fn run_tasks(wanted: impl Fn(&str) -> bool) -> Result<()> {
    let (_, folder) = root()?;
    // SAFETY: COM calls on objects owned here; the collection counts from 1.
    unsafe {
        let tasks = folder.GetTasks(0)?;
        for index in 1..=tasks.Count()? {
            let task = tasks.get_Item(&VARIANT::from(index))?;
            if wanted(&String::from_utf16_lossy(&task.Name()?)) {
                task.Run(&VARIANT::default())?;
            }
        }
    }
    Ok(())
}

pub fn enable() -> Result<()> {
    let exe =
        install_copy().map_err(|error| windows::core::Error::new(E_FAIL, error.to_string()))?;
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

        let action: IExecAction = task.Actions()?.Create(TASK_ACTION_EXEC)?.cast()?;
        action.SetPath(&BSTR::from(exe.to_string_lossy().as_ref()))?;
        action.SetArguments(&BSTR::from("--tray"))?;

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
