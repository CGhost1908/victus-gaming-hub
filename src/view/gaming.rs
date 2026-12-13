//! The Overlay screen: a tab each for the performance bar and the side panel,
//! a live preview on the left and the choices on the right.

use victushub::config::Switch;
use victushub::hudstyle::{HudItem, HudSize};
use victushub::look::{Background, Border, Look, Opacity};
use victushub::panelstyle::{Section, Side};
use victushub::text::Text;

use super::{Art, Icon, MUTED, Style, TEXT, Widget, button, card, monitor, swatch};
use crate::app::App;
use crate::command::{Command, Screen};
use crate::gdip::{Align, Canvas, Rect};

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

fn tile_widget(rect: Rect, command: Command, label: Text, icon: Icon, active: bool) -> Widget {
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

fn opacity_widgets(card: Rect, look: Look, wrap: impl Fn(Look) -> Command, list: &mut Vec<Widget>) {
    for (i, opacity) in Opacity::ALL.into_iter().enumerate() {
        let (label, level) = match opacity {
            Opacity::Low => (Text::Opacity60, 1),
            Opacity::Medium => (Text::Opacity85, 2),
            Opacity::Full => (Text::Opacity100, 3),
        };
        let command = wrap(look.with_opacity(opacity));
        let active = look.opacity == opacity;
        let rect = tile(card, i, 66.0);
        list.push(tile_widget(
            rect,
            command,
            label,
            Icon::Alpha(level),
            active,
        ));
    }
}

/// Background swatches and border samples.
fn look_widgets(look: Look, accent: u32, wrap: impl Fn(Look) -> Command, list: &mut Vec<Widget>) {
    for (i, background) in Background::ALL.into_iter().enumerate() {
        let rect = Rect::new(LOOK.x + 18.0 + i as f32 * 52.0, LOOK.y + 38.0, 34.0, 34.0);
        let [_, r, g, b] = background.rgb(accent).to_be_bytes();
        let command = wrap(look.with_background(background));
        let selected = look.background == background;
        let choice = swatch(rect, command, [r, g, b], selected);
        // No colour to show: the crossed out circle.
        list.push(if background == Background::Transparent {
            Widget {
                style: Style::LightOff { selected },
                ..choice
            }
        } else {
            choice
        });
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
    opacity_widgets(SECOND, style.look, wrap, list);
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
    opacity_widgets(FIRST, style.look, wrap, list);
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
}
