//! Tray icon, global hotkeys, background upkeep and the short on-screen notice.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, SetProcessWorkingSetSize,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use victushub::config::{FanControl, OmenKey, Switch, Theme, next_mode};
use victushub::protocol::Mode;
use victushub::text::{Text, fill};
use victushub::web::{Access, ORDERS, Order};

use crate::app::{App, Command};
use crate::command::Screen;
use crate::command::mode_text;
use crate::hub;
use crate::hud;
use crate::omen_hub;
use crate::omen_key::{self, WM_OMEN_KEY};
use crate::overlay;
use crate::phone::{self, Phone, WM_PHONE};

const WM_TRAY: u32 = WM_APP + 1;
/// Sent by a second launch to open the window of the running one.
const WM_OPEN: u32 = WM_APP + 2;
const TIMER_UPKEEP: usize = 1;
const TIMER_HIDE_NOTICE: usize = 2;
const UPKEEP_MS: u32 = 3_000;
/// Presses closer together than this count as one.
const OMEN_KEY_PAUSE: Duration = Duration::from_millis(400);
const NOTICE_MS: u32 = 1_500;

const OPEN_TRIES: u32 = 50;
const OPEN_RETRY: Duration = Duration::from_millis(200);
const MENU_ECO: usize = 1;
const MENU_BALANCED: usize = 2;
const MENU_PERFORMANCE: usize = 3;
const MENU_MAX_FAN: usize = 4;
const MENU_OPEN: usize = 5;
const TIMER_RAINBOW: usize = 3;
const RAINBOW_MS: u32 = 150;
const MENU_OVERLAY: usize = 7;
const MENU_HUD: usize = 8;
/// Retries a phone's wish that arrived while the app was inside a BIOS call.
const TIMER_PHONE: usize = 4;
const PHONE_RETRY_MS: u32 = 50;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static NOTICE: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static NOTICE_TEXT: RefCell<String> = const { RefCell::new(String::new()) };
    static MAIN: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static PHONE: RefCell<Option<Phone>> = const { RefCell::new(None) };
    static PHONE_ORDER: Cell<usize> = const { Cell::new(0) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

/// Re-entrant window messages (for example while a WMI call pumps) are skipped.
pub fn with_app<T>(action: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(action))
}

pub fn error_box(message: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(message),
            w!("Victus Gaming Hub"),
            MB_ICONERROR,
        );
    }
}

fn tray_icon(theme: Theme) -> HICON {
    let png: &[u8] = match theme {
        Theme::Blue => include_bytes!("../assets/icon_blue.png"),
        Theme::Fire => include_bytes!("../assets/icon_fire.png"),
        Theme::Neon => include_bytes!("../assets/icon_neon.png"),
        Theme::Green => include_bytes!("../assets/icon_green.png"),
    };
    unsafe {
        CreateIconFromResourceEx(png, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR)
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default()
    }
}

/// The theme's icon for the window and taskbar, made once and kept.
pub fn window_icon(theme: Theme) -> HICON {
    thread_local! {
        static ICONS: RefCell<Vec<(Theme, HICON)>> = const { RefCell::new(Vec::new()) };
    }
    ICONS.with_borrow_mut(|icons| {
        if let Some(&(_, icon)) = icons.iter().find(|(t, _)| *t == theme) {
            return icon;
        }
        let icon = tray_icon(theme);
        icons.push((theme, icon));
        icon
    })
}

/// Adds, refreshes or removes the icon to match the settings.
fn update_tray() {
    let Some((mode, fan, theme, shown)) = with_app(|app| {
        let config = app.config;
        let shown = config.is_on(Switch::TrayIcon);
        (config.mode, config.fan, config.theme, shown)
    }) else {
        return;
    };
    if !shown {
        remove_tray(MAIN.get());
        return;
    }
    let fan = match fan {
        FanControl::Auto => "",
        FanControl::Max => Text::TipMax.get(),
        FanControl::Curve => Text::TipCurve.get(),
        FanControl::Manual => Text::TipManual.get(),
    };
    let mode = mode.map_or(Text::NoMode, mode_text).get();
    let tip = format!("Victus Gaming Hub: {mode}{fan}");
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: MAIN.get(),
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: tray_icon(theme),
        ..Default::default()
    };
    let limit = data.szTip.len() - 1;
    for (slot, unit) in data.szTip.iter_mut().zip(tip.encode_utf16().take(limit)) {
        *slot = unit;
    }
    // The shell copies the icon. Both calls fail only while Explorer is not
    // ready, and TaskbarCreated retries.
    unsafe {
        if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
        }
        let _ = DestroyIcon(data.hIcon);
    }
}

fn remove_tray(window: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    };
    // Fails when there is no icon to remove.
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

/// Runs a command and refreshes everything that shows the state.
pub fn execute(command: Command) -> Option<String> {
    let text = with_app(|app| app.run(command))?;
    update_tray();
    hub::redraw();
    overlay::redraw();
    sync_overlay_hotkey();
    sync_hud();
    sync_rainbow();
    sync_phone();
    Some(text)
}

/// Used by hotkeys and the tray menu, where the window may not be visible.
fn execute_with_notice(command: Command) {
    let Some(text) = execute(command) else { return };
    NOTICE_TEXT.set(text);
    unsafe {
        let width = 420;
        let notice = NOTICE.get();
        let x = (GetSystemMetrics(SM_CXSCREEN) - width) / 2;
        let _ = SetWindowPos(
            notice,
            Some(HWND_TOPMOST),
            x,
            60,
            width,
            56,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = InvalidateRect(Some(notice), None, true);
        SetTimer(Some(MAIN.get()), TIMER_HIDE_NOTICE, NOTICE_MS, None);
    }
}

/// Opens or closes the port to match the setting, and looks up the address.
fn sync_phone() {
    let Some(config) = with_app(|app| app.config) else {
        return;
    };
    let access = PHONE.with_borrow_mut(|phone| {
        if phone.as_ref().map(Phone::key) != config.phone_key {
            // Closed first: a new key uses the same port.
            *phone = None;
            *phone = config
                .phone_key
                .and_then(|key| Phone::start(MAIN.get(), key, config).ok());
        }
        match (phone, config.phone_key) {
            (_, None) => Access::Off,
            (None, Some(_)) => Access::Failed,
            (Some(_), Some(_)) => phone::access(),
        }
    });
    with_app(|app| app.phone = access);
    publish_phone();
}

/// Tells the phone page what the app is set to.
fn publish_phone() {
    PHONE.with_borrow(|phone| {
        if let Some(phone) = phone {
            with_app(|app| phone.publish(app.config, &app.message));
        }
    });
}

fn phone_order(index: usize) {
    let Some(&(_, order)) = ORDERS.get(index) else {
        return;
    };
    let command = match order {
        Order::Mode(mode) => Command::Mode(mode),
        Order::Fan(fan) => Command::Fan(fan),
    };
    if execute(command).is_none() {
        PHONE_ORDER.set(index);
        // SAFETY: the main window lives as long as the message loop.
        unsafe { SetTimer(Some(MAIN.get()), TIMER_PHONE, PHONE_RETRY_MS, None) };
    }
}

/// Runs the rainbow timer only while the effect is chosen.
fn sync_rainbow() {
    let Some(on) = with_app(|app| app.config.rainbow) else {
        return;
    };
    let window = Some(MAIN.get());
    // SAFETY: the main window lives as long as the message loop.
    unsafe {
        if on {
            SetTimer(window, TIMER_RAINBOW, RAINBOW_MS, None);
        } else {
            // Fails when there was no timer.
            let _ = KillTimer(window, TIMER_RAINBOW);
        }
    }
}

/// Shows or hides the performance bar to match the setting.
fn sync_hud() {
    let Some(on) = with_app(|app| app.config.is_on(Switch::Hud)) else {
        return;
    };
    if let Err(error) = hud::sync(on) {
        error_box(&error.to_string());
    }
}

/// Alt + X belongs to us only while the overlay is switched on.
fn sync_overlay_hotkey() {
    let Some(on) = with_app(|app| app.config.is_on(Switch::Overlay)) else {
        return;
    };
    let window = Some(MAIN.get());
    // SAFETY: the main window lives as long as the message loop. A key taken by
    // another program still leaves the tray menu entry.
    unsafe {
        let _ = UnregisterHotKey(window, MENU_OVERLAY as i32);
        if on {
            let modifiers = MOD_ALT | MOD_NOREPEAT;
            let key = u32::from(VK_X.0);
            let _ = RegisterHotKey(window, MENU_OVERLAY as i32, modifiers, key);
        }
    }
}

pub fn open_hub() {
    if let Err(error) = hub::show() {
        error_box(&error.to_string());
    }
}

fn menu_command(choice: usize) {
    match choice {
        MENU_ECO => execute_with_notice(Command::Mode(Mode::Eco)),
        MENU_BALANCED => execute_with_notice(Command::Mode(Mode::Balanced)),
        MENU_PERFORMANCE => execute_with_notice(Command::Mode(Mode::Performance)),
        MENU_MAX_FAN => {
            let max = with_app(|app| app.config.fan == FanControl::Max).unwrap_or(false);
            execute_with_notice(Command::Fan(if max {
                FanControl::Auto
            } else {
                FanControl::Max
            }));
        }
        MENU_OPEN => open_hub(),
        MENU_HUD => {
            let Some(on) = with_app(|app| app.config.is_on(Switch::Hud)) else {
                return;
            };
            // The bar itself is the feedback; no notice over the game.
            execute(Command::Switch(Switch::Hud, !on));
        }
        MENU_OVERLAY => {
            if let Err(error) = overlay::toggle() {
                error_box(&error.to_string());
            }
        }
        _ => {}
    }
}

fn omen_key_pressed() {
    thread_local! {
        static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
    }
    let now = Instant::now();
    if LAST
        .replace(Some(now))
        .is_some_and(|last| now.duration_since(last) < OMEN_KEY_PAUSE)
    {
        return;
    }
    let state = with_app(|app| {
        app.check_omen_hub();
        let blocked = app.config.is_on(Switch::BlockOmenHub);
        (app.config.omen_key, app.config.mode, blocked)
    });
    let Some((action, mode, blocked)) = state else {
        return;
    };
    match action {
        OmenKey::OmenHub => {
            // Blocked, it would only be closed again at once.
            if !blocked && !omen_hub::open() {
                open_hub();
                hub::raise();
            }
        }
        OmenKey::OpenHub => {
            open_hub();
            hub::raise();
        }
        OmenKey::CycleMode => execute_with_notice(Command::Mode(next_mode(mode))),
        OmenKey::MaxFan => menu_command(MENU_MAX_FAN),
        OmenKey::Nothing => {}
    }
}

fn show_menu(window: HWND) {
    let Some((mode, max_fan)) =
        with_app(|app| (app.config.mode, app.config.fan == FanControl::Max))
    else {
        return;
    };
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        let add = |flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
            // A missing entry is visible to the user; nothing else to handle.
            let _ = AppendMenuW(menu, flags, id, &HSTRING::from(text));
        };
        let item = |text: Text, key: &str| fill("{}\t{}", &[text.get(), key]);
        add(MF_STRING, MENU_OPEN, Text::OpenHub.get());
        if with_app(|app| app.config.is_on(Switch::Overlay)) == Some(true) {
            let entry = item(Text::Overlay, "Alt+X");
            add(MF_STRING, MENU_OVERLAY, &entry);
        }
        let hud_on = with_app(|app| app.config.is_on(Switch::Hud)) == Some(true);
        add(check(hud_on), MENU_HUD, &item(Text::Hud, "Alt+C"));
        add(MF_SEPARATOR, 0, "");
        let modes = [
            (Mode::Eco, MENU_ECO, "Ctrl+Alt+F9"),
            (Mode::Balanced, MENU_BALANCED, "Ctrl+Alt+F10"),
            (Mode::Performance, MENU_PERFORMANCE, "Ctrl+Alt+F11"),
        ];
        for (entry, id, key) in modes {
            add(check(mode == Some(entry)), id, &item(mode_text(entry), key));
        }
        let max_item = item(Text::MaxFan, "Ctrl+Alt+F12");
        add(check(max_fan), MENU_MAX_FAN, &max_item);

        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let choice = TrackPopupMenu(menu, flags, cursor.x, cursor.y, None, window, None);
        let _ = DestroyMenu(menu);
        menu_command(choice.0 as usize);
    }
}

unsafe extern "system" fn main_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_TRAY => match lparam.0 as u32 {
            WM_LBUTTONUP => open_hub(),
            WM_RBUTTONUP => show_menu(window),
            _ => {}
        },
        WM_OPEN => open_hub(),
        WM_OMEN_KEY => omen_key_pressed(),
        WM_HOTKEY => menu_command(wparam.0),
        WM_TIMER if wparam.0 == TIMER_UPKEEP => {
            with_app(App::tick);
            publish_phone();
        }
        WM_TIMER if wparam.0 == TIMER_RAINBOW => {
            let shown = with_app(|app| app.rainbow_step() && app.screen == Screen::Light);
            if shown == Some(true) {
                hub::redraw();
            }
        }
        WM_PHONE => phone_order(wparam.0),
        WM_TIMER if wparam.0 == TIMER_PHONE => {
            let _ = KillTimer(Some(window), TIMER_PHONE);
            phone_order(PHONE_ORDER.get());
        }
        WM_TIMER if wparam.0 == TIMER_HIDE_NOTICE => {
            let _ = KillTimer(Some(window), TIMER_HIDE_NOTICE);
            let _ = ShowWindow(NOTICE.get(), SW_HIDE);
        }
        // Log-off and shutdown do not destroy windows.
        WM_ENDSESSION if wparam.0 != 0 => {
            with_app(App::shutdown);
        }
        WM_DESTROY => {
            // Free every window now; this also ends the frame trace.
            overlay::destroy();
            hub::destroy();
            let _ = hud::sync(false);
            PHONE.set(None);
            with_app(App::shutdown);
            with_app(App::give_omen_key_back);
            remove_tray(window);
            PostQuitMessage(0);
        }
        _ if message == TASKBAR_CREATED.get() => update_tray(),
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    LRESULT(0)
}

unsafe extern "system" fn notice_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message != WM_PAINT {
        return DefWindowProcW(window, message, wparam, lparam);
    }
    let mut paint = PAINTSTRUCT::default();
    let context = BeginPaint(window, &mut paint);
    let mut area = RECT::default();
    let _ = GetClientRect(window, &mut area);
    FillRect(context, &area, HBRUSH(GetStockObject(BLACK_BRUSH).0));
    SetBkMode(context, TRANSPARENT);
    SetTextColor(context, COLORREF(0x00FF_FFFF));
    let mut wide: Vec<u16> = NOTICE_TEXT.with_borrow(|text| text.encode_utf16().collect());
    DrawTextW(
        context,
        &mut wide,
        &mut area,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    let _ = EndPaint(window, &paint);
    LRESULT(0)
}

pub unsafe fn register_class(name: PCWSTR, proc: WNDPROC) -> Result<HINSTANCE> {
    let instance: HINSTANCE = GetModuleHandleW(None)?.into();
    let icon = LoadIconW(Some(instance), PCWSTR(std::ptr::without_provenance(1)))
        .unwrap_or_else(|_| window_icon(Theme::default()));
    let class = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: proc,
        hInstance: instance,
        hIcon: icon,
        lpszClassName: name,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return Err(windows::core::Error::from_thread());
    }
    Ok(instance)
}

/// An invisible window of the given class.
unsafe fn create_window(
    class: PCWSTR,
    proc: WNDPROC,
    extended: WINDOW_EX_STYLE,
    style: WINDOW_STYLE,
) -> Result<HWND> {
    let instance = register_class(class, proc)?;
    CreateWindowExW(
        extended,
        class,
        class,
        style,
        0,
        0,
        0,
        0,
        None,
        None,
        Some(instance),
        None,
    )
}

/// Asks the instance that already runs to open its window. It may still be
/// starting and have no window yet, so this waits a while, then gives up.
unsafe fn open_running() -> Result<()> {
    for _ in 0..OPEN_TRIES {
        if let Ok(running) = FindWindowW(w!("VictusHubTray"), None) {
            return PostMessageW(Some(running), WM_OPEN, WPARAM(0), LPARAM(0));
        }
        std::thread::sleep(OPEN_RETRY);
    }
    Ok(())
}

pub fn run(open_window: bool) -> Result<()> {
    unsafe {
        let _mutex = CreateMutexW(None, true, w!("Local\\VictusHub"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if !open_window {
                return Ok(());
            }
            return open_running();
        }
        // Without it Windows would only blur the window on scaled screens.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let app = App::new()?;

        let window = create_window(
            w!("VictusHubTray"),
            Some(main_proc),
            WINDOW_EX_STYLE::default(),
            WS_OVERLAPPED,
        )?;
        let notice_style =
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        let notice = create_window(
            w!("VictusHubNotice"),
            Some(notice_proc),
            notice_style,
            WS_POPUP,
        )?;
        SetLayeredWindowAttributes(notice, COLORREF(0), 220, LWA_ALPHA)?;
        MAIN.set(window);
        NOTICE.set(notice);
        APP.set(Some(app));
        omen_key::listen(window);

        // Explorer runs unelevated; let its messages reach this elevated window.
        TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        for message in [TASKBAR_CREATED.get(), WM_TRAY] {
            let _ = ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, None);
        }
        update_tray();

        let keys = [
            (MENU_ECO, VK_F9),
            (MENU_BALANCED, VK_F10),
            (MENU_PERFORMANCE, VK_F11),
            (MENU_MAX_FAN, VK_F12),
        ];
        for (command, key) in keys {
            // A key taken by another program still works from the tray menu.
            let _ = RegisterHotKey(
                Some(window),
                command as i32,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                key.0 as u32,
            );
        }
        let _ = RegisterHotKey(
            Some(window),
            MENU_HUD as i32,
            MOD_ALT | MOD_NOREPEAT,
            u32::from(VK_C.0),
        );
        sync_hud();
        sync_overlay_hotkey();
        sync_rainbow();
        sync_phone();
        SetTimer(Some(window), TIMER_UPKEEP, UPKEEP_MS, None);
        // A first start shows the window even from the installer's `--tray`,
        // to ask for the performance mode.
        if open_window || with_app(|app| app.ask_mode) == Some(true) {
            open_hub();
        } else {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        // Dropped here, while all threads still run: releasing the BIOS link
        // during process teardown hangs the exit.
        APP.set(None);
        Ok(())
    }
}
