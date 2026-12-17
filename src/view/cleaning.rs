//! The button that frees memory, on the Dashboard and the Hardware screen.

use std::time::Instant;

use victushub::cleaning::freed_text;
use victushub::text::{Text, fill};

use super::{BUTTON, FAINT, Icon, TEXT, icons};
use crate::app::App;
use crate::gdip::{Align, Canvas, Rect, argb};

const GREEN: u32 = 0xFF34_D399;
const LABEL: u32 = 0xFFD6_D6DA;

/// The bytes in use as they are shown, running down after a cleaning.
pub fn shown_memory(app: &App) -> u64 {
    let used = app.monitor.readings.memory.0;
    app.cleaning.shown(used, Instant::now())
}

fn spinner(canvas: &Canvas, r: Rect, angle: f32, accent: u32) {
    let center = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    canvas.arc(center, 6.5, (0.0, 360.0), FAINT, 2.0);
    canvas.arc(center, 6.5, (angle, 100.0), argb(accent, 255), 2.0);
}

/// Icon and label, then a spinner, then what was won.
pub fn paint_button(canvas: &Canvas, app: &App, r: Rect) {
    canvas.fill(r, 6.0, BUTTON);
    canvas.outline(r, 6.0, FAINT, 1.0);
    if let Some(angle) = app.cleaning.angle(Instant::now()) {
        spinner(canvas, r, angle, app.config.theme.colors().0);
    } else if let Some(freed) = app.cleaning.freed() {
        canvas.bold(&freed_text(freed), r, 11.5, GREEN, Align::Center);
    } else {
        icons::draw(canvas, Icon::Clean, (r.x + 18.0, r.y + r.h / 2.0), LABEL);
        let label = Rect::new(r.x + 28.0, r.y, r.w - 34.0, r.h);
        canvas.text(Text::CleanMemory.get(), label, 12.0, LABEL, Align::Center);
    }
}

/// The small one has room for the icon only; `freed_line` tells the rest.
pub fn paint_icon_button(canvas: &Canvas, app: &App, r: Rect) {
    canvas.fill(r, 6.0, BUTTON);
    canvas.outline(r, 6.0, FAINT, 1.0);
    let center = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    if let Some(angle) = app.cleaning.angle(Instant::now()) {
        spinner(canvas, r, angle, app.config.theme.colors().0);
    } else if app.cleaning.freed().is_some() {
        let tick = [
            (center.0 - 5.0, center.1),
            (center.0 - 1.5, center.1 + 4.0),
            (center.0 + 5.0, center.1 - 4.0),
        ];
        canvas.polyline(&tick, GREEN, 1.8);
    } else {
        icons::draw(canvas, Icon::Clean, center, TEXT);
    }
}

pub fn freed_line(app: &App) -> Option<String> {
    let freed = freed_text(app.cleaning.freed()?);
    let amount = freed.strip_prefix('+')?;
    Some(fill(Text::MemoryFreed.get(), &[amount]))
}
