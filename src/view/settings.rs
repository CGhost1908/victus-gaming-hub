//! Theme, behaviour switches and the hotkey list.

use victushub::config::{Switch, Theme};
use victushub::text::Text;

use super::{Art, BORDER, FAINT, SURFACE, TEXT, Widget, card, row};
use crate::app::App;
use crate::command::{Command, switch_text, theme_text};
use crate::gdip::{Align, Canvas, Rect, argb};

const THEMES: Rect = Rect::new(18.0, 66.0, 944.0, 152.0);
const SWITCHES: Rect = Rect::new(18.0, 230.0, 944.0, 266.0);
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

fn switch_y(i: usize) -> f32 {
    SWITCHES.y + 42.0 + i as f32 * 54.0
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        list.push(super::hidden(theme_rect(i), Command::Theme(theme)));
    }
    for (i, switch) in Switch::ALL.into_iter().enumerate() {
        let on = app.config.is_on(switch);
        let x = SWITCHES.x + SWITCHES.w - 70.0;
        list.push(Widget {
            rect: Rect::new(x, switch_y(i) + 8.0, 50.0, 26.0),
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

    card(canvas, SWITCHES, Text::Behaviour.get(), accent);
    for (i, switch) in Switch::ALL.into_iter().enumerate() {
        let y = switch_y(i);
        let title = Rect::new(SWITCHES.x + 16.0, y + 10.0, 640.0, 22.0);
        canvas.bold(switch_text(switch).get(), title, 13.0, TEXT, Align::Left);
        if i + 1 < Switch::ALL.len() {
            canvas.line(
                (SWITCHES.x + 16.0, y + 48.0),
                (SWITCHES.x + SWITCHES.w - 16.0, y + 48.0),
                BORDER,
                1.0,
            );
        }
    }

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
