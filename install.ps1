# Installs Victus Gaming Hub: Program Files, a Start menu entry and start at log-on.
#
#   irm https://raw.githubusercontent.com/CGhost1908/victus-gaming-hub/main/install.ps1 | iex
#
# From a cloned repository it installs your own build if there is one.
# -Remove undoes the installation.
param([switch]$Remove)
$ErrorActionPreference = 'Stop'

$repo = 'CGhost1908/victus-gaming-hub'
$script = "https://raw.githubusercontent.com/$repo/main/install.ps1"
$release = "https://github.com/$repo/releases/latest/download"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$admin = ([Security.Principal.WindowsPrincipal]$identity).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    # Run again with administrator rights, in a window that stays open.
    $again = if ($PSCommandPath) {
        "& '$($PSCommandPath -replace "'", "''")'"
    } else {
        "& ([scriptblock]::Create((irm $script)))"
    }
    if ($Remove) { $again += ' -Remove' }
    Start-Process powershell -Verb RunAs -ArgumentList '-NoExit', '-NoProfile',
        '-ExecutionPolicy', 'Bypass', '-Command', "`"$again`""
    return
}

$name = 'VictusHub'
$target = Join-Path $env:ProgramFiles $name
$exe = Join-Path $target 'victushub.exe'
$logo = Join-Path $target 'logo.ico'
$shortcut = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\Victus Gaming Hub.lnk'

function Stop-Hub {
    Stop-Process -Name victushub -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 800
}

if ($Remove) {
    Stop-Hub
    Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue
    Remove-Item $shortcut -Force -ErrorAction SilentlyContinue
    Remove-Item 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VictusGamingHub' -ErrorAction SilentlyContinue
    # A just stopped app, a scanner or an open window can hold the folder briefly.
    for ($try = 0; $try -lt 10 -and (Test-Path $target); $try++) {
        Start-Sleep -Milliseconds 500
        Remove-Item $target -Recurse -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path $target) {
        Write-Warning "$target is in use. It can be deleted after a restart."
    }
    Write-Host "Removed. Your settings are still in $env:APPDATA\VictusHub."
    return
}

# Say so when this board has not been confirmed, and ask before going on.
$board = (Get-CimInstance Win32_BaseBoard).Product
if ($board -ne '8BBE') {
    Write-Host "Board '$board' is not on the confirmed list yet. Most Victus models should work;"
    Write-Host 'please tell us how it goes with Settings > Send feedback.'
    if ((Read-Host 'Continue? [Y/n]') -eq 'n') { return }
}

# Program Files: an auto-started elevated exe must not sit in a user-writable folder.
New-Item -ItemType Directory -Force $target | Out-Null
$built = if ($PSScriptRoot) { Join-Path $PSScriptRoot 'target\release\victushub.exe' }
if ($built -and (Test-Path $built)) {
    Stop-Hub
    Copy-Item $built $exe -Force
    Copy-Item (Join-Path $PSScriptRoot 'assets\app.ico') $logo -Force
} else {
    Write-Host 'Downloading the latest release...'
    $ProgressPreference = 'SilentlyContinue'
    $new = "$exe.new"
    Invoke-WebRequest "$release/victushub.exe" -OutFile $new -UseBasicParsing
    Invoke-WebRequest "$release/victushub.exe.sha256" -OutFile "$new.sha256" -UseBasicParsing
    $expected = (Get-Content "$new.sha256" -Raw).Trim().Split()[0]
    Remove-Item "$new.sha256"
    if ((Get-FileHash $new -Algorithm SHA256).Hash -ne $expected) {
        Remove-Item $new
        throw 'The download does not match its checksum. Nothing was installed.'
    }
    Invoke-WebRequest "$release/app.ico" -OutFile $logo -UseBasicParsing
    Stop-Hub
    Move-Item $new $exe -Force
}

# A separate icon file: Windows keeps showing the cached icon of an exe path.
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath = $exe
$link.IconLocation = "$logo,0"
$link.Save()

# PawnIO is a kernel driver, so it is only installed when asked for.
$uninstall = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO'
if (-not (Test-Path $uninstall) -and (Get-Command winget -ErrorAction SilentlyContinue)) {
    Write-Host 'CPU temperature, clock and power need the PawnIO driver (https://pawnio.eu).'
    if ((Read-Host 'Install it now? [y/N]') -eq 'y') {
        winget install --id namazso.PawnIO --exact
    }
}

$user = $identity.Name
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0
Register-ScheduledTask -TaskName $name -Force `
    -Action (New-ScheduledTaskAction -Execute $exe -Argument '--tray') `
    -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $user) `
    -Principal (New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest) `
    -Settings $settings | Out-Null
Start-ScheduledTask -TaskName $name
Write-Host 'Installed. Open "Victus Gaming Hub" from the Start menu or the tray icon.'
