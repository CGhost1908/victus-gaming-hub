//! Hardware screen: a simple drawing of the inside of the laptop (seen from
//! below, as with the bottom cover removed). Parts point to their live values
//! and a click on a fan selects it for manual control.
//!
//! Part positions are taken from a photo of a Victus 16 board and are given
//! in that photo's pixels; `at` maps them into the window.

use victushub::config::FanControl;
use victushub::text::{Text, fill};

use super::{BACKGROUND, FAINT, MUTED, TEXT, Widget, bar, button, card, dash, gib, hidden};
use crate::app::App;
use crate::command::{Command, adapter_text, fan_text};
use crate::gdip::{Align, Canvas, Rect, argb};

/// The laptop body in photo pixels, and where it goes in the window.
const PHOTO: Rect = Rect::new(75.0, 60.0, 1770.0, 1215.0);
const BODY: Rect = Rect::new(360.0, 40.0, 460.0, 315.75);
const SCALE: f32 = BODY.w / PHOTO.w;

const BOX_W: f32 = 128.0;
const BOX_H: f32 = 60.0;
const LEFT_X: f32 = 220.0;
const RIGHT_X: f32 = 832.0;
const BOX_Y: [f32; 4] = [40.0, 116.0, 192.0, 268.0];

const PANEL: Rect = Rect::new(220.0, 384.0, 740.0, 232.0);

/// Fan centres in photo pixels: index 0 = CPU fan, 1 = GPU fan.
const FANS: [(f32, f32); 2] = [(1560.0, 440.0), (335.0, 440.0)];
const FAN_HOUSING: f32 = 175.0;
const FAN_BLADES: f32 = 138.0;

const COPPER: u32 = 0xC0_7A40;
const PCB: u32 = 0x12_2A55;
const RAM_GREEN: u32 = 0x2E_7D32;

fn at(x: f32, y: f32) -> (f32, f32) {
    (
        BODY.x + (x - PHOTO.x) * SCALE,
        BODY.y + (y - PHOTO.y) * SCALE,
    )
}

fn area(x1: f32, y1: f32, x2: f32, y2: f32) -> Rect {
    let (left, top) = at(x1, y1);
    Rect::new(left, top, (x2 - x1) * SCALE, (y2 - y1) * SCALE)
}

fn fan_rect(fan: usize) -> Rect {
    let (x, y) = FANS[fan];
    area(
        x - FAN_HOUSING,
        y - FAN_HOUSING,
        x + FAN_HOUSING,
        y + FAN_HOUSING,
    )
}

fn label_box(left: bool, slot: usize) -> Rect {
    Rect::new(
        if left { LEFT_X } else { RIGHT_X },
        BOX_Y[slot],
        BOX_W,
        BOX_H,
    )
}

/// Label boxes for the fans: CPU on the right, GPU on the left.
fn fan_box(fan: usize) -> Rect {
    label_box(fan == 1, 0)
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    for fan in 0..2 {
        list.push(hidden(fan_rect(fan), Command::SelectFan(fan)));
        list.push(hidden(fan_box(fan), Command::SelectFan(fan)));
    }
    let controls = [
        (FanControl::Auto, Text::Auto.get()),
        (FanControl::Max, Text::Max.get()),
        (FanControl::Curve, Text::Curve.get()),
        (FanControl::Manual, Text::Manual.get()),
    ];
    for (i, (fan, label)) in controls.into_iter().enumerate() {
        let rect = Rect::new(430.0 + i as f32 * 128.0, PANEL.y + 40.0, 120.0, 34.0);
        list.push(button(
            rect,
            Command::Fan(fan),
            label,
            app.config.fan == fan,
        ));
    }
    let fan = app.selected_fan;
    let y = PANEL.y + 112.0;
    list.push(button(
        Rect::new(430.0, y, 48.0, 44.0),
        Command::FanStep(fan, -1),
        "−",
        false,
    ));
    list.push(button(
        Rect::new(678.0, y, 48.0, 44.0),
        Command::FanStep(fan, 1),
        "+",
        false,
    ));
}

fn paint_fan(canvas: &Canvas, app: &App, fan: usize, colors: (u32, u32)) {
    let (x, y) = FANS[fan];
    let center = at(x, y);
    let housing = FAN_HOUSING * SCALE;
    let blades = FAN_BLADES * SCALE;
    let hub = blades * 0.32;
    let spinning = app
        .monitor
        .readings
        .rpm
        .is_some_and(|(c, g)| [c, g][fan] > 0);
    let selected = app.selected_fan == fan;
    let ring = Rect::new(
        center.0 - housing,
        center.1 - housing,
        housing * 2.0,
        housing * 2.0,
    );
    canvas.fill(ring, housing, 0xFF14_161C);
    canvas.outline(ring, housing, argb(0x3A3E4C, 255), 1.0);
    if selected {
        let glow = Rect::new(ring.x - 4.0, ring.y - 4.0, ring.w + 8.0, ring.h + 8.0);
        canvas.outline(glow, glow.w / 2.0, argb(colors.0, 255), 2.0);
    }
    let blade_color = if spinning {
        argb(colors.1, 200)
    } else {
        argb(0x5A5F70, 255)
    };
    let polar = |radius: f32, degrees: f32| {
        let angle = degrees.to_radians();
        (
            center.0 + radius * angle.cos(),
            center.1 + radius * angle.sin(),
        )
    };
    for blade in 0..11 {
        let start = blade as f32 * 360.0 / 11.0;
        let points = [
            polar(hub, start),
            polar((hub + blades) / 2.0, start + 14.0),
            polar(blades, start + 34.0),
        ];
        canvas.polyline(&points, blade_color, 1.6);
    }
    canvas.dot(center, hub, 0xFF1E_212A);
    canvas.dot(
        center,
        hub * 0.45,
        argb(colors.0, if spinning { 255 } else { 90 }),
    );
}

fn paint_fins(canvas: &Canvas, rect: Rect) {
    canvas.fill(rect, 3.0, 0xFF1A_1C22);
    let mut x = rect.x + 3.0;
    while x < rect.x + rect.w - 2.0 {
        canvas.line((x, rect.y + 3.0), (x, rect.y + rect.h - 3.0), FAINT, 1.0);
        x += 3.5;
    }
}

fn paint_board(canvas: &Canvas, colors: (u32, u32), battery_label: &str) {
    canvas.fill(BODY, 14.0, 0xFF0B_0D12);
    canvas.outline(BODY, 14.0, argb(colors.0, 120), 1.5);
    canvas.fill(area(560.0, 250.0, 1800.0, 880.0), 8.0, argb(PCB, 150));
    paint_fins(canvas, area(190.0, 95.0, 560.0, 250.0));
    paint_fins(canvas, area(1330.0, 95.0, 1740.0, 250.0));
    // Heat pipes from the dies out to both fin stacks.
    let pipes: [&[(f32, f32)]; 3] = [
        &[
            (520.0, 190.0),
            (800.0, 250.0),
            (1100.0, 250.0),
            (1380.0, 190.0),
        ],
        &[(470.0, 240.0), (700.0, 380.0), (900.0, 470.0)],
        &[(1480.0, 240.0), (1300.0, 330.0), (1150.0, 380.0)],
    ];
    for pipe in pipes {
        let points: Vec<(f32, f32)> = pipe.iter().map(|&(x, y)| at(x, y)).collect();
        canvas.polyline(&points, argb(COPPER, 150), 7.0);
        canvas.polyline(&points, argb(0xE0A070, 120), 1.5);
    }
    // Shrouds over the GPU (left) and CPU (right) with the dies marked.
    canvas.fill(area(560.0, 330.0, 945.0, 720.0), 6.0, 0xFF1A_1C22);
    canvas.fill(area(945.0, 300.0, 1275.0, 470.0), 6.0, 0xFF1A_1C22);
    canvas.fill(area(690.0, 480.0, 830.0, 600.0), 3.0, argb(colors.1, 150));
    canvas.fill(area(1050.0, 345.0, 1170.0, 435.0), 3.0, argb(colors.0, 150));
    canvas.bold(
        "GPU",
        area(690.0, 480.0, 830.0, 600.0),
        9.0,
        TEXT,
        Align::Center,
    );
    canvas.bold(
        "CPU",
        area(1050.0, 345.0, 1170.0, 435.0),
        9.0,
        TEXT,
        Align::Center,
    );
    for (top, bottom) in [(515.0, 680.0), (690.0, 860.0)] {
        canvas.fill(area(975.0, top, 1330.0, bottom), 2.0, argb(RAM_GREEN, 230));
    }
    for rect in [
        area(140.0, 740.0, 555.0, 850.0),
        area(1355.0, 725.0, 1780.0, 840.0),
    ] {
        canvas.fill(rect, 2.0, argb(COPPER, 200));
        canvas.text("SSD", rect, 9.0, BACKGROUND, Align::Center);
    }
    let battery = area(180.0, 890.0, 1745.0, 1195.0);
    canvas.fill(battery, 6.0, 0xFF16_181E);
    canvas.outline(battery, 6.0, argb(0x3A3E4C, 255), 1.0);
    canvas.text(battery_label, battery, 12.0, MUTED, Align::Center);
    canvas.fill(area(1780.0, 540.0, 1845.0, 620.0), 2.0, argb(0x8B90A0, 255));
}

/// One value box with a leader line to its part.
struct Callout {
    rect: Rect,
    anchor: (f32, f32),
    title: &'static str,
    value: String,
    detail: String,
    selected: bool,
}

fn paint_callout(canvas: &Canvas, callout: &Callout, colors: (u32, u32)) {
    let r = callout.rect;
    let left = r.x < BODY.x;
    let start = (if left { r.x + r.w } else { r.x }, r.y + r.h / 2.0);
    canvas.line(start, callout.anchor, argb(BACKGROUND, 200), 4.0);
    canvas.line(start, callout.anchor, argb(colors.0, 200), 1.3);
    canvas.dot(callout.anchor, 4.0, argb(colors.0, 255));
    canvas.dot(callout.anchor, 1.8, BACKGROUND);
    canvas.fill(r, 8.0, 0xFF0F_1117);
    let border = if callout.selected {
        argb(colors.0, 255)
    } else {
        argb(colors.0, 60)
    };
    canvas.outline(r, 8.0, border, if callout.selected { 1.8 } else { 1.0 });
    let line = |y: f32, h: f32| Rect::new(r.x + 10.0, r.y + y, r.w - 20.0, h);
    canvas.bold(callout.title, line(4.0, 16.0), 9.5, MUTED, Align::Left);
    canvas.bold(&callout.value, line(19.0, 22.0), 15.0, TEXT, Align::Left);
    canvas.text(&callout.detail, line(40.0, 16.0), 10.5, MUTED, Align::Left);
}

fn callouts(app: &App) -> Vec<Callout> {
    let r = &app.monitor.readings;
    let rpm = |fan: usize| r.rpm.map(|(c, g)| [c, g][fan]);
    let fan_callout = |fan: usize, title: Text| {
        let (x, y) = FANS[fan];
        let edge = if fan == 1 {
            x - FAN_HOUSING
        } else {
            x + FAN_HOUSING
        };
        Callout {
            rect: fan_box(fan),
            anchor: at(edge, y),
            title: title.get(),
            value: rpm(fan).map_or_else(dash, |v| format!("{v} RPM")),
            detail: rpm(fan).map_or_else(dash, |v| {
                let max = u32::from(app.fan_max) * 100;
                fill(Text::OfMax.get(), &[&(v * 100 / max.max(1)).to_string()])
            }),
            selected: app.selected_fan == fan,
        }
    };
    let gpu = r.gpu;
    let (used, total) = r.memory;
    vec![
        fan_callout(1, Text::GpuFan),
        Callout {
            rect: label_box(true, 1),
            anchor: at(690.0, 540.0),
            title: Text::GraphicsCard.get(),
            value: gpu.map_or_else(dash, |g| format!("{}°C", g.temp)),
            detail: gpu.map_or_else(dash, |g| match g.watts {
                Some(w) => format!("{}% · {w:.0} W", g.load),
                None => fill(Text::LoadShort.get(), &[&g.load.to_string()]),
            }),
            selected: false,
        },
        Callout {
            rect: label_box(true, 2),
            anchor: at(250.0, 795.0),
            title: "SSD (C:)",
            value: r.disk.map_or_else(dash, |(free, _)| {
                fill(Text::FreeGb.get(), &[&format!("{:.0}", gib(free))])
            }),
            detail: r.disk.map_or_else(dash, |(_, t)| {
                fill(Text::TotalGb.get(), &[&format!("{:.0}", gib(t))])
            }),
            selected: false,
        },
        Callout {
            rect: label_box(true, 3),
            anchor: at(400.0, 1040.0),
            title: Text::BatteryTitle.get(),
            value: r.power.percent.map_or_else(dash, |p| format!("{p}%")),
            detail: r.battery.rate.map_or_else(
                || {
                    let state = if r.power.on_ac {
                        Text::PluggedShort
                    } else {
                        Text::BatteryShort
                    };
                    state.get().into()
                },
                |mw| format!("{:+.1} W", mw as f64 / 1000.0),
            ),
            selected: false,
        },
        fan_callout(0, Text::CpuFan),
        Callout {
            rect: label_box(false, 1),
            anchor: at(1170.0, 390.0),
            title: Text::Processor.get(),
            value: r
                .cpu
                .package
                .or(r.sensor)
                .map_or_else(dash, |t| format!("{t}°C")),
            detail: match r.cpu.watts {
                Some(w) => format!("{}% · {w:.0} W", r.cpu_load),
                None => fill(Text::LoadShort.get(), &[&r.cpu_load.to_string()]),
            },
            selected: false,
        },
        Callout {
            rect: label_box(false, 2),
            anchor: at(1300.0, 690.0),
            title: Text::Memory.get(),
            value: format!("{:.1} GB", gib(used)),
            detail: format!("/ {:.1} GB", gib(total)),
            selected: false,
        },
        Callout {
            rect: label_box(false, 3),
            anchor: at(1812.0, 580.0),
            title: Text::Adapter.get(),
            value: if r.power.on_ac {
                Text::Connected.get().into()
            } else {
                Text::Missing.get().into()
            },
            detail: r
                .adapter
                .map_or_else(dash, |s| adapter_text(s).get().into()),
            selected: false,
        },
    ]
}

fn paint_gauge(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    let fan = app.selected_fan;
    let rpm = app.monitor.readings.rpm.map(|(c, g)| [c, g][fan]);
    let max = (u32::from(app.fan_max) * 100).max(1);
    let center = (PANEL.x + 98.0, PANEL.y + 140.0);
    let fraction = rpm.map_or(0.0, |v| (v as f32 / max as f32).min(1.0));
    canvas.arc(center, 62.0, (135.0, 270.0), FAINT, 10.0);
    if fraction > 0.0 {
        canvas.arc(
            center,
            62.0,
            (135.0, 270.0 * fraction),
            argb(colors.1, 255),
            10.0,
        );
    }
    let value = rpm.map_or_else(dash, |v| v.to_string());
    let text = Rect::new(center.0 - 60.0, center.1 - 22.0, 120.0, 34.0);
    canvas.bold(&value, text, 24.0, TEXT, Align::Center);
    let unit = Rect::new(center.0 - 60.0, center.1 + 12.0, 120.0, 16.0);
    canvas.text("RPM", unit, 11.0, MUTED, Align::Center);
    let limit = fill(Text::Limit.get(), &[&max.to_string()]);
    canvas.text(
        &limit,
        Rect::new(center.0 - 60.0, center.1 + 56.0, 120.0, 16.0),
        10.5,
        MUTED,
        Align::Center,
    );
}

fn paint_panel(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    let fan = app.selected_fan;
    card(canvas, PANEL, fan_text(fan).get(), colors.0);
    paint_gauge(canvas, app, colors);
    let level = u32::from(app.config.manual[fan]) * 100;
    let manual = app.config.fan == FanControl::Manual;
    let target = Rect::new(486.0, PANEL.y + 112.0, 184.0, 26.0);
    canvas.bold(
        &format!("{level} RPM"),
        target,
        20.0,
        if manual { TEXT } else { MUTED },
        Align::Center,
    );
    let caption = Rect::new(486.0, PANEL.y + 138.0, 184.0, 16.0);
    canvas.text(
        &fill(Text::ManualTarget.get(), &[fan_text(fan).get()]),
        caption,
        10.5,
        MUTED,
        Align::Center,
    );
    let fraction = level as f32 / (f32::from(app.fan_max) * 100.0).max(1.0);
    bar(
        canvas,
        Rect::new(744.0, PANEL.y + 128.0, 196.0, 8.0),
        fraction,
        colors.0,
    );
}

pub fn paint(canvas: &Canvas, app: &App) {
    let colors = app.config.theme.colors();
    paint_board(canvas, colors, Text::BatteryTitle.get());
    for fan in 0..2 {
        paint_fan(canvas, app, fan, colors);
    }
    for callout in callouts(app) {
        paint_callout(canvas, &callout, colors);
    }
    paint_panel(canvas, app, colors);
}
