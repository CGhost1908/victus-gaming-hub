//! Performance modes, fan control and the draggable fan curve.

use victushub::config::{FanControl, Switch};
use victushub::curve::{LEVEL_MIN, TEMPERATURES};
use victushub::protocol::Mode;
use victushub::text::{Text, fill};

use super::{BORDER, Icon, MUTED, SURFACE, Style, TEXT, Widget, button, card, dash, hidden, row};
use crate::app::App;
use crate::command::{Command, CurveFans, Screen, switch_text};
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
    for (i, (fans, _)) in CURVE_TABS.into_iter().enumerate() {
        list.push(hidden(tab_rect(i), Command::Curve(fans)));
    }
}

const CURVE_TABS: [(CurveFans, Text); 3] = [
    (CurveFans::Both, Text::BothFans),
    (CurveFans::Cpu, Text::CpuFan),
    (CurveFans::Gpu, Text::GpuFan),
];

/// Tabs on the top left edge of the graph: whose curve it shows.
fn tab_rect(i: usize) -> Rect {
    const WIDTH: f32 = 80.0;
    Rect::new(
        GRAPH.x - 24.0 + i as f32 * WIDTH,
        GRAPH.y - 52.0,
        WIDTH,
        26.0,
    )
}

fn shown_curve(app: &App) -> CurveFans {
    match (app.config.split_curves, app.gpu_curve_shown) {
        (false, _) => CurveFans::Both,
        (true, false) => CurveFans::Cpu,
        (true, true) => CurveFans::Gpu,
    }
}

fn paint_tabs(canvas: &Canvas, app: &App, accent: u32) {
    for (i, (fans, label)) in CURVE_TABS.into_iter().enumerate() {
        let r = tab_rect(i);
        if fans != shown_curve(app) {
            canvas.text(label.get(), r, 12.0, MUTED, Align::Center);
            continue;
        }
        canvas.bold(label.get(), r, 12.0, TEXT, Align::Center);
        let y = r.y + r.h;
        let ends = ((r.x + 12.0, y), (r.x + r.w - 12.0, y));
        canvas.line(ends.0, ends.1, argb(accent, 255), 2.0);
    }
}

/// Where point `index` of the CPU or GPU fan's curve is drawn.
fn point(app: &App, gpu: bool, index: usize) -> (f32, f32) {
    let span = f32::from(app.fan_max.saturating_sub(LEVEL_MIN).max(1));
    let height =
        f32::from(app.config.fan_curve(gpu).levels[index].saturating_sub(LEVEL_MIN)) / span;
    let x = GRAPH.x + GRAPH.w * index as f32 / (TEMPERATURES.len() - 1) as f32;
    (x, GRAPH.y + GRAPH.h * (1.0 - height.min(1.0)))
}

pub fn curve_point_at(app: &App, x: f32, y: f32) -> Option<usize> {
    if app.screen != Screen::Performance {
        return None;
    }
    (0..TEMPERATURES.len()).find(|&i| {
        let (px, py) = point(app, app.gpu_curve_shown, i);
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
        let (x, _) = point(app, false, i);
        canvas.line((x, GRAPH.y), (x, GRAPH.y + GRAPH.h), BORDER, 1.0);
        canvas.text(
            &format!("{temperature}°"),
            Rect::new(x - 24.0, GRAPH.y + GRAPH.h + 8.0, 48.0, 16.0),
            11.0,
            MUTED,
            Align::Center,
        );
    }
    let shown = app.gpu_curve_shown;
    let line = |gpu| -> Vec<(f32, f32)> {
        (0..TEMPERATURES.len())
            .map(|i| point(app, gpu, i))
            .collect()
    };
    if app.config.split_curves {
        // The other fan's curve, to compare.
        canvas.polyline(&line(!shown), argb(colors.1, 90), 1.5);
    }
    let points = line(shown);
    canvas.polyline(&points, argb(colors.0, alpha), 2.2);
    for (i, &(x, y)) in points.iter().enumerate() {
        canvas.dot((x, y), 5.5, argb(colors.0, alpha));
        let rpm = u32::from(app.config.fan_curve(shown).levels[i]) * 100;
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
    let cpu = r.cpu.package.or(r.sensor);
    let gpu = r.gpu.map(|g| g.temp);
    let temp = match (app.config.split_curves, shown) {
        (false, _) => cpu.max(gpu),
        (true, false) => cpu,
        (true, true) => gpu,
    };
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
        Rect::new(GRAPH.x + GRAPH.w - 236.0, GRAPH.y - 46.0, 260.0, 16.0),
        10.0,
        MUTED,
        Align::Right,
    );
    paint_curve(canvas, app, colors);
    paint_tabs(canvas, app, colors.0);
    paint_side(canvas, app);
}
