# victushub

A small Windows tray app in Rust that replaces OMEN Gaming Hub on an HP Victus 16
(board `8BBE`): performance modes, fan control, keyboard light, graphics mode and
live sensor readings. No UI framework: plain Win32 and GDI+.

## OMEN key

The app can give the OMEN key its own action (Settings). While OMEN Gaming Hub is
installed, the key always opens it as well. If you do not want that, uninstall it:

```powershell
Get-AppxPackage AD2F1837.OMENCommandCenter | Remove-AppxPackage
```

It can be installed again from the Microsoft Store.

## Build and run

```powershell
cargo test --lib                  # hardware-free logic
cargo run --example preview       # every screen with sample data -> target/preview/*.png
cargo build --release             # the app asks for admin rights (BIOS WMI)
.\install.ps1                     # run elevated: install and start at log-on
```

CPU temperature needs the [PawnIO](https://pawnio.eu) driver; without it the BIOS
chassis sensor is used.

## Layout

| Path | Role | Redesign? |
| --- | --- | --- |
| `src/view/` | screens: layout, widgets, painting | yes |
| `src/gdip.rs` | drawing primitives | yes, extend as needed |
| `src/text.rs` | every visible string (English) | yes |
| `assets/`, `tools/make_assets.py` | logo and icons | yes |
| `src/hub.rs`, `src/tray.rs` | window, scaling, tray, hotkeys | only if the design needs it |
| `src/app.rs`, `src/command.rs` | state and user commands | keep behaviour |
| `src/bios.rs`, `src/pawn.rs`, `src/sensors.rs`, `src/protocol.rs` | hardware access | do not change |

A screen lists its clickable `Widget`s once; the same list drives drawing and
clicks. The logical canvas is `view::WIDTH` x `view::HEIGHT` and is scaled per
monitor.

## Hardware facts

- The keyboard is **single-zone**: one colour for all keys.
- Fans are set in steps of 100 RPM; the BIOS drops manual levels after about two
  minutes, so the app renews them.
- A graphics mode switch needs a restart.

## Third party

`assets/IntelMSR.bin` is from [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules),
LGPL-2.1 (`assets/PawnIO-Modules-COPYING.txt`).

Not affiliated with HP.
