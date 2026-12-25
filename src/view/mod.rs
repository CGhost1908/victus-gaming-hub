//! Window layout and painting. Each screen lists its widgets once; the same
//! list drives drawing and clicks.

pub mod banner;
mod cleaning;
mod gaming;
mod hardware;
pub mod hud;
mod icons;
mod light;
mod monitor;
pub mod overlay;
mod panel;
mod performance;
mod phone;
mod settings;
mod sidebar;
mod system;
pub mod titlebar;
mod welcome;

use victushub::config::Theme;
use victushub::history::{HISTORY_LEN, History};
use victushub::look::Border;
use victushub::protocol::Mode;

use crate::app::App;
use crate::command::{Command, Screen};
use crate::gdip::{Align, Canvas, Image, Rect, argb};
pub use icons::Icon;

pub const WIDTH: i32 = 1180;
pub const HEIGHT: i32 = 634;
pub const SIDEBAR_W: f32 = 200.0;
/// Screens are laid out in their own coordinates; this places them in the window.
const ORIGIN: (f32, f32) = (SIDEBAR_W, -20.0);
const MESSAGE: Rect = Rect::new(18.0, 634.0, 944.0, 18.0);

pub const BACKGROUND: u32 = 0xFF1C_1C1E;
pub const SIDEBAR: u32 = 0xFF13_1314;
pub const CARD: u32 = 0xFF14_1416;
pub const SURFACE: u32 = 0xFF10_1012;
pub const BUTTON: u32 = 0xFF23_2326;
pub const TEXT: u32 = 0xFFF4_F4F5;
pub const MUTED: u32 = 0xFF9A_9AA2;
pub const BORDER: u32 = 0xFF2A_2A2E;
pub const FAINT: u32 = 0xFF36_363B;

pub enum Style {
    Button {
        label: &'static str,
        active: bool,
        icon: Option<Icon>,
        /// A second, smaller line inside a tall button.
        note: Option<&'static str>,
    },
    Nav {
        screen: Screen,
        active: bool,
    },
    Swatch {
        color: u32,
        selected: bool,
    },
    /// The "no light" choice beside the colour swatches.
    LightOff {
        selected: bool,
    },
    Switch {
        on: bool,
    },
    /// The colour-cycle choice beside the swatches.
    Rainbow {
        selected: bool,
    },
    /// The small cross that closes the overlay.
    Close,
    /// A tall choice: icon above its label.
    Tile {
        label: &'static str,
        icon: Icon,
        active: bool,
    },
    /// A choice of border, shown on a small bar.
    BorderTile {
        label: &'static str,
        border: Border,
        active: bool,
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
        style: Style::Button {
            label,
            active,
            icon: None,
            note: None,
        },
    }
}

impl Widget {
    /// The same button with an icon before its label; other widgets are kept.
    pub fn with_icon(self, icon: Icon) -> Widget {
        let style = match self.style {
            Style::Button {
                label,
                active,
                note,
                ..
            } => Style::Button {
                label,
                active,
                icon: Some(icon),
                note,
            },
            other => other,
        };
        Widget { style, ..self }
    }
}

impl Widget {
    /// The same button with an explanation under its label.
    pub fn with_note(self, note: &'static str) -> Widget {
        let style = match self.style {
            Style::Button {
                label,
                active,
                icon,
                ..
            } => Style::Button {
                label,
                active,
                icon,
                note: Some(note),
            },
            other => other,
        };
        Widget { style, ..self }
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

/// Whether (x, y), in window units, is on the Overlay screen's slider.
pub fn on_slider(app: &App, x: f32, y: f32) -> bool {
    !app.ask_mode
        && app.screen == Screen::Overlay
        && gaming::on_slider(app, x - ORIGIN.0, y - ORIGIN.1)
}

/// What dragging the slider to `x` changes.
pub fn slide(app: &App, x: f32) -> Option<Command> {
    gaming::slide(app, x - ORIGIN.0)
}

pub fn hidden(rect: Rect, command: Command) -> Widget {
    Widget {
        rect,
        command,
        style: Style::Hidden,
    }
}

/// The logos of all themes: decoded only while the window is open.
pub struct Art {
    logos: [Option<Image>; 4],
    theme: Theme,
}

pub fn logo_png(theme: Theme) -> &'static [u8] {
    match theme {
        Theme::Blue => include_bytes!("../../assets/logo_blue.png"),
        Theme::Fire => include_bytes!("../../assets/logo_fire.png"),
        Theme::Neon => include_bytes!("../../assets/logo_neon.png"),
        Theme::Green => include_bytes!("../../assets/logo_green.png"),
    }
}

impl Art {
    pub fn load(theme: Theme) -> Art {
        Art {
            logos: Theme::ALL.map(|t| Image::load(logo_png(t))),
            theme,
        }
    }

    pub fn logo(&self, theme: Theme) -> Option<&Image> {
        let index = Theme::ALL.iter().position(|&t| t == theme)?;
        self.logos[index].as_ref()
    }

    /// The logo of the theme in use.
    pub fn current(&self) -> Option<&Image> {
        self.logo(self.theme)
    }
}

/// Green when cool, amber when warm, red when hot.
pub fn temp_color(temp: Option<u32>) -> u32 {
    match temp {
        Some(t) if t >= 85 => 0xFFEF_4444,
        Some(t) if t >= 70 => 0xFFFB_BF24,
        Some(_) => 0xFF34_D399,
        None => MUTED,
    }
}

const RING_R: f32 = 36.0;

/// Load as a ring with the temperature beneath, the way OMEN shows "My PC".
pub fn gauge(
    canvas: &Canvas,
    center: (f32, f32),
    load: Option<u32>,
    temp: Option<u32>,
    accent: u32,
) {
    const START: f32 = -90.0;
    canvas.arc(center, RING_R, (0.0, 360.0), BORDER, 5.0);
    if let Some(load) = load.filter(|&load| load > 0) {
        let sweep = 360.0 * load.min(100) as f32 / 100.0;
        canvas.arc(center, RING_R, (START, sweep), argb(accent, 255), 5.0);
    }
    let text = load.map_or_else(dash, |load| format!("{load}%"));
    let inside = Rect::new(center.0 - RING_R, center.1 - 12.0, RING_R * 2.0, 24.0);
    canvas.bold(&text, inside, 17.0, TEXT, Align::Center);
    let color = temp_color(temp);
    let temp = temp.map_or_else(dash, |t| format!("{t}°C"));
    let below = Rect::new(center.0 - 50.0, center.1 + RING_R + 8.0, 100.0, 22.0);
    canvas.bold(&temp, below, 16.0, color, Align::Center);
}

fn screen_widgets(app: &App) -> Vec<Widget> {
    let mut list = Vec::new();
    match app.screen {
        Screen::Panel => panel::widgets(app, &mut list),
        Screen::Hardware => hardware::widgets(app, &mut list),
        Screen::Performance => performance::widgets(app, &mut list),
        Screen::Light => light::widgets(app, &mut list),
        Screen::System => system::widgets(app, &mut list),
        Screen::Overlay => gaming::widgets(app, &mut list),
        Screen::Phone => phone::widgets(app, &mut list),
        Screen::Settings => settings::widgets(app, &mut list),
    }
    list
}

/// Every clickable area in window coordinates.
pub fn widgets(app: &App) -> Vec<Widget> {
    if app.ask_mode {
        return welcome::widgets();
    }
    let mut list = Vec::new();
    sidebar::widgets(app, &mut list);
    banner::widgets(app, &mut list);
    list.extend(screen_widgets(app).into_iter().map(|w| Widget {
        rect: Rect::new(w.rect.x + ORIGIN.0, w.rect.y + ORIGIN.1, w.rect.w, w.rect.h),
        ..w
    }));
    list
}

/// Fan curve point under a window position.
pub fn curve_point_at(app: &App, x: f32, y: f32) -> Option<usize> {
    // Nothing hidden behind the question may be grabbed.
    if app.ask_mode {
        return None;
    }
    performance::curve_point_at(app, x - ORIGIN.0, y - ORIGIN.1)
}

/// The choice under the pointer while the mode is being asked for.
pub fn hovered_mode(app: &App, x: f32, y: f32) -> Option<Mode> {
    app.ask_mode.then(|| welcome::mode_at(x, y)).flatten()
}

/// Fan level for a window height inside the curve graph.
pub fn level_at(app: &App, y: f32) -> u8 {
    performance::level_at(app, y - ORIGIN.1)
}

/// Flat card with a hairline border and uppercase caption. with a crisp 1px hairline border and uppercase caption.
pub fn card(canvas: &Canvas, rect: Rect, title: &str, _accent: u32) {
    canvas.fill(rect, 6.0, CARD);
    canvas.outline(rect, 6.0, BORDER, 1.0);
    let area = Rect::new(rect.x + 14.0, rect.y + 10.0, rect.w - 28.0, 16.0);
    canvas.bold(&title.to_uppercase(), area, 11.0, 0xFFD6_D6DA, Align::Left);
}

/// "name ........ value" row.
pub fn row(canvas: &Canvas, rect: Rect, name: &str, value: &str) {
    canvas.text(name, rect, 12.0, MUTED, Align::Left);
    canvas.text(value, rect, 12.0, TEXT, Align::Right);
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

/// The brightest channel of an 0xRRGGBB colour.
fn luminance(rgb: u32) -> u32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    u32::from(r.max(g).max(b))
}

/// The box of a tile; returns the colour for what is on it.
fn tile_face(canvas: &Canvas, r: Rect, active: bool, accent: u32) -> u32 {
    let (fill, edge, width, color) = if active {
        (argb(accent, 34), argb(accent, 255), 1.5, TEXT)
    } else {
        (BUTTON, FAINT, 1.0, MUTED)
    };
    canvas.fill(r, 8.0, fill);
    canvas.outline(r, 8.0, edge, width);
    color
}

/// Which side of an overlay carries the single accent line.
#[derive(Clone, Copy)]
pub enum Edge {
    Left,
    Right,
    Bottom,
}

/// The chosen border around (or along) `r`.
pub fn paint_border(canvas: &Canvas, r: Rect, border: Border, accent: u32, edge: Edge) {
    match border {
        Border::None => {}
        Border::Line => {
            let strip = match edge {
                Edge::Left => Rect::new(r.x, r.y, 3.0, r.h),
                Edge::Right => Rect::new(r.x + r.w - 3.0, r.y, 3.0, r.h),
                Edge::Bottom => Rect::new(r.x, r.y + r.h - 2.0, r.w, 2.0),
            };
            canvas.fill(strip, 0.0, argb(accent, 255));
        }
        Border::Frame | Border::Accent => {
            let color = if border == Border::Frame {
                0xFF5A_5A62
            } else {
                argb(accent, 255)
            };
            let inner = Rect::new(r.x + 0.75, r.y + 0.75, r.w - 1.5, r.h - 1.5);
            canvas.outline(inner, 0.0, color, 1.5);
        }
    }
}

fn paint_widget(canvas: &Canvas, app: &App, widget: &Widget) {
    let accent = app.config.theme.colors().0;
    let r = widget.rect;
    match widget.style {
        Style::Button {
            label,
            active,
            icon,
            note,
        } => {
            let (fill, edge, width, color) = if active {
                (argb(accent, 34), argb(accent, 255), 1.5, TEXT)
            } else {
                (BUTTON, FAINT, 1.0, 0xFFD6_D6DA)
            };
            canvas.fill(r, 6.0, fill);
            canvas.outline(r, 6.0, edge, width);
            // Icon and label are centred together.
            let size = 12.5;
            let text_width = canvas.text_width(label, size, active);
            let lead = if icon.is_some() { 24.0 } else { 0.0 };
            let left = r.x + (r.w - lead - text_width) / 2.0;
            // With a note the title moves up to make room for it.
            let title = Rect::new(r.x, r.y, r.w, if note.is_some() { 46.0 } else { r.h });
            if let Some(icon) = icon {
                icons::draw(canvas, icon, (left + 8.0, title.y + title.h / 2.0), color);
            }
            let area = Rect::new(left + lead - 4.0, title.y, text_width + 8.0, title.h);
            if active {
                canvas.bold(label, area, size, color, Align::Center);
            } else {
                canvas.text(label, area, size, color, Align::Center);
            }
            if let Some(note) = note {
                let line = Rect::new(r.x + 8.0, r.y + 42.0, r.w - 16.0, 20.0);
                canvas.text(note, line, 11.5, MUTED, Align::Center);
            }
        }
        Style::Nav { screen, active } => sidebar::paint_item(canvas, r, screen, active, accent),
        Style::Swatch { color, selected } => {
            canvas.fill(r, r.w / 2.0, argb(color, 255));
            // Dark colours would vanish into the card without an edge.
            if luminance(color) < 0x40 {
                canvas.outline(r, r.w / 2.0, FAINT, 1.0);
            }
            if selected {
                let ring = Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0);
                canvas.outline(ring, ring.w / 2.0, TEXT, 1.5);
            }
        }
        Style::LightOff { selected } => {
            let center = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            let color = if selected { TEXT } else { MUTED };
            canvas.fill(r, r.w / 2.0, BUTTON);
            canvas.outline(r, r.w / 2.0, color, 2.0);
            // Slash across the circle, ending on its rim.
            let reach = r.w / 2.0 * std::f32::consts::FRAC_1_SQRT_2;
            let from = (center.0 - reach, center.1 + reach);
            let to = (center.0 + reach, center.1 - reach);
            canvas.line(from, to, color, 2.0);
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
        Style::Rainbow { selected } => {
            // A ring of six flat colours.
            let center = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            for i in 0..6 {
                let start = i as f32 * 60.0 - 90.0;
                let rgb = victushub::color::hue_to_rgb(i as f32 * 60.0);
                let color = argb(victushub::color::to_u32(rgb), 255);
                canvas.arc(center, r.w / 2.0 - 5.0, (start, 60.0), color, 9.0);
            }
            if selected {
                let ring = Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0);
                canvas.outline(ring, ring.w / 2.0, TEXT, 1.5);
            }
        }
        Style::Close => {
            let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            canvas.fill(r, r.h / 2.0, BUTTON);
            canvas.outline(r, r.h / 2.0, FAINT, 1.0);
            canvas.line((x - 4.5, y - 4.5), (x + 4.5, y + 4.5), TEXT, 1.7);
            canvas.line((x - 4.5, y + 4.5), (x + 4.5, y - 4.5), TEXT, 1.7);
        }
        Style::Tile {
            label,
            icon,
            active,
        } => {
            let color = tile_face(canvas, r, active, accent);
            let middle = (r.x + r.w / 2.0, r.y + r.h * 0.38);
            // Icons are drawn for 16 px; tiles have room for more.
            canvas.scaled(middle, 1.4, || icons::draw(canvas, icon, (0.0, 0.0), color));
            let area = Rect::new(r.x, r.y + r.h - 24.0, r.w, 18.0);
            canvas.text(label, area, 12.0, color, Align::Center);
        }
        Style::BorderTile {
            label,
            border,
            active,
        } => {
            let color = tile_face(canvas, r, active, accent);
            let sample = Rect::new(r.x + 14.0, r.y + 9.0, r.w - 28.0, 16.0);
            canvas.fill(sample, 0.0, 0xFF0C_0C0E);
            paint_border(canvas, sample, border, accent, Edge::Bottom);
            let area = Rect::new(r.x, r.y + r.h - 24.0, r.w, 18.0);
            canvas.text(label, area, 12.0, color, Align::Center);
        }
        Style::Hidden => {}
    }
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    canvas.clear(BACKGROUND);
    if app.ask_mode {
        welcome::paint(canvas, app);
        return;
    }
    sidebar::paint(canvas, app, art);
    banner::paint(canvas, app);
    let mut nav = Vec::new();
    sidebar::widgets(app, &mut nav);
    banner::widgets(app, &mut nav);
    for widget in &nav {
        paint_widget(canvas, app, widget);
    }
    canvas.translate(ORIGIN.0, ORIGIN.1);
    match app.screen {
        Screen::Panel => panel::paint(canvas, app),
        Screen::Hardware => hardware::paint(canvas, app),
        Screen::Performance => performance::paint(canvas, app),
        Screen::Light => light::paint(canvas, app),
        Screen::System => system::paint(canvas, app),
        Screen::Overlay => gaming::paint(canvas, app, art),
        Screen::Phone => phone::paint(canvas, app),
        Screen::Settings => settings::paint(canvas, app, art),
    }
    for widget in screen_widgets(app) {
        paint_widget(canvas, app, &widget);
    }
    if !app.message.is_empty() {
        canvas.text(&app.message, MESSAGE, 11.5, MUTED, Align::Center);
    }
    canvas.translate(-ORIGIN.0, -ORIGIN.1);
    titlebar::paint(canvas, None, app.config.theme.colors().0);
}
