//! Our own title bar in place of the Windows one: two buttons at the top
//! right, and the space around them drags the window.

use super::{BUTTON, FAINT, SIDEBAR_W, TEXT, WIDTH};
use crate::gdip::{Canvas, Rect, argb};

/// Height of the strip above the screens.
pub const TITLE_H: f32 = 44.0;
/// The sidebar's logo area drags the window too.
const LOGO_H: f32 = 74.0;
const CLOSE_RED: u32 = 0xFFE5_3946;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Caption {
    Minimize,
    Close,
}

/// The capsule holding both buttons; its right edge lines up with the cards.
const CAPSULE: Rect = Rect::new(WIDTH as f32 - 98.0, 8.0, 80.0, 30.0);

fn rect(button: Caption) -> Rect {
    let half = CAPSULE.w / 2.0;
    let x = match button {
        Caption::Minimize => CAPSULE.x,
        Caption::Close => CAPSULE.x + half,
    };
    Rect::new(x, CAPSULE.y, half, CAPSULE.h)
}

pub fn button_at(x: f32, y: f32) -> Option<Caption> {
    [Caption::Minimize, Caption::Close]
        .into_iter()
        .find(|&button| rect(button).contains(x, y))
}

/// Whether pressing at this point moves the window.
pub fn drags(x: f32, y: f32) -> bool {
    let strip = if x < SIDEBAR_W { LOGO_H } else { TITLE_H };
    y < strip && button_at(x, y).is_none()
}

pub fn paint(canvas: &Canvas, hovered: Option<Caption>, accent: u32) {
    let radius = CAPSULE.h / 2.0;
    canvas.fill(CAPSULE, radius, BUTTON);
    canvas.outline(CAPSULE, radius, FAINT, 1.0);
    let middle = CAPSULE.x + CAPSULE.w / 2.0;
    let divider = (CAPSULE.y + 8.0, CAPSULE.y + CAPSULE.h - 8.0);
    canvas.line((middle, divider.0), (middle, divider.1), FAINT, 1.0);
    for button in [Caption::Minimize, Caption::Close] {
        let r = rect(button);
        let lit = hovered == Some(button);
        if lit {
            let fill = match button {
                Caption::Close => CLOSE_RED,
                Caption::Minimize => argb(accent, 120),
            };
            let inner = Rect::new(r.x + 3.0, r.y + 3.0, r.w - 6.0, r.h - 6.0);
            canvas.fill(inner, inner.h / 2.0, fill);
        }
        let color = if lit { TEXT } else { 0xFFC4_C4CA };
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        match button {
            // A chevron pointing down: away to the taskbar.
            Caption::Minimize => canvas.polyline(
                &[(x - 5.0, y - 2.5), (x, y + 2.5), (x + 5.0, y - 2.5)],
                color,
                1.7,
            ),
            Caption::Close => {
                canvas.line((x - 4.5, y - 4.5), (x + 4.5, y + 4.5), color, 1.7);
                canvas.line((x - 4.5, y + 4.5), (x + 4.5, y - 4.5), color, 1.7);
            }
        }
    }
}
