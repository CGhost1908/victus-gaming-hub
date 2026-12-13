//! The performance bar: one line of live numbers for the top corner.

use super::{Edge, FAINT, MUTED, TEXT, dash, gib, paint_border, temp_color};
use crate::gdip::{Align, Canvas, Rect, argb};
use crate::readings::Readings;
use victushub::hudstyle::{HudItem, HudStyle};
use victushub::look::Background;

pub const HEIGHT: i32 = 30;

/// One size for labels and values, so that they share a baseline.
const SIZE: f32 = 12.5;
const LABEL_GAP: f32 = 3.0;
const TEMP_GAP: f32 = 1.0;
const EDGE: f32 = 6.0;
/// Fixed widths, so that changing numbers never move the separators.
const fn column(item: HudItem) -> (&'static str, f32) {
    match item {
        HudItem::Fps => ("FPS", 80.0),
        HudItem::Cpu => ("CPU", 118.0),
        HudItem::Gpu => ("GPU", 118.0),
        HudItem::Ram => ("RAM", 108.0),
        HudItem::Fan => ("FAN", 88.0),
    }
}

/// Logical width of the bar with the chosen readings.
pub fn width(style: HudStyle) -> i32 {
    let columns: f32 = HudItem::ALL
        .into_iter()
        .filter(|&item| style.shows(item))
        .map(|item| column(item).1)
        .sum();
    (columns + 2.0 * EDGE) as i32
}

/// What one column shows; the temperature is coloured by how hot it is.
struct Reading {
    value: String,
    temp: Option<Option<u32>>,
}

fn values(readings: &Readings, fps: Option<u32>) -> [Reading; 5] {
    let plain = |value: String| Reading { value, temp: None };
    let load_and_temp = |load: Option<u32>, temp: Option<u32>| Reading {
        value: load.map_or_else(dash, |l| format!("{l}%")),
        temp: Some(temp),
    };
    let gpu = readings.gpu;
    let cpu_temp = readings.cpu.package.or(readings.sensor);
    let (used, total) = readings.memory;
    [
        plain(fps.map_or_else(|| "N/A".into(), |f| f.to_string())),
        load_and_temp((total > 0).then_some(readings.cpu_load), cpu_temp),
        load_and_temp(gpu.map(|g| g.load), gpu.map(|g| g.temp)),
        plain(if total > 0 {
            format!("{:.1} GB", gib(used))
        } else {
            dash()
        }),
        plain(
            readings
                .rpm
                .map_or_else(dash, |(cpu, gpu)| cpu.max(gpu).to_string()),
        ),
    ]
}

/// Fills the whole canvas with the bar.
pub fn paint(canvas: &Canvas, style: HudStyle, readings: &Readings, fps: Option<u32>, accent: u32) {
    canvas.clear(argb(style.look.background.rgb(accent), 255));
    draw(canvas, style, readings, fps, accent);
}

/// Draws the bar at the origin, leaving the rest of the canvas alone.
pub fn draw(canvas: &Canvas, style: HudStyle, readings: &Readings, fps: Option<u32>, accent: u32) {
    let whole = Rect::new(0.0, 0.0, width(style) as f32, HEIGHT as f32);
    let bare = style.look.background == Background::Transparent;
    if !bare {
        canvas.fill(whole, 0.0, argb(style.look.background.rgb(accent), 255));
    }
    // Over the game itself, a shadow keeps the text readable.
    let write = |text: &str, rect: Rect, color: u32, bold: bool| {
        let put = |rect: Rect, color: u32| {
            if bold {
                canvas.bold(text, rect, SIZE, color, Align::Left);
            } else {
                canvas.text(text, rect, SIZE, color, Align::Left);
            }
        };
        if bare {
            put(
                Rect::new(rect.x + 1.0, rect.y + 1.0, rect.w, rect.h),
                0xFF00_0000,
            );
        }
        put(rect, color);
    };
    paint_border(canvas, whole, style.look.border, accent, Edge::Bottom);
    let height = HEIGHT as f32;
    let mut x = EDGE;
    let shown = HudItem::ALL
        .into_iter()
        .zip(values(readings, fps))
        .filter(|(item, _)| style.shows(*item));
    for (i, (item, reading)) in shown.enumerate() {
        let (label, width) = column(item);
        if i > 0 {
            canvas.line((x, 8.0), (x, height - 8.0), FAINT, 1.0);
        }
        let temp = reading.temp.map(|t| {
            let text = t.map_or_else(dash, |t| format!("{t}°"));
            (text, temp_color(t))
        });
        // Label, value and temperature as one group in the middle of the column.
        let label_width = canvas.text_width(label, SIZE, false);
        let value_width = canvas.text_width(&reading.value, SIZE, true);
        let temp_width = temp.as_ref().map_or(0.0, |(text, _)| {
            TEMP_GAP + canvas.text_width(text, SIZE, true)
        });
        let group = label_width + LABEL_GAP + value_width + temp_width;
        let left = x + (width - group) / 2.0;
        let name = Rect::new(left, 0.0, label_width + 8.0, height);
        write(label, name, if bare { TEXT } else { MUTED }, false);
        let start = left + label_width + LABEL_GAP;
        let number = Rect::new(start, 0.0, value_width + 8.0, height);
        write(&reading.value, number, TEXT, true);
        if let Some((text, color)) = temp {
            let area = Rect::new(
                start + value_width + TEMP_GAP,
                0.0,
                temp_width + 8.0,
                height,
            );
            write(&text, area, color, true);
        }
        x += width;
    }
}
