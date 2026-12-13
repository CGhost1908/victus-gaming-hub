//! The overlay window: a panel on the right edge of the monitor in use. It
//! exists only while shown and closes when it loses focus.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

use victushub::layout::fit_scale;

use crate::app::{App, Command};
use crate::gdip::Session;
use crate::hub;
use crate::sampler::{Sampler, WM_SAMPLE};
use crate::tray::{self, with_app};
use crate::view::{Art, overlay as panel};

/// Retries a click that arrived while the app was inside a BIOS call.
const TIMER_RETRY: usize = 1;
const RETRY_MS: u32 = 30;
/// How solid the panel is over the game (255 = opaque).
const OPACITY: u8 = 242;

/// Field order matters: images must be freed before the GDI+ session.
struct Resources {
    art: Art,
    _session: Session,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static RESOURCES: RefCell<Option<Resources>> = const { RefCell::new(None) };
    static SAMPLER: RefCell<Option<Sampler>> = const { RefCell::new(None) };
    static PENDING: Cell<Option<LPARAM>> = const { Cell::new(None) };
}

pub fn redraw() {
    let window = WINDOW.get();
    if !window.is_invalid() {
        // Nothing to do if the window is already going away.
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
    }
}

pub fn is_open() -> bool {
    !WINDOW.get().is_invalid()
}

pub fn close() {
    let window = WINDOW.get();
    if !window.is_invalid() {
        // Posted, so it is safe to call from inside a window message.
        let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

pub fn toggle() -> Result<()> {
    if WINDOW.get().is_invalid() {
        // SAFETY: plain window creation on the UI thread.
        unsafe { show() }
    } else {
        close();
        Ok(())
    }
}

unsafe fn show() -> Result<()> {
    // The monitor of whatever the user is doing right now.
    let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return Err(windows::core::Error::from_thread());
    }
    let area = info.rcMonitor;
    let session = Session::start().ok_or_else(windows::core::Error::from_thread)?;
    let theme = with_app(|app| app.config.theme).unwrap_or_default();
    RESOURCES.set(Some(Resources {
        art: Art::load(theme),
        _session: session,
    }));
    let instance = tray::register_class(w!("VictusOverlayWindow"), Some(window_proc))?;
    let window = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
        w!("VictusOverlayWindow"),
        w!("Victus overlay"),
        WS_POPUP,
        area.left,
        area.top,
        1,
        1,
        None,
        None,
        Some(instance),
        None,
    )?;
    SetLayeredWindowAttributes(window, COLORREF(0), OPACITY, LWA_ALPHA)?;
    // Full height on the right edge, scaled for that monitor.
    let height = area.bottom - area.top;
    let scale = fit_scale(
        GetDpiForWindow(window),
        (area.right - area.left, height),
        (panel::WIDTH, panel::HEIGHT),
    );
    let width = (panel::WIDTH as f32 * scale).round() as i32;
    SetWindowPos(
        window,
        Some(HWND_TOPMOST),
        area.right - width,
        area.top,
        width,
        height,
        SWP_SHOWWINDOW,
    )?;
    WINDOW.set(window);
    SAMPLER.set(Some(Sampler::start(window)));
    // Takes the mouse back from the game.
    let _ = SetForegroundWindow(window);
    Ok(())
}

unsafe fn paint(window: HWND) {
    hub::paint_buffered(window, panel::WIDTH, |canvas| {
        RESOURCES.with_borrow(|resources| {
            let resources = resources.as_ref()?;
            with_app(|app| panel::paint(canvas, app, &resources.art))
        })
    });
}

fn click(window: HWND, lparam: LPARAM) {
    let (x, y) = hub::mouse(window, lparam, panel::WIDTH);
    let hit = with_app(|app| {
        panel::widgets(app)
            .into_iter()
            .find(|w| w.rect.contains(x, y))
            .map(|w| w.command)
    });
    let Some(command) = hit else {
        PENDING.set(Some(lparam));
        unsafe { SetTimer(Some(window), TIMER_RETRY, RETRY_MS, None) };
        return;
    };
    match command {
        Some(Command::CloseOverlay) => close(),
        Some(Command::OpenApp) => {
            close();
            tray::open_hub();
        }
        Some(command) => {
            tray::execute(command);
        }
        None => {}
    }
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
            let latest = SAMPLER.with_borrow(|s| s.as_ref().and_then(Sampler::latest));
            if let Some(snapshot) = latest {
                // Skipped if the app is busy; the next sample follows soon.
                with_app(|app| app.update(snapshot));
                redraw();
            }
        }
        WM_TIMER if wparam.0 == TIMER_RETRY => {
            let _ = KillTimer(Some(window), TIMER_RETRY);
            if let Some(pending) = PENDING.take() {
                click(window, pending);
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => click(window, lparam),
        WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => close(),
        WM_ACTIVATE if wparam.0 as u16 == WA_INACTIVE as u16 => close(),
        WM_DESTROY => {
            WINDOW.set(HWND::default());
            PENDING.set(None);
            SAMPLER.set(None);
            RESOURCES.set(None);
            with_app(App::release_gpu);
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    LRESULT(0)
}
