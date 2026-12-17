//! The bar above the screens that offers to open this app on the OMEN key, the
//! way a browser offers to become the default. The key stays as it is before.

use victushub::text::Text;

use super::{CARD, FAINT, SIDEBAR_W, TEXT, Widget, button, hidden};
use crate::app::App;
use crate::command::Command;
use crate::gdip::{Align, Canvas, Rect, argb};

const BAR: Rect = Rect::new(SIDEBAR_W + 18.0, 8.0, 852.0, 30.0);
const ACCEPT: Rect = Rect::new(BAR.x + BAR.w - 210.0, BAR.y + 4.0, 130.0, 22.0);
const DECLINE: Rect = Rect::new(BAR.x + BAR.w - 74.0, BAR.y + 4.0, 70.0, 22.0);

/// In window coordinates, unlike the widgets of the screens.
pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    if !app.offers_omen_key {
        return;
    }
    list.push(hidden(ACCEPT, Command::OmenHubChoice(true)));
    list.push(button(
        DECLINE,
        Command::OmenHubChoice(false),
        Text::OmenHubDecline.get(),
        false,
    ));
}

/// Whether a button of the bar is here, where the title bar drags the window.
pub fn has_button_at(app: &App, x: f32, y: f32) -> bool {
    !app.ask_mode && app.offers_omen_key && (ACCEPT.contains(x, y) || DECLINE.contains(x, y))
}

pub fn paint(canvas: &Canvas, app: &App) {
    if !app.offers_omen_key {
        return;
    }
    canvas.fill(BAR, 6.0, CARD);
    canvas.outline(BAR, 6.0, FAINT, 1.0);
    let text = Rect::new(BAR.x + 14.0, BAR.y, ACCEPT.x - BAR.x - 24.0, BAR.h);
    canvas.text(Text::OmenHubOffer.get(), text, 12.0, TEXT, Align::Left);
    // Like a chosen button, but with the plain edge of the one beside it.
    let accent = app.config.theme.colors().0;
    canvas.fill(ACCEPT, 6.0, argb(accent, 34));
    canvas.outline(ACCEPT, 6.0, FAINT, 1.0);
    let label = Text::OmenHubAccept.get();
    canvas.bold(label, ACCEPT, 12.5, TEXT, Align::Center);
}
