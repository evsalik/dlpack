//! What the kit remembers between two pictures: the clock, every running movement, whether
//! the last input was a key, what the pointer is on.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

use dlpack_motion::{Bez, Elastic, FADE_MS, Gentle, LIGHT_MS, Settle, Tween, Unroll};
use gpui::{
    App, Bounds, ElementId, FocusHandle, Global, Pixels, Point, SharedString, TextRun, Window, black, font,
    px,
};

use crate::scale::{set_zoom, z, zoom};
use crate::text::Type;

/// What a part of the kit is known by between two pictures. Made from the element id a screen
/// gives the part; ids must differ across the whole window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(u64);

impl Key {
    pub fn new(id: &ElementId) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut h);
        let key = Self(h.finish());
        crate::boxes::name_key(key, || id.to_string());
        key
    }

    /// Another key that belongs to this one: the nth choice of a group, the hover of a row.
    pub fn part(self, n: u64) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.0, n).hash(&mut h);
        let key = Self(h.finish());
        crate::boxes::name_key(key, || format!("{}#{n}", crate::boxes::name_of(self)));
        key
    }
}

/// A key of a screen's own, for a movement it asks the kit for itself. Never the key of an
/// element, whatever its id: `Key::from("dim")` and a link with the id `"dim"` do not meet.
impl From<&'static str> for Key {
    fn from(name: &'static str) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        ("a screen's own", name).hash(&mut h);
        Self(h.finish())
    }
}

/// How the kit is set up at the start of the program.
#[derive(Clone, Copy, Debug)]
pub struct KitOptions {
    /// Draws everything by this factor, beside the display's own scaling (`--scale`).
    pub zoom: f32,
    /// The clock stands still and only [`Kit::advance`] moves it: for pictures of a moment.
    pub stopped_clock: bool,
}

impl Default for KitOptions {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            stopped_clock: false,
        }
    }
}

/// A parked pointer may move by so many px without pointing at anything: a hand that rests on the mouse.
const TREMBLE: f32 = 4.0;

/// What the pointer does to a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum By {
    Over,
    Down,
}

enum Clock {
    Running(Instant),
    Stopped(f64),
}

struct State {
    clock: Clock,
    /// The last input was a key: changes then happen at once.
    keys: bool,
    /// The player walks through the window by keys: the focus ring shows.
    walk: bool,
    /// When the player last did something; a movement that follows starts then, not a picture later.
    acted_at: f64,
    /// The moment the last picture shows.
    drawn_at: f64,
    tweens: HashMap<Key, Tween>,
    strips: HashMap<Key, Elastic>,
    gentles: HashMap<Key, Gentle>,
    unrolls: HashMap<Key, Unroll>,
    settles: HashMap<Key, Settle>,
    /// What is drawn now is not to be walked to by Tab.
    still: bool,
    /// What last changed for a key, and when.
    changes: HashMap<Key, (u64, Option<f64>)>,
    /// For what plays once each time it comes: which time this is, and when it began. Kept while it is not drawn,
    /// or it would play again on coming back.
    turns: HashMap<Key, (u64, f64)>,
    /// The movements that were asked for since the last [`Kit::frame`].
    asked: HashSet<Key>,
    /// The last place something had before it went, for as long as it fades.
    places: HashMap<Key, f32>,
    /// Something that goes round and round was drawn since the last [`Kit::frame`].
    turning: bool,
    /// The slider whose knob is held.
    drag: Option<Drag>,
    /// The slider whose knob was just let go from where the pointer had pulled it, until it is drawn.
    let_go: Option<Key>,
    flags: HashSet<(Key, By)>,
    /// The parts that were drawn since the last [`Kit::frame`] and answer the pointer.
    drawn: HashSet<Key>,
    hint: Option<(Key, SharedString)>,
    /// Where the pointer stands while it points at nothing: see [`Kit::park`].
    parked: Option<Point<Pixels>>,
    widths: HashMap<(SharedString, &'static str, u32), f32>,
    wraps: HashMap<(SharedString, &'static str, u32, u32), Rc<[SharedString]>>,
    focus: HashMap<Key, FocusHandle>,
    /// Text on its way into a box that has just been given the keyboard.
    seed: Option<(Key, SharedString)>,
    root_focus: Option<FocusHandle>,
    rings: Rings,
    /// The text of the picture being drawn, noted for the screen walk (`boxes.rs`).
    texts: Vec<crate::TextBox>,
    /// The parts of that picture that answer the pointer, and the stop that has the focus.
    spots: Vec<crate::Spot>,
    focused: Option<Key>,
    walked: Walked,
}

/// Where the focus ring is, for who scrolls: see [`Kit::ring_drawn`].
#[derive(Default)]
struct Rings {
    /// The stop that shows the ring in the picture being made.
    stop: Option<Key>,
    /// The picture being made is at a part whose rings are watched.
    watched: bool,
    /// The ring of the picture being made, and that of the one before.
    now: Option<(Key, Bounds<Pixels>)>,
    last: Option<(Key, Bounds<Pixels>)>,
}

/// The stops of the window in their order, so that Tab goes on where the keyboard was, also when what it
/// was on has gone: a link that was pressed and is not there any more.
#[derive(Default)]
struct Walked {
    /// The stops of the picture being made, or of the last one while no picture is made.
    now: Vec<Key>,
    /// The last stop that had the focus.
    stood: Option<Key>,
    /// The stops of the last picture that had `stood`.
    then: Vec<Key>,
}

impl Walked {
    fn next_picture(&mut self) {
        let drawn = std::mem::take(&mut self.now);
        if self.stood.is_some_and(|stood| drawn.contains(&stood)) {
            self.then = drawn;
        }
    }

    /// From which stop Tab goes on (`back`: Shift+Tab) when none has the focus: the one the keyboard was on,
    /// or its nearest neighbour on the side the walk comes from that is still there.
    fn from(&self, back: bool) -> Option<Key> {
        let there = |key: &&Key| self.now.contains(key);
        let stood = self.stood?;
        if there(&&stood) {
            return Some(stood);
        }
        let at = self.then.iter().position(|key| *key == stood)?;
        let (before, after) = (&self.then[..at], &self.then[at..]);
        if back {
            after.iter().find(there).copied()
        } else {
            before.iter().rev().find(there).copied()
        }
    }
}

impl State {
    fn new(clock: Clock) -> Self {
        Self {
            clock,
            texts: Vec::new(),
            spots: Vec::new(),
            focused: None,
            keys: false,
            walk: false,
            acted_at: -1000.0,
            drawn_at: 0.0,
            tweens: HashMap::new(),
            strips: HashMap::new(),
            gentles: HashMap::new(),
            unrolls: HashMap::new(),
            settles: HashMap::new(),
            still: false,
            changes: HashMap::new(),
            turns: HashMap::new(),
            asked: HashSet::new(),
            places: HashMap::new(),
            turning: false,
            drag: None,
            let_go: None,
            flags: HashSet::new(),
            drawn: HashSet::new(),
            hint: None,
            parked: None,
            widths: HashMap::new(),
            wraps: HashMap::new(),
            focus: HashMap::new(),
            seed: None,
            root_focus: None,
            rings: Rings::default(),
            walked: Walked::default(),
        }
    }

    fn now(&self) -> f64 {
        match self.clock {
            Clock::Running(t0) => t0.elapsed().as_secs_f64() * 1000.0,
            Clock::Stopped(t) => t,
        }
    }

    /// When a movement that is noticed now began: at the player's last input if that was a
    /// moment ago, so that it does not start one picture late.
    fn start(&self, now: f64) -> f64 {
        if now - self.acted_at <= 100.0 {
            self.acted_at.min(now)
        } else {
            now
        }
    }

    fn step(&mut self, now: f64) {
        for g in self.gentles.values_mut() {
            g.step(now);
        }
        for u in self.unrolls.values_mut() {
            u.step(now);
        }
        for s in self.settles.values_mut() {
            s.step(now);
        }
    }

    /// Forgets the parts that were not in the last picture. A part that is not drawn any more
    /// never hears that the pointer has left it: it is not pointed at, and what the foot line
    /// said about it goes with it.
    fn forget_gone(&mut self) {
        // seen again, a part is in its place at once, as everything is when a panel opens
        self.turning = false;
        let asked = std::mem::take(&mut self.asked);
        self.tweens.retain(|key, _| asked.contains(key));
        self.strips.retain(|key, _| asked.contains(key));
        self.gentles.retain(|key, _| asked.contains(key));
        self.unrolls.retain(|key, _| asked.contains(key));
        self.settles.retain(|key, _| asked.contains(key));
        self.changes.retain(|key, _| asked.contains(key));
        self.places.retain(|key, _| asked.contains(key));

        self.forget_hint();
        let drawn = std::mem::take(&mut self.drawn);
        self.flags.retain(|(key, _)| drawn.contains(key));
    }

    /// The foot line stops speaking of a part that the last picture did not draw: with the pointer on it
    /// or not, as when the pointer left it for the line of another part. True if it did.
    fn forget_hint(&mut self) -> bool {
        let gone = self
            .hint
            .as_ref()
            .is_some_and(|(key, _)| !self.drawn.contains(key));
        if gone {
            self.hint = None;
        }
        gone
    }

    fn rolling(&self) -> bool {
        self.gentles.values().any(Gentle::moving) || self.unrolls.values().any(Unroll::moving)
    }

    fn moving(&self, now: f64) -> bool {
        self.rolling()
            || self.settles.values().any(Settle::moving)
            || self.turning
            || self.tweens.values().any(|t| t.moving(now))
            || self.strips.values().any(|e| e.moving(now))
            || self
                .changes
                .values()
                .any(|(_, at)| at.is_some_and(|at| now - at < 400.0))
    }
}

/// A knob that is held.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Drag {
    key: Key,
    /// Over how many steps it has been dragged so far.
    pub(crate) steps: u32,
    /// Where the pointer pressed, and how far to the right of the knob's middle that was.
    pub(crate) pressed_at: f32,
    pub(crate) grab: f32,
    /// Where the pointer has pulled the knob's middle to. None while the pointer has not moved.
    pub(crate) knob: Option<f32>,
}

/// The kit's memory. One for the program; every part finds it by itself.
///
/// A screen needs it for three things: [`Kit::frame`] first in its `render`, the clock and the
/// keys flag for movements of its own, and measuring text.
#[derive(Clone)]
pub struct Kit(Rc<RefCell<State>>);

impl Global for Kit {}

impl Kit {
    /// Once, before the first window: loads the fonts and sets the kit up.
    pub fn install(cx: &mut App, options: KitOptions) -> gpui::Result<()> {
        crate::text::add_fonts(cx)?;
        set_zoom(options.zoom);
        let clock = if options.stopped_clock {
            Clock::Stopped(0.0)
        } else {
            Clock::Running(Instant::now())
        };
        cx.set_global(Kit(Rc::new(RefCell::new(State::new(clock)))));
        Ok(())
    }

    /// The kit of this program. Panics before [`Kit::install`].
    pub fn of(cx: &App) -> Kit {
        cx.global::<Kit>().clone()
    }

    // ---- the clock ----

    /// Milliseconds on the kit's clock.
    pub fn now(&self) -> f64 {
        self.0.borrow().now()
    }

    /// First thing in the root view's `render`: moves the springs on and asks for the next
    /// picture while anything moves. Without it nothing animates. What was not drawn since the
    /// last call is forgotten, so every part on the screen has to be drawn each time: no part of
    /// the window may be a cached view.
    pub fn frame(&self, window: &mut Window) {
        crate::scale::set_screen(window.scale_factor());
        let mut s = self.0.borrow_mut();
        let now = s.now();
        if matches!(s.clock, Clock::Running(_)) {
            s.step(now);
        }
        s.forget_gone();
        s.drawn_at = now;
        s.walked.next_picture();
        s.texts.clear();
        s.spots.clear();
        s.focused = None;
        s.rings = Rings {
            last: s.rings.now.take(),
            ..Rings::default()
        };
        // Most movements only begin while this picture is drawn, after this call: so whether
        // another picture is needed is asked once it is there.
        let kit = self.clone();
        window.on_next_frame(move |window, _| {
            let unfinished = {
                let mut s = kit.0.borrow_mut();
                let unsaid = s.forget_hint();
                unsaid || s.moving(s.drawn_at)
            };
            if unfinished {
                window.refresh();
            }
        });
    }

    /// Whether the clock stands, for pictures of one moment.
    pub fn stopped(&self) -> bool {
        matches!(self.0.borrow().clock, Clock::Stopped(_))
    }

    /// Moves a stopped clock on by `ms`, in the 4 ms frames the 1.3.x page was measured with.
    /// Does nothing on a running clock.
    pub fn advance(&self, ms: f64) {
        let mut s = self.0.borrow_mut();
        let Clock::Stopped(mut t) = s.clock else { return };
        let mut left = ms;
        while left > 1e-9 {
            let d = left.min(4.0);
            left -= d;
            t += d;
            s.clock = Clock::Stopped(t);
            s.step(t);
        }
    }

    /// Stops a running clock where it stands, for pictures of one moment: from here on only
    /// [`Kit::advance`] moves it.
    pub fn stop(&self) {
        let mut s = self.0.borrow_mut();
        let now = s.now();
        s.clock = Clock::Stopped(now);
    }

    /// Lets a stopped clock run on from where it stands.
    pub fn run(&self) {
        let mut s = self.0.borrow_mut();
        let Clock::Stopped(t) = s.clock else { return };
        let began = Instant::now().checked_sub(Duration::from_secs_f64(t.max(0.0) / 1000.0));
        s.clock = Clock::Running(began.unwrap_or_else(Instant::now));
    }

    /// Whether anything of the kit is moving.
    pub fn moving(&self) -> bool {
        let s = self.0.borrow();
        s.moving(s.now())
    }

    /// Whether something is opening or shutting. The light on rows is off meanwhile.
    pub fn rolling(&self) -> bool {
        self.0.borrow().rolling()
    }

    // ---- a height that glides ----

    /// How much to add to the true height that goes by this key, so that what is shown glides after a jump.
    /// Ask at every picture, also when there was none.
    pub fn settle(&self, key: Key) -> f32 {
        let mut s = self.0.borrow_mut();
        s.asked.insert(key);
        s.settles.get(&key).map_or(0.0, |settle| settle.off() as f32)
    }

    /// The true height jumped: `by` is the old one minus the new one.
    pub fn settle_jump(&self, key: Key, by: f32) {
        let mut s = self.0.borrow_mut();
        let now = s.now();
        s.settles.entry(key).or_default().jump(now, f64::from(by));
    }

    /// The height is the true one at once.
    pub fn settle_stop(&self, key: Key) {
        self.0.borrow_mut().settles.remove(&key);
    }

    /// While `on`, the Tab key has no stop in what is drawn. For [`crate::Unheard`].
    pub(crate) fn still(&self, on: bool) {
        self.0.borrow_mut().still = on;
    }

    pub(crate) fn is_still(&self) -> bool {
        self.0.borrow().still
    }

    // ---- keys and pointer ----

    /// True after a key and until the next press of a pointer: changes then happen at once,
    /// without motion.
    pub fn keys(&self) -> bool {
        self.0.borrow().keys
    }

    /// True while the player walks through the window by Tab or the arrow keys: only then the
    /// focus ring shows.
    pub fn walking(&self) -> bool {
        self.0.borrow().walk
    }

    /// A key went down. True if that changed [`Kit::keys`] or [`Kit::walking`].
    pub fn key_down(&self, key: &str) -> bool {
        let mut s = self.0.borrow_mut();
        let walks = matches!(
            key,
            "tab" | "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
        );
        let changed = !s.keys || (walks && !s.walk);
        s.keys = true;
        s.walk |= walks;
        s.acted_at = s.now();
        changed
    }

    /// A pointer was pressed. True if that changed [`Kit::keys`], [`Kit::walking`] or what is pointed at.
    pub fn pointer_down(&self) -> bool {
        let mut s = self.0.borrow_mut();
        let changed = s.keys || s.walk || s.parked.is_some();
        s.keys = false;
        s.walk = false;
        s.parked = None;
        s.acted_at = s.now();
        changed
    }

    // ---- movements, said as "this is where it should be now" ----

    /// A number that follows `to` with the fade every colour and opacity has (150 ms). Seen
    /// for the first time it is there at once: a panel opens with everything in place.
    pub fn fade(&self, key: Key, to: f32) -> f32 {
        self.tween(key, to, FADE_MS, Bez::EASE, false)
    }

    /// The light of what the pointer is on: it comes faster than it goes (80 and 150 ms), 0 to 1.
    pub fn light(&self, key: Key, on: bool) -> f32 {
        let ms = if on { LIGHT_MS } else { FADE_MS };
        self.tween(key, f32::from(u8::from(on)), ms, Bez::EASE, false)
    }

    /// [`Kit::fade`] for what changes at once after a key: a switch's track, a dot, a choice.
    pub fn fade_keys(&self, key: Key, to: f32) -> f32 {
        let keys = self.keys();
        self.tween(key, to, FADE_MS, Bez::EASE, keys)
    }

    /// A number that follows `to` in `ms` along `bez`, by the rules of a CSS transition.
    pub fn tween(&self, key: Key, to: f32, ms: f64, bez: Bez, at_once: bool) -> f32 {
        let mut s = self.0.borrow_mut();
        let now = s.now();
        let start = s.start(now);
        s.asked.insert(key);
        let t = s.tweens.entry(key).or_insert_with(|| Tween::at_rest(to as f64));
        t.go_or_set(start, to as f64, ms, bez, at_once);
        t.value(now) as f32
    }

    /// Where the movement of this key is now, without a word about where it should be.
    #[cfg(test)]
    pub(crate) fn peek(&self, key: Key) -> Option<f32> {
        let s = self.0.borrow();
        let now = s.now();
        s.tweens.get(&key).map(|t| t.value(now) as f32)
    }

    /// A strip from `left` to `right` that follows elastically: a plate, a line under a tab.
    /// At once after a key. Returns where its edges are now.
    pub fn strip(&self, key: Key, left: f32, right: f32) -> (f32, f32) {
        self.with_strip(key, (left, right), false, |e, start, at_once| {
            e.travel_or_set(start, left as f64, right as f64, at_once);
        })
    }

    pub(crate) fn with_strip(
        &self,
        key: Key,
        first: (f32, f32),
        always_full_give: bool,
        f: impl FnOnce(&mut Elastic, f64, bool),
    ) -> (f32, f32) {
        let mut s = self.0.borrow_mut();
        let now = s.now();
        let start = s.start(now);
        let keys = s.keys;
        s.asked.insert(key);
        let e = s
            .strips
            .entry(key)
            .or_insert_with(|| Elastic::placed(first.0 as f64, first.1 as f64, always_full_give));
        f(e, start, keys);
        let (l, r) = e.at(now);
        (l as f32, r as f32)
    }

    /// One thing that opens and shuts gently, as it stands now. At once after a key.
    pub fn gentle(&self, key: Key, open: bool) -> Gentle {
        let mut s = self.0.borrow_mut();
        let now = s.now();
        let start = s.start(now);
        let keys = s.keys;
        s.asked.insert(key);
        let g = s.gentles.entry(key).or_insert_with(|| Gentle::new(open));
        g.set_open(start, open, keys);
        *g
    }

    /// Shuts what is known by `key` because another one of the same height opens in this very
    /// picture: together they keep that height. Say it before [`Kit::gentle`] or a
    /// [`crate::GentlePanel`] hears that it is shut.
    pub fn make_room(&self, key: Key) {
        let mut s = self.0.borrow_mut();
        let start = s.start(s.now());
        let keys = s.keys;
        if let Some(g) = s.gentles.get_mut(&key) {
            g.make_room(start, keys);
        }
    }

    /// `lines` lines that open and shut together, one after another, as they stand now.
    /// Another number of lines means other rows: those are at rest.
    pub fn unroll(&self, key: Key, open: bool, lines: usize) -> Unroll {
        let mut s = self.0.borrow_mut();
        let now = s.now();
        let start = s.start(now);
        let keys = s.keys;
        s.asked.insert(key);
        let u = s.unrolls.entry(key).or_insert_with(|| Unroll::new(lines, open));
        if u.len() != lines {
            *u = Unroll::new(lines, open);
        } else if u.is_open() != open {
            u.set_open(start, open, keys);
        }
        u.clone()
    }

    /// Milliseconds since `what` last changed for this key: for rows and words that come in
    /// with `dlpack_motion::arrived`. `None` while nothing has changed since it was first
    /// seen, and after a key: then it is simply there.
    pub fn since_change(&self, key: Key, what: u64) -> Option<f64> {
        let mut s = self.0.borrow_mut();
        let now = s.now();
        let start = s.start(now);
        let keys = s.keys;
        s.asked.insert(key);
        let e = s.changes.entry(key).or_insert((what, None));
        if e.0 != what {
            *e = (what, if keys { None } else { Some(start) });
        }
        e.1.map(|at| now - at)
    }

    /// How far something that never stops is on its way round, 0 to 1, when one round takes `ms`.
    /// The window is drawn all the time while this is asked: only for what shows work going on.
    pub fn turn(&self, ms: f64) -> f32 {
        let mut s = self.0.borrow_mut();
        s.turning = true;
        ((s.now() / ms).fract()) as f32
    }

    /// `place` while there is one, then the last one there was: what goes fades where it stood.
    pub(crate) fn last_place(&self, key: Key, place: Option<f32>) -> Option<f32> {
        let mut s = self.0.borrow_mut();
        s.asked.insert(key);
        if let Some(place) = place {
            s.places.insert(key, place);
        }
        s.places.get(&key).copied()
    }

    /// Milliseconds since this key was first asked for with this `turn`, for something that plays once each time it
    /// comes, whatever was pressed before: a figure that counts up at the end of an install. `None` for 0: it has
    /// not come yet.
    pub fn since_turn(&self, key: Key, turn: u64) -> Option<f64> {
        if turn == 0 {
            return None;
        }
        let mut s = self.0.borrow_mut();
        let now = s.now();
        let e = s.turns.entry(key).or_insert((turn, now));
        if e.0 != turn {
            *e = (turn, now);
        }
        Some(now - e.1)
    }

    // ---- pointer on things ----

    /// Over how many steps the knob known by `key` has been dragged. None while it is not held.
    pub(crate) fn drag(&self, key: Key) -> Option<u32> {
        self.held(key).map(|drag| drag.steps)
    }

    /// The hold on the knob known by `key`.
    pub(crate) fn held(&self, key: Key) -> Option<Drag> {
        self.0.borrow().drag.filter(|drag| drag.key == key)
    }

    pub(crate) fn start_drag(&self, key: Key) {
        let mut s = self.0.borrow_mut();
        s.let_go = None;
        s.drag = Some(Drag {
            key,
            steps: 0,
            grab: 0.0,
            pressed_at: 0.0,
            knob: None,
        });
    }

    /// Where the pointer pressed, and how far from the knob's middle: the knob is held there.
    pub(crate) fn grab(&self, key: Key, pressed_at: f32, grab: f32) {
        self.change_drag(key, |drag| (drag.pressed_at, drag.grab) = (pressed_at, grab));
    }

    /// The pointer pulled the knob's middle to `x`.
    pub(crate) fn pull(&self, key: Key, x: f32) {
        self.change_drag(key, |drag| drag.knob = Some(x));
    }

    pub(crate) fn step_drag(&self, key: Key) {
        {
            let mut s = self.0.borrow_mut();
            s.acted_at = s.now();
        }
        self.change_drag(key, |drag| drag.steps += 1);
    }

    fn change_drag(&self, key: Key, change: impl FnOnce(&mut Drag)) {
        let mut s = self.0.borrow_mut();
        if let Some(drag) = s.drag.as_mut().filter(|drag| drag.key == key) {
            change(drag);
        }
    }

    pub(crate) fn end_drag(&self, key: Key) {
        let mut s = self.0.borrow_mut();
        s.acted_at = s.now();
        if let Some(drag) = s.drag.take_if(|drag| drag.key == key)
            && drag.knob.is_some()
        {
            s.let_go = Some(key);
        }
    }

    /// Whether this knob was let go after a pull. True once: the movement to its place begins then.
    pub(crate) fn just_let_go(&self, key: Key) -> bool {
        self.0.borrow_mut().let_go.take_if(|k| *k == key).is_some()
    }

    /// Something else was put under the pointer, and the player has not moved it there: until it moves or is
    /// pressed, it points at nothing.
    pub fn park(&self, window: &Window) {
        self.0.borrow_mut().parked = Some(window.mouse_position());
    }

    /// The pointer is here now. True if it was parked and points at things again.
    pub(crate) fn pointer_at(&self, at: Point<Pixels>) -> bool {
        let mut s = self.0.borrow_mut();
        let moved = s.parked.is_some_and(|from| {
            let by = at - from;
            by.x.abs().max(by.y.abs()) > px(TREMBLE)
        });
        if moved {
            s.parked = None;
            s.acted_at = s.now();
        }
        moved
    }

    /// Whether the pointer is on the thing that [`crate::Touch::touch`] watches under this key.
    pub fn hovered(&self, key: Key) -> bool {
        let s = self.0.borrow();
        s.parked.is_none() && s.flags.contains(&(key, By::Over))
    }

    /// Whether the pointer is held down on it.
    pub fn pressed(&self, key: Key) -> bool {
        self.0.borrow().flags.contains(&(key, By::Down))
    }

    pub(crate) fn set_hovered(&self, key: Key, on: bool) -> bool {
        self.set_flag(key, By::Over, on)
    }

    pub(crate) fn set_pressed(&self, key: Key, on: bool) -> bool {
        self.set_flag(key, By::Down, on)
    }

    /// True if that changed anything.
    fn set_flag(&self, key: Key, by: By, on: bool) -> bool {
        let mut s = self.0.borrow_mut();
        s.acted_at = s.now();
        if on {
            s.flags.insert((key, by))
        } else {
            s.flags.remove(&(key, by))
        }
    }

    /// A part that answers the pointer is drawn. If the foot line speaks about it, it says
    /// `hint` from now on: the words of a row change while the pointer stays on it.
    pub(crate) fn draws(&self, key: Key, hint: Option<&SharedString>) {
        let mut s = self.0.borrow_mut();
        s.drawn.insert(key);
        if let Some(text) = hint
            && let Some((k, said)) = &mut s.hint
            && *k == key
            && said != text
        {
            *said = text.clone();
        }
    }

    /// What the foot line says about the thing the pointer or the focus is on.
    pub fn hint(&self) -> Option<SharedString> {
        let s = self.0.borrow();
        let (key, text) = s.hint.as_ref()?;
        // what lies under a parked pointer says nothing, what has the focus does
        let silent = s.parked.is_some() && s.flags.contains(&(*key, By::Over));
        (!silent).then(|| text.clone())
    }

    /// Says it. It stays until [`Kit::clear_hint`], as the page kept it while the pointer was
    /// between two rows.
    pub fn set_hint(&self, key: Key, text: SharedString) {
        self.0.borrow_mut().hint = Some((key, text));
    }

    /// Says it from inside a `render`, for the thing that has the focus. The foot line may
    /// have been built already, so the window is drawn once more if this is news.
    pub fn set_hint_now(&self, key: Key, text: &SharedString, window: &mut Window) {
        let mut s = self.0.borrow_mut();
        // whoever says it here is being drawn
        s.drawn.insert(key);
        if s.hint.as_ref().is_some_and(|(k, t)| *k == key && t == text) {
            return;
        }
        s.hint = Some((key, text.clone()));
        window.request_animation_frame();
    }

    /// The pointer left the rows.
    pub fn clear_hint(&self) {
        self.0.borrow_mut().hint = None;
    }

    // ---- text ----

    /// The width of one line of text in px of the design.
    pub fn width(&self, window: &Window, text: &str, ty: Type) -> f32 {
        let key = (SharedString::from(text.to_string()), ty.family, ty.size.to_bits());
        if let Some(w) = self.0.borrow().widths.get(&key) {
            return *w;
        }
        let mut f = font(ty.family);
        if ty.even_figures {
            f.features = crate::text::even_figures();
        }
        let run = TextRun {
            len: text.len(),
            font: f,
            color: black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(key.0.clone(), z(ty.size), &[run], None);
        let w = f32::from(line.width()) / zoom();
        self.0.borrow_mut().widths.insert(key, w);
        w
    }

    /// The text broken into lines no wider than `width` px of the design, the way the 1.3.x
    /// page broke its explanations: as many words on a line as fit, but a last line never
    /// holds one word alone if the line above can spare one.
    pub fn wrap(&self, window: &Window, text: &str, ty: Type, width: f32) -> Rc<[SharedString]> {
        let key = (
            SharedString::from(text.to_string()),
            ty.family,
            ty.size.to_bits(),
            width.to_bits(),
        );
        if let Some(lines) = self.0.borrow().wraps.get(&key) {
            return lines.clone();
        }
        let lines: Rc<[SharedString]> = wrap_words(text, width, |s| self.width(window, s, ty))
            .into_iter()
            .map(SharedString::from)
            .collect();
        self.0.borrow_mut().wraps.insert(key, lines.clone());
        lines
    }

    // ---- focus ----

    pub(crate) fn seed(&self, key: Key, text: SharedString) {
        self.0.borrow_mut().seed = Some((key, text));
    }

    pub(crate) fn take_seed(&self, key: Key) -> Option<SharedString> {
        let mut s = self.0.borrow_mut();
        match &s.seed {
            Some((k, _)) if *k == key => s.seed.take().map(|(_, text)| text),
            _ => None,
        }
    }

    /// The focus handle of a part: a stop for the Tab key.
    pub fn focus_handle(&self, key: Key, cx: &mut App) -> FocusHandle {
        let mut s = self.0.borrow_mut();
        let still = s.still;
        s.focus
            .entry(key)
            .or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true))
            .clone()
            .tab_stop(!still)
    }

    /// The stop `key` is in this picture, `focused` or not. Every part that is a stop says so, in the order
    /// of the window.
    pub(crate) fn stop_drawn(&self, key: Key, focused: bool) {
        let mut s = self.0.borrow_mut();
        s.walked.now.push(key);
        if focused {
            s.walked.stood = Some(key);
            s.focused = Some(key);
        }
    }

    /// The stop Tab goes on from when nothing has the focus.
    pub(crate) fn walk_from(&self, back: bool, cx: &mut App) -> Option<FocusHandle> {
        let from = self.0.borrow().walked.from(back)?;
        Some(self.focus_handle(from, cx))
    }

    /// Where the last picture had the focus ring, if it was inside [`crate::rings_watched`]: the
    /// stop it belongs to and the ring's box in the window. For a part that scrolls and wants what
    /// has the focus in view. The first picture with the ring at another stop asks for one more.
    pub fn ring_drawn(&self) -> Option<(Key, Bounds<Pixels>)> {
        self.0.borrow().rings.last
    }

    pub(crate) fn note_text(&self, text: crate::TextBox) {
        self.0.borrow_mut().texts.push(text);
    }

    /// The text of the last picture, if it is watched ([`crate::watch_text`]).
    pub fn text_boxes(&self) -> Vec<crate::TextBox> {
        self.0.borrow().texts.clone()
    }

    pub(crate) fn note_spot(&self, spot: crate::Spot) {
        self.0.borrow_mut().spots.push(spot);
    }

    /// The parts of the last picture that answer the pointer, if they are watched ([`crate::watch_text`]).
    pub fn spots(&self) -> Vec<crate::Spot> {
        self.0.borrow().spots.clone()
    }

    /// The ids of the Tab stops of the last picture in their order, and of the one that has the focus. Also only
    /// while they are watched.
    pub fn stops(&self) -> (Vec<String>, Option<String>) {
        let s = self.0.borrow();
        let stops = s.walked.now.iter().map(|key| crate::boxes::name_of(*key));
        (stops.collect(), s.focused.map(crate::boxes::name_of))
    }

    /// The stop `key` shows the ring in this picture.
    pub(crate) fn ring_stop(&self, key: Key) {
        self.0.borrow_mut().rings.stop = Some(key);
    }

    pub(crate) fn rings_watched(&self, watched: bool) {
        self.0.borrow_mut().rings.watched = watched;
    }

    /// A ring was laid out at `bounds`. True when a watched ring is at another stop than in the
    /// last picture.
    pub(crate) fn ring_at(&self, bounds: Bounds<Pixels>) -> bool {
        let mut s = self.0.borrow_mut();
        let (true, Some(stop)) = (s.rings.watched, s.rings.stop) else {
            return false;
        };
        s.rings.now = Some((stop, bounds));
        s.rings.last.map(|(last, _)| last) != Some(stop)
    }

    pub(crate) fn root_focus(&self, cx: &mut App) -> FocusHandle {
        let mut s = self.0.borrow_mut();
        s.root_focus.get_or_insert_with(|| cx.focus_handle()).clone()
    }
}

/// Breaks `text` into lines, see [`Kit::wrap`]. `width_of` measures one line.
pub fn wrap_words(text: &str, width: f32, width_of: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines: Vec<Vec<&str>> = Vec::new();
    for para in text.split('\n') {
        let mut line: Vec<&str> = Vec::new();
        for mut word in para.split_whitespace() {
            // a word wider than the line goes on in the next one, or it would run out of the window
            while width_of(word) > width {
                let first = word.chars().next().map_or(0, char::len_utf8);
                let ends = word.char_indices().map(|(end, _)| end).skip(1);
                let end = ends
                    .take_while(|end| width_of(&word[..*end]) <= width)
                    .last()
                    .unwrap_or(first);
                if end == word.len() {
                    break;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                lines.push(vec![&word[..end]]);
                word = &word[end..];
            }
            if !line.is_empty() {
                let mut tried = line.join(" ");
                tried.push(' ');
                tried.push_str(word);
                if width_of(&tried) > width {
                    lines.push(std::mem::take(&mut line));
                }
            }
            line.push(word);
        }
        let n = lines.len();
        if line.len() == 1 && n > 0 && lines[n - 1].len() > 2 {
            // one word alone on the last line: the line above gives it company
            let company = lines[n - 1].pop().expect("more than two words");
            if width_of(&format!("{company} {}", line[0])) <= width {
                line.insert(0, company);
            } else {
                lines[n - 1].push(company);
            }
        }
        lines.push(line);
    }
    lines.into_iter().map(|l| l.join(" ")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_wider_than_the_line_goes_on_in_the_next() {
        let width = |words: &str| words.chars().count() as f32;
        let wrap = |text: &str| wrap_words(text, 10.0, width);
        assert_eq!(
            wrap(&format!("{}. Stays as it is.", "W".repeat(24))),
            ["WWWWWWWWWW", "WWWWWWWWWW", "WWWW.", "Stays as", "it is."]
        );
        // what stands before it keeps its own line, and nothing of the word is lost
        assert_eq!(wrap("my Жжжжжжжжжжжж"), ["my", "Жжжжжжжжжж", "жж"]);
        // a word as wide as the line, and a line too narrow for one letter
        assert_eq!(wrap("WWWWWWWWWW"), ["WWWWWWWWWW"]);
        assert_eq!(wrap_words("ab", 0.5, width), ["a", "b"]);
    }

    #[test]
    fn a_walk_goes_on_beside_what_has_gone() {
        let key = |n| Key::from("stop").part(n);
        let keys = |l: &[u64]| l.iter().map(|n| key(*n)).collect::<Vec<_>>();
        let mut w = Walked {
            now: keys(&[1, 2, 3, 4]),
            stood: Some(key(3)),
            then: Vec::new(),
        };
        // it is still there and only has the focus no more: a box that Enter was pressed in
        assert_eq!((w.from(false), w.from(true)), (Some(key(3)), Some(key(3))));
        w.next_picture();
        // others stand in its place: Tab comes to the first of them, Shift+Tab to the one before it
        w.now = keys(&[1, 2, 7, 8, 4]);
        assert_eq!((w.from(false), w.from(true)), (Some(key(2)), Some(key(4))));
        // and pictures later still
        w.next_picture();
        w.now = keys(&[1, 7]);
        assert_eq!((w.from(false), w.from(true)), (Some(key(1)), None));
        assert_eq!(Walked::default().from(false), None);
    }

    #[test]
    fn the_clock_stops_where_it_stands_and_runs_on_from_there() {
        let kit = Kit(Rc::new(RefCell::new(State::new(Clock::Running(Instant::now())))));
        // a running clock is not moved by hand
        kit.advance(5000.0);
        assert!(!kit.stopped() && kit.now() < 4000.0);
        kit.stop();
        let stood = kit.now();
        assert!(kit.stopped());
        std::thread::sleep(Duration::from_millis(15));
        assert_eq!(kit.now(), stood);
        kit.advance(120.0);
        // it moves in steps of 4 ms, whose sum is off by a last digit now and then
        let moved = kit.now();
        assert!((moved - stood - 120.0).abs() < 1e-6, "{moved} after {stood}");
        kit.run();
        assert!(!kit.stopped());
        let now = kit.now();
        assert!(now >= moved && now < stood + 4000.0, "{now} after {stood}");
        // running already: nothing happens
        kit.run();
        assert!(kit.now() >= now);
    }

    /// The pointer has left the row before another part takes its place, so nothing says that the row is gone.
    #[test]
    fn a_hint_goes_with_its_part_also_when_the_pointer_left_it_before() {
        let kit = Kit(Rc::new(RefCell::new(State::new(Clock::Stopped(0.0)))));
        let row = Key::from("preset");
        let picture = |drawn: bool| {
            kit.0.borrow_mut().forget_gone();
            if drawn {
                kit.draws(row, None);
            }
        };
        picture(true);
        kit.set_hovered(row, true);
        kit.set_hint(row, "Texture resolution".into());
        kit.set_hovered(row, false);
        picture(true);
        assert!(kit.hint().is_some(), "between two rows it goes on saying it");
        picture(false);
        assert!(
            kit.0.borrow_mut().forget_hint(),
            "gone from the picture just drawn"
        );
        assert!(kit.hint().is_none());
        assert!(!kit.0.borrow_mut().forget_hint(), "nothing more to draw for");
    }

    #[test]
    fn what_is_gone_is_forgotten() {
        let kit = Kit(Rc::new(RefCell::new(State::new(Clock::Stopped(0.0)))));
        let (row, fade) = (Key::from("row"), Key::from("fade"));
        let picture = |drawn: bool| {
            kit.0.borrow_mut().forget_gone();
            if drawn {
                kit.draws(row, None);
            }
        };
        picture(true);
        kit.set_hovered(row, true);
        kit.set_hint(row, "Snow".into());
        kit.fade(fade, 0.0);
        picture(true);
        assert!(kit.hovered(row) && kit.hint().is_some());
        // still asked for: it sets out from where it was
        assert_eq!(kit.fade(fade, 1.0), 0.0);
        picture(false);
        // drawn in the picture before this one
        assert!(kit.hovered(row));
        picture(true);
        assert!(!kit.hovered(row) && kit.hint().is_none());
        // not asked for in a whole picture: seen again it is there at once
        assert_eq!(kit.fade(fade, 1.0), 1.0);
    }

    #[test]
    fn what_goes_round_keeps_the_window_drawing_only_while_it_is_there() {
        let kit = Kit(Rc::new(RefCell::new(State::new(Clock::Stopped(350.0)))));
        assert!(!kit.moving());
        assert_eq!(kit.turn(1400.0), 0.25);
        assert!(kit.moving());
        kit.0.borrow_mut().forget_gone();
        assert!(!kit.moving());
    }

    #[test]
    fn what_plays_once_goes_on_and_does_not_play_again() {
        let kit = Kit(Rc::new(RefCell::new(State::new(Clock::Stopped(0.0)))));
        let figure = Key::from("figure");
        let at = |ms: f64| {
            kit.0.borrow_mut().clock = Clock::Stopped(ms);
            kit.0.borrow_mut().forget_gone();
        };
        assert_eq!(kit.since_turn(figure, 0), None);
        assert_eq!(kit.since_turn(figure, 1), Some(0.0));
        for ms in [16.0, 32.0, 48.0] {
            at(ms);
            assert_eq!(kit.since_turn(figure, 1), Some(ms));
        }
        // pictures without it, then it is back
        at(500.0);
        at(1000.0);
        assert_eq!(kit.since_turn(figure, 1), Some(1000.0));
        assert_eq!(kit.since_turn(figure, 2), Some(0.0));
    }

    #[test]
    fn a_hint_keeps_up_with_its_words() {
        let kit = Kit(Rc::new(RefCell::new(State::new(Clock::Stopped(0.0)))));
        let (row, other) = (Key::from("row"), Key::from("other"));
        kit.draws(row, Some(&"1.8 is about 90° wide.".into()));
        assert_eq!(kit.hint(), None);
        kit.set_hint(row, "1.8 is about 90° wide.".into());
        kit.draws(other, Some(&"Another row.".into()));
        kit.draws(row, Some(&"2 is about 95° wide.".into()));
        assert_eq!(kit.hint().as_deref(), Some("2 is about 95° wide."));
    }

    /// Every character 6 px wide.
    fn six(s: &str) -> f32 {
        s.chars().count() as f32 * 6.0
    }

    #[test]
    fn as_many_words_as_fit() {
        assert_eq!(
            wrap_words("one two three four", 60.0, six),
            ["one two", "three four"]
        );
        assert_eq!(wrap_words("short", 60.0, six), ["short"]);
        assert_eq!(wrap_words("", 60.0, six), [""]);
        // a word wider than the line goes on in the next one
        assert_eq!(
            wrap_words("a incomprehensibilities b", 60.0, six),
            ["a", "incomprehe", "nsibilitie", "s b"]
        );
    }

    #[test]
    fn a_last_word_is_not_left_alone() {
        // 192 px at 6 px a character = 32 characters
        let got = wrap_words("The glow stays visible at high FPS.", 192.0, six);
        assert_eq!(got, ["The glow stays visible at", "high FPS."]);
        // but two words above stay two words
        assert_eq!(wrap_words("aaaa bbbb cc", 54.0, six), ["aaaa bbbb", "cc"]);
        // and a line that is given by hand is kept
        assert_eq!(
            wrap_words("first line\nsecond", 600.0, six),
            ["first line", "second"]
        );
    }

    #[gpui::test]
    fn a_light_comes_faster_than_it_goes(cx: &mut gpui::TestAppContext) {
        let options = KitOptions {
            stopped_clock: true,
            ..KitOptions::default()
        };
        cx.update(|cx| Kit::install(cx, options).expect("the kit"));
        let kit = cx.update(|cx| Kit::of(cx));
        let key = Key::from("light");
        kit.light(key, false);
        kit.light(key, true);
        kit.advance(60.0);
        assert!(kit.light(key, true) > 0.9);
        kit.advance(500.0);
        kit.light(key, false);
        kit.advance(100.0);
        let left = kit.light(key, false);
        assert!(left > 0.02 && left < 0.5, "{left}");
        kit.advance(60.0);
        assert_eq!(kit.light(key, false), 0.0);
    }

    #[test]
    fn keys_belong_together_and_differ() {
        let a = Key::new(&ElementId::Name("row".into()));
        assert_eq!(a, Key::new(&ElementId::Name("row".into())));
        assert_ne!(a, Key::new(&ElementId::Name("other".into())));
        assert_ne!(a.part(1), a.part(2));
        assert_eq!(a.part(1), a.part(1));
        assert_ne!(a.part(1), a);
        assert_ne!(Key::new(&ElementId::NamedInteger("row".into(), 1)), a);
        // a screen's own key is never an element's
        assert_eq!(Key::from("row"), Key::from("row"));
        assert_ne!(Key::from("row"), a);
    }
}
