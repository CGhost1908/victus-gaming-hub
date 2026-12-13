//! The in-game overlay panel: live values and the switches worth reaching
//! without leaving the game.

use victushub::config::{FanControl, Switch};
use victushub::protocol::Mode;
use victushub::text::Text;

use super::{
    Art, BACKGROUND, BORDER, CARD, Icon, MUTED, Style, TEXT, Widget, button, card, dash, gauge,
    gib, paint_widget, row,
};
use crate::app::App;
use crate::command::{Command, Screen, mode_text, switch_text};
use crate::gdip::{Align, Canvas, Rect, argb};

pub const WIDTH: i32 = 380;
pub const HEIGHT: i32 = 696;

const QUICK_SWITCHES: [Switch; 2] = [Switch::Hud, Switch::WinKeyLock];
const EDGE: f32 = 16.0;
const INNER: f32 = WIDTH as f32 - 2.0 * EDGE;
const CPU: Rect = Rect::new(EDGE, 60.0, 169.0, 146.0);
const GPU: Rect = Rect::new(EDGE + 179.0, 60.0, 169.0, 146.0);
const STATS: Rect = Rect::new(EDGE, 216.0, INNER, 120.0);
const MODES: Rect = Rect::new(EDGE, 346.0, INNER, 82.0);
const FANS: Rect = Rect::new(EDGE, 438.0, INNER, 82.0);
const QUICK: Rect = Rect::new(EDGE, 530.0, INNER, 104.0);
const OPEN: Rect = Rect::new(EDGE, 646.0, INNER, 36.0);
const CLOSE: Rect = Rect::new(WIDTH as f32 - 44.0, 16.0, 28.0, 28.0);

/// Button `i` of `count` equal ones in the body of a card.
fn cell(card: Rect, i: usize, count: usize) -> Rect {
    const GAP: f32 = 6.0;
    let width = (card.w - 20.0 - GAP * (count - 1) as f32) / count as f32;
    let x = card.x + 10.0 + i as f32 * (width + GAP);
    Rect::new(x, card.y + 34.0, width, 38.0)
}

pub fn widgets(app: &App) -> Vec<Widget> {
    let modes = [Mode::Eco, Mode::Balanced, Mode::Performance];
    let fans = [
        (FanControl::Auto, Text::Auto),
        (FanControl::Max, Text::Max),
        (FanControl::Curve, Text::Curve),
    ];
    // No icons on the modes: three labels need the full width.
    let mut list: Vec<Widget> = modes
        .into_iter()
        .enumerate()
        .map(|(i, mode)| {
            let active = app.config.mode == Some(mode);
            let label = mode_text(mode).get();
            button(cell(MODES, i, 3), Command::Mode(mode), label, active)
        })
        .collect();
    list.extend(fans.into_iter().enumerate().map(|(i, (fan, label))| {
        let active = app.config.fan == fan;
        button(cell(FANS, i, 3), Command::Fan(fan), label.get(), active).with_icon(Icon::fan(fan))
    }));
    for (i, switch) in QUICK_SWITCHES.into_iter().enumerate() {
        let on = app.config.is_on(switch);
        let y = QUICK.y + 36.0 + i as f32 * 32.0;
        list.push(Widget {
            rect: Rect::new(QUICK.x + QUICK.w - 60.0, y, 46.0, 24.0),
            command: Command::Switch(switch, !on),
            style: Style::Switch { on },
        });
    }
    let open = button(OPEN, Command::OpenApp, Text::OmenOpen.get(), false);
    list.push(open.with_icon(Icon::Screen(Screen::Panel)));
    list.push(Widget {
        rect: CLOSE,
        command: Command::CloseOverlay,
        style: Style::Close,
    });
    list
}

struct Unit {
    load: Option<u32>,
    temp: Option<u32>,
    watts: Option<f64>,
}

fn paint_unit(canvas: &Canvas, rect: Rect, title: &str, unit: &Unit, accent: u32) {
    card(canvas, rect, title, accent);
    let center = (rect.x + rect.w / 2.0, rect.y + 68.0);
    gauge(canvas, center, unit.load, unit.temp, accent);
    let watts = unit.watts.map_or_else(dash, |w| format!("{w:.0} W"));
    let corner = Rect::new(rect.x + rect.w - 70.0, rect.y + 10.0, 58.0, 16.0);
    canvas.text(&watts, corner, 11.0, MUTED, Align::Right);
}

fn paint_stats(canvas: &Canvas, app: &App) {
    canvas.fill(STATS, 6.0, CARD);
    canvas.outline(STATS, 6.0, BORDER, 1.0);
    let r = &app.monitor.readings;
    let rpm = |i: usize| {
        r.rpm
            .map_or_else(dash, |(c, g)| format!("{} RPM", [c, g][i]))
    };
    let (used, total) = r.memory;
    let lines = [
        ("CPU fan", rpm(0)),
        ("GPU fan", rpm(1)),
        ("Memory", format!("{:.1} / {:.1} GB", gib(used), gib(total))),
        (
            "Battery",
            r.power.percent.map_or_else(dash, |p| format!("{p}%")),
        ),
    ];
    for (i, (name, value)) in lines.iter().enumerate() {
        let y = STATS.y + 10.0 + i as f32 * 26.0;
        let line = Rect::new(STATS.x + 12.0, y, STATS.w - 24.0, 22.0);
        row(canvas, line, name, value);
    }
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    let accent = app.config.theme.colors().0;
    canvas.clear(BACKGROUND);
    // Taller than the design: the window runs to the bottom of the monitor.
    let strip = Rect::new(0.0, 0.0, 3.0, 4.0 * HEIGHT as f32);
    canvas.fill(strip, 0.0, argb(accent, 255));
    if let Some(logo) = art.current() {
        canvas.image(logo, Rect::new(EDGE, 18.0, 48.0, 24.0));
    }
    let title = Rect::new(EDGE + 58.0, 18.0, 120.0, 24.0);
    canvas.bold("VICTUS", title, 15.0, TEXT, Align::Left);

    let r = &app.monitor.readings;
    let cpu = Unit {
        load: Some(r.cpu_load),
        temp: r.cpu.package.or(r.sensor),
        watts: r.cpu.watts,
    };
    paint_unit(canvas, CPU, "CPU", &cpu, accent);
    let gpu = Unit {
        load: r.gpu.map(|g| g.load),
        temp: r.gpu.map(|g| g.temp),
        watts: r.gpu.and_then(|g| g.watts).map(f64::from),
    };
    paint_unit(canvas, GPU, "GPU", &gpu, accent);
    paint_stats(canvas, app);

    card(canvas, MODES, Text::ModeTitle.get(), accent);
    card(canvas, FANS, Text::FanTitle.get(), accent);
    card(canvas, QUICK, Text::Quick.get(), accent);
    for (i, switch) in QUICK_SWITCHES.into_iter().enumerate() {
        let y = QUICK.y + 36.0 + i as f32 * 32.0;
        let label = Rect::new(QUICK.x + 14.0, y, 260.0, 24.0);
        canvas.text(switch_text(switch).get(), label, 12.5, TEXT, Align::Left);
    }
    for widget in widgets(app) {
        paint_widget(canvas, app, &widget);
    }
}
