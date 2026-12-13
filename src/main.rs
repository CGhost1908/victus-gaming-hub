#![windows_subsystem = "windows"]
// SAFETY: every `unsafe` here is a Win32, GDI+, NVML, PawnIO or WMI call with pointers to
// locals that outlive the call; handles are released by their owning types.
#![allow(unsafe_op_in_unsafe_fn)]

mod app;
mod autostart;
mod bios;
mod command;
mod feedback;
mod fps;
mod gdip;
mod hub;
mod hud;
mod layered;
mod monitor;
mod omen_key;
mod overlay;
mod pawn;
mod readings;
mod sampler;
mod sensors;
mod system_hooks;
mod tray;
mod view;

fn main() {
    // `--tray` (used at log-on) starts without opening the window.
    let open_window = !std::env::args().any(|arg| arg == "--tray");
    if let Err(error) = tray::run(open_window) {
        tray::error_box(&error.to_string());
    }
}
