//! Hardware screen: 1:1 schematic of the HP Victus 16 internals (bottom cover
//! removed) with clean leader lines to core live values and clickable fans.

use victushub::config::FanControl;
use victushub::text::{Text, fill};

use super::{BORDER, CARD, MUTED, SURFACE, TEXT, Widget, bar, button, card, dash, gib, hidden};
use crate::app::App;
use crate::command::{Command, fan_text};
use crate::gdip::{Align, Canvas, Rect, argb};

const SCHEMATIC: Rect = Rect::new(18.0, 66.0, 944.0, 384.0);
const PANEL: Rect = Rect::new(18.0, 462.0, 944.0, 168.0);

/// Laptop chassis inside the schematic card.
const BODY: Rect = Rect::new(224.0, 82.0, 532.0, 352.0);

/// Fan centres in logical coordinates: 0 = CPU fan (right), 1 = GPU fan (left).
const FANS: [(f32, f32); 2] = [(674.0, 184.0), (304.0, 184.0)];
const FAN_R: f32 = 44.0;

const BOX_W: f32 = 148.0;
const BOX_H: f32 = 72.0;
const LEFT_X: f32 = 34.0;
const RIGHT_X: f32 = 798.0;
const BOX_Y: [f32; 3] = [104.0, 210.0, 316.0];

const PCB_BLUE: u32 = 0xFF0D_2A60;
const PCB_EDGE: u32 = 0xFF1A_458E;
const COPPER_DARK: u32 = 0xFF8C_522E;
const COPPER_LIGHT: u32 = 0xFFC5_7B49;
const SSD_SILVER: u32 = 0xFF94_A3B8;
const SSD_EDGE: u32 = 0xFFCB_D5E1;
const RAM_GREEN: u32 = 0xFF17_5438;
const RAM_EDGE: u32 = 0xFF23_7B52;

fn fan_rect(fan: usize) -> Rect {
    let (x, y) = FANS[fan];
    Rect::new(x - FAN_R, y - FAN_R, FAN_R * 2.0, FAN_R * 2.0)
}

fn label_box(left: bool, slot: usize) -> Rect {
    Rect::new(
        if left { LEFT_X } else { RIGHT_X },
        BOX_Y[slot],
        BOX_W,
        BOX_H,
    )
}

/// Fan callout boxes: CPU fan on right (0), GPU fan on left (1).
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
        let rect = Rect::new(474.0 + i as f32 * 118.0, PANEL.y + 18.0, 110.0, 32.0);
        list.push(button(
            rect,
            Command::Fan(fan),
            label,
            app.config.fan == fan,
        ));
    }
    let fan = app.selected_fan;
    let y = PANEL.y + 82.0;
    list.push(button(
        Rect::new(254.0, y + 10.0, 44.0, 44.0),
        Command::FanStep(fan, -1),
        "−",
        false,
    ));
    list.push(button(
        Rect::new(466.0, y + 10.0, 44.0, 44.0),
        Command::FanStep(fan, 1),
        "+",
        false,
    ));
}

fn paint_heatsink(canvas: &Canvas, rect: Rect) {
    canvas.fill(rect, 2.0, 0xFF18_202C);
    canvas.outline(rect, 2.0, 0xFF2D_3848, 1.0);
    let fins = ((rect.w - 8.0) / 7.0) as i32;
    for i in 0..=fins {
        let x = rect.x + 4.0 + i as f32 * 7.0;
        canvas.line(
            (x, rect.y + 2.0),
            (x, rect.y + rect.h - 2.0),
            0xFF47_5569,
            1.2,
        );
    }
}

fn paint_heatpipe(canvas: &Canvas, points: &[(f32, f32)], width: f32) {
    canvas.curve(points, 0.2, COPPER_DARK, width);
    canvas.curve(points, 0.2, COPPER_LIGHT, (width - 3.5).max(2.0));
}

fn paint_fan(canvas: &Canvas, app: &App, fan: usize, accent: u32) {
    let (cx, cy) = FANS[fan];
    let selected = app.selected_fan == fan;
    let spinning = app
        .monitor
        .readings
        .rpm
        .is_some_and(|(c, g)| [c, g][fan] > 0);

    // Angled blower shroud housing (matches Victus 16 photo)
    let shroud = if fan == 1 {
        // GPU fan (left)
        vec![
            (cx - 50.0, cy + 44.0),
            (cx - 52.0, cy - 58.0),
            (cx + 38.0, cy - 58.0),
            (cx + 50.0, cy - 10.0),
            (cx + 46.0, cy + 44.0),
        ]
    } else {
        // CPU fan (right)
        vec![
            (cx - 46.0, cy + 44.0),
            (cx - 50.0, cy - 10.0),
            (cx - 38.0, cy - 58.0),
            (cx + 52.0, cy - 58.0),
            (cx + 50.0, cy + 44.0),
        ]
    };
    canvas.polygon(&shroud, 0xFF14_1922);
    canvas.polygon_outline(&shroud, 0xFF28_3242, 1.2);

    // Circular impeller well
    let well = Rect::new(cx - FAN_R, cy - FAN_R, FAN_R * 2.0, FAN_R * 2.0);
    canvas.fill(
        well,
        FAN_R,
        if selected { 0xFF0D_1826 } else { 0xFF0A_0E14 },
    );

    // Curved impeller blades
    let blades = 11;
    let blade_color = if selected {
        argb(accent, 220)
    } else if spinning {
        0xFF52_6075
    } else {
        0xFF33_3D4D
    };
    for i in 0..blades {
        let a = (i as f32) * std::f32::consts::TAU / blades as f32;
        let b = a + 0.34;
        let inner = (cx + a.cos() * 14.0, cy + a.sin() * 14.0);
        let mid = (cx + (a + 0.16).cos() * 27.0, cy + (a + 0.16).sin() * 27.0);
        let outer = (cx + b.cos() * (FAN_R - 5.0), cy + b.sin() * (FAN_R - 5.0));
        canvas.curve(&[inner, mid, outer], 0.5, blade_color, 1.9);
    }

    // Center hub + outer ring
    canvas.dot((cx, cy), 14.0, 0xFF1A_2230);
    canvas.outline(
        Rect::new(cx - 14.0, cy - 14.0, 28.0, 28.0),
        14.0,
        if selected {
            argb(accent, 255)
        } else {
            0xFF47_5569
        },
        1.4,
    );
    canvas.dot(
        (cx, cy),
        4.5,
        if selected {
            argb(accent, 255)
        } else {
            0xFF64_748B
        },
    );
    canvas.outline(
        well,
        FAN_R,
        if selected {
            argb(accent, 255)
        } else {
            0xFF2E_394A
        },
        if selected { 2.2 } else { 1.4 },
    );
}

fn paint_board(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    // Subtle CAD grid inside schematic card
    let mut gx = SCHEMATIC.x + 24.0;
    while gx < SCHEMATIC.x + SCHEMATIC.w {
        canvas.line(
            (gx, SCHEMATIC.y + 8.0),
            (gx, SCHEMATIC.y + SCHEMATIC.h - 8.0),
            0xFF14_1922,
            1.0,
        );
        gx += 28.0;
    }
    let mut gy = SCHEMATIC.y + 28.0;
    while gy < SCHEMATIC.y + SCHEMATIC.h {
        canvas.line(
            (SCHEMATIC.x + 8.0, gy),
            (SCHEMATIC.x + SCHEMATIC.w - 8.0, gy),
            0xFF14_1922,
            1.0,
        );
        gy += 28.0;
    }

    // Laptop chassis
    canvas.fill(BODY, 14.0, 0xFF0C_1017);
    canvas.outline(BODY, 14.0, 0xFF2A_3444, 1.5);
    let inner = Rect::new(BODY.x + 10.0, BODY.y + 10.0, BODY.w - 20.0, BODY.h - 20.0);
    canvas.fill(inner, 8.0, 0xFF0F_141C);
    canvas.outline(inner, 8.0, 0xFF1A_222E, 1.0);

    // Blue Victus 16 Motherboard PCB
    let pcb = Rect::new(240.0, 108.0, 500.0, 198.0);
    canvas.fill(pcb, 6.0, PCB_BLUE);
    canvas.outline(pcb, 6.0, PCB_EDGE, 1.2);

    // Top Heatsink Fin Arrays
    paint_heatsink(canvas, Rect::new(244.0, 92.0, 138.0, 20.0));
    paint_heatsink(canvas, Rect::new(594.0, 92.0, 142.0, 20.0));

    // Fans (behind heatpipes where pipes sweep over)
    paint_fan(canvas, app, 1, colors.0);
    paint_fan(canvas, app, 0, colors.0);

    // 1:1 Victus 16-r0xxx Heatpipes:
    // 1) Upper parallel pipe across both heatsinks, beneath GPU/CPU blocks
    paint_heatpipe(
        canvas,
        &[
            (254.0, 105.0),
            (334.0, 105.0),
            (378.0, 152.0),
            (485.0, 152.0),
            (574.0, 152.0),
            (618.0, 105.0),
            (724.0, 105.0),
        ],
        8.0,
    );
    // 2) Lower parallel pipe across both heatsinks
    paint_heatpipe(
        canvas,
        &[
            (254.0, 116.0),
            (324.0, 116.0),
            (368.0, 165.0),
            (485.0, 165.0),
            (584.0, 165.0),
            (628.0, 116.0),
            (724.0, 116.0),
        ],
        8.0,
    );
    // 3) 3rd pipe running below coldplates and wrapping around the bottom of the right fan
    paint_heatpipe(
        canvas,
        &[
            (416.0, 177.0),
            (500.0, 177.0),
            (586.0, 177.0),
            (626.0, 224.0),
            (682.0, 238.0),
            (726.0, 220.0),
        ],
        7.0,
    );

    // GPU Coldplate (upper-left-center, side-by-side with CPU)
    let gpu_plate = Rect::new(392.0, 104.0, 88.0, 44.0);
    canvas.fill(gpu_plate, 4.0, 0xFF16_1B24);
    canvas.outline(gpu_plate, 4.0, 0xFF33_4155, 1.2);
    let gpu_die = Rect::new(418.0, 114.0, 36.0, 24.0);
    canvas.fill(gpu_die, 3.0, 0xFF1D_4ED8);
    canvas.outline(gpu_die, 3.0, 0xFF60_A5FA, 1.0);
    canvas.bold("GPU", gpu_die, 9.0, TEXT, Align::Center);

    // CPU Coldplate (upper-right-center, side-by-side with GPU)
    let cpu_plate = Rect::new(484.0, 102.0, 94.0, 46.0);
    canvas.fill(cpu_plate, 4.0, 0xFF16_1B24);
    canvas.outline(cpu_plate, 4.0, 0xFF33_4155, 1.2);
    let cpu_die = Rect::new(514.0, 113.0, 34.0, 24.0);
    canvas.fill(cpu_die, 3.0, 0xFF0E_3A5F);
    canvas.outline(cpu_die, 3.0, argb(colors.0, 220), 1.0);
    canvas.bold("CPU", cpu_die, 9.0, TEXT, Align::Center);

    // Dual Green SODIMM RAM Modules (left-center, right of GPU fan)
    for idx in 0..2 {
        let ry = 194.0 + idx as f32 * 38.0;
        let ram = Rect::new(394.0, ry, 122.0, 30.0);
        canvas.fill(ram, 3.0, RAM_GREEN);
        canvas.outline(ram, 3.0, RAM_EDGE, 1.0);
        for chip in 0..4 {
            let cx = ram.x + 10.0 + chip as f32 * 26.0;
            canvas.fill(Rect::new(cx, ram.y + 5.0, 16.0, 20.0), 1.5, 0xFF0D_1C14);
        }
        canvas.fill(
            Rect::new(ram.x + 26.0, ram.y + 9.0, 70.0, 12.0),
            1.5,
            0xFFD8_E0E8,
        );
    }

    // Angled Wi-Fi M.2 Card (between RAM and right fan)
    let wifi = [
        (556.0, 222.0),
        (580.0, 236.0),
        (566.0, 260.0),
        (542.0, 246.0),
    ];
    canvas.polygon(&wifi, 0xFF1B_4D3E);
    canvas.polygon_outline(&wifi, 0xFF34_D399, 0.8);

    // Single Silver M.2 SSD (bottom-right, above battery)
    let ssd = Rect::new(598.0, 266.0, 136.0, 30.0);
    canvas.fill(ssd, 3.0, SSD_SILVER);
    canvas.outline(ssd, 3.0, SSD_EDGE, 1.0);
    canvas.bold("NVMe C:", ssd, 9.5, 0xFF0F_172A, Align::Center);

    // Full-width Battery (WK04XL)
    let battery = Rect::new(244.0, 318.0, 492.0, 98.0);
    canvas.fill(battery, 6.0, 0xFF14_1922);
    canvas.outline(battery, 6.0, 0xFF2A_3444, 1.2);
    for i in 1..4 {
        let bx = battery.x + battery.w * i as f32 / 4.0;
        canvas.line(
            (bx, battery.y + 8.0),
            (bx, battery.y + battery.h - 8.0),
            0xFF1E_2634,
            1.0,
        );
    }
    canvas.bold("BATTERY · WK04XL", battery, 10.5, MUTED, Align::Center);
}

struct Callout<'a> {
    rect: Rect,
    title: &'a str,
    value: &'a str,
    sub: &'a str,
    points: &'a [(f32, f32)],
    selected: bool,
}

fn paint_callout(canvas: &Canvas, c: &Callout, accent: u32) {
    let rect = c.rect;
    let line_color = if c.selected {
        argb(accent, 240)
    } else {
        argb(accent, 140)
    };
    canvas.polyline(c.points, line_color, 1.3);
    if let Some(&target) = c.points.last() {
        canvas.dot(target, 3.2, argb(accent, 255));
    }

    if c.selected {
        canvas.fill(rect, 6.0, argb(accent, 30));
        canvas.outline(rect, 6.0, argb(accent, 255), 1.5);
    } else {
        canvas.fill(rect, 6.0, SURFACE);
        canvas.outline(rect, 6.0, BORDER, 1.0);
    }

    let title_color = if c.selected { argb(accent, 255) } else { MUTED };
    canvas.bold(
        c.title,
        Rect::new(rect.x + 12.0, rect.y + 8.0, rect.w - 24.0, 14.0),
        9.5,
        title_color,
        Align::Left,
    );
    canvas.mono_bold(
        c.value,
        Rect::new(rect.x + 12.0, rect.y + 24.0, rect.w - 24.0, 24.0),
        16.0,
        TEXT,
        Align::Left,
    );
    canvas.mono(
        c.sub,
        Rect::new(rect.x + 12.0, rect.y + 49.0, rect.w - 24.0, 15.0),
        10.5,
        if c.selected { 0xFFBA_E6FD } else { MUTED },
        Align::Left,
    );
}

fn paint_callouts(canvas: &Canvas, app: &App, accent: u32) {
    let r = &app.monitor.readings;
    let rpm_of = |i: usize| r.rpm.map(|(c, g)| [c, g][i]);
    let pct_of = |rpm: Option<u32>| {
        rpm.map_or_else(dash, |rpm| {
            let max = u32::from(app.fan_max.max(1)) * 100;
            fill(Text::OfMax.get(), &[&(rpm * 100 / max).to_string()])
        })
    };

    // Left 0: GPU Fan (index 1)
    let gpu_rpm = rpm_of(1);
    let r_l0 = label_box(true, 0);
    paint_callout(
        canvas,
        &Callout {
            rect: r_l0,
            title: "GPU FAN",
            value: &gpu_rpm.map_or_else(dash, |v| format!("{v} RPM")),
            sub: &pct_of(gpu_rpm),
            points: &[
                (r_l0.x + r_l0.w, r_l0.y + r_l0.h / 2.0),
                (204.0, r_l0.y + r_l0.h / 2.0),
                (FANS[1].0 - 28.0, FANS[1].1 - 24.0),
            ],
            selected: app.selected_fan == 1,
        },
        accent,
    );

    // Left 1: Graphics (routed cleanly above left fan shroud to GPU coldplate)
    let gpu_temp = r.gpu.map_or_else(dash, |g| format!("{}°C", g.temp));
    let gpu_sub = r.gpu.map_or_else(dash, |g| {
        let w = g.watts.map_or_else(dash, |w| format!("{w} W"));
        format!("{}% · {w}", g.load)
    });
    let r_l1 = label_box(true, 1);
    paint_callout(
        canvas,
        &Callout {
            rect: r_l1,
            title: Text::GraphicsCard.get(),
            value: &gpu_temp,
            sub: &gpu_sub,
            points: &[
                (r_l1.x + r_l1.w, r_l1.y + r_l1.h / 2.0),
                (210.0, r_l1.y + r_l1.h / 2.0),
                (210.0, 126.0),
                (394.0, 126.0),
            ],
            selected: false,
        },
        accent,
    );

    // Left 2: Battery
    let bat = r.power.percent.map_or_else(dash, |p| format!("{p}%"));
    let bat_sub = r.battery.rate.map_or_else(
        || {
            if r.power.on_ac {
                Text::PluggedShort
            } else {
                Text::BatteryShort
            }
            .get()
            .into()
        },
        |mw| format!("{:+.1} W", mw as f64 / 1000.0),
    );
    let r_l2 = label_box(true, 2);
    paint_callout(
        canvas,
        &Callout {
            rect: r_l2,
            title: Text::BatteryTitle.get(),
            value: &bat,
            sub: &bat_sub,
            points: &[
                (r_l2.x + r_l2.w, r_l2.y + r_l2.h / 2.0),
                (214.0, r_l2.y + r_l2.h / 2.0),
                (252.0, 352.0),
            ],
            selected: false,
        },
        accent,
    );

    // Right 0: CPU Fan (index 0)
    let cpu_rpm = rpm_of(0);
    let r_r0 = label_box(false, 0);
    paint_callout(
        canvas,
        &Callout {
            rect: r_r0,
            title: "CPU FAN",
            value: &cpu_rpm.map_or_else(dash, |v| format!("{v} RPM")),
            sub: &pct_of(cpu_rpm),
            points: &[
                (r_r0.x, r_r0.y + r_r0.h / 2.0),
                (776.0, r_r0.y + r_r0.h / 2.0),
                (FANS[0].0 + 28.0, FANS[0].1 - 24.0),
            ],
            selected: app.selected_fan == 0,
        },
        accent,
    );

    // Right 1: Processor (routed around the CPU fan shroud)
    let cpu_temp = r
        .cpu
        .package
        .or(r.sensor)
        .map_or_else(dash, |t| format!("{t}°C"));
    let cpu_sub = format!(
        "{}% · {}",
        r.cpu_load,
        r.cpu.watts.map_or_else(dash, |w| format!("{w:.0} W"))
    );
    let r_r1 = label_box(false, 1);
    paint_callout(
        canvas,
        &Callout {
            rect: r_r1,
            title: Text::Processor.get(),
            value: &cpu_temp,
            sub: &cpu_sub,
            points: &[
                (r_r1.x, r_r1.y + r_r1.h / 2.0),
                (762.0, r_r1.y + r_r1.h / 2.0),
                (762.0, 124.0),
                (578.0, 124.0),
            ],
            selected: false,
        },
        accent,
    );

    // Right 2: Memory (routed cleanly below SSD to bottom of RAM)
    let (used, total) = r.memory;
    let r_r2 = label_box(false, 2);
    paint_callout(
        canvas,
        &Callout {
            rect: r_r2,
            title: Text::Memory.get(),
            value: &format!("{:.1} GB", gib(used)),
            sub: &format!("/ {:.1} GB", gib(total)),
            points: &[
                (r_r2.x, r_r2.y + r_r2.h / 2.0),
                (546.0, r_r2.y + r_r2.h / 2.0),
                (506.0, 262.0),
            ],
            selected: false,
        },
        accent,
    );
}

fn paint_panel(canvas: &Canvas, app: &App, colors: (u32, u32)) {
    let fan = app.selected_fan;
    let fan_name = fan_text(fan).get();
    card(canvas, PANEL, &fan_name.to_uppercase(), colors.0);

    // Gauge
    let max_rpm = u32::from(app.fan_max.max(1)) * 100;
    let rpm = app.monitor.readings.rpm.map(|(c, g)| [c, g][fan]);
    let fraction = rpm
        .map_or(0.0, |v| v as f32 / max_rpm as f32)
        .clamp(0.0, 1.0);
    let center = (PANEL.x + 114.0, PANEL.y + 92.0);
    canvas.arc(center, 52.0, (135.0, 270.0), BORDER, 8.0);
    if fraction > 0.0 {
        canvas.arc(
            center,
            52.0,
            (135.0, 270.0 * fraction),
            argb(colors.0, 255),
            8.0,
        );
    }
    canvas.mono_bold(
        &rpm.map_or_else(dash, |v| v.to_string()),
        Rect::new(center.0 - 46.0, center.1 - 20.0, 92.0, 26.0),
        22.0,
        TEXT,
        Align::Center,
    );
    canvas.bold(
        "RPM",
        Rect::new(center.0 - 40.0, center.1 + 8.0, 80.0, 14.0),
        10.0,
        MUTED,
        Align::Center,
    );
    canvas.mono(
        &fill(Text::Limit.get(), &[&max_rpm.to_string()]),
        Rect::new(center.0 - 46.0, center.1 + 48.0, 92.0, 14.0),
        10.0,
        MUTED,
        Align::Center,
    );

    // Manual target control strip
    let strip = Rect::new(238.0, PANEL.y + 72.0, 704.0, 76.0);
    canvas.fill(strip, 8.0, SURFACE);
    canvas.outline(strip, 8.0, BORDER, 1.0);

    let target = u32::from(app.config.manual[fan]) * 100;
    let readout = Rect::new(310.0, strip.y + 14.0, 144.0, 48.0);
    canvas.mono_bold(
        &format!("{target} RPM"),
        Rect::new(readout.x, readout.y, readout.w, 26.0),
        19.0,
        TEXT,
        Align::Center,
    );
    canvas.text(
        &fill(Text::ManualTarget.get(), &[fan_name]),
        Rect::new(readout.x, readout.y + 28.0, readout.w, 16.0),
        11.0,
        MUTED,
        Align::Center,
    );

    let level_bar = Rect::new(530.0, strip.y + 34.0, 390.0, 8.0);
    bar(canvas, level_bar, target as f32 / max_rpm as f32, colors.0);
}

pub fn paint(canvas: &Canvas, app: &App) {
    let colors = app.config.theme.colors();
    canvas.fill(SCHEMATIC, 8.0, CARD);
    canvas.outline(SCHEMATIC, 8.0, BORDER, 1.0);
    paint_board(canvas, app, colors);
    paint_callouts(canvas, app, colors.0);
    paint_panel(canvas, app, colors);
}
