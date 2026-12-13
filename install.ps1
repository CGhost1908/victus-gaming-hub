# Run from an elevated PowerShell. -Remove undoes the installation.
param([switch]$Remove)
$ErrorActionPreference = 'Stop'
$name = 'VictusHub'
$target = Join-Path $env:ProgramFiles $name
$exe = Join-Path $target 'victushub.exe'
$shortcut = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\Victus Gaming Hub.lnk'

# 'VictusMod' is the earlier tray-only version.
Stop-Process -Name victushub, victusmod -Force -ErrorAction SilentlyContinue
foreach ($old in 'VictusMod', $name) {
    Unregister-ScheduledTask -TaskName $old -Confirm:$false -ErrorAction SilentlyContinue
}
$oldFolder = Join-Path $env:ProgramFiles 'VictusMod'
if (Test-Path $oldFolder) { Remove-Item $oldFolder -Recurse -Force }
if ($Remove) {
    Remove-Item $shortcut -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500
    if (Test-Path $target) { Remove-Item $target -Recurse -Force }
    return
}

# Program Files: an auto-started elevated exe must not sit in a user-writable folder.
New-Item -ItemType Directory -Force $target | Out-Null
Start-Sleep -Milliseconds 500
Copy-Item (Join-Path $PSScriptRoot 'target\release\victushub.exe') $exe -Force

$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath = $exe
# A separate file: Windows keeps showing the cached icon of an exe path.
$logo = Join-Path $target 'logo.ico'
Copy-Item (Join-Path $PSScriptRoot 'assets\app.ico') $logo -Force
$link.IconLocation = "$logo,0"
$link.Save()

$user = [Security.Principal.WindowsIdentity]::GetCurrent().Name
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0
Register-ScheduledTask -TaskName $name -Force `
    -Action (New-ScheduledTaskAction -Execute $exe -Argument '--tray') `
    -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $user) `
    -Principal (New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest) `
    -Settings $settings | Out-Null
Start-ScheduledTask -TaskName $name
