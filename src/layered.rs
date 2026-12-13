//! Paints the overlay windows with an alpha value per pixel, so that their
//! background can fade while the text on it stays solid.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gdip::Canvas;

/// Posted to an overlay window to have it painted again.
pub const WM_REDRAW: u32 = WM_APP + 30;

pub fn redraw(window: HWND) {
    // Fails only for a window that is already going away.
    let _ = unsafe { PostMessageW(Some(window), WM_REDRAW, WPARAM(0), LPARAM(0)) };
}

/// Draws the window's picture and hands it to Windows. `draw` gets the height
/// in logical units and returns None when the app is busy, which keeps the old
/// picture.
pub fn present(window: HWND, logical_width: i32, draw: impl FnOnce(&Canvas, f32) -> Option<()>) {
    let mut area = RECT::default();
    // SAFETY: every handle is created, used and released inside this call, and
    // the canvas is dropped before the bitmap that it draws into.
    unsafe {
        if GetClientRect(window, &mut area).is_err() || area.right < 1 || area.bottom < 1 {
            return;
        }
        let header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: area.right,
                // Negative: the first row is the top one.
                biHeight: -area.bottom,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(None, &header, DIB_RGB_COLORS, &mut bits, None, 0) else {
            return;
        };
        let buffer = CreateCompatibleDC(None);
        let previous = SelectObject(buffer, bitmap.into());
        let scale = area.right as f32 / logical_width as f32;
        let height = area.bottom as f32 / scale;
        let size = (area.right, area.bottom);
        let drawn = Canvas::on_bits(bits.cast(), size, scale).and_then(|c| draw(&c, height));
        if drawn.is_some() {
            let size = SIZE {
                cx: area.right,
                cy: area.bottom,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            // Fails only for a destroyed window.
            let _ = UpdateLayeredWindow(
                window,
                None,
                None,
                Some(&size),
                Some(buffer),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
        SelectObject(buffer, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(buffer);
    }
}
