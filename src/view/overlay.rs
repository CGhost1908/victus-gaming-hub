//! The in-game overlay panel: live values and the switches worth reaching
//! without leaving the game.

use victushub::brand::SHORT_NAME;
use victushub::config::{FanControl, Switch};
use victushub::panelstyle::{PanelStyle, Section, Side};
use victushub::protocol::Mode;
use victushub::text::Text;

use super::{
    Art, BORDER, CARD, Edge, Icon, MUTED, Style, TEXT, Widget, button, card, dash, gauge, gib,
    paint_border, paint_widget, row,
};
use crate::app::App;
use crate::command::{Command, Screen, mode_text, switch_text};
use crate::gdip::{Align, Canvas, Rect, argb};

pub const WIDTH: i32 = 380;
pub const HEIGHT: i32 = 696;

const QUICK_SWITCHES: [Switch; 2] = [Switch::Hud, Switch::WinKeyLock];
const EDGE: f32 = 16.0;
const INNER: f32 = WIDTH as f32 - 2.0 * EDGE;
const CLOSE: Rect = Rect::new(WIDTH as f32 - 44.0, 16.0, 28.0, 28.0);

/// Where each shown section goes, and the button under the last one.
struct Layout {
    tops: [Option<f32>; 5],
    open: Rect,
}

fn layout(style: PanelStyle) -> Layout {
    const HEIGHTS: [f32; 5] = [146.0, 120.0, 82.0, 82.0, 104.0];
    let mut y = 60.0;
    let mut tops = [None; 5];
    for (i, section) in Section::ALL.into_iter().enumerate() {
        if style.shows(section) {
            tops[i] = Some(y);
            y += HEIGHTS[i] + 10.0;
        }
    }
    let open = Rect::new(EDGE, y + 6.0, INNER, 36.0);
    Layout { tops, open }
}

/// Button `i` of `count` equal ones in the body of the card starting at `top`.
fn cell(top: f32, i: usize, count: usize) -> Rect {
    const GAP: f32 = 6.0;
    let width = (INNER - 20.0 - GAP * (count - 1) as f32) / count as f32;
    let x = EDGE + 10.0 + i as f32 * (width + GAP);
    Rect::new(x, top + 34.0, width, 38.0)
}

pub fn widgets(app: &App) -> Vec<Widget> {
    let modes = [Mode::Eco, Mode::Balanced, Mode::Performance];
    let fans = [
        (FanControl::Auto, Text::Auto),
        (FanControl::Max, Text::Max),
        (FanControl::Curve, Text::Curve),
    ];
    let layout = layout(app.config.panel);
    let [_, _, mode_top, fan_top, quick_top] = layout.tops;
    let mut list = Vec::new();
    if let Some(top) = mode_top {
        // No icons on the modes: three labels need the full width.
        for (i, mode) in modes.into_iter().enumerate() {
            let active = app.config.mode == Some(mode);
            let label = mode_text(mode).get();
            list.push(button(cell(top, i, 3), Command::Mode(mode), label, active));
        }
    }
    if let Some(top) = fan_top {
        for (i, (fan, label)) in fans.into_iter().enumerate() {
            let active = app.config.fan == fan;
            let choice = button(cell(top, i, 3), Command::Fan(fan), label.get(), active);
            list.push(choice.with_icon(Icon::fan(fan)));
        }
    }
    if let Some(top) = quick_top {
        for (i, switch) in QUICK_SWITCHES.into_iter().enumerate() {
            let on = app.config.is_on(switch);
            let y = top + 36.0 + i as f32 * 32.0;
            list.push(Widget {
                rect: Rect::new(EDGE + INNER - 60.0, y, 46.0, 24.0),
                command: Command::Switch(switch, !on),
                style: Style::Switch { on },
            });
        }
    }
    let open = button(layout.open, Command::OpenApp, Text::OmenOpen.get(), false);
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

fn paint_stats(canvas: &Canvas, app: &App, top: f32) {
    let stats = Rect::new(EDGE, top, INNER, 120.0);
    canvas.fill(stats, 6.0, CARD);
    canvas.outline(stats, 6.0, BORDER, 1.0);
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
        let y = top + 10.0 + i as f32 * 26.0;
        let line = Rect::new(EDGE + 12.0, y, INNER - 24.0, 22.0);
        row(canvas, line, name, value);
    }
}

/// The panel at the origin, `height` logical units tall.
pub fn draw(canvas: &Canvas, app: &App, art: &Art, height: f32) {
    let accent = app.config.theme.colors().0;
    let style = app.config.panel;
    let whole = Rect::new(0.0, 0.0, WIDTH as f32, height);
    // Never quite empty: a pixel with no alpha lets the click through.
    let alpha = style.look.alpha().max(1);
    canvas.fill(whole, 0.0, argb(style.look.background.rgb(accent), alpha));
    // The single line goes on the side that faces the game.
    let edge = match style.side {
        Side::Left => Edge::Right,
        Side::Right => Edge::Left,
    };
    paint_border(canvas, whole, style.look.border, accent, edge);
    if let Some(logo) = art.current() {
        canvas.image(logo, Rect::new(EDGE, 18.0, 48.0, 24.0));
    }
    let title = Rect::new(EDGE + 58.0, 18.0, 120.0, 24.0);
    canvas.bold(SHORT_NAME, title, 15.0, TEXT, Align::Left);

    let [gauges, stats, modes, fans, quick] = layout(style).tops;
    if let Some(top) = gauges {
        paint_gauges(canvas, app, top);
    }
    if let Some(top) = stats {
        paint_stats(canvas, app, top);
    }
    let cards = [
        (modes, Text::ModeTitle, 82.0),
        (fans, Text::FanTitle, 82.0),
        (quick, Text::Quick, 104.0),
    ];
    for (top, name, tall) in cards {
        if let Some(top) = top {
            card(
                canvas,
                Rect::new(EDGE, top, INNER, tall),
                name.get(),
                accent,
            );
        }
    }
    if let Some(top) = quick {
        for (i, switch) in QUICK_SWITCHES.into_iter().enumerate() {
            let y = top + 36.0 + i as f32 * 32.0;
            let label = Rect::new(EDGE + 14.0, y, 260.0, 24.0);
            canvas.text(switch_text(switch).get(), label, 12.5, TEXT, Align::Left);
        }
    }
    for widget in widgets(app) {
        paint_widget(canvas, app, &widget);
    }
}

fn paint_gauges(canvas: &Canvas, app: &App, top: f32) {
    let accent = app.config.theme.colors().0;
    let r = &app.monitor.readings;
    let cpu = Unit {
        load: Some(r.cpu_load),
        temp: r.cpu.package.or(r.sensor),
        watts: r.cpu.watts,
    };
    let left = Rect::new(EDGE, top, 169.0, 146.0);
    paint_unit(canvas, left, "CPU", &cpu, accent);
    let gpu = Unit {
        load: r.gpu.map(|g| g.load),
        temp: r.gpu.map(|g| g.temp),
        watts: r.gpu.and_then(|g| g.watts).map(f64::from),
    };
    let right = Rect::new(EDGE + 179.0, top, 169.0, 146.0);
    paint_unit(canvas, right, "GPU", &gpu, accent);
}
