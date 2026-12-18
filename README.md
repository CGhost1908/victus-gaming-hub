# Victus Gaming Hub

A small, offline replacement for OMEN Gaming Hub on the HP Victus 16, written in
Rust with plain Win32 and GDI+. One exe under 1 MB, no UI framework, no account,
no network connections.

![Dashboard](docs/screenshots/dashboard.png)

## What it does

- Performance modes (Eco, Balanced, Performance) and the matching Windows power mode
- Fan control: auto, max, a temperature curve (shared or one per fan) or fixed speeds
- Optional: the app runs the automatic fans itself, for a cooler laptop
- Keyboard light: colours, rainbow, off on battery
- Graphics mode (hybrid or discrete)
- CPU, GPU, memory, fan and battery readings
- **Clean** button that frees memory programs hold but do not use
- **Performance bar** over games (Alt + C): FPS, temperatures, RAM, fan speed
- **Side panel** over games (Alt + X): live values and quick switches
- Both overlays can be moved, resized and recoloured, with adjustable background opacity
- Its own action for the OMEN key, four themes, start with Windows

![Overlay settings](docs/screenshots/overlay.png)

## Resource use

![Memory and CPU of Victus Gaming Hub compared with OMEN Gaming Hub](docs/usage.png)

| | Victus Gaming Hub | OMEN Gaming Hub |
| --- | --- | --- |
| Window open | 13 MB, 0.14 % CPU | 483 MB, 1.72 % CPU |
| In the background | 3.0 MB, 0.08 % CPU | 228 MB, 2.17 % CPU |
| With the performance bar | 3.2 MB, 0.13 % CPU | not measured |

Measured once on a Victus 16-r0xxx (i5-13500H): memory is the private working
set, as in Task Manager, summed over each app's processes; CPU is the share of
all 16 threads over 30 seconds. OMEN Gaming Hub offers much more (game library,
store, AI tuning, network booster), so this is the cost of each app, not a like
for like test.

The window only exists while it is open; closing it hands its memory back and
leaves a small tray process.

## Screenshots

Drawn by the app's own painting code with sample data.

<table>
<tr>
<th width="50%">Hardware</th>
<th width="50%">Performance</th>
</tr>
<tr>
<td><img src="docs/screenshots/hardware.png" alt="Hardware"></td>
<td><img src="docs/screenshots/performance.png" alt="Performance"></td>
</tr>
<tr>
<th width="50%">Keyboard</th>
<th width="50%">System</th>
</tr>
<tr>
<td><img src="docs/screenshots/keyboard.png" alt="Keyboard light"></td>
<td><img src="docs/screenshots/system.png" alt="System"></td>
</tr>
<tr>
<th width="50%">Settings</th>
<th width="50%">Side panel settings</th>
</tr>
<tr>
<td><img src="docs/screenshots/settings.png" alt="Settings"></td>
<td><img src="docs/screenshots/side-panel-settings.png" alt="Side panel settings"></td>
</tr>
</table>

## Supported laptops

Built for the HP Victus and it should work on most models, which share the same
BIOS commands. Confirmed so far:

| Model | Board |
| --- | --- |
| Victus 16-r0xxx (i5-13500H, RTX 4060) | `8BBE` |

Older Victus 16-d and 16-e boards (`88EE`, `88F8`, `8A25`, `8A26`) only offer Auto
and Max fans: their BIOS has no fan levels, so Curve and Manual are not available.

**Tried it on another one? Please tell us.** Settings → **Send feedback** opens a
GitHub issue with your laptop's details already filled in: model, board, BIOS,
CPU, GPU and which features were detected. No serial number or user name. You
see the whole text before submitting, and the app itself sends nothing. We add
confirmed models to this list.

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

On Intel processors the app reads temperature, clock, power and every core. On
AMD Ryzen it reads the temperature only, and that has not been tested on an AMD
laptop yet: if you have one, please report what you see with **Send feedback**.

### OMEN Gaming Hub beside this app

Both can stay installed. While this app runs it alone answers the OMEN key: it ends
the two programs of OMEN Gaming Hub that listen to it
(`OmenCommandCenterBackground.exe` and `OmenInstallMonitor.exe`). The key still
opens OMEN Gaming Hub until you choose **Set as default** in the bar at the top of
the window, or another action in Settings. You can open OMEN Gaming Hub yourself at
any time; its window needs those two programs, so they run until you close it. When
you exit this app, OMEN Gaming Hub gets the key back.

Settings has a box for it while it is installed. **Block OMEN Gaming Hub** keeps it
and its background programs closed and stops its service (`HPOmenCap`) until you
turn the block off or exit this app. **Remove OMEN Gaming Hub** uninstalls it after
a second click.

The same by hand (it can be reinstalled from the Microsoft Store):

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

`assets/IntelMSR.bin` and `assets/AMDFamily17.bin` are from
[PawnIO.Modules](https://github.com/namazso/PawnIO.Modules),
LGPL-2.1 (`assets/PawnIO-Modules-COPYING.txt`).

Not affiliated with or endorsed by HP. HP, Victus and OMEN are trademarks of HP.
The OMEN Gaming Hub logo is HP's and is shown only to identify it in the
comparison above; it is not covered by this project's license.
