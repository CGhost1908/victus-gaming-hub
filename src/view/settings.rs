//! Theme, behaviour switches and the hotkey list.

use victushub::config::{Switch, Theme};
use victushub::text::Text;

use super::{FAINT, TEXT, Widget, card, row};
use crate::app::App;
use crate::command::{Command, switch_text, theme_text};
use crate::gdip::{Align, Canvas, Rect, argb};

const THEMES: Rect = Rect::new(220.0, 20.0, 740.0, 160.0);
const SWITCHES: Rect = Rect::new(220.0, 192.0, 740.0, 280.0);
const KEYS: Rect = Rect::new(220.0, 484.0, 740.0, 112.0);

fn theme_rect(i: usize) -> Rect {
    Rect::new(
        THEMES.x + 16.0 + i as f32 * 180.0,
        THEMES.y + 44.0,
        168.0,
        100.0,
    )
}

fn switch_y(i: usize) -> f32 {
    SWITCHES.y + 46.0 + i as f32 * 56.0
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        list.push(super::hidden(theme_rect(i), Command::Theme(theme)));
    }
    for (i, switch) in Switch::ALL.into_iter().enumerate() {
        let on = app.config.is_on(switch);
        let x = SWITCHES.x + SWITCHES.w - 76.0;
        list.push(Widget {
            rect: Rect::new(x, switch_y(i) + 8.0, 52.0, 26.0),
            command: Command::Switch(switch, !on),
            style: super::Style::Switch { on },
        });
    }
}

pub fn paint(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    card(canvas, THEMES, Text::ThemeTitle.get(), accent);
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        let rect = theme_rect(i);
        let color = theme.colors().0;
        canvas.fill(rect, 10.0, 0xFF14_161C);
        let strip = Rect::new(rect.x + 12.0, rect.y + 14.0, rect.w - 24.0, 34.0);
        canvas.fill(strip, 8.0, argb(color, 210));
        let label = Rect::new(rect.x, rect.y + 56.0, rect.w, 24.0);
        canvas.bold(theme_text(theme).get(), label, 13.0, TEXT, Align::Center);
        let selected = app.config.theme == theme;
        let border = if selected { argb(color, 255) } else { FAINT };
        canvas.outline(rect, 10.0, border, if selected { 2.0 } else { 1.0 });
    }

    card(canvas, SWITCHES, Text::Behaviour.get(), accent);
    for (i, switch) in Switch::ALL.into_iter().enumerate() {
        let y = switch_y(i);
        let title = Rect::new(SWITCHES.x + 16.0, y + 10.0, 560.0, 22.0);
        canvas.bold(switch_text(switch).get(), title, 13.0, TEXT, Align::Left);
    }

    card(canvas, KEYS, Text::Hotkeys.get(), accent);
    let keys = [
        (Text::Eco, "Ctrl + Alt + F9"),
        (Text::Balanced, "Ctrl + Alt + F10"),
        (Text::Performance, "Ctrl + Alt + F11"),
        (Text::MaxFanToggle, "Ctrl + Alt + F12"),
    ];
    for (i, (name, key)) in keys.iter().enumerate() {
        let x = KEYS.x + 16.0 + (i % 2) as f32 * 362.0;
        let y = KEYS.y + 40.0 + (i / 2) as f32 * 28.0;
        row(canvas, Rect::new(x, y, 340.0, 22.0), name.get(), key);
    }
}
