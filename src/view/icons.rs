//! 16 px line icons for buttons, drawn with primitives so nothing is loaded.

use victushub::config::FanControl;
use victushub::protocol::Mode;

use super::sidebar;
use crate::command::Screen;
use crate::gdip::{Canvas, Rect};

#[derive(Clone, Copy)]
pub enum Icon {
    /// The navigation icon of a screen.
    Screen(Screen),
    Eco,
    Balanced,
    Performance,
    Auto,
    Max,
    Curve,
    Manual,
    Fan,
    Hybrid,
    Discrete,
    Swap,
    Off,
    /// An arrow leaving a box: another program.
    Outside,
    /// A speech bubble.
    Feedback,
    Fps,
    Ram,
    /// A broom.
    Clean,
    /// Performance bar size, 1 to 3.
    Size(u8),
    /// A screen with a panel on the right (true) or left.
    Side(bool),
    /// A screen with a bar along its top.
    BarShape,
    Clock,
    Battery,
}

const WIDTH: f32 = 1.6;

impl Icon {
    pub fn mode(mode: Mode) -> Icon {
        match mode {
            Mode::Eco => Icon::Eco,
            Mode::Balanced => Icon::Balanced,
            Mode::Performance => Icon::Performance,
        }
    }

    pub fn fan(fan: FanControl) -> Icon {
        match fan {
            FanControl::Auto => Icon::Auto,
            FanControl::Max => Icon::Max,
            FanControl::Curve => Icon::Curve,
            FanControl::Manual => Icon::Manual,
        }
    }
}

/// Draws `icon` centred on `(x, y)`.
pub fn draw(canvas: &Canvas, icon: Icon, (x, y): (f32, f32), color: u32) {
    let at = |p: (f32, f32)| (x + p.0, y + p.1);
    let path = |points: &[(f32, f32)]| {
        let moved: Vec<(f32, f32)> = points.iter().map(|&p| at(p)).collect();
        canvas.polyline(&moved, color, WIDTH);
    };
    let ring = |radius: f32, start: f32, sweep: f32| {
        canvas.arc((x, y), radius, (start, sweep), color, WIDTH);
    };
    match icon {
        Icon::Screen(screen) => sidebar::icon(canvas, screen, (x, y), color),
        // A leaf: two curved sides and the stem.
        Icon::Eco => {
            canvas.curve(
                &[at((-6.0, 5.0)), at((-4.0, -4.0)), at((7.0, -7.0))],
                0.6,
                color,
                WIDTH,
            );
            canvas.curve(
                &[at((-6.0, 5.0)), at((4.0, 3.0)), at((7.0, -7.0))],
                0.6,
                color,
                WIDTH,
            );
            path(&[(-8.0, 8.0), (1.0, -1.0)]);
        }
        Icon::Balanced => {
            path(&[(0.0, -7.0), (0.0, 7.0)]);
            path(&[(-5.0, 7.0), (5.0, 7.0)]);
            path(&[(-8.0, -4.0), (8.0, -4.0)]);
            path(&[(-8.0, -4.0), (-5.5, 2.0), (-3.0, -4.0)]);
            path(&[(3.0, -4.0), (5.5, 2.0), (8.0, -4.0)]);
        }
        Icon::Performance => path(&[
            (2.0, -8.0),
            (-5.0, 1.0),
            (0.0, 1.0),
            (-2.0, 8.0),
            (5.0, -1.0),
            (0.0, -1.0),
            (2.0, -8.0),
        ]),
        // A capital A in a ring: the firmware decides.
        Icon::Auto => {
            ring(8.0, 0.0, 360.0);
            path(&[(-3.5, 4.0), (0.0, -4.5), (3.5, 4.0)]);
            path(&[(-2.0, 1.0), (2.0, 1.0)]);
        }
        Icon::Max => {
            path(&[(-6.0, 1.0), (0.0, -5.0), (6.0, 1.0)]);
            path(&[(-6.0, 7.0), (0.0, 1.0), (6.0, 7.0)]);
        }
        Icon::Curve => {
            path(&[(-7.0, -7.0), (-7.0, 7.0), (8.0, 7.0)]);
            path(&[(-4.0, 3.0), (0.0, 1.0), (3.0, -4.0), (7.0, -6.0)]);
        }
        // Two sliders.
        Icon::Manual => {
            for (row, knob) in [(-4.0, 3.0), (4.0, -3.0)] {
                path(&[(-8.0, row), (8.0, row)]);
                canvas.dot(at((knob, row)), 2.8, color);
            }
        }
        Icon::Fan => {
            ring(8.0, 0.0, 360.0);
            canvas.dot((x, y), 1.8, color);
            for step in 0..3 {
                let angle = step as f32 * std::f32::consts::TAU / 3.0;
                let turn = |a: f32, r: f32| (r * a.cos(), r * a.sin());
                path(&[
                    turn(angle, 2.0),
                    turn(angle + 0.5, 4.5),
                    turn(angle + 1.1, 6.0),
                ]);
            }
        }
        // Two chips sharing the work, or one card with its own fan.
        Icon::Hybrid => {
            canvas.outline(Rect::new(x - 8.0, y - 7.0, 10.0, 10.0), 1.5, color, WIDTH);
            canvas.outline(Rect::new(x - 2.0, y - 2.0, 10.0, 10.0), 1.5, color, WIDTH);
        }
        Icon::Discrete => {
            canvas.outline(Rect::new(x - 8.0, y - 5.0, 16.0, 10.0), 1.5, color, WIDTH);
            canvas.arc((x + 2.0, y), 2.8, (0.0, 360.0), color, WIDTH);
            path(&[(-6.0, 5.0), (-6.0, 8.0)]);
            path(&[(-2.0, 5.0), (-2.0, 8.0)]);
        }
        Icon::Swap => {
            path(&[(-7.0, -3.0), (6.0, -3.0), (3.0, -6.0)]);
            path(&[(7.0, 3.0), (-6.0, 3.0), (-3.0, 6.0)]);
        }
        Icon::Off => {
            ring(7.0, 0.0, 360.0);
            path(&[(-5.0, 5.0), (5.0, -5.0)]);
        }
        Icon::Outside => {
            path(&[
                (-1.0, -5.0),
                (-6.0, -5.0),
                (-6.0, 6.0),
                (5.0, 6.0),
                (5.0, 1.0),
            ]);
            path(&[(-1.0, 1.0), (6.0, -6.0)]);
            path(&[(2.0, -6.0), (6.0, -6.0), (6.0, -2.0)]);
        }
        Icon::Feedback => {
            canvas.outline(Rect::new(x - 8.0, y - 7.0, 16.0, 11.0), 2.5, color, WIDTH);
            path(&[(-3.0, 4.0), (-5.0, 8.0), (1.0, 4.0)]);
        }
        // A dial with its needle.
        Icon::Fps => {
            ring(8.0, 150.0, 240.0);
            path(&[(0.0, 1.0), (4.0, -4.0)]);
            canvas.dot((x, y + 1.0), 1.8, color);
        }
        Icon::Clean => {
            path(&[(7.0, -7.0), (1.0, -1.0)]);
            path(&[(-2.0, -2.0), (2.0, 2.0)]);
            path(&[(-2.0, -2.0), (-7.0, 1.0), (-1.0, 7.0), (2.0, 2.0)]);
            path(&[(-4.5, 3.0), (-2.5, 1.0)]);
        }
        // A memory stick with its contacts.
        Icon::Ram => {
            canvas.outline(Rect::new(x - 8.0, y - 5.0, 16.0, 8.0), 1.0, color, WIDTH);
            for offset in [-4.0, 0.0, 4.0] {
                path(&[(offset, -2.0), (offset, 0.0)]);
                path(&[(offset, 3.0), (offset, 6.0)]);
            }
        }
        Icon::Size(level) => {
            let half = 2.0 + 2.2 * f32::from(level);
            let rect = Rect::new(x - half, y - half * 0.6, half * 2.0, half * 1.2);
            canvas.outline(rect, 2.0, color, WIDTH);
        }
        Icon::Side(right) => {
            canvas.outline(Rect::new(x - 8.0, y - 6.0, 16.0, 12.0), 1.5, color, WIDTH);
            let left = if right { x + 2.0 } else { x - 7.0 };
            canvas.fill(Rect::new(left, y - 5.0, 5.0, 10.0), 0.0, color);
        }
        Icon::Clock => {
            ring(8.0, 0.0, 360.0);
            path(&[(0.0, -4.5), (0.0, 0.5), (3.5, 2.5)]);
        }
        Icon::Battery => {
            canvas.outline(Rect::new(x - 8.0, y - 4.5, 14.0, 9.0), 1.5, color, WIDTH);
            path(&[(8.0, -1.5), (8.0, 1.5)]);
            for offset in [-5.0, -2.0, 1.0] {
                path(&[(offset, -1.5), (offset, 1.5)]);
            }
        }
        Icon::BarShape => {
            canvas.outline(Rect::new(x - 8.0, y - 6.0, 16.0, 12.0), 1.5, color, WIDTH);
            canvas.fill(Rect::new(x - 6.0, y - 4.0, 12.0, 3.0), 0.0, color);
        }
    }
}
