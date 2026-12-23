//! The main window. It exists only while open, so the tray stays small.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};

use victushub::layout::{fit_scale, keep_inside};
use victushub::text::Text;

use crate::app::{App, Command};
use crate::gdip::{Canvas, Session};
use crate::sampler::{Sampler, WM_SAMPLE};
use crate::tray::{self, with_app};
use crate::view::titlebar::{self, Caption};
use crate::view::{self, Art};

/// Retries a click that arrived while the app was inside a BIOS call.
const TIMER_RETRY: usize = 1;
const RETRY_MS: u32 = 30;
/// Draws the cleaning of memory, only while it lasts.
const TIMER_CLEANING: usize = 2;
const CLEANING_MS: u32 = 33;
/// No Windows frame: the view draws its own title bar.
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_POPUP.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
/// Hairline around the window, as a COLORREF (blue, green, red).
const EDGE_COLOR: u32 = 0x002E_2A2A;
/// Not exported by the features in use.
const WM_MOUSELEAVE: u32 = 0x02A3;

/// Field order matters: images must be freed before the GDI+ session.
struct Resources {
    art: Art,
    _session: Session,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static RESOURCES: RefCell<Option<Resources>> = const { RefCell::new(None) };
    static DRAG: Cell<Option<usize>> = const { Cell::new(None) };
    static SLIDING: Cell<bool> = const { Cell::new(false) };
    static SAMPLER: RefCell<Option<Sampler>> = const { RefCell::new(None) };
    static PENDING: Cell<Option<LPARAM>> = const { Cell::new(None) };
    static HOVER: Cell<Option<Caption>> = const { Cell::new(None) };
}

/// Removes the window at once, freeing what it holds.
pub fn destroy() {
    let window = WINDOW.get();
    if !window.is_invalid() {
        // SAFETY: the window belongs to this thread. Fails only if it is gone.
        let _ = unsafe { DestroyWindow(window) };
    }
}

pub fn redraw() {
    let window = WINDOW.get();
    if !window.is_invalid() {
        // Nothing to do if the window is already going away.
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
    }
}

fn set_window_icon(window: HWND, theme: victushub::config::Theme) {
    let icon = tray::window_icon(theme);
    unsafe {
        let _ = SendMessageW(
            window,
            WM_SETICON,
            Some(WPARAM(ICON_SMALL as usize)),
            Some(LPARAM(icon.0 as isize)),
        );
        let _ = SendMessageW(
            window,
            WM_SETICON,
            Some(WPARAM(ICON_BIG as usize)),
            Some(LPARAM(icon.0 as isize)),
        );
    }
}

fn reload_art() {
    let Some(theme) = with_app(|app| app.config.theme) else {
        return;
    };
    RESOURCES.with_borrow_mut(|resources| {
        if let Some(resources) = resources {
            resources.art = Art::load(theme);
        }
    });
    let window = WINDOW.get();
    if !window.is_invalid() {
        set_window_icon(window, theme);
    }
}

/// Puts the window above others; a key press seen through WMI does not give
/// the app the right to take focus by itself.
pub fn raise() {
    let window = WINDOW.get();
    if window.is_invalid() {
        return;
    }
    let flags = SWP_NOMOVE | SWP_NOSIZE;
    // SAFETY: the window belongs to this thread; failure only leaves it behind.
    unsafe {
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        let _ = SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
    }
}

pub fn show() -> Result<()> {
    unsafe {
        let existing = WINDOW.get();
        if !existing.is_invalid() {
            let _ = ShowWindow(existing, SW_RESTORE);
            let _ = SetForegroundWindow(existing);
            return Ok(());
        }
        let session = Session::start().ok_or_else(windows::core::Error::from_thread)?;
        let (theme, saved) =
            with_app(|app| (app.config.theme, app.config.window)).unwrap_or_default();
        RESOURCES.set(Some(Resources {
            art: Art::load(theme),
            _session: session,
        }));

        let instance = tray::register_class(w!("VictusHubWindow"), Some(window_proc))?;
        // Created hidden where it was last left, then sized for that monitor.
        let (x, y) = saved.unwrap_or((CW_USEDEFAULT, CW_USEDEFAULT));
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("VictusHubWindow"),
            w!("Victus Gaming Hub"),
            STYLE,
            x,
            y,
            view::WIDTH,
            view::HEIGHT,
            None,
            None,
            Some(instance),
            None,
        )?;
        resize(window, saved);
        set_window_icon(window, theme);
        WINDOW.set(window);
        set_frame(window);
        SAMPLER.set(Some(Sampler::start(window)));
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        Ok(())
    }
}

/// Rounded corners and a thin edge. Cosmetic: older builds keep square ones.
unsafe fn set_frame(window: HWND) {
    let corners = DWMWCP_ROUND;
    let edge = EDGE_COLOR;
    let _ = DwmSetWindowAttribute(
        window,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        (&raw const corners).cast(),
        size_of_val(&corners) as u32,
    );
    let _ = DwmSetWindowAttribute(
        window,
        DWMWA_BORDER_COLOR,
        (&raw const edge).cast(),
        size_of_val(&edge) as u32,
    );
}

/// Sizes the window for its monitor's DPI, never larger than the work area.
/// Without `position` it is centred; with one it is kept inside the work area.
unsafe fn resize(window: HWND, position: Option<(i32, i32)>) {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return;
    }
    let work = info.rcWork;
    let dpi = GetDpiForWindow(window);
    let mut border = RECT::default();
    // On failure the border stays zero and the window is a little tight.
    let _ = AdjustWindowRectExForDpi(&mut border, STYLE, false, WINDOW_EX_STYLE::default(), dpi);
    let (extra_w, extra_h) = (border.right - border.left, border.bottom - border.top);
    let available = (
        work.right - work.left - extra_w,
        work.bottom - work.top - extra_h,
    );
    let scale = fit_scale(dpi, available, (view::WIDTH, view::HEIGHT));
    let width = (view::WIDTH as f32 * scale).round() as i32 + extra_w;
    let height = (view::HEIGHT as f32 * scale).round() as i32 + extra_h;
    let area = (work.left, work.top, work.right, work.bottom);
    let (x, y) = match position {
        Some(position) => keep_inside(position, (width, height), area),
        None => (
            work.left + (work.right - work.left - width) / 2,
            work.top + (work.bottom - work.top - height) / 2,
        ),
    };
    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
    // Fails only for a destroyed window.
    let _ = SetWindowPos(window, None, x, y, width, height, flags);
    let _ = InvalidateRect(Some(window), None, false);
}

/// Saves where the user dragged the window, so it opens there next time.
unsafe fn remember_position(window: HWND) {
    let mut rect = RECT::default();
    if IsIconic(window).as_bool() || GetWindowRect(window, &mut rect).is_err() {
        return;
    }
    let position = Some((rect.left, rect.top));
    with_app(|app| {
        if app.config.window != position {
            app.config.window = position;
            app.save();
        }
    });
}

/// Physical pixels per logical unit, from the size the window actually has.
fn scale_of(window: HWND, logical_width: i32) -> f32 {
    let mut area = RECT::default();
    // Fails only for a destroyed window, where the scale no longer matters.
    let _ = unsafe { GetClientRect(window, &mut area) };
    (area.right as f32 / logical_width as f32).max(0.1)
}

/// Paints off screen and copies the result, so nothing flickers. `draw` returns
/// None when the app is busy, which keeps the old picture.
pub unsafe fn paint_buffered(
    window: HWND,
    logical_width: i32,
    draw: impl FnOnce(&Canvas) -> Option<()>,
) {
    let mut paint = PAINTSTRUCT::default();
    let target = BeginPaint(window, &mut paint);
    let mut area = RECT::default();
    let _ = GetClientRect(window, &mut area);
    let buffer = CreateCompatibleDC(Some(target));
    let bitmap = CreateCompatibleBitmap(target, area.right, area.bottom);
    let previous = SelectObject(buffer, bitmap.into());
    let drawn = Canvas::new(buffer, scale_of(window, logical_width)).and_then(|c| draw(&c));
    if drawn.is_some() {
        let _ = BitBlt(
            target,
            0,
            0,
            area.right,
            area.bottom,
            Some(buffer),
            0,
            0,
            SRCCOPY,
        );
    }
    SelectObject(buffer, previous);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(buffer);
    let _ = EndPaint(window, &paint);
}

unsafe fn paint(window: HWND) {
    paint_buffered(window, view::WIDTH, |canvas| {
        RESOURCES.with_borrow(|resources| {
            let resources = resources.as_ref()?;
            with_app(|app| {
                view::paint(canvas, app, &resources.art);
                let accent = app.config.theme.colors().0;
                titlebar::paint(canvas, HOVER.get(), accent);
            })
        })
    });
}

/// Pointer position in logical units.
pub fn mouse(window: HWND, lparam: LPARAM, logical_width: i32) -> (f32, f32) {
    let scale = scale_of(window, logical_width);
    let x = f32::from(lparam.0 as u16 as i16);
    let y = f32::from((lparam.0 >> 16) as u16 as i16);
    (x / scale, y / scale)
}

/// Lets the empty part of the title bar drag the window.
unsafe fn hit_test(window: HWND, lparam: LPARAM) -> LRESULT {
    let mut point = POINT {
        x: i32::from(lparam.0 as u16 as i16),
        y: i32::from((lparam.0 >> 16) as u16 as i16),
    };
    // Fails only for a destroyed window.
    let _ = ScreenToClient(window, &mut point);
    let scale = scale_of(window, view::WIDTH);
    let (x, y) = (point.x as f32 / scale, point.y as f32 / scale);
    let on_button = with_app(|app| view::banner::has_button_at(app, x, y)) == Some(true);
    let drags = titlebar::drags(x, y) && !on_button;
    LRESULT(if drags { HTCAPTION } else { HTCLIENT } as isize)
}

fn set_hover(window: HWND, hovered: Option<Caption>, point: Option<(f32, f32)>) {
    let mode = with_app(|app| {
        let mode = point.and_then(|(x, y)| view::hovered_mode(app, x, y));
        let changed = app.hovered_mode != mode;
        app.hovered_mode = mode;
        (mode, changed)
    });
    let (mode, changed) = mode.unwrap_or_default();
    if HOVER.replace(hovered) != hovered || changed {
        redraw();
    }
    if hovered.is_some() || mode.is_some() {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: window,
            dwHoverTime: 0,
        };
        // Without it the highlight would only clear on the next move.
        let _ = unsafe { TrackMouseEvent(&mut track) };
    }
}

fn press(window: HWND, button: Caption) {
    HOVER.set(None);
    match button {
        // SAFETY: the window belongs to this thread.
        Caption::Minimize => unsafe {
            let _ = ShowWindow(window, SW_MINIMIZE);
        },
        // SAFETY: as above; posted so the click finishes first.
        Caption::Close => unsafe {
            let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
        },
    }
}

/// The bounds of the main display; the overlays stay there.
pub fn primary_area() -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure states its size. The origin is on the main display.
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        GetMonitorInfoW(monitor, &mut info)
            .as_bool()
            .then_some(info.rcMonitor)
    }
}

/// Switching the graphics mux needs a restart, so ask first.
fn confirmed(window: HWND, command: Command) -> bool {
    let Command::Graphics(mode) = command else {
        return true;
    };
    if with_app(|app| app.graphics) == Some(Some(mode)) {
        return false;
    }
    let Some(question) = with_app(|_| Text::GraphicsConfirm.get()) else {
        return false;
    };
    let question = HSTRING::from(question);
    let flags = MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2;
    unsafe { MessageBoxW(Some(window), &question, w!("Victus Gaming Hub"), flags) == IDYES }
}

fn slide(x: f32) {
    if let Some(command) = with_app(|app| view::slide(app, x)).flatten() {
        tray::execute(command);
        redraw();
    }
}

fn click(window: HWND, lparam: LPARAM) {
    let (x, y) = mouse(window, lparam, view::WIDTH);
    if let Some(button) = titlebar::button_at(x, y) {
        press(window, button);
        return;
    }
    if with_app(|app| view::on_slider(app, x, y)) == Some(true) {
        SLIDING.set(true);
        unsafe { SetCapture(window) };
        slide(x);
        return;
    }
    let hit = with_app(|app| {
        let point = view::curve_point_at(app, x, y);
        let command = view::widgets(app)
            .into_iter()
            .find(|w| w.rect.contains(x, y))
            .map(|w| w.command);
        (point, command)
    });
    let Some((point, command)) = hit else {
        // Busy inside a BIOS call: try the same click again shortly.
        PENDING.set(Some(lparam));
        unsafe { SetTimer(Some(window), TIMER_RETRY, RETRY_MS, None) };
        return;
    };
    if point.is_some() {
        DRAG.set(point);
        unsafe { SetCapture(window) };
        return;
    }
    let Some(command) = command else { return };
    if !confirmed(window, command) {
        return;
    }
    tray::execute(command);
    if command == Command::CleanMemory {
        // Without it the result shows with the next reading.
        unsafe { SetTimer(Some(window), TIMER_CLEANING, CLEANING_MS, None) };
    }
    if matches!(command, Command::Theme(_)) {
        reload_art();
    }
    redraw();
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
                with_app(|app| {
                    app.update(snapshot);
                    app.follow_cleaning();
                });
                redraw();
            }
        }
        WM_TIMER if wparam.0 == TIMER_RETRY => {
            let _ = KillTimer(Some(window), TIMER_RETRY);
            if let Some(pending) = PENDING.take() {
                click(window, pending);
            }
        }
        WM_TIMER if wparam.0 == TIMER_CLEANING => {
            // Busy in a BIOS call counts as going on.
            if with_app(App::follow_cleaning) == Some(false) {
                let _ = KillTimer(Some(window), TIMER_CLEANING);
            }
            redraw();
        }
        // A rapid second click arrives as a double click; treat it as a click.
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => click(window, lparam),
        WM_DPICHANGED => {
            // SAFETY: for this message lparam points to the suggested RECT.
            let suggested = *(lparam.0 as *const RECT);
            resize(window, Some((suggested.left, suggested.top)));
        }
        WM_DISPLAYCHANGE => resize(window, None),
        WM_EXITSIZEMOVE => remember_position(window),
        WM_NCHITTEST => return hit_test(window, lparam),
        WM_MOUSELEAVE => set_hover(window, None, None),
        WM_MOUSEMOVE => {
            let (x, y) = mouse(window, lparam, view::WIDTH);
            set_hover(window, titlebar::button_at(x, y), Some((x, y)));
            if SLIDING.get() {
                slide(x);
            }
            if let Some(index) = DRAG.get() {
                with_app(|app| {
                    let level = view::level_at(app, y);
                    app.drag_curve(index, level);
                });
                redraw();
            }
        }
        WM_LBUTTONUP => {
            if SLIDING.take() {
                // Fails only if the capture is already gone.
                let _ = ReleaseCapture();
            }
            if DRAG.take().is_some() {
                // Fails only if the capture is already gone.
                let _ = ReleaseCapture();
                with_app(App::commit_curve);
                redraw();
            }
        }
        WM_DESTROY => {
            WINDOW.set(HWND::default());
            DRAG.set(None);
            SLIDING.set(false);
            PENDING.set(None);
            HOVER.set(None);
            SAMPLER.set(None);
            RESOURCES.set(None);
            with_app(App::release_gpu);
            // Give the window's memory back; only the tray remains.
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    LRESULT(0)
}
