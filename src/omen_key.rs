//! The OMEN key: the BIOS raises a WMI event for it, which we forward to the
//! main window. Runs on its own thread because waiting for the event blocks.

use std::thread;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemServices, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
    WBEM_INFINITE,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::{BSTR, Result};

use crate::bios;

/// Posted to the main window on every press.
pub const WM_OMEN_KEY: u32 = WM_APP + 20;
/// Event 29 with data 0x21A5 is the OMEN key.
const QUERY: &str = "SELECT * FROM hpqBEvnt WHERE eventID = 29 AND eventData = 8613";

/// Listens for the rest of the process lifetime.
pub fn listen(window: HWND) {
    // A window handle is just a number to another thread.
    let window = window.0 as isize;
    // Without the subscription the key keeps doing nothing here, and the BIOS
    // connection the app needs anyway would already have reported a WMI fault.
    thread::spawn(move || {
        let _ = forward(HWND(window as *mut _));
    });
}

fn forward(window: HWND) -> Result<()> {
    let services: IWbemServices = bios::connect_wmi()?;
    let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
    // SAFETY: the strings and the result array outlive each call.
    unsafe {
        let events =
            services.ExecNotificationQuery(&BSTR::from("WQL"), &BSTR::from(QUERY), flags, None)?;
        loop {
            let mut batch: [Option<IWbemClassObject>; 1] = [None];
            let mut count = 0;
            events.Next(WBEM_INFINITE, &mut batch, &mut count).ok()?;
            if count > 0 {
                // Fails only while the app is closing.
                let _ = PostMessageW(Some(window), WM_OMEN_KEY, WPARAM(0), LPARAM(0));
            }
        }
    }
}
