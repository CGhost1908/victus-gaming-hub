# Partner Center submission

## Short description

Small, offline fan, performance and keyboard light control for HP Victus laptops.

## Description

For HP Victus laptops only. CPU temperature from the processor itself needs the
separate, optional PawnIO driver, which is not included; without it a
chassis sensor is shown.

Amber Gaming Hub is a small, open-source control panel for HP Victus laptops:

- Eco, Balanced and Performance modes
- Fan control: automatic, maximum or your own curve
- Keyboard light colour, rainbow effect and on/off
- Graphics mode switching (needs a restart)
- Live temperatures, load, clock speeds, memory, network and battery
- In-game performance bar with FPS (Alt + C) and side panel (Alt + X)
- Hotkeys, and your own choice of what the OMEN key does

The app makes no network connections and collects no data. It runs as
administrator, because the laptop's BIOS accepts these settings only from an
administrator.

Confirmed on the Victus 16-r0xxx (board 8BBE); other models may support fewer
features.

Amber Gaming Hub is an independent project. It is not affiliated with or
endorsed by HP. HP, Victus and OMEN are trademarks of HP Inc.

## Other fields

| Field | Value |
|---|---|
| Category | Utilities & tools |
| Price | Free |
| Keywords | fan control; performance mode; laptop cooling; keyboard light; temperature monitor; FPS overlay |
| Privacy policy | https://github.com/CGhost1908/victus-gaming-hub/blob/store/store/PRIVACY.md |
| Website | https://github.com/CGhost1908/victus-gaming-hub |
| Support | https://github.com/CGhost1908/victus-gaming-hub/issues |
| Screenshots | store/screenshots, in order |

## Restricted capability justification (runFullTrust, allowElevation)

The app is a classic Win32 desktop program. It sets the performance mode, fan
speed, keyboard light and graphics mode of HP Victus laptops through HP's BIOS
WMI interface (root\wmi, hpqBIntM), which Windows only allows from an elevated
process. Frame rates for the in-game bar come from an Event Tracing for Windows
session, which also needs elevation. No part of the app can do its job without
it, so the whole app requests administrator rights and the user sees the UAC
prompt when starting it.

## Notes for certification

- Requires an HP Victus laptop. On any other computer the app shows a message
  saying so and closes; this is intended.
- To test on a Victus: start the app, approve the UAC prompt and choose a
  performance mode on the first screen. All other screens then open.
- "Start with Windows" is switched on when the user picks a mode on the first
  screen, which says so; it keeps the hotkeys working. It creates a logon
  scheduled task named AmberHub that starts this package. The user can switch it
  off in Settings, and the task deletes itself at the next logon after the app
  is uninstalled.
- Optional dependency: the third-party PawnIO driver (https://pawnio.eu), used
  only to read CPU temperature, clock and power if the user has installed it
  themselves. The package neither contains nor installs it. When it is missing,
  a button on the Dashboard opens the PawnIO website in the browser.
- The app makes no network connections.
- Source code: https://github.com/CGhost1908/victus-gaming-hub/tree/store
