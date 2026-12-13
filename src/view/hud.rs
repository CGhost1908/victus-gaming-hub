//! The performance bar: one line of live numbers for the top corner.

use super::{FAINT, MUTED, TEXT, dash, gib};
use crate::gdip::{Align, Canvas, Rect};
use crate::readings::Readings;

pub const WIDTH: i32 = 540;
pub const HEIGHT: i32 = 30;

const BACKGROUND: u32 = 0xFF0C_0C0E;
/// Fixed widths, so that changing numbers never move their neighbours.
const COLUMNS: [(&str, f32); 5] = [
    ("FPS", 78.0),
    ("GPU", 122.0),
    ("CPU", 122.0),
    ("RAM", 100.0),
    ("FAN", 106.0),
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
        percent_and_temp(gpu.map(|g| g.load), gpu.map(|g| g.temp)),
        percent_and_temp((total > 0).then_some(readings.cpu_load), cpu_temp),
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
    let mut x = 6.0;
    for (i, ((label, width), value)) in COLUMNS.into_iter().zip(values(readings, fps)).enumerate() {
        if i > 0 {
            canvas.line((x, 8.0), (x, HEIGHT as f32 - 8.0), FAINT, 1.0);
        }
        let name = Rect::new(x + 8.0, 0.0, 34.0, HEIGHT as f32);
        canvas.text(label, name, 12.0, MUTED, Align::Left);
        let number = Rect::new(x + 42.0, 0.0, width - 43.0, HEIGHT as f32);
        canvas.bold(&value, number, 12.5, TEXT, Align::Left);
        x += width;
    }
}
