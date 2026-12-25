//! Phone access: a switch, and the QR code that lets a phone in.

use qrcodegen::{QrCode, QrCodeEcc};
use victushub::phonestyle::{HIDE, Part, PhoneStyle};
use victushub::text::Text;
use victushub::web::{Access, key_text};

use super::gaming::tile_widget;
use super::{Icon, MUTED, SURFACE, Style, TEXT, Widget, button, card};
use crate::app::App;
use crate::command::Command;
use crate::gdip::{Align, Canvas, Rect};

const CODE: Rect = Rect::new(18.0, 66.0, 380.0, 392.0);
const ACCESS: Rect = Rect::new(410.0, 66.0, 552.0, 392.0);
const SWITCH: Rect = Rect::new(ACCESS.x + ACCESS.w - 64.0, ACCESS.y + 40.0, 46.0, 24.0);
const CONTROL: Rect = Rect::new(SWITCH.x, SWITCH.y + 36.0, SWITCH.w, SWITCH.h);
const SHOW: Rect = Rect::new(18.0, 468.0, 572.0, 162.0);
const HIDING: Rect = Rect::new(600.0, 468.0, 362.0, 162.0);
const QR: f32 = 320.0;
/// Empty modules a scanner needs around the code.
const QUIET: i32 = 4;

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let on = app.config.phone_key.is_some();
    list.push(Widget {
        rect: SWITCH,
        command: Command::Phone(!on),
        style: Style::Switch { on },
    });
    let style = app.config.phone;
    let watching = PhoneStyle {
        control: !style.control,
        ..style
    };
    list.push(Widget {
        rect: CONTROL,
        command: Command::PhoneStyle(watching),
        style: Style::Switch { on: style.control },
    });
    let step = (SHOW.w - 28.0 + 8.0) / Part::ALL.len() as f32;
    for (i, part) in Part::ALL.into_iter().enumerate() {
        let x = SHOW.x + 14.0 + i as f32 * step;
        let rect = Rect::new(x, SHOW.y + 38.0, step - 8.0, 108.0);
        let (label, icon) = part_face(part);
        let next = Command::PhoneStyle(style.toggled(part));
        list.push(tile_widget(rect, next, label, icon, style.shows(part)));
    }
    let labels = [
        Text::PhoneHideShort,
        Text::PhoneHideLong,
        Text::PhoneHideNever,
    ];
    let step = (HIDING.w - 28.0 + 8.0) / HIDE.len() as f32;
    for (i, (hide, label)) in HIDE.into_iter().zip(labels).enumerate() {
        let x = HIDING.x + 14.0 + i as f32 * step;
        let rect = Rect::new(x, HIDING.y + 38.0, step - 8.0, 44.0);
        let next = Command::PhoneStyle(PhoneStyle { hide, ..style });
        list.push(button(rect, next, label.get(), style.hide == hide));
    }
}

fn part_face(part: Part) -> (Text, Icon) {
    match part {
        Part::Clock => (Text::PartClock, Icon::Clock),
        Part::Graphs => (Text::PartGraphs, Icon::Curve),
        Part::Fans => (Text::PartFans, Icon::Fan),
        Part::Memory => (Text::PartMemory, Icon::Ram),
        Part::Network => (Text::PartNetwork, Icon::Swap),
        Part::Battery => (Text::PartBattery, Icon::Battery),
    }
}

/// Black on white in every theme: scanners need the contrast.
fn paint_code(canvas: &Canvas, area: Rect, link: &str) {
    canvas.fill(area, 6.0, 0xFFFF_FFFF);
    let Ok(code) = QrCode::encode_text(link, QrCodeEcc::Low) else {
        return;
    };
    let size = code.size();
    let step = (area.w / (size + 2 * QUIET) as f32).floor();
    let left = area.x + ((area.w - step * size as f32) / 2.0).floor();
    let top = area.y + ((area.h - step * size as f32) / 2.0).floor();
    for y in 0..size {
        let mut x = 0;
        while x < size {
            let run = (x..size).take_while(|&x| code.get_module(x, y)).count() as i32;
            if run > 0 {
                let (x, y) = (left + x as f32 * step, top + y as f32 * step);
                // A little taller, or the smoothed edges leave gaps between rows.
                let bar = Rect::new(x, y, run as f32 * step, step + 0.5);
                canvas.fill(bar, 0.0, 0xFF00_0000);
            }
            x += run.max(1);
        }
    }
}

pub fn paint(canvas: &Canvas, app: &App) {
    let accent = app.config.theme.colors().0;
    card(canvas, CODE, Text::PhoneCodeTitle.get(), accent);
    let area = Rect::new(CODE.x + (CODE.w - QR) / 2.0, CODE.y + 42.0, QR, QR);
    match (&app.phone, app.config.phone_key) {
        (Access::Ready(address), Some(key)) => {
            // Behind '#' the key stays in the phone's browser.
            paint_code(canvas, area, &format!("{address}#{}", key_text(key)));
        }
        (state, _) => {
            canvas.fill(area, 6.0, SURFACE);
            let text = match state {
                Access::Failed => Text::PhoneFailed,
                Access::NoNetwork => Text::PhoneNoNetwork,
                _ => Text::PhoneOff,
            };
            canvas.text(text.get(), area, 12.5, MUTED, Align::Center);
        }
    }

    card(canvas, ACCESS, Text::PhoneTitle.get(), accent);
    let line = |y: f32, w: f32| Rect::new(ACCESS.x + 16.0, ACCESS.y + y, w, 22.0);
    let label = Text::PhoneSwitch.get();
    canvas.bold(label, line(41.0, 420.0), 13.0, TEXT, Align::Left);
    let label = Text::PhoneControl.get();
    canvas.bold(label, line(77.0, 420.0), 13.0, TEXT, Align::Left);
    card(canvas, SHOW, Text::BarItems.get(), accent);
    card(canvas, HIDING, Text::PhoneHideTitle.get(), accent);
    let note = Rect::new(HIDING.x + 14.0, HIDING.y + 92.0, HIDING.w - 28.0, 20.0);
    canvas.text(Text::PhoneHideNote.get(), note, 12.0, MUTED, Align::Left);
    let lines = [
        (118.0, Text::PhoneStepWifi),
        (144.0, Text::PhoneStepScan),
        (170.0, Text::PhoneStepSave),
        (216.0, Text::PhoneCan),
        (242.0, Text::PhoneRunning),
        (288.0, Text::PhonePrivate),
        (314.0, Text::PhoneRevoke),
        (340.0, Text::PhoneTrusted),
    ];
    for (y, text) in lines {
        canvas.text(
            text.get(),
            line(y, ACCESS.w - 32.0),
            12.5,
            MUTED,
            Align::Left,
        );
    }
}
