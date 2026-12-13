//! The little screen on the Overlay page: the real bar or panel, scaled down,
//! over a plain game-like backdrop.

use victushub::hudstyle::HudPosition;
use victushub::look::{Background, Look};
use victushub::panelstyle::Side;

use super::{Art, FAINT, Widget, hidden, hud, overlay};
use crate::app::App;
use crate::command::Command;
use crate::gdip::{Canvas, Rect, argb};

pub const SCREEN: Rect = Rect::new(64.0, 156.0, 480.0, 270.0);
const BEZEL: f32 = 8.0;
/// The screen stands for one this many logical pixels wide.
const WIDE: f32 = 800.0;
const SKY: u32 = 0x10_1826;

/// Clicking a part of the screen moves the overlay there.
pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    if app.panel_tab {
        let half = SCREEN.w / 2.0;
        for (i, side) in [Side::Left, Side::Right].into_iter().enumerate() {
            let rect = Rect::new(SCREEN.x + i as f32 * half, SCREEN.y, half, SCREEN.h);
            let next = app.config.panel.on_side(side);
            list.push(hidden(rect, Command::Panel(next)));
        }
        return;
    }
    let (w, h) = (SCREEN.w / 3.0, SCREEN.h / 2.0);
    for (i, position) in HudPosition::ALL.into_iter().enumerate() {
        let x = SCREEN.x + (i % 3) as f32 * w;
        let y = SCREEN.y + (i / 3) as f32 * h;
        let next = app.config.hud.placed(position);
        list.push(hidden(Rect::new(x, y, w, h), Command::Hud(next)));
    }
}

fn backdrop(canvas: &Canvas, accent: u32) {
    let frame = Rect::new(
        SCREEN.x - BEZEL,
        SCREEN.y - BEZEL,
        SCREEN.w + 2.0 * BEZEL,
        SCREEN.h + 2.0 * BEZEL,
    );
    canvas.fill(frame, 10.0, 0xFF05_0506);
    canvas.outline(frame, 10.0, FAINT, 1.5);
    canvas.fill(SCREEN, 0.0, argb(SKY, 255));
    let at = |x: f32, y: f32| (SCREEN.x + x * SCREEN.w, SCREEN.y + y * SCREEN.h);
    canvas.dot(at(0.72, 0.36), 22.0, argb(accent, 60));
    canvas.polygon(
        &[
            at(0.0, 0.66),
            at(0.2, 0.42),
            at(0.34, 0.58),
            at(0.52, 0.34),
            at(0.78, 0.7),
            at(1.0, 0.5),
            at(1.0, 1.0),
            at(0.0, 1.0),
        ],
        0xFF17_2339,
    );
    canvas.polygon(
        &[
            at(0.0, 0.82),
            at(0.3, 0.64),
            at(0.58, 0.86),
            at(0.8, 0.72),
            at(1.0, 0.82),
            at(1.0, 1.0),
            at(0.0, 1.0),
        ],
        0xFF0C_1322,
    );
    // The stand.
    let under = SCREEN.y + SCREEN.h + BEZEL;
    let middle = SCREEN.x + SCREEN.w / 2.0;
    let stand = [
        (middle - 26.0, under),
        (middle + 26.0, under),
        (middle + 44.0, under + 9.0),
        (middle - 44.0, under + 9.0),
    ];
    canvas.polygon(&stand, 0xFF2A_2A2E);
}

/// Fades what was drawn in `rect` towards the backdrop, as opacity would.
fn fade(canvas: &Canvas, rect: Rect, look: Look) {
    // A tint over a bare background would draw the box that is not there.
    if look.background != Background::Transparent {
        canvas.fill(rect, 0.0, argb(SKY, 255 - look.opacity.alpha()));
    }
}

fn paint_bar(canvas: &Canvas, app: &App) {
    let style = app.config.hud;
    let accent = app.config.theme.colors().0;
    // No marker under the bar itself.
    for position in HudPosition::ALL
        .into_iter()
        .filter(|&p| p != style.position)
    {
        let area = (
            SCREEN.x as i32 + 10,
            SCREEN.y as i32 + 10,
            (SCREEN.x + SCREEN.w) as i32 - 10,
            (SCREEN.y + SCREEN.h) as i32 - 10,
        );
        let (x, y) = position.origin(area, (8, 8));
        canvas.dot((x as f32 + 4.0, y as f32 + 4.0), 3.5, 0x66FF_FFFF);
    }
    let factor = SCREEN.w / WIDE * style.size.factor();
    let size = (
        hud::width(style) as f32 * factor,
        hud::HEIGHT as f32 * factor,
    );
    let area = (
        SCREEN.x as i32,
        SCREEN.y as i32,
        (SCREEN.x + SCREEN.w) as i32,
        (SCREEN.y + SCREEN.h) as i32,
    );
    let size_px = (size.0.round() as i32, size.1.round() as i32);
    let (x, y) = style.position.origin(area, size_px);
    let origin = (x as f32, y as f32);
    canvas.scaled(origin, factor, || {
        hud::draw(canvas, style, &app.monitor.readings, None, accent);
    });
    let drawn = Rect::new(origin.0, origin.1, size.0, size.1);
    fade(canvas, drawn, style.look);
}

fn paint_panel(canvas: &Canvas, app: &App, art: &Art) {
    let style = app.config.panel;
    let factor = SCREEN.h / overlay::HEIGHT as f32;
    let width = overlay::WIDTH as f32 * factor;
    let x = match style.side {
        Side::Left => SCREEN.x,
        Side::Right => SCREEN.x + SCREEN.w - width,
    };
    canvas.scaled((x, SCREEN.y), factor, || {
        overlay::draw(canvas, app, art, overlay::HEIGHT as f32);
    });
    let drawn = Rect::new(x, SCREEN.y, width, SCREEN.h);
    fade(canvas, drawn, style.look);
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    backdrop(canvas, app.config.theme.colors().0);
    if app.panel_tab {
        paint_panel(canvas, app, art);
    } else {
        paint_bar(canvas, app);
    }
}
