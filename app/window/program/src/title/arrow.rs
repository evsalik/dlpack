//! The round arrow of the title bar. It turns while updates are looked for and is a ring that fills while one
//! is downloaded. The turn is always finished: the desk holds an answer back until the arrow stands as it does
//! at rest, so all of it is counted from the moment the check began.

use dlpack_kit::gpui::{App, Rgba, point, px};
use dlpack_kit::motion::Bez;
use dlpack_kit::{Brush, Key, Kit, stroke, thinned};

/// One turn, ms.
const TURN_MS: f64 = 900.0;
/// How long the arrow takes to become the ring, and the ring to get to a new share, ms.
const MOVE_MS: f64 = 200.0;
/// The part of the circle that the arrow is, and where it begins, degrees past three o'clock.
const ARROW: f32 = 0.82;
const ARROW_FROM: f32 = 25.0;
/// The ring begins at the top.
const RING_FROM: f32 = -90.0;
/// How strong the ring is where it is not full yet.
const FAINT: f32 = 0.3;

/// The drawing is 14 units wide, 15 px of the design, in the middle of a button of 42 x 36.
const UNIT: f32 = 15.0 / 14.0;
const LEFT: f32 = 13.5;
const TOP: f32 = 10.5;
const MIDDLE: f32 = 7.0;
const RADIUS: f32 = 4.6;
const THICK: f32 = 1.2;
const HEAD: [(f32, f32); 3] = [(11.3, 2.1), (11.3, 4.9), (8.5, 4.9)];

/// Since when it turns.
#[derive(Default)]
pub struct Turn(Option<f64>);

impl Turn {
    /// `up` is what the model says about updates now (`TitleView::up`).
    pub fn heard(&mut self, up: &str, now: f64) {
        self.0 = (up == "checking").then(|| self.0.unwrap_or(now));
    }

    /// How far round it is, 0 to 1. None: it stands.
    fn at(&self, now: f64) -> Option<f32> {
        self.0
            .map(|since| ((now - since) / TURN_MS).fract().max(0.0) as f32)
    }

    pub fn turning(&self) -> bool {
        self.0.is_some()
    }
}

/// What is drawn at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// How far all of it is turned, 0 to 1.
    turned: f32,
    /// Where the line begins, degrees past three o'clock, and how much of the circle it is.
    from: f32,
    share: f32,
    /// How far it is a ring, 0 to 1: the arrow's head goes and the rest of the circle comes. The ring is as
    /// light as the arrow is under the pointer.
    pub ring: f32,
}

/// `share`: how full the ring is. The page let all of this move after a key too.
pub fn shape(turn: &Turn, up: &str, share: f64, cx: &App) -> Shape {
    let kit = Kit::of(cx);
    let key = Key::from("title-arrow");
    let down = up == "downloading";
    let (from, share) = if down {
        (RING_FROM, share.clamp(0.0, 1.0) as f32)
    } else {
        (ARROW_FROM, ARROW)
    };
    Shape {
        turned: turn.at(kit.now()).unwrap_or(0.0),
        from: kit.tween(key.part(1), from, MOVE_MS, Bez::SOFT, false),
        share: kit.tween(key.part(2), share, MOVE_MS, Bez::SOFT, false),
        ring: kit.fade(key.part(3), if down { 1.0 } else { 0.0 }),
    }
}

impl Shape {
    /// The points of the line, in units of the drawing, on a circle whose first point is where the line begins.
    fn line(&self) -> Vec<(f32, f32)> {
        // a line of no length still shows its round ends: a dot at the top
        let share = self.share.max(0.0005);
        let steps = (share * 48.0).ceil().max(1.0) as usize;
        let place = |n: usize| {
            let angle = (self.from + 360.0 * (share * n as f32 / steps as f32 + self.turned)).to_radians();
            (MIDDLE + RADIUS * angle.cos(), MIDDLE + RADIUS * angle.sin())
        };
        (0..=steps).map(place).collect()
    }

    fn head(&self) -> Vec<(f32, f32)> {
        let (sin, cos) = (self.turned * std::f32::consts::TAU).sin_cos();
        let place = |(x, y): (f32, f32)| {
            let (x, y) = (x - MIDDLE, y - MIDDLE);
            (MIDDLE + x * cos - y * sin, MIDDLE + x * sin + y * cos)
        };
        HEAD.map(place).to_vec()
    }

    /// Into a button's box. The page put the drawing's own box on whole screen pixels, a half going up.
    pub fn draw(&self, b: &mut Brush, colour: Rgba) {
        let s = b.s * UNIT;
        let (x, y) = (b.whole(b.x + LEFT * b.s), b.whole(b.y + TOP * b.s));
        let mut line = |points: Vec<(f32, f32)>, colour: Rgba| {
            let mut path = stroke(THICK * s);
            for (n, (ux, uy)) in points.into_iter().enumerate() {
                let at = point(px(x + ux * s), px(y + uy * s));
                if n == 0 {
                    path.move_to(at);
                } else {
                    path.line_to(at);
                }
            }
            if let Ok(path) = path.build() {
                b.window.paint_path(path, colour);
            }
        };
        if self.ring > 0.0 {
            let round = Shape { share: 1.0, ..*self };
            line(round.line(), thinned(colour, FAINT * self.ring));
        }
        line(self.line(), colour);
        if self.ring < 1.0 {
            line(self.head(), thinned(colour, 1.0 - self.ring));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REST: Shape = Shape {
        turned: 0.0,
        from: ARROW_FROM,
        share: ARROW,
        ring: 0.0,
    };

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.02 && (a.1 - b.1).abs() < 0.02
    }

    #[test]
    fn it_turns_from_the_moment_a_check_begins_and_stands_with_the_answer() {
        let mut turn = Turn::default();
        turn.heard("", 50.0);
        assert_eq!(turn.at(60.0), None);
        turn.heard("checking", 100.0);
        assert_eq!(turn.at(100.0), Some(0.0));
        // said again while it turns: it goes on
        turn.heard("checking", 300.0);
        assert_eq!(turn.at(325.0), Some(0.25));
        assert_eq!(turn.at(100.0 + 900.0 + 450.0), Some(0.5));
        // the desk lets the answer go when a turn is whole
        assert_eq!(turn.at(1900.0), Some(0.0));
        turn.heard("current", 1900.0);
        assert_eq!(turn.at(1900.0), None);
        turn.heard("checking", 5000.0);
        assert_eq!(turn.at(5000.0), Some(0.0));
    }

    #[test]
    fn it_turns_clockwise_and_its_head_with_it() {
        let quarter = Shape { turned: 0.25, ..REST };
        // three o'clock goes to six o'clock
        let flat = |shape: Shape| Shape { from: 0.0, ..shape }.line()[0];
        assert!(near(flat(REST), (11.6, 7.0)) && near(flat(quarter), (7.0, 11.6)));
        assert!(near(REST.head()[1], (11.3, 4.9)));
        assert!(near(quarter.head()[1], (9.1, 11.3)));
    }

    #[test]
    fn the_ring_fills_from_the_top_clockwise() {
        let ring = |share: f32| {
            let shape = Shape {
                from: RING_FROM,
                share,
                ring: 1.0,
                ..REST
            };
            *shape.line().last().expect("points")
        };
        assert!(near(ring(0.0), (7.0, 2.4)));
        assert!(near(ring(0.25), (11.6, 7.0)));
        assert!(near(ring(0.5), (7.0, 11.6)));
        assert!(near(ring(1.0), (7.0, 2.4)));
    }
}
