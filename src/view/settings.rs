//! Theme, the OMEN key, behaviour switches and the hotkey list.

use victushub::config::{OmenKey, Switch, Theme};
use victushub::omen::Removal;
use victushub::text::Text;

use super::{Art, BORDER, BUTTON, FAINT, Icon, MUTED, SURFACE, TEXT, Widget, button, card, row};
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

/// The box about OMEN Gaming Hub, there only while that is installed. The
/// switches then share their row with it.
const OMEN_BOX: Rect = Rect::new(
    SWITCHES.x + SWITCHES.w - 316.0,
    SWITCHES.y,
    316.0,
    SWITCHES.h,
);
const BLOCK: Rect = Rect::new(
    OMEN_BOX.x + OMEN_BOX.w - 60.0,
    OMEN_BOX.y + 32.0,
    46.0,
    24.0,
);
const REMOVE: Rect = Rect::new(
    OMEN_BOX.x + 14.0,
    OMEN_BOX.y + 102.0,
    OMEN_BOX.w - 28.0,
    32.0,
);

/// How the switches are laid out, row by row.
struct Grid {
    card: Rect,
    columns: usize,
    /// Where the first row starts, and how far apart they are.
    top: f32,
    row: f32,
}

impl Grid {
    fn of(app: &App) -> Grid {
        if app.omen_installed {
            Grid {
                card: Rect {
                    w: SWITCHES.w - OMEN_BOX.w - 10.0,
                    ..SWITCHES
                },
                columns: 2,
                top: 27.0,
                row: 36.0,
            }
        } else {
            Grid {
                card: SWITCHES,
                columns: 3,
                top: 38.0,
                row: 50.0,
            }
        }
    }

    fn column_width(&self) -> f32 {
        self.card.w / self.columns as f32
    }

    fn origin(&self, i: usize) -> (f32, f32) {
        let column = (i % self.columns) as f32 * self.column_width();
        (
            self.card.x + 16.0 + column,
            self.card.y + self.top + (i / self.columns) as f32 * self.row,
        )
    }

    fn switch(&self, i: usize) -> Rect {
        let (x, y) = self.origin(i);
        Rect::new(x + self.column_width() - 78.0, y + 8.0, 46.0, 24.0)
    }
}

/// The switches listed here; battery and overlay ones sit on their own screens.
const SHOWN: [Switch; 4] = [
    Switch::WinKeyLock,
    Switch::PowerSync,
    Switch::TrayIcon,
    Switch::AutoFans,
];
/// "Start with Windows" takes the cell after them.
const AUTOSTART_CELL: usize = SHOWN.len();

/// The actions on offer; opening OMEN Gaming Hub takes having it.
fn omen_actions(app: &App) -> &'static [OmenKey] {
    let all = &OmenKey::ALL;
    if app.omen_installed {
        all
    } else {
        &all[..all.len() - 1]
    }
}

/// What the key does now. Without OMEN Gaming Hub it opens this app.
fn omen_action(app: &App) -> OmenKey {
    match app.config.omen_key {
        OmenKey::OmenHub if !app.omen_installed => OmenKey::OpenHub,
        action => action,
    }
}

/// "Open OMEN Gaming Hub" has the longest name.
const LAST_ACTION_W: f32 = 212.0;
const ACTION_GAP: f32 = 8.0;

fn omen_rect(app: &App, i: usize) -> Rect {
    let others = OmenKey::ALL.len() - 1;
    let room = if app.omen_installed {
        OMEN.w - 28.0 - LAST_ACTION_W
    } else {
        OMEN.w - 28.0 + ACTION_GAP
    };
    let step = room / others as f32;
    let w = if i == others {
        LAST_ACTION_W
    } else {
        step - ACTION_GAP
    };
    Rect::new(OMEN.x + 14.0 + i as f32 * step, OMEN.y + 36.0, w, 38.0)
}

/// A blocked OMEN Gaming Hub cannot be opened, so it cannot be chosen either.
fn is_available(app: &App, action: OmenKey) -> bool {
    action != OmenKey::OmenHub || !app.config.is_on(Switch::BlockOmenHub)
}

/// Laid out like the button it stands for, with the icon before the label.
fn paint_unavailable(canvas: &Canvas, r: Rect, icon: Icon, label: &str) {
    const DIM: u32 = 0xFF5A_5A61;
    const SIZE: f32 = 12.5;
    const LEAD: f32 = 24.0;
    canvas.fill(r, 6.0, SURFACE);
    canvas.outline(r, 6.0, BORDER, 1.0);
    let width = canvas.text_width(label, SIZE, false);
    let left = r.x + (r.w - LEAD - width) / 2.0;
    super::icons::draw(canvas, icon, (left + 8.0, r.y + r.h / 2.0), DIM);
    let area = Rect::new(left + LEAD - 4.0, r.y, width + 8.0, r.h);
    canvas.text(label, area, SIZE, DIM, Align::Center);
}

fn omen_key_icon(action: OmenKey) -> Icon {
    match action {
        OmenKey::OmenHub => Icon::Outside,
        OmenKey::OpenHub => Icon::Screen(Screen::Panel),
        OmenKey::CycleMode => Icon::Swap,
        OmenKey::MaxFan => Icon::Fan,
        OmenKey::Nothing => Icon::Off,
    }
}

fn omen_note(app: &App) -> Text {
    if !app.omen_installed || app.config.omen_key == OmenKey::OmenHub {
        Text::OmenKeyNote
    } else if app.config.is_on(Switch::BlockOmenHub) {
        Text::OmenKeyBlocked
    } else {
        Text::OmenKeyOurs
    }
}

fn omen_box_widgets(app: &App, list: &mut Vec<Widget>) {
    let on = app.config.is_on(Switch::BlockOmenHub);
    list.push(Widget {
        rect: BLOCK,
        command: Command::Switch(Switch::BlockOmenHub, !on),
        style: super::Style::Switch { on },
    });
    list.push(super::hidden(REMOVE, Command::RemoveOmenHub));
}

/// Red in every theme: an edge at first, filled while it waits for the second
/// click.
fn paint_remove(canvas: &Canvas, removal: Removal) {
    const RED: u32 = 0xFFE5_3946;
    let (label, fill, edge) = match removal {
        Removal::Idle => (Text::OmenRemove, BUTTON, RED),
        Removal::Confirm(_) => (Text::OmenRemoveConfirm, RED, RED),
        Removal::Running => (Text::OmenRemoving, BUTTON, FAINT),
    };
    canvas.fill(REMOVE, 6.0, fill);
    canvas.outline(REMOVE, 6.0, edge, 1.0);
    canvas.bold(label.get(), REMOVE, 12.5, TEXT, Align::Center);
}

fn paint_omen_box(canvas: &Canvas, removal: Removal, accent: u32) {
    card(canvas, OMEN_BOX, Text::OmenBoxTitle.get(), accent);
    let line = |y: f32, w: f32, h: f32| Rect::new(OMEN_BOX.x + 14.0, OMEN_BOX.y + y, w, h);
    let label = switch_text(Switch::BlockOmenHub).get();
    canvas.bold(label, line(33.0, 220.0, 22.0), 13.0, TEXT, Align::Left);
    paint_remove(canvas, removal);
    for (y, note) in [(60.0, Text::OmenBlockNote), (77.0, Text::OmenRemoveNote)] {
        let area = line(y, OMEN_BOX.w - 28.0, 18.0);
        canvas.text(note.get(), area, 11.5, MUTED, Align::Left);
    }
}

pub fn widgets(app: &App, list: &mut Vec<Widget>) {
    let feedback = button(FEEDBACK, Command::Feedback, Text::Feedback.get(), false);
    list.push(feedback.with_icon(Icon::Feedback));
    for (i, action) in omen_actions(app).iter().copied().enumerate() {
        if !is_available(app, action) {
            continue;
        }
        let button = button(
            omen_rect(app, i),
            Command::OmenKey(action),
            omen_key_text(action).get(),
            omen_action(app) == action,
        );
        list.push(button.with_icon(omen_key_icon(action)));
    }
    if app.omen_installed {
        omen_box_widgets(app, list);
    }
    let grid = Grid::of(app);
    list.push(Widget {
        rect: grid.switch(AUTOSTART_CELL),
        command: Command::Autostart(!app.autostart),
        style: super::Style::Switch { on: app.autostart },
    });
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        list.push(super::hidden(theme_rect(i), Command::Theme(theme)));
    }
    for (i, switch) in SHOWN.into_iter().enumerate() {
        let on = app.config.is_on(switch);
        list.push(Widget {
            rect: grid.switch(i),
            command: Command::Switch(switch, !on),
            style: super::Style::Switch { on },
        });
    }
}

pub fn paint(canvas: &Canvas, app: &App, art: &Art) {
    let accent = app.config.theme.colors().0;
    card(canvas, THEMES, Text::ThemeTitle.get(), accent);
    let credit = Rect::new(THEMES.x + 200.0, THEMES.y + 10.0, THEMES.w - 214.0, 16.0);
    canvas.text(Text::LogoCredit.get(), credit, 11.0, MUTED, Align::Right);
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
    for (i, action) in omen_actions(app).iter().copied().enumerate() {
        if !is_available(app, action) {
            let label = omen_key_text(action).get();
            paint_unavailable(canvas, omen_rect(app, i), omen_key_icon(action), label);
        }
    }
    let note = Rect::new(OMEN.x + 14.0, OMEN.y + 80.0, OMEN.w - 28.0, 18.0);
    let text = omen_note(app).get();
    canvas.text(text, note, 11.5, MUTED, Align::Left);
    if app.omen_installed {
        paint_omen_box(canvas, app.omen_removal, accent);
    }
    let grid = Grid::of(app);
    card(canvas, grid.card, Text::Behaviour.get(), accent);
    let labels = SHOWN.map(switch_text).into_iter().chain([Text::Autostart]);
    for (i, label) in labels.enumerate() {
        let (x, y) = grid.origin(i);
        let title = Rect::new(x, y + 9.0, grid.column_width() - 88.0, 22.0);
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
