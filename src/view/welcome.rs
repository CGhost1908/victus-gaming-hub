//! Shown until a performance mode is chosen, and nothing else with it: the BIOS
//! cannot be asked what it is set to, so nothing is changed until then.

use victushub::brand::AUTOSTART_ON_FIRST_START;
use victushub::protocol::Mode;
use victushub::text::Text;

use super::{BUTTON, CARD, FAINT, Icon, MUTED, TEXT, WIDTH, Widget, hidden, icons};
use crate::app::App;
use crate::command::{Command, mode_text};
use crate::gdip::{Align, Canvas, Rect, argb};

/// Each mode with its line of explanation and the colour it lights up in.
const MODES: [(Mode, Text, u32); 3] = [
    (Mode::Eco, Text::EcoNote, 0x4ADE80),
    (Mode::Balanced, Text::BalancedNote, 0xFF8A3D),
    (Mode::Performance, Text::PerformanceNote, 0xF0283C),
];
const TILE_W: f32 = 300.0;
const GAP: f32 = 30.0;

fn tile(i: usize) -> Rect {
    let left = (WIDTH as f32 - 3.0 * TILE_W - 2.0 * GAP) / 2.0;
    Rect::new(left + i as f32 * (TILE_W + GAP), 222.0, TILE_W, 250.0)
}

pub fn widgets() -> Vec<Widget> {
    MODES
        .into_iter()
        .enumerate()
        .map(|(i, (mode, ..))| hidden(tile(i), Command::Mode(mode)))
        .collect()
}

/// The mode whose tile is under the pointer.
pub fn mode_at(x: f32, y: f32) -> Option<Mode> {
    MODES
        .into_iter()
        .enumerate()
        .find(|&(i, _)| tile(i).contains(x, y))
        .map(|(_, (mode, ..))| mode)
}

pub fn paint(canvas: &Canvas, app: &App) {
    // As dark as the cards and sidebar that fill the other screens.
    canvas.clear(CARD);
    let question = Rect::new(0.0, 132.0, WIDTH as f32, 34.0);
    canvas.bold(
        Text::WelcomeQuestion.get(),
        question,
        22.0,
        TEXT,
        Align::Center,
    );
    for (i, (mode, note, color)) in MODES.into_iter().enumerate() {
        let r = tile(i);
        let hovered = app.hovered_mode == Some(mode);
        let (fill, edge, width, ink) = if hovered {
            (argb(color, 40), argb(color, 255), 2.0, argb(color, 255))
        } else {
            (BUTTON, FAINT, 1.0, TEXT)
        };
        canvas.fill(r, 10.0, fill);
        canvas.outline(r, 10.0, edge, width);
        // Icons are drawn for 16 px.
        canvas.scaled((r.x + r.w / 2.0, r.y + 90.0), 3.2, || {
            icons::draw(canvas, Icon::mode(mode), (0.0, 0.0), ink);
        });
        let name = Rect::new(r.x, r.y + 154.0, r.w, 28.0);
        canvas.bold(mode_text(mode).get(), name, 19.0, ink, Align::Center);
        let line = Rect::new(r.x, r.y + 188.0, r.w, 20.0);
        canvas.text(note.get(), line, 12.5, MUTED, Align::Center);
    }
    if AUTOSTART_ON_FIRST_START {
        let note = Rect::new(0.0, 504.0, WIDTH as f32, 20.0);
        canvas.text(
            Text::StartsWithWindows.get(),
            note,
            12.0,
            MUTED,
            Align::Center,
        );
    }
}
