//! Performance modes, fan control and the draggable fan curve.

use victushub::config::{FanControl, Switch};
use victushub::curve::{LEVEL_MIN, TEMPERATURES};
use victushub::protocol::Mode;
use victushub::text::{Text, fill};

use super::{BORDER, Icon, MUTED, SURFACE, Style, TEXT, Widget, button, card, dash, row};
use crate::app::App;
use crate::command::{Command, Screen, switch_text};
use crate::gdip::{Align, Canvas, Rect, argb};

const MODES: Rect = Rect::new(18.0, 66.0, 944.0, 114.0);
const FANS: Rect = Rect::new(18.0, 192.0, 944.0, 438.0);
const GRAPH: Rect = Rect::new(56.0, 316.0, 634.0, 270.0);
const POINT_HIT: f32 = 14.0;
/// "Eco on battery" sits in the header of the mode card.
const BATTERY_ECO: Rect = Rect::new(MODES.x + MODES.w - 60.0, MODES.y + 7.0, 46.0, 22.0);

const MODE_INFO: [(Mode, Text); 3] = [
    (Mode::Eco, Text::Eco),
    (Mode::Balanced, Text::Balanced),
    (Mode::Performance, Text::Performance),
];

fn mode_rect(i: usize) -> Rect {
    let w = (MODES.w - 28.0 - 20.0) / 3.0;
    Rect::new(
        MODES.x + 14.0 + i as f32 * (w + 10.0),
        MODES.y + 36.0,
        w,
        58.0,
    )
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let on = app.config.is_on(Switch::BatteryEco);
    list.push(Widget {
        rect: BATTERY_ECO,
        command: Command::Switch(Switch::BatteryEco, !on),
        style: Style::Switch { on },
    });
    for (i, (mode, label)) in MODE_INFO.into_iter().enumerate() {
        list.push(
            button(
                mode_rect(i),
                Command::Mode(mode),
                label.get(),
                app.config.mode == Some(mode),
            )
            .with_icon(Icon::mode(mode)),
        );
    }
    let fans = [
        (FanControl::Auto, Text::Auto.get()),
        (FanControl::Max, Text::Max.get()),
        (FanControl::Curve, Text::Curve.get()),
        (FanControl::Manual, Text::Manual.get()),
    ];
    for (i, (fan, label)) in fans.into_iter().enumerate() {
        let rect = Rect::new(FANS.x + 14.0 + i as f32 * 124.0, FANS.y + 36.0, 116.0, 34.0);
        list.push(
            button(rect, Command::Fan(fan), label, app.config.fan == fan).with_icon(Icon::fan(fan)),
        );
    }
    let rect = Rect::new(FANS.x + FANS.w - 180.0, FANS.y + 36.0, 166.0, 34.0);
    list.push(
        button(
            rect,
            Command::Screen(Screen::Hardware),
            Text::PerFan.get(),
            false,
        )
        .with_icon(Icon::Fan),
    );
}

fn point(app: &App, index: usize) -> (f32, f32) {
    let span = f32::from(app.fan_max.saturating_sub(LEVEL_MIN).max(1));
    let height = f32::from(app.config.curve.levels[index].saturating_sub(LEVEL_MIN)) / span;
    let x = GRAPH.x + GRAPH.w * index as f32 / (TEMPERATURES.len() - 1) as f32;
    (x, GRAPH.y + GRAPH.h * (1.0 - height.min(1.0)))
}

pub fn curve_point_at(app: &App, x: f32, y: f32) -> Option<usize> {
    if app.screen != Screen::Performance {
        return None;
    }
    (0..TEMPERATURES.len()).find(|&i| {
        let (px, py) = point(app, i);
        (x - px).abs() <= POINT_HIT && (y - py).abs() <= POINT_HIT
    })
}

/// Fan level for a mouse height inside the graph.
pub fn level_at(app: &App, y: f32) -> u8 {
    let height = 1.0 - ((y - GRAPH.y) / GRAPH.h).clamp(0.0, 1.0);
    let span = f32::from(app.fan_max.saturating_sub(LEVEL_MIN));
    LEVEL_MIN + (height * span).round() as u8
}

fn paint_curve(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    let plot_box = Rect::new(
        GRAPH.x - 24.0,
        GRAPH.y - 26.0,
        GRAPH.w + 48.0,
        GRAPH.h + 56.0,
    );
    canvas.fill(plot_box, 6.0, SURFACE);
    canvas.outline(plot_box, 6.0, BORDER, 1.0);

    let alpha = if app.config.fan == FanControl::Curve {
        255
    } else {
        95
    };
    for step in 1..4 {
        let y = GRAPH.y + GRAPH.h * step as f32 / 4.0;
        canvas.dashed_line((GRAPH.x, y), (GRAPH.x + GRAPH.w, y), BORDER, 1.0);
    }
    for (i, temperature) in TEMPERATURES.iter().enumerate() {
        let (x, _) = point(app, i);
        canvas.line((x, GRAPH.y), (x, GRAPH.y + GRAPH.h), BORDER, 1.0);
        canvas.text(
            &format!("{temperature}°"),
            Rect::new(x - 24.0, GRAPH.y + GRAPH.h + 8.0, 48.0, 16.0),
            11.0,
            MUTED,
            Align::Center,
        );
    }
    let points: Vec<(f32, f32)> = (0..TEMPERATURES.len()).map(|i| point(app, i)).collect();
    canvas.polyline(&points, argb(colors.0, alpha), 2.2);
    for (i, &(x, y)) in points.iter().enumerate() {
        canvas.dot((x, y), 5.5, argb(colors.0, alpha));
        let rpm = u32::from(app.config.curve.levels[i]) * 100;
        canvas.bold(
            &rpm.to_string(),
            Rect::new(x - 28.0, y - 24.0, 56.0, 16.0),
            11.0,
            TEXT,
            Align::Center,
        );
    }

    // Current temperature indicator on the curve
    let r = &app.monitor.readings;
    let temp = [r.cpu.package.or(r.sensor), r.gpu.map(|g| g.temp)]
        .into_iter()
        .flatten()
        .max();
    if let Some(temp) = temp {
        let (low, high) = (TEMPERATURES[0] as f32, TEMPERATURES[4] as f32);
        let t = ((temp as f32 - low) / (high - low)).clamp(0.0, 1.0);
        let x = GRAPH.x + GRAPH.w * t;
        canvas.line(
            (x, GRAPH.y),
            (x, GRAPH.y + GRAPH.h),
            argb(colors.1, 180),
            1.5,
        );
        let label = Rect::new(x - 32.0, GRAPH.y - 22.0, 64.0, 16.0);
        canvas.bold(
            &fill(Text::Now.get(), &[&temp.to_string()]),
            label,
            10.5,
            argb(colors.0, 255),
            Align::Center,
        );
    }
}

fn paint_side(canvas: &Canvas, app: &App) {
    let side = Rect::new(720.0, GRAPH.y - 26.0, 228.0, GRAPH.h + 56.0);
    canvas.fill(side, 6.0, SURFACE);
    canvas.outline(side, 6.0, BORDER, 1.0);
    canvas.bold(
        "TELEMETRY",
        Rect::new(side.x + 14.0, side.y + 12.0, side.w - 28.0, 16.0),
        10.0,
        MUTED,
        Align::Left,
    );

    let r = &app.monitor.readings;
    let rpm = |fan: usize| {
        r.rpm
            .map_or_else(dash, |(c, g)| format!("{} RPM", [c, g][fan]))
    };
    let temp = |t: Option<u32>| t.map_or_else(dash, |t| format!("{t}°C"));
    let lines = [
        ("CPU", temp(r.cpu.package.or(r.sensor))),
        ("GPU", temp(r.gpu.map(|g| g.temp))),
        (Text::Chassis.get(), temp(r.sensor)),
        (Text::CpuFan.get(), rpm(0)),
        (Text::GpuFan.get(), rpm(1)),
        (
            Text::FanLimit.get(),
            format!("{} RPM", u32::from(app.fan_max) * 100),
        ),
    ];
    for (i, (name, value)) in lines.iter().enumerate() {
        let y = side.y + 42.0 + i as f32 * 36.0;
        let rect = Rect::new(side.x + 14.0, y, side.w - 28.0, 20.0);
        row(canvas, rect, name, value);
        if i + 1 < lines.len() {
            canvas.line(
                (side.x + 14.0, y + 27.0),
                (side.x + side.w - 14.0, y + 27.0),
                BORDER,
                1.0,
            );
        }
    }
}

pub fn paint(canvas: &Canvas, app: &App) {
    let colors = app.config.theme.colors();
    card(canvas, MODES, Text::ModeTitle.get(), colors.0);
    let label = Rect::new(BATTERY_ECO.x - 210.0, BATTERY_ECO.y, 200.0, BATTERY_ECO.h);
    canvas.bold(
        switch_text(Switch::BatteryEco).get(),
        label,
        12.0,
        TEXT,
        Align::Right,
    );
    card(canvas, FANS, Text::FanTitle.get(), colors.0);
    canvas.bold(
        Text::CurveTitle.get(),
        Rect::new(FANS.x + 14.0, GRAPH.y - 46.0, 260.0, 16.0),
        10.0,
        MUTED,
        Align::Left,
    );
    paint_curve(canvas, app, colors);
    paint_side(canvas, app);
}
