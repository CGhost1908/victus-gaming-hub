//! Window layout and painting. Each screen lists its widgets once; the same
//! list drives drawing and clicks.

mod hardware;
mod light;
mod panel;
mod performance;
mod settings;
mod system;

use victushub::config::Theme;
use victushub::history::{HISTORY_LEN, History};
use victushub::text::Text;

use crate::app::App;
use crate::command::{Command, Screen, mode_text};
use crate::gdip::{Align, Canvas, Image, Rect, argb};

pub use performance::{curve_point_at, level_at};

pub const WIDTH: i32 = 980;
pub const HEIGHT: i32 = 660;

pub const BACKGROUND: u32 = 0xFF05_0608;
pub const SIDEBAR: u32 = 0xFF0A_0B10;
pub const CARD: u32 = 0xFF0F_1117;
pub const BUTTON: u32 = 0xFF18_1B24;
pub const TEXT: u32 = 0xFFF2_F4F8;
pub const MUTED: u32 = 0xFF8B_90A0;
pub const FAINT: u32 = 0xFF2A_2D3A;

/// Area right of the sidebar where screens draw.
pub const CONTENT: Rect = Rect::new(220.0, 20.0, 740.0, 596.0);
const NAV_TOP: f32 = 150.0;
const NAV_HEIGHT: f32 = 42.0;

pub enum Style {
    Button {
        label: &'static str,
        active: bool,
    },
    Nav {
        label: &'static str,
        active: bool,
    },
    Swatch {
        color: u32,
        selected: bool,
    },
    Switch {
        on: bool,
    },
    /// Clickable area drawn by the screen itself.
    Hidden,
}

pub struct Widget {
    pub rect: Rect,
    pub command: Command,
    pub style: Style,
}

pub fn button(rect: Rect, command: Command, label: &'static str, active: bool) -> Widget {
    Widget {
        rect,
        command,
        style: Style::Button { label, active },
    }
}

pub fn swatch(rect: Rect, command: Command, rgb: [u8; 3], selected: bool) -> Widget {
    Widget {
        rect,
        command,
        style: Style::Swatch {
            color: victushub::color::to_u32(rgb),
            selected,
        },
    }
}

pub fn hidden(rect: Rect, command: Command) -> Widget {
    Widget {
        rect,
        command,
        style: Style::Hidden,
    }
}

/// Theme logo: decoded only while the window is open.
pub struct Art {
    pub logo: Option<Image>,
}

impl Art {
    pub fn load(theme: Theme) -> Art {
        let logo: &[u8] = match theme {
            Theme::Blue => include_bytes!("../../assets/logo_blue.png"),
            Theme::Fire => include_bytes!("../../assets/logo_fire.png"),
            Theme::Neon => include_bytes!("../../assets/logo_neon.png"),
            Theme::Green => include_bytes!("../../assets/logo_green.png"),
        };
        Art {
            logo: Image::load(logo),
        }
    }
}

pub fn widgets(app: &App) -> Vec<Widget> {
    let mut list: Vec<Widget> = Screen::ALL
        .into_iter()
        .enumerate()
        .map(|(i, screen)| Widget {
            rect: Rect::new(14.0, NAV_TOP + i as f32 * NAV_HEIGHT, 186.0, 36.0),
            command: Command::Screen(screen),
            style: Style::Nav {
                label: screen.text().get(),
                active: app.screen == screen,
            },
        })
        .collect();
    match app.screen {
        Screen::Panel => panel::widgets(app, &mut list),
        Screen::Hardware => hardware::widgets(app, &mut list),
        Screen::Performance => performance::widgets(app, &mut list),
        Screen::Light => light::widgets(app, &mut list),
        Screen::System => system::widgets(app, &mut list),
        Screen::Settings => settings::widgets(app, &mut list),
    }
    list
}

/// Card background with a small caption.
pub fn card(canvas: &Canvas, rect: Rect, title: &str, accent: u32) {
    canvas.fill(rect, 10.0, CARD);
    canvas.outline(rect, 10.0, argb(accent, 50), 1.0);
    let area = Rect::new(rect.x + 16.0, rect.y + 8.0, rect.w - 32.0, 18.0);
    canvas.bold(title, area, 11.0, MUTED, Align::Left);
}

/// "name ........ value" row.
pub fn row(canvas: &Canvas, rect: Rect, name: &str, value: &str) {
    canvas.text(name, rect, 12.0, MUTED, Align::Left);
    canvas.text(value, rect, 12.0, TEXT, Align::Right);
}

/// Horizontal level bar, `fraction` from 0 to 1.
pub fn bar(canvas: &Canvas, rect: Rect, fraction: f32, color: u32) {
    canvas.fill(rect, rect.h / 2.0, FAINT);
    let width = rect.w * fraction.clamp(0.0, 1.0);
    if width >= rect.h {
        let filled = Rect::new(rect.x, rect.y, width, rect.h);
        canvas.fill(filled, rect.h / 2.0, argb(color, 255));
    }
}

/// Line graph of a history scaled to `max`, with a soft fill under it.
pub fn sparkline(canvas: &Canvas, rect: Rect, history: &History, max: f32, color: u32) {
    if history.len() < 2 {
        return;
    }
    let step = rect.w / (HISTORY_LEN - 1) as f32;
    let start = rect.x + rect.w - step * (history.len() - 1) as f32;
    let points: Vec<(f32, f32)> = history
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let height = (value / max).clamp(0.0, 1.0);
            (start + step * i as f32, rect.y + rect.h * (1.0 - height))
        })
        .collect();
    let bottom = rect.y + rect.h;
    let mut area = points.clone();
    area.push((rect.x + rect.w, bottom));
    area.push((start, bottom));
    canvas.polygon(&area, argb(color, 40));
    canvas.polyline(&points, argb(color, 255), 1.6);
}

pub fn dash() -> String {
    "—".into()
}

pub fn gib(bytes: u64) -> f64 {
    bytes as f64 / (1u64 << 30) as f64
}

pub fn rate_text(bytes_per_second: u64) -> String {
    let kib = bytes_per_second as f64 / 1024.0;
    if kib >= 1024.0 {
        format!("{:.1} MB/s", kib / 1024.0)
    } else {
        format!("{kib:.0} KB/s")
    }
}

fn paint_widget(canvas: &Canvas, app: &App, widget: &Widget) {
    let accent = app.config.theme.colors().0;
    let r = widget.rect;
    match widget.style {
        Style::Button { label, active } => {
            // Flat and dim; the selected one is marked by its border and tint.
            canvas.fill(r, 8.0, BUTTON);
            if active {
                canvas.fill(r, 8.0, argb(accent, 55));
                canvas.outline(r, 8.0, argb(accent, 255), 1.5);
                canvas.bold(label, r, 13.0, TEXT, Align::Center);
            } else {
                canvas.outline(r, 8.0, FAINT, 1.0);
                canvas.text(label, r, 13.0, TEXT, Align::Center);
            }
        }
        Style::Nav { label, active } => {
            if active {
                canvas.fill(r, 8.0, argb(accent, 28));
                let marker = Rect::new(r.x, r.y + 8.0, 3.0, r.h - 16.0);
                canvas.fill(marker, 1.5, argb(accent, 255));
            }
            let text = Rect::new(r.x + 18.0, r.y, r.w - 18.0, r.h);
            let color = if active { TEXT } else { MUTED };
            canvas.bold(label, text, 13.0, color, Align::Left);
        }
        Style::Swatch { color, selected } => {
            canvas.fill(r, r.w / 2.0, argb(color, 255));
            if selected {
                let ring = Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0);
                canvas.outline(ring, ring.w / 2.0, TEXT, 1.5);
            }
        }
        Style::Switch { on } => {
            let track = if on { argb(accent, 190) } else { FAINT };
            canvas.fill(r, r.h / 2.0, track);
            let x = if on {
                r.x + r.w - r.h / 2.0
            } else {
                r.x + r.h / 2.0
            };
            canvas.dot((x, r.y + r.h / 2.0), r.h / 2.0 - 3.0, TEXT);
        }
        Style::Hidden => {}
    }
}

fn paint_sidebar(canvas: &Canvas, app: &App, art: &Art) {
    let (from, _) = app.config.theme.colors();
    canvas.fill(Rect::new(0.0, 0.0, 208.0, HEIGHT as f32), 0.0, SIDEBAR);
    if let Some(logo) = &art.logo {
        canvas.image(logo, Rect::new(46.0, 18.0, 116.0, 58.0));
    }
    canvas.bold(
        "V I C T U S",
        Rect::new(0.0, 84.0, 208.0, 26.0),
        19.0,
        TEXT,
        Align::Center,
    );
    canvas.text(
        "G A M I N G   H U B",
        Rect::new(0.0, 110.0, 208.0, 18.0),
        10.5,
        argb(from, 255),
        Align::Center,
    );
    let readings = &app.monitor.readings;
    let cpu = readings
        .cpu
        .package
        .or(readings.sensor)
        .map_or_else(dash, |t| format!("{t}°"));
    let gpu = readings.gpu.map_or_else(dash, |g| format!("{}°", g.temp));
    let mode = app.config.mode.map_or(Text::NoMode, mode_text).get();
    let lines = [
        (mode.to_string(), TEXT),
        (format!("CPU {cpu}   ·   GPU {gpu}"), MUTED),
    ];
    for (i, (text, color)) in lines.iter().enumerate() {
        let rect = Rect::new(22.0, 560.0 + i as f32 * 22.0, 170.0, 20.0);
        canvas.text(text, rect, 12.0, *color, Align::Left);
    }
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    canvas.clear(BACKGROUND);
    paint_sidebar(canvas, app, art);
    match app.screen {
        Screen::Panel => panel::paint(canvas, app),
        Screen::Hardware => hardware::paint(canvas, app),
        Screen::Performance => performance::paint(canvas, app),
        Screen::Light => light::paint(canvas, app),
        Screen::System => system::paint(canvas, app),
        Screen::Settings => settings::paint(canvas, app),
    }
    for widget in widgets(app) {
        paint_widget(canvas, app, &widget);
    }
    canvas.text(
        &app.message,
        Rect::new(CONTENT.x, 628.0, CONTENT.w, 22.0),
        12.0,
        MUTED,
        Align::Center,
    );
}
