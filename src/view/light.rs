//! Single-zone keyboard light: one colour for all keys.

use victushub::config::Switch;
use victushub::text::Text;

use super::{BACKGROUND, BORDER, MUTED, SURFACE, Style, TEXT, Widget, card, swatch};
use crate::app::App;
use crate::command::{Command, switch_text};
use crate::gdip::{Align, Canvas, Rect, argb};

const BOARD: Rect = Rect::new(18.0, 66.0, 944.0, 344.0);
const KEYS: Rect = Rect::new(42.0, 112.0, 896.0, 276.0);
const COLORS: Rect = Rect::new(18.0, 422.0, 944.0, 208.0);
const UNITS: f32 = 19.5;
const ROWS: usize = 6;
const PER_ROW: usize = 12;

/// By hue; after "off" and "rainbow" these fill three rows of twelve.
const SWATCHES: [[u8; 3]; PER_ROW * 3 - 2] = [
    [255, 255, 255],
    [255, 225, 190],
    [255, 180, 120],
    [200, 220, 255],
    [255, 200, 220],
    [255, 0, 0],
    [255, 40, 0],
    [255, 100, 0],
    [255, 130, 0],
    [255, 170, 0],
    [255, 210, 0],
    [255, 255, 0],
    [190, 255, 0],
    [120, 255, 0],
    [60, 255, 0],
    [0, 255, 0],
    [0, 255, 60],
    [0, 255, 120],
    [0, 255, 180],
    [0, 255, 230],
    [0, 255, 255],
    [0, 210, 255],
    [0, 160, 255],
    [0, 110, 255],
    [0, 60, 255],
    [0, 0, 255],
    [60, 0, 255],
    [110, 0, 255],
    [170, 0, 255],
    [220, 0, 255],
    [255, 0, 220],
    [255, 0, 160],
    [255, 0, 100],
    [255, 0, 50],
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
            KEYS.x + x * unit + 2.5,
            KEYS.y + row as f32 * height + 2.5,
            width * unit - 5.0,
            height - 5.0,
        )
    };
    let mut list = Vec::new();
    for (row, widths) in MAIN_ROWS.iter().enumerate() {
        let mut x = 0.0;
        for &width in widths.iter() {
            list.push(key(x, row, width));
            x += width;
        }
        for column in 0..4 {
            list.push(key(15.5 + column as f32, row, 1.0));
        }
    }
    list
}

/// "Light off on battery" sits in the header of the colour card.
const BATTERY_OFF: Rect = Rect::new(COLORS.x + COLORS.w - 60.0, COLORS.y + 7.0, 46.0, 22.0);

const SIZE: f32 = 38.0;
const STEP: (f32, f32) = (66.0, 54.0);

/// Position of a grid cell, the whole grid centred in the card.
fn cell(index: usize) -> Rect {
    let width = (PER_ROW - 1) as f32 * STEP.0 + SIZE;
    let left = COLORS.x + (COLORS.w - width) / 2.0;
    let x = left + (index % PER_ROW) as f32 * STEP.0;
    let y = COLORS.y + 42.0 + (index / PER_ROW) as f32 * STEP.1;
    Rect::new(x, y, SIZE, SIZE)
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let off = app.backlight == Some(false);
    list.push(Widget {
        rect: cell(0),
        command: Command::Backlight(false),
        style: Style::LightOff { selected: off },
    });
    let rainbow = app.config.rainbow && !off;
    list.push(Widget {
        rect: cell(1),
        command: Command::Rainbow,
        style: Style::Rainbow { selected: rainbow },
    });
    for (i, rgb) in SWATCHES.into_iter().enumerate() {
        list.push(swatch(
            cell(i + 2),
            Command::Color(rgb),
            rgb,
            !off && !rainbow && app.color == Some(rgb),
        ));
    }
    let on = app.config.is_on(Switch::BatteryLightOff);
    list.push(Widget {
        rect: BATTERY_OFF,
        command: Command::Switch(Switch::BatteryLightOff, !on),
        style: Style::Switch { on },
    });
}

pub fn paint(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    card(canvas, BOARD, Text::KeyboardTitle.get(), accent);

    if let Some([r, g, b]) = app.color {
        canvas.bold(
            &format!("#{r:02X}{g:02X}{b:02X}"),
            Rect::new(BOARD.x + BOARD.w - 114.0, BOARD.y + 10.0, 100.0, 16.0),
            10.5,
            MUTED,
            Align::Right,
        );
    }

    let deck = Rect::new(KEYS.x - 10.0, KEYS.y - 10.0, KEYS.w + 20.0, KEYS.h + 20.0);
    canvas.fill(deck, 8.0, SURFACE);
    canvas.outline(deck, 8.0, BORDER, 1.0);

    let color = app.color.map_or(0x5A5F6E, victushub::color::to_u32);
    let (fill_alpha, edge_alpha) = if app.backlight == Some(false) {
        (16, 45)
    } else {
        (58, 200)
    };
    for rect in keys() {
        canvas.fill(rect, 4.0, 0xFF13_1820);
        canvas.fill(rect, 4.0, argb(color, fill_alpha));
        canvas.outline(rect, 4.0, argb(color, edge_alpha), 1.1);
    }

    card(canvas, COLORS, Text::ColorTitle.get(), accent);
    let label = Rect::new(BATTERY_OFF.x - 310.0, BATTERY_OFF.y, 300.0, BATTERY_OFF.h);
    let name = switch_text(Switch::BatteryLightOff).get();
    canvas.bold(name, label, 12.0, TEXT, Align::Right);
    if app.color.is_none() {
        let rect = Rect::new(KEYS.x, KEYS.y + KEYS.h / 2.0 - 14.0, KEYS.w, 28.0);
        canvas.fill(rect, 6.0, argb(BACKGROUND, 220));
        canvas.text(
            Text::ColorUnreadable.get(),
            rect,
            12.0,
            MUTED,
            Align::Center,
        );
    }
}
