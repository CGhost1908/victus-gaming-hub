//! Our own title bar in place of the Windows one: two buttons at the top
//! right, and the space around them drags the window.

use super::{MUTED, SIDEBAR_W, TEXT, WIDTH};
use crate::gdip::{Canvas, Rect};

/// Height of the strip above the screens.
pub const TITLE_H: f32 = 44.0;
/// The sidebar's logo area drags the window too.
const LOGO_H: f32 = 74.0;
const CLOSE_RED: u32 = 0xFFE5_3946;
const HOVER: u32 = 0xFF2C_2C30;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Caption {
    Minimize,
    Close,
}

fn rect(button: Caption) -> Rect {
    let from_right = match button {
        Caption::Close => 52.0,
        Caption::Minimize => 96.0,
    };
    Rect::new(WIDTH as f32 - from_right, 8.0, 40.0, 30.0)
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

pub fn paint(canvas: &Canvas, hovered: Option<Caption>) {
    for button in [Caption::Minimize, Caption::Close] {
        let r = rect(button);
        let lit = hovered == Some(button);
        if lit {
            let fill = if button == Caption::Close {
                CLOSE_RED
            } else {
                HOVER
            };
            canvas.fill(r, 6.0, fill);
        }
        let color = if lit { TEXT } else { MUTED };
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        match button {
            Caption::Minimize => canvas.line((x - 6.0, y), (x + 6.0, y), color, 1.6),
            Caption::Close => {
                canvas.line((x - 5.0, y - 5.0), (x + 5.0, y + 5.0), color, 1.6);
                canvas.line((x - 5.0, y + 5.0), (x + 5.0, y - 5.0), color, 1.6);
            }
        }
    }
}
