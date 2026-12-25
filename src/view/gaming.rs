//! The Overlay screen: a tab each for the performance bar and the side panel,
//! a live preview on the left and the choices on the right.

use victushub::config::Switch;
use victushub::hudstyle::{HudItem, HudSize};
use victushub::look::{Background, Border, Look};
use victushub::panelstyle::{Section, Side};
use victushub::text::Text;

use super::{Art, BUTTON, Icon, MUTED, Style, TEXT, Widget, button, card, monitor, swatch};
use crate::app::App;
use crate::command::{Command, Screen};
use crate::gdip::{Align, Canvas, Rect, argb};

const PREVIEW: Rect = Rect::new(18.0, 116.0, 572.0, 330.0);
const LOOK: Rect = Rect::new(18.0, 456.0, 572.0, 174.0);
const SHOW: Rect = Rect::new(600.0, 116.0, 362.0, 270.0);
const FIRST: Rect = Rect::new(600.0, 396.0, 362.0, 112.0);
const SECOND: Rect = Rect::new(600.0, 518.0, 362.0, 112.0);
const MASTER: Rect = Rect::new(916.0, 75.0, 46.0, 22.0);
const BORDER_ROW: f32 = 108.0;

fn tab(i: usize) -> Rect {
    Rect::new(18.0 + i as f32 * 188.0, 66.0, 180.0, 40.0)
}

/// Tile `i` of a three column grid in a card.
fn tile(card: Rect, i: usize, height: f32) -> Rect {
    let width = (card.w - 28.0 - 16.0) / 3.0;
    let x = card.x + 14.0 + (i % 3) as f32 * (width + 8.0);
    let y = card.y + 36.0 + (i / 3) as f32 * (height + 8.0);
    Rect::new(x, y, width, height)
}

pub(super) fn tile_widget(
    rect: Rect,
    command: Command,
    label: Text,
    icon: Icon,
    active: bool,
) -> Widget {
    Widget {
        rect,
        command,
        style: Style::Tile {
            label: label.get(),
            icon,
            active,
        },
    }
}

fn item_face(item: HudItem) -> (Text, Icon) {
    match item {
        HudItem::Fps => (Text::HudFps, Icon::Fps),
        HudItem::Cpu => (Text::HudCpu, Icon::Screen(Screen::Hardware)),
        HudItem::Gpu => (Text::HudGpu, Icon::Discrete),
        HudItem::Ram => (Text::HudRam, Icon::Ram),
        HudItem::Fan => (Text::HudFan, Icon::Fan),
    }
}

fn section_face(section: Section) -> (Text, Icon) {
    match section {
        Section::Gauges => (Text::Gauges, Icon::Fps),
        Section::Stats => (Text::Stats, Icon::Screen(Screen::Performance)),
        Section::Modes => (Text::Modes, Icon::Balanced),
        Section::Fans => (Text::FanRow, Icon::Fan),
        Section::Quick => (Text::QuickRow, Icon::Manual),
    }
}

fn opacity_card(app: &App) -> Rect {
    if app.panel_tab { FIRST } else { SECOND }
}

/// The part of the opacity card that takes the mouse.
fn slider(card: Rect) -> Rect {
    Rect::new(card.x + 14.0, card.y + 44.0, card.w - 28.0, 44.0)
}

fn track(card: Rect) -> Rect {
    let area = slider(card);
    Rect::new(area.x + 10.0, area.y + 19.0, area.w - 20.0, 6.0)
}

pub fn on_slider(app: &App, x: f32, y: f32) -> bool {
    slider(opacity_card(app)).contains(x, y)
}

/// The change a pointer at `x` on the slider asks for, if it is one.
pub fn slide(app: &App, x: f32) -> Option<Command> {
    let track = track(opacity_card(app));
    let part = ((x - track.x) / track.w).clamp(0.0, 1.0);
    // Steps of five: finer ones cannot be told apart.
    let percent = (part * 20.0).round() as u8 * 5;
    let look = if app.panel_tab {
        app.config.panel.look
    } else {
        app.config.hud.look
    };
    let next = look.with_opacity(percent);
    (next != look).then(|| {
        if app.panel_tab {
            Command::Panel(app.config.panel.with_look(next))
        } else {
            Command::Hud(app.config.hud.with_look(next))
        }
    })
}

fn paint_slider(canvas: &Canvas, app: &App, accent: u32) {
    let card = opacity_card(app);
    let percent = if app.panel_tab {
        app.config.panel.look.opacity
    } else {
        app.config.hud.look.opacity
    };
    let track = track(card);
    let filled = track.w * f32::from(percent) / 100.0;
    canvas.fill(track, 3.0, BUTTON);
    canvas.fill(
        Rect::new(track.x, track.y, filled, track.h),
        3.0,
        argb(accent, 255),
    );
    canvas.dot((track.x + filled, track.y + 3.0), 9.0, TEXT);
    let value = Rect::new(card.x + card.w - 74.0, card.y + 10.0, 60.0, 16.0);
    canvas.bold(&format!("{percent}%"), value, 12.0, TEXT, Align::Right);
}

/// Background swatches and border samples.
fn look_widgets(look: Look, accent: u32, wrap: impl Fn(Look) -> Command, list: &mut Vec<Widget>) {
    for (i, background) in Background::ALL.into_iter().enumerate() {
        let rect = Rect::new(LOOK.x + 18.0 + i as f32 * 52.0, LOOK.y + 38.0, 34.0, 34.0);
        let [_, r, g, b] = background.rgb(accent).to_be_bytes();
        let command = wrap(look.with_background(background));
        let selected = look.background == background;
        list.push(swatch(rect, command, [r, g, b], selected));
    }
    for (i, border) in Border::ALL.into_iter().enumerate() {
        let label = match border {
            Border::None => Text::BorderNone,
            Border::Line => Text::BorderLine,
            Border::Frame => Text::BorderFrame,
            Border::Accent => Text::BorderAccent,
        };
        let rect = Rect::new(
            LOOK.x + 14.0 + i as f32 * 138.0,
            LOOK.y + BORDER_ROW,
            130.0,
            56.0,
        );
        list.push(Widget {
            rect,
            command: wrap(look.with_border(border)),
            style: Style::BorderTile {
                label: label.get(),
                border,
                active: look.border == border,
            },
        });
    }
}

fn bar_widgets(app: &App, list: &mut Vec<Widget>) {
    let style = app.config.hud;
    let accent = app.config.theme.colors().0;
    for (i, item) in HudItem::ALL.into_iter().enumerate() {
        let (label, icon) = item_face(item);
        let next = Command::Hud(style.toggled(item));
        let rect = tile(SHOW, i, 108.0);
        list.push(tile_widget(rect, next, label, icon, style.shows(item)));
    }
    for (i, size) in HudSize::ALL.into_iter().enumerate() {
        let (label, level) = match size {
            HudSize::Small => (Text::Small, 1),
            HudSize::Normal => (Text::Normal, 2),
            HudSize::Large => (Text::Large, 3),
        };
        let next = Command::Hud(style.sized(size));
        let rect = tile(FIRST, i, 66.0);
        let icon = Icon::Size(level);
        list.push(tile_widget(rect, next, label, icon, style.size == size));
    }
    let wrap = move |look| Command::Hud(style.with_look(look));
    look_widgets(style.look, accent, wrap, list);
}

fn panel_widgets(app: &App, list: &mut Vec<Widget>) {
    let style = app.config.panel;
    let accent = app.config.theme.colors().0;
    for (i, section) in Section::ALL.into_iter().enumerate() {
        let (label, icon) = section_face(section);
        let next = Command::Panel(style.toggled(section));
        let rect = tile(SHOW, i, 108.0);
        list.push(tile_widget(rect, next, label, icon, style.shows(section)));
    }
    let wrap = move |look| Command::Panel(style.with_look(look));
    look_widgets(style.look, accent, wrap, list);
    let sides = [
        (Side::Left, Text::LeftSide, Icon::Side(false)),
        (Side::Right, Text::RightSide, Icon::Side(true)),
    ];
    for (i, (side, label, icon)) in sides.into_iter().enumerate() {
        let next = Command::Panel(style.on_side(side));
        let rect = tile(SECOND, i, 66.0);
        list.push(tile_widget(rect, next, label, icon, style.side == side));
    }
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let tabs = [
        (false, Text::Hud, Icon::BarShape),
        (true, Text::SidePanel, Icon::Side(true)),
    ];
    for (i, (panel, label, icon)) in tabs.into_iter().enumerate() {
        let active = app.panel_tab == panel;
        let widget = button(tab(i), Command::OverlayTab(panel), label.get(), active);
        list.push(widget.with_icon(icon));
    }
    let switch = if app.panel_tab {
        Switch::Overlay
    } else {
        Switch::Hud
    };
    let on = app.config.is_on(switch);
    list.push(Widget {
        rect: MASTER,
        command: Command::Switch(switch, !on),
        style: Style::Switch { on },
    });
    monitor::widgets(app, list);
    if app.panel_tab {
        panel_widgets(app, list);
    } else {
        bar_widgets(app, list);
    }
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    let accent = app.config.theme.colors().0;
    let (first, second, master) = if app.panel_tab {
        (Text::BarOpacity, Text::SideTitle, Text::ShowPanel)
    } else {
        (Text::BarSize, Text::BarOpacity, Text::ShowBar)
    };
    let cards = [
        (PREVIEW, Text::Preview),
        (LOOK, Text::BackgroundTitle),
        (SHOW, Text::BarItems),
        (FIRST, first),
        (SECOND, second),
    ];
    for (rect, title) in cards {
        card(canvas, rect, title.get(), accent);
    }
    let border = Rect::new(LOOK.x + 14.0, LOOK.y + BORDER_ROW - 22.0, 200.0, 16.0);
    canvas.bold(Text::BorderTitle.get(), border, 11.0, TEXT, Align::Left);
    let label = Rect::new(MASTER.x - 210.0, MASTER.y, 200.0, MASTER.h);
    canvas.bold(master.get(), label, 12.0, TEXT, Align::Right);
    let hint = Rect::new(PREVIEW.x + 200.0, PREVIEW.y + 10.0, PREVIEW.w - 214.0, 16.0);
    canvas.text(Text::MoveHint.get(), hint, 11.0, MUTED, Align::Right);
    monitor::paint(canvas, app, art);
    paint_slider(canvas, app, accent);
}
