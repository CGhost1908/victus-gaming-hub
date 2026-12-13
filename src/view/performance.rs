//! Performance modes, fan control and the draggable fan curve.

use victushub::config::FanControl;
use victushub::curve::{LEVEL_MIN, TEMPERATURES};
use victushub::protocol::Mode;

use super::{FAINT, MUTED, TEXT, Widget, button, card, dash, row};
use crate::app::App;
use victushub::text::{Text, fill};

use crate::command::{Command, Screen};
use crate::gdip::{Align, Canvas, Rect, argb};

const MODES: Rect = Rect::new(220.0, 20.0, 740.0, 126.0);
const FANS: Rect = Rect::new(220.0, 158.0, 740.0, 458.0);
const GRAPH: Rect = Rect::new(290.0, 288.0, 470.0, 280.0);
const POINT_HIT: f32 = 14.0;

const MODE_INFO: [(Mode, Text); 3] = [
    (Mode::Eco, Text::Eco),
    (Mode::Balanced, Text::Balanced),
    (Mode::Performance, Text::Performance),
];

fn mode_rect(i: usize) -> Rect {
    Rect::new(
        MODES.x + 16.0 + i as f32 * 240.0,
        MODES.y + 36.0,
        228.0,
        72.0,
    )
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    for (i, (mode, label)) in MODE_INFO.into_iter().enumerate() {
        list.push(button(
            mode_rect(i),
            Command::Mode(mode),
            label.get(),
            app.config.mode == Some(mode),
        ));
    }
    let fans = [
        (FanControl::Auto, Text::Auto.get()),
        (FanControl::Max, Text::Max.get()),
        (FanControl::Curve, Text::Curve.get()),
        (FanControl::Manual, Text::Manual.get()),
    ];
    for (i, (fan, label)) in fans.into_iter().enumerate() {
        let rect = Rect::new(FANS.x + 16.0 + i as f32 * 128.0, FANS.y + 36.0, 120.0, 34.0);
        list.push(button(
            rect,
            Command::Fan(fan),
            label,
            app.config.fan == fan,
        ));
    }
    let rect = Rect::new(FANS.x + FANS.w - 176.0, FANS.y + 36.0, 160.0, 34.0);
    list.push(button(
        rect,
        Command::Screen(Screen::Hardware),
        Text::PerFan.get(),
        false,
    ));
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
    let alpha = if app.config.fan == FanControl::Curve {
        255
    } else {
        90
    };
    for (i, temperature) in TEMPERATURES.iter().enumerate() {
        let (x, _) = point(app, i);
        canvas.line((x, GRAPH.y), (x, GRAPH.y + GRAPH.h), FAINT, 1.0);
        canvas.text(
            &format!("{temperature}°"),
            Rect::new(x - 24.0, GRAPH.y + GRAPH.h + 8.0, 48.0, 16.0),
            11.0,
            MUTED,
            Align::Center,
        );
    }
    let points: Vec<(f32, f32)> = (0..TEMPERATURES.len()).map(|i| point(app, i)).collect();
    canvas.polyline(&points, argb(colors.0, alpha), 2.5);
    for (i, &(x, y)) in points.iter().enumerate() {
        canvas.dot((x, y), 6.0, argb(colors.1, alpha));
        let rpm = u32::from(app.config.curve.levels[i]) * 100;
        canvas.text(
            &rpm.to_string(),
            Rect::new(x - 28.0, y - 25.0, 56.0, 16.0),
            11.0,
            TEXT,
            Align::Center,
        );
    }
    // Where the curve input sits right now.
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
            argb(colors.1, 140),
            1.5,
        );
        let label = Rect::new(x - 30.0, GRAPH.y - 22.0, 60.0, 16.0);
        canvas.bold(
            &fill(Text::Now.get(), &[&temp.to_string()]),
            label,
            10.5,
            argb(colors.1, 255),
            Align::Center,
        );
    }
}

fn paint_side(canvas: &Canvas, app: &App) {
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
        let rect = Rect::new(790.0, GRAPH.y + i as f32 * 26.0, 150.0, 20.0);
        row(canvas, rect, name, value);
    }
}

pub fn paint(canvas: &Canvas, app: &App) {
    let colors = app.config.theme.colors();
    card(canvas, MODES, Text::ModeTitle.get(), colors.0);
    card(canvas, FANS, Text::FanTitle.get(), colors.0);
    canvas.text(
        Text::CurveTitle.get(),
        Rect::new(GRAPH.x - 54.0, GRAPH.y - 46.0, 240.0, 16.0),
        11.0,
        MUTED,
        Align::Left,
    );
    paint_curve(canvas, app, colors);
    paint_side(canvas, app);
}
