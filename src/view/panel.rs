//! Dashboard: temperatures, usage and quick switches.

use victushub::config::FanControl;
use victushub::protocol::Mode;

use super::{FAINT, MUTED, TEXT, Widget, bar, button, card, dash, gib, rate_text, row, sparkline};
use crate::app::App;
use victushub::text::Text;

use crate::command::Command;
use crate::gdip::{Align, Canvas, Rect, argb};
use victushub::history::History;

const CPU_CARD: Rect = Rect::new(220.0, 20.0, 364.0, 214.0);
const GPU_CARD: Rect = Rect::new(596.0, 20.0, 364.0, 214.0);
const SMALL_Y: f32 = 246.0;
const SMALL_W: f32 = 176.0;
const QUICK: Rect = Rect::new(220.0, 378.0, 364.0, 238.0);
const CORES: Rect = Rect::new(596.0, 378.0, 364.0, 238.0);

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let modes = [
        (Mode::Eco, Text::Eco.get()),
        (Mode::Balanced, Text::Balanced.get()),
        (Mode::Performance, Text::Performance.get()),
    ];
    for (i, (mode, label)) in modes.into_iter().enumerate() {
        let rect = Rect::new(
            QUICK.x + 16.0 + i as f32 * 112.0,
            QUICK.y + 36.0,
            104.0,
            40.0,
        );
        list.push(button(
            rect,
            Command::Mode(mode),
            label,
            app.config.mode == Some(mode),
        ));
    }
    let fans = [
        (FanControl::Auto, Text::FanAuto.get()),
        (FanControl::Max, Text::FanMax.get()),
    ];
    for (i, (fan, label)) in fans.into_iter().enumerate() {
        let rect = Rect::new(
            QUICK.x + 16.0 + i as f32 * 168.0,
            QUICK.y + 88.0,
            160.0,
            34.0,
        );
        list.push(button(
            rect,
            Command::Fan(fan),
            label,
            app.config.fan == fan,
        ));
    }
}

/// Large temperature card with load, power, clock and a history graph.
struct Unit<'a> {
    title: &'a str,
    temp: Option<u32>,
    rows: [(&'a str, String); 3],
    temps: &'a History,
    loads: &'a History,
}

fn paint_unit(canvas: &Canvas, rect: Rect, unit: &Unit, colors: (u32, u32)) {
    card(canvas, rect, unit.title, colors.0);
    let temp = unit.temp.map_or_else(dash, |t| format!("{t}°C"));
    canvas.bold(
        &temp,
        Rect::new(rect.x + 16.0, rect.y + 30.0, 160.0, 54.0),
        40.0,
        TEXT,
        Align::Left,
    );
    for (i, (name, value)) in unit.rows.iter().enumerate() {
        let line = Rect::new(rect.x + 190.0, rect.y + 34.0 + i as f32 * 20.0, 158.0, 18.0);
        row(canvas, line, name, value);
    }
    let graph = Rect::new(rect.x + 16.0, rect.y + 112.0, rect.w - 32.0, 86.0);
    canvas.fill(graph, 6.0, argb(0x000000, 90));
    for step in 1..4 {
        let y = graph.y + graph.h * step as f32 / 4.0;
        canvas.line((graph.x, y), (graph.x + graph.w, y), FAINT, 1.0);
    }
    sparkline(canvas, graph, unit.loads, 100.0, 0x5A5F70);
    sparkline(canvas, graph, unit.temps, 100.0, colors.1);
}

fn paint_units(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    let r = &app.monitor.readings;
    let h = &app.monitor.history;
    let watts = |w: Option<f64>| w.map_or_else(dash, |w| format!("{w:.1} W"));
    let mhz = |m: Option<u32>| m.map_or_else(dash, |m| format!("{m} MHz"));
    let cpu = Unit {
        title: Text::Processor.get(),
        temp: r.cpu.package.or(r.sensor),
        rows: [
            (Text::Load.get(), format!("{}%", r.cpu_load)),
            (Text::Power.get(), watts(r.cpu.watts)),
            (Text::Clock.get(), mhz(r.cpu.clock_mhz)),
        ],
        temps: &h.cpu_temp,
        loads: &h.cpu_load,
    };
    paint_unit(canvas, CPU_CARD, &cpu, colors);
    let gpu = r.gpu;
    let unit = Unit {
        title: Text::GraphicsCard.get(),
        temp: gpu.map(|g| g.temp),
        rows: [
            (
                Text::Load.get(),
                gpu.map_or_else(dash, |g| format!("{}%", g.load)),
            ),
            (
                Text::Power.get(),
                watts(gpu.and_then(|g| g.watts).map(f64::from)),
            ),
            (Text::Clock.get(), mhz(gpu.and_then(|g| g.clock_mhz))),
        ],
        temps: &h.gpu_temp,
        loads: &h.gpu_load,
    };
    paint_unit(canvas, GPU_CARD, &unit, colors);
}

fn paint_small(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    let r = &app.monitor.readings;
    let rect = |i: usize| Rect::new(220.0 + i as f32 * (SMALL_W + 12.0), SMALL_Y, SMALL_W, 120.0);
    let big = |canvas: &Canvas, rect: Rect, text: &str| {
        let area = Rect::new(rect.x + 16.0, rect.y + 30.0, rect.w - 32.0, 32.0);
        canvas.bold(text, area, 22.0, TEXT, Align::Left);
    };
    let line = |rect: Rect, i: usize| {
        Rect::new(
            rect.x + 16.0,
            rect.y + 70.0 + i as f32 * 20.0,
            rect.w - 32.0,
            18.0,
        )
    };

    let memory = rect(0);
    card(canvas, memory, Text::Memory.get(), colors.0);
    let (used, total) = r.memory;
    big(canvas, memory, &format!("{:.1} GB", gib(used)));
    let fraction = used as f32 / total.max(1) as f32;
    bar(
        canvas,
        Rect::new(memory.x + 16.0, memory.y + 74.0, memory.w - 32.0, 8.0),
        fraction,
        colors.0,
    );
    row(
        canvas,
        line(memory, 1),
        Text::Total.get(),
        &format!("{:.1} GB", gib(total)),
    );

    let fans = rect(1);
    card(canvas, fans, Text::Fans.get(), colors.0);
    let rpm = |v: Option<u32>| v.map_or_else(dash, |v| format!("{v} RPM"));
    big(canvas, fans, &rpm(r.rpm.map(|(cpu, gpu)| cpu.max(gpu))));
    row(canvas, line(fans, 0), "CPU", &rpm(r.rpm.map(|f| f.0)));
    row(canvas, line(fans, 1), "GPU", &rpm(r.rpm.map(|f| f.1)));

    let network = rect(2);
    card(canvas, network, Text::Network.get(), colors.0);
    let (down, up) = r.network.unwrap_or_default();
    big(canvas, network, &rate_text(down));
    row(
        canvas,
        line(network, 0),
        Text::Download.get(),
        &rate_text(down),
    );
    row(canvas, line(network, 1), Text::Upload.get(), &rate_text(up));

    let battery = rect(3);
    card(canvas, battery, Text::BatteryTitle.get(), colors.0);
    let charge = r.power.percent;
    big(
        canvas,
        battery,
        &charge.map_or_else(dash, |p| format!("{p}%")),
    );
    let fraction = f32::from(charge.unwrap_or(0)) / 100.0;
    bar(
        canvas,
        Rect::new(battery.x + 16.0, battery.y + 74.0, battery.w - 32.0, 8.0),
        fraction,
        colors.0,
    );
    let state = if r.power.on_ac {
        Text::PluggedIn
    } else {
        Text::OnBattery
    };
    row(canvas, line(battery, 1), Text::State.get(), state.get());
}

fn paint_quick(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    card(canvas, QUICK, Text::Quick.get(), colors.0);
    let r = &app.monitor.readings;
    let lines = [
        (
            Text::ChassisSensor.get(),
            r.sensor.map_or_else(dash, |t| format!("{t}°C")),
        ),
        (
            "VRAM",
            r.gpu
                .and_then(|g| g.vram)
                .map_or_else(dash, |(u, t)| format!("{:.1} / {:.1} GB", gib(u), gib(t))),
        ),
        (
            Text::DiskFree.get(),
            r.disk
                .map_or_else(dash, |(f, t)| format!("{:.0} / {:.0} GB", gib(f), gib(t))),
        ),
        (
            Text::GraphicsMode.get(),
            graphics_label(app.graphics).into(),
        ),
    ];
    for (i, (name, value)) in lines.iter().enumerate() {
        let rect = Rect::new(
            QUICK.x + 16.0,
            QUICK.y + 138.0 + i as f32 * 22.0,
            QUICK.w - 32.0,
            18.0,
        );
        row(canvas, rect, name, value);
    }
}

pub fn graphics_label(mode: Option<u8>) -> &'static str {
    match mode {
        Some(0) => Text::Hybrid.get(),
        Some(1) => Text::Discrete.get(),
        Some(_) => Text::Other.get(),
        None => "—",
    }
}

fn paint_cores(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    card(canvas, CORES, Text::CoreTemps.get(), colors.0);
    let cores = &app.monitor.readings.cpu.cores;
    if cores.is_empty() {
        let note = Text::NoCores.get();
        let rect = Rect::new(CORES.x + 16.0, CORES.y + 100.0, CORES.w - 32.0, 20.0);
        canvas.text(note, rect, 12.0, MUTED, Align::Center);
        return;
    }
    let area = Rect::new(CORES.x + 16.0, CORES.y + 40.0, CORES.w - 32.0, 160.0);
    let slot = area.w / cores.len() as f32;
    for (i, &temp) in cores.iter().enumerate() {
        let height = area.h * (temp as f32 / 100.0).clamp(0.05, 1.0);
        let column = Rect::new(area.x + slot * i as f32 + 2.0, area.y, slot - 4.0, area.h);
        canvas.fill(column, 3.0, argb(0x1A1D26, 255));
        let filled = Rect::new(column.x, area.y + area.h - height, column.w, height);
        let hot = temp >= 85;
        let color = if hot {
            argb(0xFF3B30, 255)
        } else {
            argb(colors.1, 220)
        };
        canvas.fill(filled, 3.0, color);
        canvas.text(
            &temp.to_string(),
            Rect::new(column.x - 4.0, area.y + area.h + 4.0, column.w + 8.0, 14.0),
            9.5,
            MUTED,
            Align::Center,
        );
    }
}

pub fn paint(canvas: &Canvas, app: &App) {
    let colors = app.config.theme.colors();
    paint_units(canvas, app, colors);
    paint_small(canvas, app, colors);
    paint_quick(canvas, app, colors);
    paint_cores(canvas, app, colors);
}
