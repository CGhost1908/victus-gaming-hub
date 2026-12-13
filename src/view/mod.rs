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
use victushub::protocol::Mode;

use crate::app::App;
use crate::command::{Command, Screen};
use crate::gdip::{Align, Canvas, Image, Rect, argb};

pub use performance::{curve_point_at, level_at};

pub const WIDTH: i32 = 980;
pub const HEIGHT: i32 = 660;

pub const BACKGROUND: u32 = 0xFF0B_0D10;
pub const HEADER: u32 = 0xFF0F_1318;
pub const CARD: u32 = 0xFF11_151B;
pub const SURFACE: u32 = 0xFF0D_1117;
pub const BUTTON: u32 = 0xFF16_1B22;
pub const TEXT: u32 = 0xFFF2_F5FA;
pub const MUTED: u32 = 0xFF7E_8898;
pub const BORDER: u32 = 0xFF1E_2530;
pub const FAINT: u32 = 0xFF25_2D3A;

pub const TOP_H: f32 = 52.0;
/// Full-width content area below the top navigation bar.
pub const CONTENT: Rect = Rect::new(18.0, 66.0, 944.0, 566.0);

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

fn nav_label(screen: Screen) -> &'static str {
    match screen {
        Screen::Light => "Keyboard",
        _ => screen.text().get(),
    }
}

fn nav_width(screen: Screen) -> f32 {
    match screen {
        Screen::Panel => 86.0,
        Screen::Hardware => 80.0,
        Screen::Performance => 98.0,
        Screen::Light => 80.0,
        Screen::System => 70.0,
        Screen::Settings => 74.0,
    }
}

pub fn widgets(app: &App) -> Vec<Widget> {
    let mut list = Vec::new();
    let mut x = 166.0;
    for screen in Screen::ALL {
        let w = nav_width(screen);
        list.push(Widget {
            rect: Rect::new(x, 10.0, w, 32.0),
            command: Command::Screen(screen),
            style: Style::Nav {
                label: nav_label(screen),
                active: app.screen == screen,
            },
        });
        x += w + 4.0;
    }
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

/// Flat obsidian card with a crisp 1px hairline border and uppercase caption.
pub fn card(canvas: &Canvas, rect: Rect, title: &str, _accent: u32) {
    canvas.fill(rect, 8.0, CARD);
    canvas.outline(rect, 8.0, BORDER, 1.0);
    let area = Rect::new(rect.x + 14.0, rect.y + 10.0, rect.w - 28.0, 16.0);
    canvas.bold(title, area, 10.5, MUTED, Align::Left);
}

/// "name ........ value" row with monospace value.
pub fn row(canvas: &Canvas, rect: Rect, name: &str, value: &str) {
    canvas.text(name, rect, 12.0, MUTED, Align::Left);
    canvas.mono(value, rect, 12.0, TEXT, Align::Right);
}

/// Horizontal level bar, `fraction` from 0 to 1.
pub fn bar(canvas: &Canvas, rect: Rect, fraction: f32, color: u32) {
    canvas.fill(rect, rect.h / 2.0, BORDER);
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
    canvas.polygon(&area, argb(color, 34));
    canvas.polyline(&points, argb(color, 255), 1.8);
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
            if active {
                canvas.fill(r, 6.0, argb(accent, 34));
                canvas.outline(r, 6.0, argb(accent, 255), 1.5);
                canvas.bold(label, r, 12.5, TEXT, Align::Center);
            } else {
                canvas.fill(r, 6.0, BUTTON);
                canvas.outline(r, 6.0, FAINT, 1.0);
                canvas.text(label, r, 12.5, 0xFFD2_DAE6, Align::Center);
            }
        }
        Style::Nav { label, active } => {
            if active {
                canvas.fill(r, 6.0, argb(accent, 28));
                canvas.outline(r, 6.0, argb(accent, 220), 1.0);
                canvas.bold(label, r, 12.5, TEXT, Align::Center);
            } else {
                canvas.text(label, r, 12.5, MUTED, Align::Center);
            }
        }
        Style::Swatch { color, selected } => {
            canvas.fill(r, r.w / 2.0, argb(color, 255));
            if selected {
                let ring = Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0);
                canvas.outline(ring, ring.w / 2.0, TEXT, 1.5);
            }
        }
        Style::Switch { on } => {
            let track = if on { argb(accent, 200) } else { FAINT };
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

fn paint_topbar(canvas: &Canvas, app: &App, art: &Art) {
    let accent = app.config.theme.colors().0;
    canvas.fill(Rect::new(0.0, 0.0, WIDTH as f32, TOP_H), 0.0, HEADER);
    canvas.line((0.0, TOP_H), (WIDTH as f32, TOP_H), BORDER, 1.0);

    // Same Victus logo asset as the tray icon, paired with "Victus Gaming Hub"
    if let Some(logo) = &art.logo {
        canvas.image(logo, Rect::new(14.0, 14.0, 48.0, 24.0));
    }
    canvas.bold(
        "VICTUS",
        Rect::new(66.0, 10.0, 88.0, 18.0),
        12.5,
        TEXT,
        Align::Left,
    );
    canvas.bold(
        "GAMING HUB",
        Rect::new(66.0, 27.0, 88.0, 14.0),
        8.5,
        argb(accent, 255),
        Align::Left,
    );

    // Right live telemetry pill
    let pill = Rect::new(724.0, 11.0, 238.0, 30.0);
    canvas.fill(pill, 6.0, SURFACE);
    canvas.outline(pill, 6.0, BORDER, 1.0);
    canvas.dot((pill.x + 14.0, pill.y + 15.0), 3.5, argb(accent, 255));

    let mode_short = match app.config.mode {
        Some(Mode::Eco) => "ECO",
        Some(Mode::Balanced) => "BAL",
        Some(Mode::Performance) => "PERF",
        None => "—",
    };
    let r = &app.monitor.readings;
    let cpu = r
        .cpu
        .package
        .or(r.sensor)
        .map_or_else(dash, |t| format!("{t}°"));
    let gpu = r.gpu.map_or_else(dash, |g| format!("{}°", g.temp));

    canvas.mono_bold(
        mode_short,
        Rect::new(pill.x + 24.0, pill.y, 38.0, pill.h),
        11.5,
        TEXT,
        Align::Left,
    );
    canvas.line(
        (pill.x + 66.0, pill.y + 8.0),
        (pill.x + 66.0, pill.y + 22.0),
        FAINT,
        1.0,
    );
    canvas.mono(
        &format!("CPU {cpu}"),
        Rect::new(pill.x + 74.0, pill.y, 74.0, pill.h),
        11.5,
        argb(accent, 255),
        Align::Left,
    );
    canvas.mono(
        &format!("GPU {gpu}"),
        Rect::new(pill.x + 152.0, pill.y, 78.0, pill.h),
        11.5,
        MUTED,
        Align::Right,
    );
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    canvas.clear(BACKGROUND);
    paint_topbar(canvas, app, art);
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
    if !app.message.is_empty() {
        canvas.text(
            &app.message,
            Rect::new(CONTENT.x, 636.0, CONTENT.w, 20.0),
            11.5,
            MUTED,
            Align::Center,
        );
    }
}
