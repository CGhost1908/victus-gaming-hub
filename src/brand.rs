//! What the app is called. The Microsoft Store build (`--features store`) has a
//! name and logo of its own; the logo files are chosen in `build.rs`.

/// The first line of the two-line title.
pub const SHORT_NAME: &str = if cfg!(feature = "store") {
    "AMBER"
} else {
    "VICTUS"
};

pub const NAME: &str = if cfg!(feature = "store") {
    "Amber Gaming Hub"
} else {
    "Victus Gaming Hub"
};

/// The logon task. Both builds can be installed, so each has its own.
pub const TASK_NAME: &str = if cfg!(feature = "store") {
    "AmberHub"
} else {
    "VictusHub"
};

/// The hexagon is as tall as it is wide, so it needs more height than the V.
pub const SIDEBAR_LOGO_HEIGHT: f32 = if cfg!(feature = "store") { 40.0 } else { 26.0 };

/// The Store has no installer, so the first start is where "Start with
/// Windows" gets switched on, and where the user is told.
pub const AUTOSTART_ON_FIRST_START: bool = cfg!(feature = "store");

/// The logo designers are credited where their logo is used.
pub const SHOW_LOGO_CREDIT: bool = !cfg!(feature = "store");
