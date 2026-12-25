//! Left navigation in the manner of OMEN Gaming Hub: icon and capital label per
//! screen, an accent strip on the active one, live status at the bottom.

use victushub::protocol::Mode;
use victushub::text::Text;

use super::{Art, Style};
use super::{FAINT, HEIGHT, MUTED, SIDEBAR, SIDEBAR_W, TEXT, Widget, dash};
use crate::app::App;
use crate::command::{Command, Screen};
use crate::gdip::{Align, Canvas, Rect, argb};

const ITEM_Y: f32 = 84.0;
const ITEM_H: f32 = 40.0;
/// Extra space before a group of items, where a separator is drawn.
const GROUP_GAP: f32 = 17.0;
const GROUP_STARTS: [Screen; 2] = [Screen::Light, Screen::Phone];

fn label(screen: Screen) -> String {
    match screen {
        Screen::Light => "KEYBOARD".into(),
        _ => screen.text().get().to_uppercase(),
    }
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let mut y = ITEM_Y;
    for screen in Screen::ALL {
        if GROUP_STARTS.contains(&screen) {
            y += GROUP_GAP;
        }
        list.push(Widget {
            rect: Rect::new(0.0, y, SIDEBAR_W, ITEM_H),
            command: Command::Screen(screen),
            style: Style::Nav {
                screen,
                active: app.screen == screen,
            },
        });
        y += ITEM_H;
    }
}

/// A 16 px line icon centred on `(x, y)`.
pub(super) fn icon(canvas: &Canvas, screen: Screen, (x, y): (f32, f32), color: u32) {
    let line = |from: (f32, f32), to: (f32, f32)| {
        canvas.line((x + from.0, y + from.1), (x + to.0, y + to.1), color, 1.6);
    };
    let frame = |left: f32, top: f32, w: f32, h: f32| {
        canvas.outline(Rect::new(x + left, y + top, w, h), 1.5, color, 1.6);
    };
    match screen {
        Screen::Panel => {
            line((-8.0, -1.0), (0.0, -8.0));
            line((0.0, -8.0), (8.0, -1.0));
            frame(-6.0, -1.0, 12.0, 9.0);
        }
        Screen::Hardware => {
            frame(-5.0, -5.0, 10.0, 10.0);
            for offset in [-2.0, 2.0] {
                line((offset, -8.0), (offset, -5.0));
                line((offset, 5.0), (offset, 8.0));
                line((-8.0, offset), (-5.0, offset));
                line((5.0, offset), (8.0, offset));
            }
        }
        Screen::Performance => {
            line((-6.0, 7.0), (-6.0, 1.0));
            line((0.0, 7.0), (0.0, -7.0));
            line((6.0, 7.0), (6.0, -2.0));
        }
        Screen::Light => {
            frame(-8.0, -5.0, 16.0, 11.0);
            for offset in [-4.0, 0.0, 4.0] {
                line((offset - 1.0, -1.0), (offset + 1.0, -1.0));
            }
            line((-4.0, 3.0), (4.0, 3.0));
        }
        Screen::System => {
            frame(-8.0, -7.0, 16.0, 11.0);
            line((0.0, 4.0), (0.0, 7.0));
            line((-4.0, 7.0), (4.0, 7.0));
        }
        Screen::Overlay => {
            frame(-8.0, -7.0, 16.0, 13.0);
            frame(0.0, -4.0, 5.0, 3.0);
        }
        Screen::Phone => {
            frame(-5.0, -8.0, 10.0, 16.0);
            line((-1.0, 5.0), (1.0, 5.0));
        }
        Screen::Settings => {
            canvas.arc((x, y), 4.0, (0.0, 360.0), color, 1.6);
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::FRAC_PI_4;
                let (sin, cos) = angle.sin_cos();
                line((cos * 4.5, sin * 4.5), (cos * 7.5, sin * 7.5));
            }
        }
    }
}

pub fn paint_item(canvas: &Canvas, rect: Rect, screen: Screen, active: bool, accent: u32) {
    if active {
        canvas.fill(rect, 0.0, argb(accent, 38));
        canvas.fill(
            Rect::new(rect.x, rect.y, 4.0, rect.h),
            0.0,
            argb(accent, 255),
        );
    }
    let color = if active { TEXT } else { 0xFFC4_C4CA };
    icon(
        canvas,
        screen,
        (rect.x + 28.0, rect.y + rect.h / 2.0),
        color,
    );
    let area = Rect::new(rect.x + 48.0, rect.y, rect.w - 52.0, rect.h);
    canvas.bold(&label(screen), area, 11.5, color, Align::Left);
}

fn paint_status(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    let top = HEIGHT as f32 - 70.0;
    canvas.line((14.0, top), (SIDEBAR_W - 14.0, top), FAINT, 1.0);
    let mode = match app.config.mode {
        Some(Mode::Eco) => Text::Eco.get(),
        Some(Mode::Balanced) => Text::Balanced.get(),
        Some(Mode::Performance) => Text::Performance.get(),
        None => "—",
    };
    let readings = &app.monitor.readings;
    let cpu = readings
        .cpu
        .package
        .or(readings.sensor)
        .map_or_else(dash, |t| format!("{t}°"));
    let gpu = readings.gpu.map_or_else(dash, |g| format!("{}°", g.temp));
    canvas.dot((22.0, top + 23.0), 3.5, argb(accent, 255));
    let name = Rect::new(32.0, top + 13.0, SIDEBAR_W - 46.0, 20.0);
    canvas.bold(mode, name, 12.0, TEXT, Align::Left);
    let temps = Rect::new(18.0, top + 36.0, SIDEBAR_W - 32.0, 18.0);
    let text = format!("CPU {cpu}    GPU {gpu}");
    canvas.text(&text, temps, 11.5, MUTED, Align::Left);
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    let accent = app.config.theme.colors().0;
    let back = Rect::new(0.0, 0.0, SIDEBAR_W, HEIGHT as f32);
    canvas.fill(back, 0.0, SIDEBAR);
    if let Some(logo) = art.current() {
        canvas.image(logo, Rect::new(16.0, 26.0, 52.0, 26.0));
    }
    let title = Rect::new(76.0, 20.0, 118.0, 20.0);
    canvas.bold("VICTUS", title, 15.0, TEXT, Align::Left);
    let subtitle = Rect::new(76.0, 40.0, 118.0, 16.0);
    canvas.bold("GAMING HUB", subtitle, 9.0, argb(accent, 255), Align::Left);
    let mut y = ITEM_Y;
    for screen in Screen::ALL {
        if GROUP_STARTS.contains(&screen) {
            let line = y + GROUP_GAP / 2.0;
            canvas.line((14.0, line), (SIDEBAR_W - 14.0, line), FAINT, 1.0);
            y += GROUP_GAP;
        }
        y += ITEM_H;
    }
    paint_status(canvas, app);
}
