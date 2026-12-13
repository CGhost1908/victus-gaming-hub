//! The performance bar: one line of live numbers for the top corner.

use super::{FAINT, MUTED, TEXT, dash, gib};
use crate::gdip::{Align, Canvas, Rect};
use crate::readings::Readings;

pub const WIDTH: i32 = 524;
pub const HEIGHT: i32 = 30;

const BACKGROUND: u32 = 0xFF0C_0C0E;
/// One size for labels and values, so that they share a baseline.
const SIZE: f32 = 12.5;
const LABEL_GAP: f32 = 3.0;
const EDGE: f32 = 6.0;
/// Fixed widths, so that changing numbers never move the separators.
const COLUMNS: [(&str, f32); 5] = [
    ("FPS", 80.0),
    ("CPU", 118.0),
    ("GPU", 118.0),
    ("RAM", 108.0),
    ("FAN", 88.0),
];

fn values(readings: &Readings, fps: Option<u32>) -> [String; 5] {
    let percent_and_temp = |load: Option<u32>, temp: Option<u32>| {
        let load = load.map_or_else(dash, |l| format!("{l}%"));
        let temp = temp.map_or_else(dash, |t| format!("{t}°"));
        format!("{load}  {temp}")
    };
    let gpu = readings.gpu;
    let cpu_temp = readings.cpu.package.or(readings.sensor);
    let (used, total) = readings.memory;
    [
        fps.map_or_else(|| "N/A".into(), |f| f.to_string()),
        percent_and_temp((total > 0).then_some(readings.cpu_load), cpu_temp),
        percent_and_temp(gpu.map(|g| g.load), gpu.map(|g| g.temp)),
        if total > 0 {
            format!("{:.1} GB", gib(used))
        } else {
            dash()
        },
        readings
            .rpm
            .map_or_else(dash, |(cpu, gpu)| cpu.max(gpu).to_string()),
    ]
}

pub fn paint(canvas: &Canvas, readings: &Readings, fps: Option<u32>, accent: u32) {
    canvas.clear(BACKGROUND);
    canvas.fill(
        Rect::new(0.0, HEIGHT as f32 - 2.0, WIDTH as f32, 2.0),
        0.0,
        accent,
    );
    let height = HEIGHT as f32;
    let mut x = EDGE;
    for (i, ((label, width), value)) in COLUMNS.into_iter().zip(values(readings, fps)).enumerate() {
        if i > 0 {
            canvas.line((x, 8.0), (x, height - 8.0), FAINT, 1.0);
        }
        // Label and value as one group in the middle of their column.
        let label_width = canvas.text_width(label, SIZE, false);
        let value_width = canvas.text_width(&value, SIZE, true);
        let left = x + (width - label_width - LABEL_GAP - value_width) / 2.0;
        let name = Rect::new(left, 0.0, label_width + 8.0, height);
        canvas.text(label, name, SIZE, MUTED, Align::Left);
        let start = left + label_width + LABEL_GAP;
        let number = Rect::new(start, 0.0, value_width + 8.0, height);
        canvas.bold(&value, number, SIZE, TEXT, Align::Left);
        x += width;
    }
}
