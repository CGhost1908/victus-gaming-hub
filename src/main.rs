#![windows_subsystem = "windows"]
// SAFETY: every `unsafe` here is a Win32, GDI+, NVML, PawnIO or WMI call with pointers to
// locals that outlive the call; handles are released by their owning types.
#![allow(unsafe_op_in_unsafe_fn)]

mod app;
mod autostart;
mod bios;
mod cleaner;
mod command;
mod fans;
mod feedback;
mod fps;
mod gdip;
mod hub;
mod hud;
mod install;
mod layered;
mod monitor;
mod omen_control;
mod omen_hub;
mod omen_key;
mod overlay;
mod pawn;
mod phone;
mod processes;
mod readings;
mod sampler;
mod sensors;
mod system_hooks;
mod tray;
mod view;

fn main() {
    let given = |flag: &str| std::env::args().any(|arg| arg == flag);
    if given("--install") || given("--uninstall") {
        let done = if given("--install") {
            install::install()
        } else {
            install::uninstall()
        };
        std::process::exit(i32::from(done.is_err()));
    }
    // `--tray` (used at log-on) starts without opening the window.
    let open_window = !given("--tray");
    if let Err(error) = tray::run(open_window) {
        tray::error_box(&error.to_string());
    }
}
