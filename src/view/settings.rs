//! Theme, the OMEN key, behaviour switches and the hotkey list.

use victushub::brand::SHOW_LOGO_CREDIT;
use victushub::config::{OmenKey, Switch, Theme};
use victushub::text::Text;

use super::{Art, FAINT, Icon, MUTED, SURFACE, TEXT, Widget, button, card, row};
use crate::app::App;
use crate::command::{Command, Screen, omen_key_text, switch_text, theme_text};
use crate::gdip::{Align, Canvas, Rect, argb};

const THEMES: Rect = Rect::new(18.0, 66.0, 944.0, 136.0);
const OMEN: Rect = Rect::new(18.0, 212.0, 944.0, 104.0);
const SWITCHES: Rect = Rect::new(18.0, 326.0, 944.0, 144.0);
const KEYS: Rect = Rect::new(18.0, 480.0, 944.0, 98.0);
const FEEDBACK: Rect = Rect::new(18.0, 590.0, 220.0, 38.0);

fn theme_rect(i: usize) -> Rect {
    let w = (THEMES.w - 28.0 - 36.0) / 4.0;
    Rect::new(
        THEMES.x + 14.0 + i as f32 * (w + 12.0),
        THEMES.y + 36.0,
        w,
        90.0,
    )
}

const COLUMNS: usize = 3;
const COLUMN_WIDTH: f32 = SWITCHES.w / COLUMNS as f32;

/// Switches fill three columns, row by row.
fn switch_origin(i: usize) -> (f32, f32) {
    let column = (i % COLUMNS) as f32 * COLUMN_WIDTH;
    (
        SWITCHES.x + 16.0 + column,
        SWITCHES.y + 38.0 + (i / COLUMNS) as f32 * 50.0,
    )
}

fn switch_rect(x: f32, y: f32) -> Rect {
    Rect::new(x + COLUMN_WIDTH - 78.0, y + 8.0, 46.0, 24.0)
}

/// The switches listed here; battery and overlay ones sit on their own screens.
const SHOWN: [Switch; 4] = [
    Switch::WinKeyLock,
    Switch::PowerSync,
    Switch::TrayIcon,
    Switch::HeatGuard,
];
/// "Start with Windows" takes the cell after them.
const AUTOSTART_CELL: usize = SHOWN.len();

fn omen_rect(i: usize) -> Rect {
    let w = (OMEN.w - 28.0 - 24.0) / 4.0;
    Rect::new(OMEN.x + 14.0 + i as f32 * (w + 8.0), OMEN.y + 36.0, w, 38.0)
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let feedback = button(FEEDBACK, Command::Feedback, Text::Feedback.get(), false);
    list.push(feedback.with_icon(Icon::Feedback));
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
    let (x, y) = switch_origin(AUTOSTART_CELL);
    list.push(Widget {
        rect: switch_rect(x, y),
        command: Command::Autostart(!app.autostart),
        style: super::Style::Switch { on: app.autostart },
    });
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        list.push(super::hidden(theme_rect(i), Command::Theme(theme)));
    }
    for (i, switch) in SHOWN.into_iter().enumerate() {
        let on = app.config.is_on(switch);
        let (x, y) = switch_origin(i);
        list.push(Widget {
            rect: switch_rect(x, y),
            command: Command::Switch(switch, !on),
            style: super::Style::Switch { on },
        });
    }
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    let accent = app.config.theme.colors().0;
    card(canvas, THEMES, Text::ThemeTitle.get(), accent);
    let credit = Rect::new(THEMES.x + 200.0, THEMES.y + 10.0, THEMES.w - 214.0, 16.0);
    if SHOW_LOGO_CREDIT {
        canvas.text(Text::LogoCredit.get(), credit, 11.0, MUTED, Align::Right);
    }
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        let rect = theme_rect(i);
        let color = theme.colors().0;
        canvas.fill(rect, 8.0, SURFACE);
        if let Some(logo) = art.logo(theme) {
            let area = Rect::new(rect.x + (rect.w - 108.0) / 2.0, rect.y + 8.0, 108.0, 54.0);
            canvas.image(logo, area);
        }
        let label = Rect::new(rect.x, rect.y + 64.0, rect.w, 22.0);
        canvas.bold(theme_text(theme).get(), label, 13.0, TEXT, Align::Center);
        let selected = app.config.theme == theme;
        let border = if selected { argb(color, 255) } else { FAINT };
        canvas.outline(rect, 8.0, border, if selected { 1.8 } else { 1.0 });
    }

    card(canvas, OMEN, Text::OmenKeyTitle.get(), accent);
    let note = Rect::new(OMEN.x + 14.0, OMEN.y + 80.0, OMEN.w - 28.0, 18.0);
    canvas.text(Text::OmenKeyNote.get(), note, 11.5, MUTED, Align::Left);
    card(canvas, SWITCHES, Text::Behaviour.get(), accent);
    let labels = SHOWN.map(switch_text).into_iter().chain([Text::Autostart]);
    for (i, label) in labels.enumerate() {
        let (x, y) = switch_origin(i);
        let title = Rect::new(x, y + 9.0, COLUMN_WIDTH - 88.0, 22.0);
        canvas.bold(label.get(), title, 13.0, TEXT, Align::Left);
    }

    let note = Rect::new(
        FEEDBACK.x + FEEDBACK.w + 14.0,
        FEEDBACK.y,
        700.0,
        FEEDBACK.h,
    );
    canvas.text(Text::FeedbackNote.get(), note, 11.5, MUTED, Align::Left);
    card(canvas, KEYS, Text::Hotkeys.get(), accent);
    let keys = [
        (Text::Eco, "Ctrl + Alt + F9"),
        (Text::Balanced, "Ctrl + Alt + F10"),
        (Text::Performance, "Ctrl + Alt + F11"),
        (Text::MaxFanToggle, "Ctrl + Alt + F12"),
        (Text::Overlay, "Alt + X"),
        (Text::Hud, "Alt + C"),
    ];
    for (i, (name, key)) in keys.iter().enumerate() {
        let width = (KEYS.w - 32.0 - 48.0) / 3.0;
        let x = KEYS.x + 16.0 + (i % 3) as f32 * (width + 24.0);
        let y = KEYS.y + 36.0 + (i / 3) as f32 * 27.0;
        row(canvas, Rect::new(x, y, width, 22.0), name.get(), key);
    }
}
