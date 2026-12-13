//! Graphics mode, battery and system information.

use victushub::text::{Text, fill};

use super::{MUTED, Widget, bar, button, card, dash, gib, row};
use crate::app::App;
use crate::command::{Command, adapter_text};
use crate::gdip::{Align, Canvas, Rect};

const GRAPHICS: Rect = Rect::new(220.0, 20.0, 740.0, 100.0);
const BATTERY: Rect = Rect::new(220.0, 132.0, 740.0, 200.0);
const INFO: Rect = Rect::new(220.0, 344.0, 740.0, 200.0);

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let Some(mode) = app.graphics else { return };
    for (i, label) in [Text::Hybrid, Text::Discrete].into_iter().enumerate() {
        let x = GRAPHICS.x + 16.0 + i as f32 * 168.0;
        let rect = Rect::new(x, GRAPHICS.y + 40.0, 160.0, 38.0);
        let command = Command::Graphics(i as u8);
        list.push(button(rect, command, label.get(), usize::from(mode) == i));
    }
}

fn lines(canvas: &Canvas, rect: Rect, top: f32, items: &[(&str, String)]) {
    for (i, (name, value)) in items.iter().enumerate() {
        let y = rect.y + top + i as f32 * 24.0;
        let line = Rect::new(rect.x + 16.0, y, rect.w - 32.0, 20.0);
        row(canvas, line, name, value);
    }
}

fn paint_graphics(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    card(canvas, GRAPHICS, Text::GraphicsModeTitle.get(), accent);
    if app.graphics.is_none() {
        let line = Rect::new(GRAPHICS.x + 16.0, GRAPHICS.y + 44.0, 700.0, 20.0);
        canvas.text(Text::NoGraphics.get(), line, 12.0, MUTED, Align::Left);
    }
}

fn paint_battery(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    let r = &app.monitor.readings;
    card(canvas, BATTERY, Text::BatteryTitle.get(), accent);
    let percent = r.power.percent;
    let fraction = f32::from(percent.unwrap_or(0)) / 100.0;
    let level = Rect::new(BATTERY.x + 16.0, BATTERY.y + 40.0, BATTERY.w - 32.0, 10.0);
    bar(canvas, level, fraction, accent);
    let battery = &r.battery;
    let watts = |text: Text, mw: i64| fill(text.get(), &[&format!("{:.1}", mw as f64 / 1000.0)]);
    let mwh = |v: Option<i64>| v.map_or_else(dash, |v| format!("{:.1} Wh", v as f64 / 1000.0));
    let state = match (r.power.on_ac, battery.rate) {
        (_, Some(mw)) if mw > 0 => watts(Text::Charging, mw),
        (false, Some(mw)) => watts(Text::Discharging, -mw),
        (true, _) => Text::PluggedIn.get().into(),
        (false, None) => Text::OnBattery.get().into(),
    };
    let charge = percent.map_or_else(dash, |p| format!("{p}%"));
    let health = battery.health().map_or_else(dash, |h| format!("{h}%"));
    let capacity = format!("{} / {}", mwh(battery.full), mwh(battery.design));
    let adapter = r
        .adapter
        .map_or_else(dash, |s| adapter_text(s).get().into());
    lines(
        canvas,
        BATTERY,
        62.0,
        &[
            (Text::Charge.get(), charge),
            (Text::State.get(), state),
            (Text::Health.get(), health),
            (Text::Capacity.get(), capacity),
            (Text::AdapterRow.get(), adapter),
        ],
    );
}

pub fn paint(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    let r = &app.monitor.readings;
    paint_graphics(canvas, app);
    paint_battery(canvas, app);

    card(canvas, INFO, Text::SystemInfo.get(), accent);
    let info = &app.monitor.info;
    let text = |value: &str| {
        if value.is_empty() {
            dash()
        } else {
            value.to_string()
        }
    };
    let disk = r.disk.map_or_else(dash, |(free, total)| {
        let gb = |bytes| format!("{:.0}", gib(bytes));
        fill(Text::DiskValue.get(), &[&gb(free), &gb(total)])
    });
    lines(
        canvas,
        INFO,
        36.0,
        &[
            (Text::Model.get(), text(&info.model)),
            (Text::CpuRow.get(), text(&info.cpu)),
            (Text::GpuRow.get(), text(&info.gpu)),
            ("BIOS", text(&info.bios)),
            (Text::MemoryRow.get(), format!("{:.1} GB", gib(r.memory.1))),
            (Text::SystemDisk.get(), disk),
        ],
    );
}
