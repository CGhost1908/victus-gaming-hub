//! Asked once, on the first start: which performance mode to use. The BIOS
//! cannot be asked what it is set to, so nothing is changed until then.

use victushub::protocol::Mode;
use victushub::text::Text;

use super::{Icon, MUTED, Style, TEXT, Widget, button, card};
use crate::app::App;
use crate::command::{Command, mode_text};
use crate::gdip::{Align, Canvas, Rect};

const CARD: Rect = Rect::new(18.0, 66.0, 944.0, 432.0);
const MODES: [(Mode, Text); 3] = [
    (Mode::Eco, Text::EcoNote),
    (Mode::Balanced, Text::BalancedNote),
    (Mode::Performance, Text::PerformanceNote),
];
const KEEP: Rect = Rect::new(380.0, 432.0, 220.0, 38.0);

fn tile(i: usize) -> Rect {
    Rect::new(CARD.x + 28.0 + i as f32 * 302.0, 176.0, 284.0, 168.0)
}

pub fn widgets(_app: &App, list: &mut Vec<Widget>) {
    for (i, (mode, _)) in MODES.into_iter().enumerate() {
        list.push(Widget {
            rect: tile(i),
            command: Command::Mode(mode),
            style: Style::Tile {
                label: mode_text(mode).get(),
                icon: Icon::mode(mode),
                active: false,
            },
        });
    }
    list.push(button(KEEP, Command::KeepMode, Text::KeepMode.get(), false));
}

pub fn paint(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    card(canvas, CARD, Text::WelcomeTitle.get(), accent);
    let question = Rect::new(CARD.x, 116.0, CARD.w, 30.0);
    canvas.bold(
        Text::WelcomeQuestion.get(),
        question,
        20.0,
        TEXT,
        Align::Center,
    );
    for (i, (_, note)) in MODES.into_iter().enumerate() {
        let rect = tile(i);
        let below = Rect::new(rect.x, rect.y + rect.h + 8.0, rect.w, 20.0);
        canvas.text(note.get(), below, 12.0, MUTED, Align::Center);
    }
    let later = Rect::new(CARD.x, 400.0, CARD.w, 20.0);
    canvas.text(Text::WelcomeNote.get(), later, 11.5, MUTED, Align::Center);
}
