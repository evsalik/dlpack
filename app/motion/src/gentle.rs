use crate::Spring;

/// The lines of an unroll start this long after one another, top to bottom, also when shutting.
pub const LINE_AFTER_LINE_MS: f64 = 16.0;
/// How wide the soft edge is under which the content comes out, in px.
pub const SOFT_EDGE: f64 = 14.0;
/// How far below its place the content starts, in px.
pub const RISE: f64 = 6.0;

/// Where a thing of the full height `full` is, `p` of the way open (0 shut, 1 open).
///
/// It is uncovered from its top: what is below moves down by `room`, the content shows from its
/// top down to `edge` and fades out over the last `soft` px before it, it sits `shift` px off its
/// place (negative: higher) and is drawn with `alpha`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reveal {
    /// How much height it takes now.
    pub room: f64,
    /// How far down from its top the content is uncovered.
    pub edge: f64,
    /// How much of that ends in a fade.
    pub soft: f64,
    /// Offset of the content from its final place.
    pub shift: f64,
    /// Opacity of the content.
    pub alpha: f64,
}

/// The one rule by which everything in the window opens and shuts gently: the explanations of
/// "What they do", and every panel that opens under a row.
pub fn reveal(p: f64, full: f64) -> Reveal {
    let p = p.clamp(0.0, 1.0);
    let edge = p * full + p.powi(6) * SOFT_EDGE;
    Reveal {
        room: p * full,
        edge,
        soft: if p >= 1.0 { 0.0 } else { SOFT_EDGE.min(edge) },
        shift: (p - 1.0) * RISE,
        alpha: p,
    }
}

/// One thing that opens and shuts gently, such as the picture of a setting under its row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gentle {
    spring: Spring,
}

impl Gentle {
    /// At rest, open or shut.
    pub fn new(open: bool) -> Self {
        Self {
            spring: Spring::at_rest(if open { 1.0 } else { 0.0 }),
        }
    }

    /// Opens or shuts it from where it is, keeping its speed. `at_once` after a key: no motion.
    pub fn set_open(&mut self, now: f64, open: bool, at_once: bool) {
        let to = if open { 1.0 } else { 0.0 };
        if at_once {
            self.spring.jump(to);
        } else if self.spring.target() != to {
            self.spring.aim(now, 0.0, to);
        }
    }

    /// Shuts it because another one of the same height opens now. Together they keep that height,
    /// so nothing below them moves.
    pub fn make_room(&mut self, now: f64, at_once: bool) {
        if at_once {
            self.spring.jump(0.0);
        } else if self.is_open() {
            self.spring.yield_to_opening(now);
        }
    }

    /// One frame.
    pub fn step(&mut self, now: f64) {
        self.spring.step(now);
    }

    /// Whether it is open or on its way there.
    pub fn is_open(&self) -> bool {
        self.spring.target() >= 0.5
    }

    /// False once it is fully shut and at rest: then nothing of it needs drawing.
    pub fn shows(&self) -> bool {
        self.spring.p() > 0.0 || self.spring.moving()
    }

    pub fn moving(&self) -> bool {
        self.spring.moving()
    }

    /// 0 shut, 1 open.
    pub fn p(&self) -> f64 {
        self.spring.p()
    }

    /// Where a content of the height `full` is now.
    pub fn reveal(&self, full: f64) -> Reveal {
        reveal(self.spring.p(), full)
    }

    /// How fast the room grows, in px per second, for a content of the height `full`.
    pub fn growth(&self, full: f64) -> f64 {
        self.spring.speed() * full
    }
}

/// Several lines that open and shut together, each starting a little after the one above:
/// the explanations under every row of a group.
#[derive(Clone, Debug, PartialEq)]
pub struct Unroll {
    lines: Vec<Spring>,
    open: bool,
}

impl Unroll {
    /// `lines` lines at rest, open or shut.
    pub fn new(lines: usize, open: bool) -> Self {
        Self {
            lines: vec![Spring::at_rest(if open { 1.0 } else { 0.0 }); lines],
            open,
        }
    }

    /// Opens or shuts all lines. `at_once` after a key: no motion.
    pub fn set_open(&mut self, now: f64, open: bool, at_once: bool) {
        self.open = open;
        let to = if open { 1.0 } else { 0.0 };
        for (i, line) in self.lines.iter_mut().enumerate() {
            if at_once {
                line.jump(to);
            } else {
                line.aim(now, LINE_AFTER_LINE_MS * i as f64, to);
            }
        }
    }

    /// Other rows: `lines` lines at rest in the state it is in or was heading for.
    pub fn reset(&mut self, lines: usize) {
        *self = Self::new(lines, self.open);
    }

    /// One frame.
    pub fn step(&mut self, now: f64) {
        for line in &mut self.lines {
            line.step(now);
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn moving(&self) -> bool {
        self.lines.iter().any(Spring::moving)
    }

    /// 0 shut, 1 open, for line `i`. A line that is not there counts as at rest.
    pub fn p(&self, i: usize) -> f64 {
        self.lines
            .get(i)
            .map_or(if self.open { 1.0 } else { 0.0 }, Spring::p)
    }

    /// Where the content of line `i` is, if it is `full` high when open.
    pub fn reveal(&self, i: usize, full: f64) -> Reveal {
        reveal(self.p(i), full)
    }

    /// How much height all lines take now; `rooms[i]` is what line `i` takes when open.
    pub fn room(&self, rooms: &[f64]) -> f64 {
        rooms.iter().enumerate().map(|(i, room)| room * self.p(i)).sum()
    }

    /// How fast that grows, in px per second.
    pub fn growth(&self, rooms: &[f64]) -> f64 {
        rooms
            .iter()
            .zip(&self.lines)
            .map(|(room, line)| room * line.speed())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(u: &mut Unroll, from: f64, until: f64) {
        let mut now = from;
        while now < until - 1e-9 {
            now += 4.0;
            u.step(now);
        }
    }

    // The 1.3.0 page in Chrome, group "More FPS": four rows that each get 18 px taller. The top
    // of the foot line under them, measured frame by frame (4 ms frames), was 388 px when shut.
    #[test]
    fn four_rows_open_as_the_page_did() {
        let rooms = [18.0; 4];
        let mut u = Unroll::new(4, false);
        u.set_open(0.0, true, false);
        let mut now = 0.0;
        for (t, foot) in [
            (40.0, 394.31),
            (80.0, 413.05),
            (120.0, 431.70),
            (160.0, 444.31),
            (200.0, 451.73),
            (240.0, 455.78),
            (320.0, 458.97),
        ] {
            run(&mut u, now, t);
            now = t;
            let got = 388.0 + u.room(&rooms);
            assert!((got - foot).abs() < 0.01, "{t} ms: {got} vs {foot}");
        }
        // the page was done after 448 ms
        run(&mut u, now, 444.0);
        assert!(u.moving());
        run(&mut u, 444.0, 448.0);
        assert!(!u.moving());
        assert_eq!(u.room(&rooms), 72.0);
    }

    // Six lines with 18, 18 and four times 36 px ("Quality of life"); foot at 496 px when shut.
    #[test]
    fn six_lines_of_two_heights_open_as_the_page_did() {
        let rooms = [18.0, 18.0, 36.0, 36.0, 36.0, 36.0];
        let mut u = Unroll::new(6, false);
        u.set_open(0.0, true, false);
        let mut now = 0.0;
        for (t, foot) in [
            (40.0, 502.79),
            (80.0, 532.11),
            (120.0, 580.01),
            (160.0, 619.94),
            (200.0, 645.48),
            (240.0, 660.10),
            (280.0, 667.96),
            (320.0, 672.02),
            (400.0, 675.07),
        ] {
            run(&mut u, now, t);
            now = t;
            let got = 496.0 + u.room(&rooms);
            assert!((got - foot).abs() < 0.01, "{t} ms: {got} vs {foot}");
        }
        run(&mut u, now, 480.0);
        assert!(!u.moving());
    }

    #[test]
    fn shutting_is_quicker_and_also_runs_top_to_bottom() {
        let mut u = Unroll::new(4, true);
        u.set_open(0.0, false, false);
        run(&mut u, 0.0, 40.0);
        assert!(u.p(0) < u.p(1) && u.p(1) < u.p(2) && u.p(2) < u.p(3));
        // the page needed about 336 ms
        run(&mut u, 40.0, 332.0);
        assert!(u.moving());
        run(&mut u, 332.0, 340.0);
        assert!(!u.moving());
        assert_eq!(u.room(&[18.0; 4]), 0.0);
    }

    #[test]
    fn a_key_opens_it_in_one_step_and_other_rows_start_at_rest() {
        let mut u = Unroll::new(3, false);
        u.set_open(0.0, true, true);
        assert!(!u.moving());
        assert_eq!(u.room(&[10.0, 20.0, 30.0]), 60.0);
        u.set_open(0.0, false, false);
        u.reset(5);
        assert_eq!(u.len(), 5);
        assert!(!u.moving() && !u.is_open());
        assert_eq!(u.p(4), 0.0);
        assert_eq!(u.p(9), 0.0);
    }

    #[test]
    fn the_content_comes_out_from_its_top_under_a_soft_edge() {
        let shut = reveal(0.0, 36.0);
        assert_eq!(
            (shut.room, shut.edge, shut.alpha, shut.shift),
            (0.0, 0.0, 0.0, -6.0)
        );
        let half = reveal(0.5, 36.0);
        assert_eq!(half.room, 18.0);
        assert!((half.edge - (18.0 + 14.0 / 64.0)).abs() < 1e-12);
        assert_eq!(half.soft, 14.0);
        assert_eq!(half.shift, -3.0);
        let open = reveal(1.0, 36.0);
        assert_eq!(
            (open.room, open.shift, open.alpha, open.soft),
            (36.0, 0.0, 1.0, 0.0)
        );
        // at the end the edge is past the content, so nothing of it is faded
        assert_eq!(open.edge, 50.0);
        // a first sliver has an edge no wider than itself
        let start = reveal(0.1, 36.0);
        assert!(start.soft <= start.edge);
    }

    // A panel under a row: the same spring as the explanations, never a jump.
    #[test]
    fn a_panel_opens_and_shuts_by_the_same_spring() {
        let full = 299.0;
        let mut g = Gentle::new(false);
        assert!(!g.shows());
        g.set_open(0.0, true, false);
        assert!(g.is_open() && g.shows() && g.moving());
        let mut now = 0.0;
        let mut last = 0.0;
        let mut biggest_step = 0.0f64;
        while g.moving() {
            now += 4.0;
            g.step(now);
            let room = g.reveal(full).room;
            assert!(room >= last, "it never goes back while opening");
            biggest_step = biggest_step.max(room - last);
            last = room;
        }
        assert_eq!(last, full);
        // no frame takes more than a small share of the way: it is never just there
        assert!(biggest_step < full * 0.04, "{biggest_step}");
        assert!((now - 448.0).abs() <= 48.0, "{now}");
        // same numbers as one line of the unroll
        let mut g2 = Gentle::new(false);
        let mut s = Spring::at_rest(0.0);
        g2.set_open(0.0, true, false);
        s.aim(0.0, 0.0, 1.0);
        for i in 1..=30 {
            g2.step(4.0 * i as f64);
            s.step(4.0 * i as f64);
        }
        assert_eq!(g2.p(), s.p());
    }

    // The picture of one row shuts while that of another opens: the window must keep its height.
    #[test]
    fn a_panel_that_makes_room_shuts_as_the_other_opens() {
        let full = 299.0;
        let (mut a, mut b) = (Gentle::new(true), Gentle::new(false));
        a.make_room(0.0, false);
        b.set_open(0.0, true, false);
        assert!(!a.is_open());
        let mut now = 0.0;
        for frame in [4.0, 16.7, 6.1, 60.0].iter().cycle().take(60) {
            now += frame;
            a.step(now);
            b.step(now);
            let sum = a.reveal(full).room + b.reveal(full).room;
            assert!((sum - full).abs() < 1e-9, "{now} ms: {sum}");
        }
        assert!(!a.moving() && !b.moving() && !a.shows());
        // said again, or as plain shutting, it goes on as it was
        let mut c = Gentle::new(true);
        c.make_room(0.0, false);
        c.step(40.0);
        let before = c;
        c.make_room(44.0, false);
        c.set_open(44.0, false, false);
        assert_eq!(c, before);
        // and after a key it is shut at once
        c.make_room(44.0, true);
        assert!(!c.shows());
    }

    #[test]
    fn a_panel_turned_round_goes_on_from_where_it_is() {
        let mut g = Gentle::new(false);
        g.set_open(0.0, true, false);
        for i in 1..=20 {
            g.step(4.0 * i as f64);
        }
        let p = g.p();
        g.set_open(80.0, false, false);
        assert!(!g.is_open());
        g.step(84.0);
        assert!((g.p() - p).abs() < 0.03, "no jump: {} after {p}", g.p());
        // asking for the same again does not start it anew
        let before = g;
        g.set_open(84.0, false, false);
        assert_eq!(g, before);
        for i in 22..=200 {
            g.step(4.0 * i as f64);
        }
        assert!(!g.shows());
        // and after a key there is no motion at all
        g.set_open(900.0, true, true);
        assert_eq!(g.p(), 1.0);
        assert!(!g.moving());
        assert!(g.growth(299.0) == 0.0);
    }
}
