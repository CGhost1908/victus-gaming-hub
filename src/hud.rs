//! The performance bar window: a corner of the main display, always on top,
//! never takes focus and lets every click through to the game.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

use victushub::hudstyle::HudStyle;
use victushub::layout::fit_scale;

use crate::fps::FrameWatch;
use crate::gdip::Session;
use crate::hub;
use crate::overlay;
use crate::readings::Readings;
use crate::sampler::{Sampler, WM_SAMPLE};
use crate::tray::{self, with_app};
use crate::view::hud as bar;

const TIMER_FRAMES: usize = 1;
const FRAMES_MS: u32 = 1000;

/// Everything that exists only while the bar is shown.
struct Live {
    sampler: Sampler,
    frames: Option<FrameWatch>,
    readings: Readings,
    fps: Option<u32>,
    _session: Session,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

/// Shows or removes the bar so that it matches the setting.
pub fn sync(on: bool) -> Result<()> {
    let window = WINDOW.get();
    match (on, window.is_invalid()) {
        // SAFETY: plain window creation on the UI thread.
        (true, true) => unsafe { show() },
        // SAFETY: the window belongs to this thread.
        (false, false) => unsafe { DestroyWindow(window) },
        // Already shown: a changed look applies at once.
        // SAFETY: as above.
        (true, false) => unsafe {
            place(window);
            redraw(window);
            Ok(())
        },
        (false, true) => Ok(()),
    }
}

unsafe fn show() -> Result<()> {
    let session = Session::start().ok_or_else(windows::core::Error::from_thread)?;
    let instance = tray::register_class(w!("VictusHudWindow"), Some(window_proc))?;
    let window = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
        w!("VictusHudWindow"),
        w!("Victus performance bar"),
        WS_POPUP,
        0,
        0,
        1,
        1,
        None,
        None,
        Some(instance),
        None,
    )?;
    WINDOW.set(window);
    LIVE.set(Some(Live {
        sampler: Sampler::start(window),
        frames: FrameWatch::start(),
        readings: Readings::default(),
        fps: None,
        _session: session,
    }));
    place(window);
    let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
    SetTimer(Some(window), TIMER_FRAMES, FRAMES_MS, None);
    Ok(())
}

/// Hides the bar while the panel lies over it, since a see-through panel
/// would show both at once. `None` brings it back.
pub fn make_way(panel: Option<RECT>) {
    let window = WINDOW.get();
    if window.is_invalid() {
        return;
    }
    let mut bar = RECT::default();
    let mut shared = RECT::default();
    // SAFETY: the window belongs to this thread and the rectangles are local.
    unsafe {
        let covered = panel.is_some_and(|panel| {
            GetWindowRect(window, &mut bar).is_ok()
                && IntersectRect(&mut shared, &bar, &panel).as_bool()
        });
        let _ = ShowWindow(window, if covered { SW_HIDE } else { SW_SHOWNOACTIVATE });
    }
}

/// Keeps the bar in its chosen place on the main display and
/// above windows that have since claimed the top.
unsafe fn place(window: HWND) {
    // The panel covers this corner; do not climb over it.
    if overlay::is_open() {
        return;
    }
    let Some(area) = hub::primary_area() else {
        return;
    };
    let style = current_style();
    // Fails only for a destroyed window.
    let _ = hub::apply_look(window, style.look);
    let logical = (bar::width(style), bar::HEIGHT);
    let available = (area.right - area.left, area.bottom - area.top);
    let scale = fit_scale(GetDpiForWindow(window), available, logical) * style.size.factor();
    let size = (
        (logical.0 as f32 * scale).round() as i32,
        (logical.1 as f32 * scale).round() as i32,
    );
    let edges = (area.left, area.top, area.right, area.bottom);
    let (x, y) = style.position.origin(edges, size);
    let _ = SetWindowPos(
        window,
        Some(HWND_TOPMOST),
        x,
        y,
        size.0,
        size.1,
        SWP_NOACTIVATE,
    );
}

/// The saved look; the default while the app is busy.
fn current_style() -> HudStyle {
    with_app(|app| app.config.hud).unwrap_or_default()
}

fn redraw(window: HWND) {
    // Nothing to do if the window is already going away.
    let _ = unsafe { InvalidateRect(Some(window), None, false) };
}

unsafe fn paint(window: HWND) {
    // Skipped while the app is busy; the next sample repaints.
    let Some((accent, style)) = with_app(|app| (app.config.theme.colors().0, app.config.hud))
    else {
        let _ = ValidateRect(Some(window), None);
        return;
    };
    hub::paint_buffered(window, bar::width(style), |canvas| {
        LIVE.with_borrow(|live| {
            let live = live.as_ref()?;
            bar::paint(canvas, style, &live.readings, live.fps, accent);
            Some(())
        })
    });
}

/// Process of the window the user is working in.
unsafe fn foreground_process() -> u32 {
    let mut process = 0;
    GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process));
    process
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => paint(window),
        WM_ERASEBKGND => return LRESULT(1),
        WM_SAMPLE => {
            LIVE.with_borrow_mut(|live| {
                if let Some(live) = live
                    && let Some(snapshot) = live.sampler.latest()
                {
                    live.readings = snapshot.readings;
                }
            });
            redraw(window);
        }
        WM_TIMER if wparam.0 == TIMER_FRAMES => {
            let process = foreground_process();
            LIVE.with_borrow_mut(|live| {
                if let Some(live) = live {
                    live.fps = live.frames.as_mut().and_then(|f| f.rate(process));
                }
            });
            place(window);
            redraw(window);
        }
        WM_DESTROY => {
            WINDOW.set(HWND::default());
            LIVE.set(None);
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    LRESULT(0)
}
