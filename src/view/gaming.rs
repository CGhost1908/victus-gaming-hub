//! The Overlay screen: the performance bar with its options, and the side panel.

use victushub::config::Switch;
use victushub::hudstyle::{HudItem, HudOpacity, HudPosition, HudSize};
use victushub::text::Text;

use super::{SURFACE, Style, TEXT, Widget, button, card, hud};
use crate::app::App;
use crate::command::{Command, switch_text};
use crate::gdip::{Align, Canvas, Rect};

const PREVIEW: Rect = Rect::new(18.0, 66.0, 944.0, 122.0);
const ITEMS: Rect = Rect::new(18.0, 198.0, 944.0, 92.0);
const POSITION: Rect = Rect::new(18.0, 300.0, 466.0, 180.0);
const SIZE: Rect = Rect::new(496.0, 300.0, 466.0, 85.0);
const OPACITY: Rect = Rect::new(496.0, 395.0, 466.0, 85.0);
const PANEL: Rect = Rect::new(18.0, 490.0, 944.0, 40.0);
/// The position buttons are tall enough to fill their card.
const TALL: f32 = 62.0;

/// The switch at the right of a card's header.
fn header_switch(card: Rect) -> Rect {
    Rect::new(card.x + card.w - 60.0, card.y + 9.0, 46.0, 22.0)
}

/// Button `column` of `columns` across a card.
fn cell(card: Rect, columns: usize, column: usize) -> Rect {
    const GAP: f32 = 8.0;
    let width = (card.w - 28.0 - GAP * (columns - 1) as f32) / columns as f32;
    let x = card.x + 14.0 + column as f32 * (width + GAP);
    Rect::new(x, card.y + 36.0, width, 38.0)
}

fn item_text(item: HudItem) -> Text {
    match item {
        HudItem::Fps => Text::HudFps,
        HudItem::Cpu => Text::HudCpu,
        HudItem::Gpu => Text::HudGpu,
        HudItem::Ram => Text::HudRam,
        HudItem::Fan => Text::HudFan,
    }
}

fn position_text(position: HudPosition) -> Text {
    match position {
        HudPosition::TopLeft => Text::TopLeft,
        HudPosition::TopCentre => Text::TopCentre,
        HudPosition::TopRight => Text::TopRight,
        HudPosition::BottomLeft => Text::BottomLeft,
        HudPosition::BottomCentre => Text::BottomCentre,
        HudPosition::BottomRight => Text::BottomRight,
    }
}

fn size_text(size: HudSize) -> Text {
    match size {
        HudSize::Small => Text::Small,
        HudSize::Normal => Text::Normal,
        HudSize::Large => Text::Large,
    }
}

fn opacity_text(opacity: HudOpacity) -> Text {
    match opacity {
        HudOpacity::Low => Text::Opacity60,
        HudOpacity::Medium => Text::Opacity85,
        HudOpacity::Full => Text::Opacity100,
    }
}

fn toggle(app: &App, card: Rect, switch: Switch) -> Widget {
    let on = app.config.is_on(switch);
    Widget {
        rect: header_switch(card),
        command: Command::Switch(switch, !on),
        style: Style::Switch { on },
    }
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let style = app.config.hud;
    list.push(toggle(app, PREVIEW, Switch::Hud));
    list.push(toggle(app, PANEL, Switch::Overlay));
    for (i, item) in HudItem::ALL.into_iter().enumerate() {
        let next = Command::Hud(style.toggled(item));
        let rect = cell(ITEMS, HudItem::ALL.len(), i);
        list.push(button(rect, next, item_text(item).get(), style.shows(item)));
    }
    for (i, position) in HudPosition::ALL.into_iter().enumerate() {
        let next = Command::Hud(style.placed(position));
        let top = cell(POSITION, 3, i % 3);
        let y = top.y + (i / 3) as f32 * (TALL + 8.0);
        let rect = Rect::new(top.x, y, top.w, TALL);
        let label = position_text(position).get();
        list.push(button(rect, next, label, style.position == position));
    }
    for (i, size) in HudSize::ALL.into_iter().enumerate() {
        let next = Command::Hud(style.sized(size));
        let label = size_text(size).get();
        list.push(button(cell(SIZE, 3, i), next, label, style.size == size));
    }
    for (i, opacity) in HudOpacity::ALL.into_iter().enumerate() {
        let next = Command::Hud(style.faded(opacity));
        let rect = cell(OPACITY, 3, i);
        let label = opacity_text(opacity).get();
        list.push(button(rect, next, label, style.opacity == opacity));
    }
}

/// The bar as it will look, with the current readings.
fn paint_preview(canvas: &Canvas, app: &App) {
    let well = Rect::new(PREVIEW.x + 14.0, PREVIEW.y + 40.0, PREVIEW.w - 28.0, 70.0);
    canvas.fill(well, 6.0, SURFACE);
    let style = app.config.hud;
    let x = well.x + (well.w - hud::width(style) as f32) / 2.0;
    let y = well.y + (well.h - hud::HEIGHT as f32) / 2.0;
    let accent = app.config.theme.colors().0;
    canvas.translate(x, y);
    hud::draw(canvas, style, &app.monitor.readings, None, accent);
    canvas.translate(-x, -y);
}

fn switch_label(canvas: &Canvas, card: Rect, switch: Switch) {
    let button = header_switch(card);
    let area = Rect::new(button.x - 310.0, button.y, 300.0, button.h);
    let name = switch_text(switch).get();
    canvas.bold(name, area, 12.0, TEXT, Align::Right);
}

pub fn paint(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    let cards = [
        (PREVIEW, Text::BarTitle),
        (ITEMS, Text::BarItems),
        (POSITION, Text::BarPosition),
        (SIZE, Text::BarSize),
        (OPACITY, Text::BarOpacity),
        (PANEL, Text::PanelTitle),
    ];
    for (rect, title) in cards {
        card(canvas, rect, title.get(), accent);
    }
    switch_label(canvas, PREVIEW, Switch::Hud);
    switch_label(canvas, PANEL, Switch::Overlay);
    paint_preview(canvas, app);
}
