# Victus Gaming Hub

A small, offline replacement for OMEN Gaming Hub on the HP Victus 16, written in
Rust with plain Win32 and GDI+. One exe under 1 MB, no UI framework, no account,
no network connections.

![Dashboard](docs/screenshots/dashboard.png)

## What it does

- Performance modes (Eco, Balanced, Performance) and the matching Windows power mode
- Fan control: auto, max, a temperature curve or fixed speeds
- Keyboard light: colours, rainbow, off on battery
- Graphics mode (hybrid or discrete)
- CPU, GPU, memory, fan and battery readings
- **Performance bar** over games (Alt + C): FPS, temperatures, RAM, fan speed
- **Side panel** over games (Alt + X): live values and quick switches
- Both overlays can be moved, resized and recoloured, with adjustable background opacity
- Its own action for the OMEN key, four themes, start with Windows

![Overlay settings](docs/screenshots/overlay.png)

## Resource use

![About 3 MB of RAM and 0.1 % CPU while in the tray](docs/usage.png)

The window only exists while it is open; closing it hands its memory back and
leaves a small tray process. The figures are what Task Manager shows as
"Memory" (private working set).

## Screenshots

Drawn by the app's own painting code with sample data.

| Hardware | Performance |
| --- | --- |
| ![Hardware](docs/screenshots/hardware.png) | ![Performance](docs/screenshots/performance.png) |
| **Keyboard** | **System** |
| ![Keyboard light](docs/screenshots/keyboard.png) | ![System](docs/screenshots/system.png) |
| **Settings** | **Side panel settings** |
| ![Settings](docs/screenshots/settings.png) | ![Side panel settings](docs/screenshots/side-panel-settings.png) |

Over the game, the performance bar (Alt + C) and the side panel (Alt + X):

![Performance bar](docs/screenshots/performance-bar.png)

<img src="docs/screenshots/side-panel.png" alt="Side panel" width="300">

## Supported laptops

Tested on **one** machine: HP Victus 16-r0xxx, board `8BBE` (i5-13500H,
RTX 4060 Laptop). Other HP Victus and OMEN models use similar BIOS commands but
have **not** been tried; use it on them at your own risk. To see your board:

```powershell
(Get-CimInstance Win32_BaseBoard).Product
```

## Install

Paste into PowerShell:

```powershell
irm https://raw.githubusercontent.com/CGhost1908/victus-gaming-hub/main/install.ps1 | iex
```

It asks for administrator rights, downloads the latest release, checks it,
copies it to `C:\Program Files\VictusHub`, adds a Start menu entry and starts it
at log-on.

Or download `victushub.exe` from
[Releases](https://github.com/CGhost1908/victus-gaming-hub/releases/latest) and run it.
Turning on **Start with Windows** in Settings then installs it.

The exe is not code signed, so Windows SmartScreen may warn about it
(**More info → Run anyway**). It runs as administrator because the BIOS only
accepts fan and power commands from an elevated program.

### CPU temperature

Needs the [PawnIO](https://pawnio.eu) driver (the install script offers it, or
`winget install namazso.PawnIO`). Without it the BIOS chassis sensor is used.

### Optional: remove HP's OMEN Gaming Hub

The app can give the OMEN key its own action (Settings). While OMEN Gaming Hub
is installed, the key opens it as well, and both may fight over the fans. To
remove it (it can be reinstalled from the Microsoft Store):

```powershell
Get-AppxPackage AD2F1837.OMENCommandCenter | Remove-AppxPackage
```

## Hotkeys

| Keys | Action |
| --- | --- |
| Alt + C | Performance bar |
| Alt + X | Side panel |
| Ctrl + Alt + F9 / F10 / F11 | Eco / Balanced / Performance |
| Ctrl + Alt + F12 | Max fan |

## Build

```powershell
cargo test --lib                  # hardware-free logic
cargo run --example preview       # every screen with sample data -> target/preview/*.png
cargo build --release
.\install.ps1                     # installs your build
```

Pushing a tag such as `v0.1.0` builds and publishes a release.

| Path | Role |
| --- | --- |
| `src/view/` | screens: layout, widgets, painting |
| `src/gdip.rs`, `src/layered.rs` | drawing and the see-through overlay windows |
| `src/hub.rs`, `src/tray.rs`, `src/hud.rs`, `src/overlay.rs` | windows, tray, hotkeys |
| `src/app.rs`, `src/config.rs` | state and saved settings |
| `src/bios.rs`, `src/pawn.rs`, `src/sensors.rs` | hardware access |

Hardware notes: the keyboard is single-zone (one colour for all keys), fans are
set in steps of 100 RPM, and a graphics mode switch needs a restart.

## Uninstall Victus Gaming Hub

Only if you no longer want **this** app. This does not touch OMEN Gaming Hub.

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/CGhost1908/victus-gaming-hub/main/install.ps1))) -Remove
```

Settings stay in `%APPDATA%\VictusHub`.

## Credits

Logo design: [u/realdro_](https://www.reddit.com/user/realdro_) and
[u/AceSepacio95](https://www.reddit.com/user/AceSepacio95) on Reddit.

## License

[MIT](LICENSE), except the PawnIO module below.

## Third party

`assets/IntelMSR.bin` is from [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules),
LGPL-2.1 (`assets/PawnIO-Modules-COPYING.txt`).

Not affiliated with or endorsed by HP. HP, Victus and OMEN are trademarks of HP.
