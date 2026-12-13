//! Single-zone keyboard light: one colour for all keys.

use victushub::text::Text;

use super::{BACKGROUND, MUTED, Widget, button, card, swatch};
use crate::app::App;
use crate::command::Command;
use crate::gdip::{Align, Canvas, Rect, argb};

const BOARD: Rect = Rect::new(220.0, 70.0, 740.0, 320.0);
const KEYS: Rect = Rect::new(250.0, 120.0, 680.0, 240.0);
const COLORS: Rect = Rect::new(220.0, 402.0, 740.0, 160.0);
const UNITS: f32 = 19.5;
const ROWS: usize = 6;
const PER_ROW: usize = 8;

const SWATCHES: [[u8; 3]; PER_ROW * 2] = [
    [255, 255, 255],
    [255, 180, 120],
    [255, 0, 0],
    [255, 40, 0],
    [255, 90, 0],
    [255, 150, 0],
    [180, 255, 0],
    [0, 255, 0],
    [0, 255, 100],
    [0, 255, 255],
    [0, 110, 255],
    [0, 0, 255],
    [90, 0, 255],
    [170, 0, 255],
    [255, 0, 180],
    [255, 0, 70],
];

/// Key widths per row of the main block, in key units (15 per row).
const MAIN_ROWS: [&[f32]; ROWS] = [
    &[1.0; 15],
    &[
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0,
    ],
    &[
        1.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.5,
    ],
    &[
        1.75, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.25,
    ],
    &[2.25, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.75],
    &[1.25, 1.0, 1.0, 1.25, 5.5, 1.0, 1.0, 1.0, 1.0, 1.0],
];

fn keys() -> Vec<Rect> {
    let unit = KEYS.w / UNITS;
    let height = KEYS.h / ROWS as f32;
    let key = |x: f32, row: usize, width: f32| {
        Rect::new(
            KEYS.x + x * unit + 2.0,
            KEYS.y + row as f32 * height + 2.0,
            width * unit - 4.0,
            height - 4.0,
        )
    };
    let mut list = Vec::new();
    for (row, widths) in MAIN_ROWS.iter().enumerate() {
        let mut x = 0.0;
        for &width in widths.iter() {
            list.push(key(x, row, width));
            x += width;
        }
        // Number pad.
        for column in 0..4 {
            list.push(key(15.5 + column as f32, row, 1.0));
        }
    }
    list
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    for (i, rgb) in SWATCHES.into_iter().enumerate() {
        let x = COLORS.x + 22.0 + (i % PER_ROW) as f32 * 52.0;
        let y = COLORS.y + 44.0 + (i / PER_ROW) as f32 * 52.0;
        let rect = Rect::new(x, y, 36.0, 36.0);
        list.push(swatch(
            rect,
            Command::Color(rgb),
            rgb,
            app.color == Some(rgb),
        ));
    }
    let actions = [(true, Text::LightIsOn), (false, Text::LightIsOff)];
    for (i, (on, label)) in actions.into_iter().enumerate() {
        let y = COLORS.y + 44.0 + i as f32 * 52.0;
        let rect = Rect::new(COLORS.x + 464.0, y, 252.0, 38.0);
        let active = app.backlight == Some(on);
        list.push(button(rect, Command::Backlight(on), label.get(), active));
    }
}

pub fn paint(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    card(canvas, BOARD, Text::KeyboardTitle.get(), accent);
    let color = app.color.map_or(0x5A5F6E, victushub::color::to_u32);
    let alpha = if app.backlight == Some(false) {
        30
    } else {
        130
    };
    for rect in keys() {
        canvas.fill(rect, 4.0, 0xFF16_1820);
        canvas.fill(rect, 4.0, argb(color, alpha));
        canvas.outline(rect, 4.0, argb(color, alpha.saturating_add(60)), 1.0);
    }
    card(canvas, COLORS, Text::ColorTitle.get(), accent);
    if app.color.is_none() {
        let rect = Rect::new(KEYS.x, KEYS.y + KEYS.h / 2.0 - 12.0, KEYS.w, 24.0);
        canvas.fill(rect, 6.0, argb(BACKGROUND, 200));
        canvas.text(
            Text::ColorUnreadable.get(),
            rect,
            12.0,
            MUTED,
            Align::Center,
        );
    }
}
