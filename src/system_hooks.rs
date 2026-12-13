//! Windows power mode sync and the Windows key lock.

use std::cell::Cell;

use windows::Win32::Foundation::{FreeLibrary, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LWIN, VK_RWIN};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL,
};
use windows::core::{GUID, s, w};

use victushub::protocol::Mode;

/// Power mode overlay GUIDs, as the Windows settings page uses them.
fn overlay(mode: Mode) -> GUID {
    match mode {
        Mode::Eco => GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a),
        Mode::Balanced => GUID::zeroed(),
        Mode::Performance => GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238),
    }
}

/// Moves the Windows power mode slider to match `mode`.
pub fn sync_power_mode(mode: Mode) -> bool {
    type SetOverlay = unsafe extern "system" fn(GUID) -> u32;
    unsafe {
        let Ok(library) = LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
        else {
            return false;
        };
        let done =
            GetProcAddress(library, s!("PowerSetActiveOverlayScheme")).is_some_and(|address| {
                // SAFETY: the export has this signature on Windows 10 and later.
                let set: SetOverlay = std::mem::transmute(address);
                set(overlay(mode)) == 0
            });
        let _ = FreeLibrary(library);
        done
    }
}

thread_local! {
    static HOOK: Cell<Option<HHOOK>> = const { Cell::new(None) };
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for WH_KEYBOARD_LL, lparam points to a KBDLLHOOKSTRUCT.
        let key = (*(lparam.0 as *const KBDLLHOOKSTRUCT)).vkCode;
        if key == u32::from(VK_LWIN.0) || key == u32::from(VK_RWIN.0) {
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Swallows both Windows keys while on. Must run on the thread with the
/// message loop (the tray thread).
pub fn lock_windows_key(on: bool) -> bool {
    match (on, HOOK.get()) {
        (true, None) => unsafe {
            let module = GetModuleHandleW(None).ok().map(Into::into);
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0);
            HOOK.set(hook.ok());
            HOOK.get().is_some()
        },
        (false, Some(hook)) => {
            // If unhooking fails the hook dies with the process anyway.
            let _ = unsafe { UnhookWindowsHookEx(hook) };
            HOOK.set(None);
            true
        }
        _ => true,
    }
}
