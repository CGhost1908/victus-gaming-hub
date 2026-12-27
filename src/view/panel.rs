//! Dashboard: temperatures, usage and quick switches.

use victushub::config::FanControl;
use victushub::history::History;
use victushub::protocol::Mode;
use victushub::text::Text;

use super::cleaning::{paint_button, shown_memory};
use super::{
    BORDER, Icon, MUTED, SURFACE, TEXT, Widget, bar, button, card, dash, gauge, gib, hidden,
    rate_text, row, sparkline,
};
use crate::app::App;
use crate::command::{Command, Screen};
use crate::gdip::{Align, Canvas, Rect, argb};
use crate::readings::CpuDriver;

const CPU_CARD: Rect = Rect::new(18.0, 66.0, 466.0, 196.0);
const GPU_CARD: Rect = Rect::new(496.0, 66.0, 466.0, 196.0);
const SMALL_Y: f32 = 274.0;
const SMALL_W: f32 = 227.0;
const SMALL_H: f32 = 106.0;
const QUICK: Rect = Rect::new(18.0, 392.0, 444.0, 238.0);
const CORES: Rect = Rect::new(474.0, 392.0, 488.0, 238.0);

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    if offers_pawnio(app) {
        let label = Text::GetPawnIo.get();
        list.push(button(PAWNIO, Command::GetPawnIo, label, false));
    }
    let modes = [
        (Mode::Eco, Text::Eco.get()),
        (Mode::Balanced, Text::Balanced.get()),
        (Mode::Performance, Text::Performance.get()),
    ];
    let btn_w = (QUICK.w - 28.0 - 16.0) / 3.0;
    for (i, (mode, label)) in modes.into_iter().enumerate() {
        let rect = Rect::new(
            QUICK.x + 14.0 + i as f32 * (btn_w + 8.0),
            QUICK.y + 34.0,
            btn_w,
            34.0,
        );
        list.push(
            button(
                rect,
                Command::Mode(mode),
                label,
                app.config.mode == Some(mode),
            )
            .with_icon(Icon::mode(mode)),
        );
    }
    let fans = [
        (FanControl::Auto, Text::Auto.get()),
        (FanControl::Max, Text::Max.get()),
        (FanControl::Curve, Text::Curve.get()),
    ];
    let fan_w = (QUICK.w - 28.0 - 16.0) / 3.0;
    for (i, (fan, label)) in fans.into_iter().enumerate() {
        let rect = Rect::new(
            QUICK.x + 14.0 + i as f32 * (fan_w + 8.0),
            QUICK.y + 76.0,
            fan_w,
            32.0,
        );
        list.push(
            button(rect, Command::Fan(fan), label, app.config.fan == fan).with_icon(Icon::fan(fan)),
        );
    }
    list.push(hidden(clean_rect(), Command::CleanMemory));
    // The fan card leads to the curve and the rest of the fan controls.
    list.push(hidden(small_card(1), Command::Screen(Screen::Performance)));
}

/// Frees memory, beside the amount in use.
fn clean_rect() -> Rect {
    let memory = small_card(0);
    Rect::new(memory.x + memory.w - 94.0, memory.y + 33.0, 80.0, 26.0)
}

/// Card `i` of the row of four small ones.
fn small_card(i: usize) -> Rect {
    Rect::new(
        18.0 + i as f32 * (SMALL_W + 12.0),
        SMALL_Y,
        SMALL_W,
        SMALL_H,
    )
}

/// Large telemetry card with temperature, load, power, clock and a history graph.
struct Unit<'a> {
    title: &'a str,
    temp: Option<u32>,
    clock: String,
    load: Option<u32>,
    watts: String,
    temps: &'a History,
    loads: &'a History,
}

fn paint_unit(canvas: &Canvas, rect: Rect, unit: &Unit, colors: (u32, u32)) {
    card(canvas, rect, unit.title, colors.0);
    let center = (rect.x + 64.0, rect.y + 90.0);
    gauge(canvas, center, unit.load, unit.temp, colors.0);
    let left = rect.x + 128.0;
    let width = rect.x + rect.w - 14.0 - left;
    let facts = [("Clock", &unit.clock), ("Power", &unit.watts)];
    for (i, (name, value)) in facts.into_iter().enumerate() {
        let x = left + i as f32 * width / 2.0;
        let caption = Rect::new(x, rect.y + 34.0, width / 2.0 - 8.0, 14.0);
        canvas.bold(&name.to_uppercase(), caption, 9.5, MUTED, Align::Left);
        let area = Rect::new(x, rect.y + 50.0, width / 2.0 - 8.0, 22.0);
        canvas.bold(value, area, 15.0, TEXT, Align::Left);
    }
    let graph = Rect::new(left, rect.y + 84.0, width, 98.0);
    canvas.fill(graph, 6.0, SURFACE);
    for step in 1..4 {
        let y = graph.y + graph.h * step as f32 / 4.0;
        canvas.dashed_line(
            (graph.x + 4.0, y),
            (graph.x + graph.w - 4.0, y),
            BORDER,
            1.0,
        );
    }
    sparkline(canvas, graph, unit.loads, 100.0, 0x64748B);
    sparkline(canvas, graph, unit.temps, 100.0, colors.0);
}

fn paint_units(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    let r = &app.monitor.readings;
    let h = &app.monitor.history;
    let watts = |w: Option<f64>| w.map_or_else(dash, |w| format!("{w:.1} W"));
    let mhz = |m: Option<u32>| m.map_or_else(dash, |m| format!("{m} MHz"));
    let cpu = Unit {
        title: Text::Processor.get(),
        temp: r.cpu.package.or(r.sensor),
        clock: mhz(r.cpu.clock_mhz),
        load: Some(r.cpu_load),
        watts: watts(r.cpu.watts),
        temps: &h.cpu_temp,
        loads: &h.cpu_load,
    };
    paint_unit(canvas, CPU_CARD, &cpu, colors);

    let gpu = r.gpu;
    let unit = Unit {
        title: Text::GraphicsCard.get(),
        temp: gpu.map(|g| g.temp),
        clock: mhz(gpu.and_then(|g| g.clock_mhz)),
        load: gpu.map(|g| g.load),
        watts: watts(gpu.and_then(|g| g.watts).map(f64::from)),
        temps: &h.gpu_temp,
        loads: &h.gpu_load,
    };
    paint_unit(canvas, GPU_CARD, &unit, colors);
}

fn paint_small(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    let r = &app.monitor.readings;
    let big = |canvas: &Canvas, rect: Rect, text: &str| {
        canvas.bold(
            text,
            Rect::new(rect.x + 14.0, rect.y + 32.0, rect.w - 28.0, 28.0),
            21.0,
            TEXT,
            Align::Left,
        );
    };
    let tag = |canvas: &Canvas, rect: Rect, text: &str, color: u32| {
        canvas.bold(
            text,
            Rect::new(rect.x + rect.w - 90.0, rect.y + 10.0, 76.0, 16.0),
            10.5,
            color,
            Align::Right,
        );
    };

    // Memory
    let memory = small_card(0);
    card(canvas, memory, Text::Memory.get(), colors.0);
    let (used, total) = (shown_memory(app), r.memory.1);
    let pct = ((used as f64 / total.max(1) as f64) * 100.0).round() as u32;
    tag(canvas, memory, &format!("{pct}%"), MUTED);
    big(canvas, memory, &format!("{:.1} GB", gib(used)));
    paint_button(canvas, app, clean_rect());
    let fraction = used as f32 / total.max(1) as f32;
    bar(
        canvas,
        Rect::new(memory.x + 14.0, memory.y + 68.0, memory.w - 28.0, 5.0),
        fraction,
        colors.0,
    );
    row(
        canvas,
        Rect::new(memory.x + 14.0, memory.y + 80.0, memory.w - 28.0, 16.0),
        Text::Total.get(),
        &format!("{:.1} GB", gib(total)),
    );

    // Fans
    let fans = small_card(1);
    card(canvas, fans, Text::Fans.get(), colors.0);
    let fan_mode = match app.config.fan {
        FanControl::Auto => "AUTO",
        FanControl::Max => "MAX",
        FanControl::Curve => "CURVE",
        FanControl::Manual => "MANUAL",
    };
    tag(canvas, fans, fan_mode, argb(colors.0, 255));
    let rpm = |v: Option<u32>| v.map_or_else(dash, |v| format!("{v} RPM"));
    big(canvas, fans, &rpm(r.rpm.map(|(cpu, gpu)| cpu.max(gpu))));
    let sub = r.rpm.map_or_else(dash, |(c, g)| format!("{c} / {g}"));
    row(
        canvas,
        Rect::new(fans.x + 14.0, fans.y + 80.0, fans.w - 28.0, 16.0),
        "CPU / GPU",
        &sub,
    );

    // Network
    let network = small_card(2);
    card(canvas, network, Text::Network.get(), colors.0);
    let (down, up) = r.network.unwrap_or_default();
    big(canvas, network, &rate_text(down));
    row(
        canvas,
        Rect::new(network.x + 14.0, network.y + 62.0, network.w - 28.0, 16.0),
        Text::Download.get(),
        &rate_text(down),
    );
    row(
        canvas,
        Rect::new(network.x + 14.0, network.y + 80.0, network.w - 28.0, 16.0),
        Text::Upload.get(),
        &rate_text(up),
    );

    // Battery
    let battery = small_card(3);
    card(canvas, battery, Text::BatteryTitle.get(), colors.0);
    tag(
        canvas,
        battery,
        if r.power.on_ac { "AC" } else { "BAT" },
        if r.power.on_ac { 0xFF4A_DE80 } else { MUTED },
    );
    let charge = r.power.percent;
    big(
        canvas,
        battery,
        &charge.map_or_else(dash, |p| format!("{p}%")),
    );
    let fraction = f32::from(charge.unwrap_or(0)) / 100.0;
    bar(
        canvas,
        Rect::new(battery.x + 14.0, battery.y + 68.0, battery.w - 28.0, 5.0),
        fraction,
        colors.0,
    );
    let state = if r.power.on_ac {
        Text::PluggedIn
    } else {
        Text::OnBattery
    };
    row(
        canvas,
        Rect::new(battery.x + 14.0, battery.y + 80.0, battery.w - 28.0, 16.0),
        Text::State.get(),
        state.get(),
    );
}

fn paint_quick(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    card(canvas, QUICK, Text::Quick.get(), colors.0);
    canvas.line(
        (QUICK.x + 14.0, QUICK.y + 122.0),
        (QUICK.x + QUICK.w - 14.0, QUICK.y + 122.0),
        BORDER,
        1.0,
    );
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
            Text::DiskUsed.get(),
            r.disk.map_or_else(dash, |(free, total)| {
                let used = total.saturating_sub(free);
                format!("{:.0} / {:.0} GB", gib(used), gib(total))
            }),
        ),
        (
            Text::GraphicsMode.get(),
            graphics_label(app.graphics).into(),
        ),
    ];
    for (i, (name, value)) in lines.iter().enumerate() {
        let rect = Rect::new(
            QUICK.x + 14.0,
            QUICK.y + 132.0 + i as f32 * 24.0,
            QUICK.w - 28.0,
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

const PAWNIO: Rect = Rect::new(CORES.x + 104.0, CORES.y + 122.0, CORES.w - 208.0, 38.0);

/// Offered for the processors the app can read through the driver.
fn offers_pawnio(app: &App) -> bool {
    let cpu = &app.monitor.info.cpu;
    app.cpu_driver == CpuDriver::NotInstalled && (cpu.contains("Intel") || cpu.contains("Ryzen"))
}

fn paint_cores(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    card(canvas, CORES, Text::CoreTemps.get(), colors.0);
    let cores = &app.monitor.readings.cpu.cores;
    if offers_pawnio(app) {
        for (note, y) in [(Text::PawnIoNote, 78.0), (Text::PawnIoAfter, 172.0)] {
            let rect = Rect::new(CORES.x + 14.0, CORES.y + y, CORES.w - 28.0, 20.0);
            canvas.text(note.get(), rect, 12.0, MUTED, Align::Center);
        }
        return;
    }
    if cores.is_empty() {
        let note = if matches!(app.cpu_driver, CpuDriver::Failed(_)) {
            Text::PawnIoFailed.get()
        } else if app.monitor.info.cpu.contains("AMD") {
            Text::CoresIntelOnly.get()
        } else {
            Text::NoCores.get()
        };
        let rect = Rect::new(CORES.x + 14.0, CORES.y + 105.0, CORES.w - 28.0, 20.0);
        canvas.text(note, rect, 12.0, MUTED, Align::Center);
        return;
    }
    canvas.bold(
        &format!("{} CORES", cores.len()),
        Rect::new(CORES.x + CORES.w - 114.0, CORES.y + 10.0, 100.0, 16.0),
        10.5,
        MUTED,
        Align::Right,
    );
    let area = Rect::new(CORES.x + 14.0, CORES.y + 38.0, CORES.w - 28.0, 164.0);
    let slot = area.w / cores.len() as f32;
    for (i, &temp) in cores.iter().enumerate() {
        let height = area.h * (temp as f32 / 100.0).clamp(0.05, 1.0);
        let column = Rect::new(area.x + slot * i as f32 + 2.5, area.y, slot - 5.0, area.h);
        canvas.fill(column, 3.0, BORDER);
        let filled = Rect::new(column.x, area.y + area.h - height, column.w, height);
        let color = if temp >= 85 {
            argb(0xEF4444, 255)
        } else if temp >= 70 {
            argb(colors.0, 255)
        } else {
            argb(colors.1, 225)
        };
        canvas.fill(filled, 3.0, color);
        canvas.text(
            &temp.to_string(),
            Rect::new(column.x - 4.0, area.y + area.h + 5.0, column.w + 8.0, 14.0),
            10.0,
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
