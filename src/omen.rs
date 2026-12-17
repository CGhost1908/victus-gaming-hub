//! Which programs belong to OMEN Gaming Hub, and which of them listen to the
//! OMEN key.

/// The one that answers the key, and the one that starts it at log-on.
const LISTENERS: [&str; 2] = ["omencommandcenterbackground.exe", "omeninstallmonitor.exe"];
/// The window. It starts the listener and shows an error without it.
const WINDOW: &str = "hp.omen.omencommandcenter.exe";
/// How the file names of all its programs start.
const NAMES: [&str; 5] = [
    "omen",
    "hp.omen",
    "overlayhelper",
    "nvidiaoc",
    "systemoptimizer",
];
/// Where they are: the Store package, and the helpers it puts elsewhere.
const FOLDERS: [&str; 4] = [
    r"\windowsapps\ad2f1837.omencommandcenter",
    r"\hp\omeninstallmonitor\",
    r"\hp\overlay\",
    r"\hp\systemoptimizer\",
];
/// Runs as a service from the driver folder and is stopped as one.
const SERVICE_PROGRAM: &str = "omencap.exe";
/// How HP names the tasks that start them at log-on; the user's id follows.
const LISTENER_TASK: &str = "omeninstallmonitor-sid-";
const OVERLAY_TASK: &str = "omenoverlay-sid-";

/// Where the removal offered in Settings stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Removal {
    #[default]
    Idle,
    /// Waits for a second click, for this many more ticks of 3 seconds.
    Confirm(u8),
    Running,
}

impl Removal {
    pub const ASK: Removal = Removal::Confirm(2);

    pub fn after_tick(self) -> Removal {
        match self {
            Removal::Confirm(0) => Removal::Idle,
            Removal::Confirm(ticks) => Removal::Confirm(ticks - 1),
            other => other,
        }
    }
}

/// Whether a program by this file name may be part of OMEN Gaming Hub; its
/// path decides.
pub fn may_belong(file_name: &str) -> bool {
    let name = file_name.to_ascii_lowercase();
    // Ending a driver setup halfway could leave the driver broken.
    let sets_up = name.contains("install") && !may_listen(&name);
    !sets_up && name != SERVICE_PROGRAM && NAMES.iter().any(|start| name.starts_with(start))
}

pub fn belongs(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let file_name = path.rsplit('\\').next().unwrap_or_default();
    may_belong(file_name) && FOLDERS.iter().any(|folder| path.contains(folder))
}

/// Whether a program by this file name may be one of them; its path decides.
pub fn may_listen(file_name: &str) -> bool {
    LISTENERS
        .iter()
        .any(|name| file_name.eq_ignore_ascii_case(name))
}

pub fn is_window(file_name: &str) -> bool {
    file_name.eq_ignore_ascii_case(WINDOW)
}

pub fn listens(path: &str) -> bool {
    belongs(path) && may_listen(path.rsplit('\\').next().unwrap_or_default())
}
pub fn is_listener_task(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with(LISTENER_TASK)
}

pub fn is_overlay_task(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with(OVERLAY_TASK)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = r"C:\Program Files\WindowsApps\AD2F1837.OMENCommandCenter_1101.2612.2.0_x64__v10z8vjag6ke6\OmenCommandCenterApp";

    #[test]
    fn the_listener_and_its_starter_are_found() {
        assert!(listens(&format!(r"{APP}\OmenCommandCenterBackground.exe")));
        assert!(listens(
            r"C:\Program Files\HP\OmenInstallMonitor\OmenInstallMonitor.exe"
        ));
    }

    #[test]
    fn the_window_and_strangers_are_left_alone() {
        assert!(!listens(&format!(r"{APP}\HP.Omen.OmenCommandCenter.exe")));
        assert!(!listens(r"C:\Program Files\HP\Overlay\OverlayHelper.exe"));
        assert!(!listens(
            r"C:\Users\someone\OmenCommandCenterBackground.exe"
        ));
        assert!(!listens(""));
    }

    #[test]
    fn the_window_is_not_taken_for_a_listener() {
        assert!(is_window("HP.Omen.OmenCommandCenter.exe"));
        assert!(!may_listen("HP.Omen.OmenCommandCenter.exe"));
        assert!(!is_window("OmenCommandCenterBackground.exe"));
    }

    #[test]
    fn every_running_part_but_driver_setups_belongs() {
        for name in [
            "HP.Omen.OmenCommandCenter.exe",
            "OmenCommandCenterBackground.exe",
            "OMENOverlay.exe",
            "omenmqtt.exe",
            "SystemOptimizer.exe",
        ] {
            assert!(belongs(&format!(r"{APP}\{name}")), "{name}");
        }
        for path in [
            r"C:\Program Files\HP\Overlay\OverlayHelper.exe",
            r"C:\Program Files\HP\SystemOptimizer\SystemOptimizer.exe",
        ] {
            assert!(belongs(path), "{path}");
        }
        assert!(!belongs(&format!(
            r"{APP}\HPReadHWData\OMENDriverInstaller.exe"
        )));
        assert!(!belongs(&format!(
            r"{APP}\OMENLighting\OMENLightingInstall.exe"
        )));
        assert!(!belongs(r"C:\Games\Omen\omen.exe"));
        assert!(!belongs(r"C:\Program Files\VictusHub\victushub.exe"));
    }

    #[test]
    fn an_unanswered_removal_is_forgotten() {
        let ticks = [(); 3];
        let after = |start: Removal| ticks.iter().fold(start, |state, _| state.after_tick());
        assert_ne!(Removal::ASK.after_tick(), Removal::Idle);
        assert_eq!(after(Removal::ASK), Removal::Idle);
        assert_eq!(after(Removal::Running), Removal::Running);
    }

    #[test]
    fn only_the_logon_task_is_run_again() {
        assert!(is_overlay_task("OmenOverlay-sid-S-1-5-21-1-2-3-1001"));
        assert!(!is_overlay_task(
            "OmenOverlayCustomEvent-sid-S-1-5-21-1-2-3-1001"
        ));
        assert!(is_listener_task(
            "OmenInstallMonitor-sid-S-1-5-21-1-2-3-1001"
        ));
        assert!(!is_listener_task(
            "OmenInstallMonitorCustomEvent-sid-S-1-5-21-1-2-3-1001"
        ));
        assert!(!is_listener_task("VictusHub"));
    }
}
