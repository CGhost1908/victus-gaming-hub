//! Starting the Store package at log-on. Its folder is renamed by every update,
//! so the task looks the package up each time instead of storing a path.

/// The package name from its folder, `Name_version_arch__publisher`. Anything
/// but letters, digits, dots and dashes is refused, as it goes into a command.
pub fn name_from_folder(folder: &str) -> Option<&str> {
    let (name, _) = folder.split_once('_')?;
    let safe = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    (!name.is_empty() && name.chars().all(safe)).then_some(name)
}

/// Arguments for `conhost.exe`, which runs PowerShell without a window. A task
/// left behind by an uninstalled package removes itself.
pub fn logon_arguments(package: &str, task: &str) -> String {
    format!(
        "--headless powershell.exe -NoProfile -NonInteractive -Command \
         \"$p = Get-AppxPackage -Name '{package}'; \
         if ($p) {{ & (Join-Path $p.InstallLocation 'victushub.exe') --tray }} \
         else {{ Unregister-ScheduledTask -TaskName '{task}' -Confirm:$false }}\""
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_name_from_the_package_folder() {
        let folder = "CGhost1908.AmberGamingHub_0.2.0.0_x64__r2azjg6czmjpe";

        assert_eq!(name_from_folder(folder), Some("CGhost1908.AmberGamingHub"));
    }

    #[test]
    fn refuses_folders_that_are_not_packages() {
        assert_eq!(name_from_folder("VictusHub"), None);
        assert_eq!(name_from_folder("_1.0"), None);
        assert_eq!(name_from_folder("a';calc;'_1.0"), None);
    }

    #[test]
    fn looks_the_package_up_at_each_log_on() {
        let arguments = logon_arguments("Some.App", "AmberHub");

        assert!(arguments.starts_with("--headless powershell.exe"));
        assert!(arguments.contains("Get-AppxPackage -Name 'Some.App'"));
        assert!(arguments.contains("Unregister-ScheduledTask -TaskName 'AmberHub'"));
    }
}
