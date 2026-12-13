//! Theme, the OMEN key, behaviour switches and the hotkey list.

use victushub::config::{OmenKey, Switch, Theme};
use victushub::text::Text;

use super::{Art, BORDER, FAINT, Icon, MUTED, SURFACE, TEXT, Widget, button, card, row};
use crate::app::App;
use crate::command::{Command, Screen, omen_key_text, switch_text, theme_text};
use crate::gdip::{Align, Canvas, Rect, argb};

const THEMES: Rect = Rect::new(18.0, 66.0, 944.0, 152.0);
const OMEN: Rect = Rect::new(18.0, 230.0, 944.0, 108.0);
const SWITCHES: Rect = Rect::new(18.0, 348.0, 944.0, 150.0);
const KEYS: Rect = Rect::new(18.0, 508.0, 944.0, 122.0);

fn theme_rect(i: usize) -> Rect {
    let w = (THEMES.w - 28.0 - 36.0) / 4.0;
    Rect::new(
        THEMES.x + 14.0 + i as f32 * (w + 12.0),
        THEMES.y + 40.0,
        w,
        94.0,
    )
}

/// Switches fill two columns, row by row.
fn switch_origin(i: usize) -> (f32, f32) {
    let column = (i % 2) as f32 * (SWITCHES.w / 2.0);
    (
        SWITCHES.x + 16.0 + column,
        SWITCHES.y + 36.0 + (i / 2) as f32 * 54.0,
    )
}

fn omen_rect(i: usize) -> Rect {
    let w = (OMEN.w - 28.0 - 24.0) / 4.0;
    Rect::new(OMEN.x + 14.0 + i as f32 * (w + 8.0), OMEN.y + 36.0, w, 38.0)
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    for (i, action) in OmenKey::ALL.into_iter().enumerate() {
        let button = button(
            omen_rect(i),
            Command::OmenKey(action),
            omen_key_text(action).get(),
            app.config.omen_key == action,
        );
        list.push(button.with_icon(match action {
            OmenKey::OpenHub => Icon::Screen(Screen::Panel),
            OmenKey::CycleMode => Icon::Swap,
            OmenKey::MaxFan => Icon::Fan,
            OmenKey::Nothing => Icon::Off,
        }));
    }
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        list.push(super::hidden(theme_rect(i), Command::Theme(theme)));
    }
    for (i, switch) in Switch::ALL.into_iter().enumerate() {
        let on = app.config.is_on(switch);
        let (x, y) = switch_origin(i);
        list.push(Widget {
            rect: Rect::new(x + SWITCHES.w / 2.0 - 86.0, y + 8.0, 50.0, 26.0),
            command: Command::Switch(switch, !on),
            style: super::Style::Switch { on },
        });
    }
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    let accent = app.config.theme.colors().0;
    card(canvas, THEMES, Text::ThemeTitle.get(), accent);
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        let rect = theme_rect(i);
        let color = theme.colors().0;
        canvas.fill(rect, 8.0, SURFACE);
        if let Some(logo) = art.logo(theme) {
            let area = Rect::new(rect.x + (rect.w - 108.0) / 2.0, rect.y + 10.0, 108.0, 54.0);
            canvas.image(logo, area);
        }
        let label = Rect::new(rect.x, rect.y + 66.0, rect.w, 22.0);
        canvas.bold(theme_text(theme).get(), label, 13.0, TEXT, Align::Center);
        let selected = app.config.theme == theme;
        let border = if selected { argb(color, 255) } else { FAINT };
        canvas.outline(rect, 8.0, border, if selected { 1.8 } else { 1.0 });
    }

    card(canvas, OMEN, Text::OmenKeyTitle.get(), accent);
    let note = Rect::new(OMEN.x + 14.0, OMEN.y + 80.0, OMEN.w - 28.0, 18.0);
    canvas.text(Text::OmenKeyNote.get(), note, 11.5, MUTED, Align::Left);
    card(canvas, SWITCHES, Text::Behaviour.get(), accent);
    for (i, switch) in Switch::ALL.into_iter().enumerate() {
        let (x, y) = switch_origin(i);
        let title = Rect::new(x, y + 10.0, SWITCHES.w / 2.0 - 100.0, 22.0);
        canvas.bold(switch_text(switch).get(), title, 13.0, TEXT, Align::Left);
    }
    canvas.line(
        (SWITCHES.x + 16.0, SWITCHES.y + 87.0),
        (SWITCHES.x + SWITCHES.w - 16.0, SWITCHES.y + 87.0),
        BORDER,
        1.0,
    );

    card(canvas, KEYS, Text::Hotkeys.get(), accent);
    let keys = [
        (Text::Eco, "Ctrl + Alt + F9"),
        (Text::Balanced, "Ctrl + Alt + F10"),
        (Text::Performance, "Ctrl + Alt + F11"),
        (Text::MaxFanToggle, "Ctrl + Alt + F12"),
    ];
    for (i, (name, key)) in keys.iter().enumerate() {
        let x = KEYS.x + 16.0 + (i % 2) as f32 * 468.0;
        let y = KEYS.y + 42.0 + (i / 2) as f32 * 34.0;
        row(canvas, Rect::new(x, y, 444.0, 22.0), name.get(), key);
    }
}
