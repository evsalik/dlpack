//! Marking words with the pointer and copying them: what the window keeps, and what it answers.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use dlpack_kit::gpui::{
    App, Bounds, ClipboardItem, ClipboardKind, Context, Div, ElementId, Entity, FocusHandle, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window, canvas, prelude::*,
};
use dlpack_kit::{Kit, zoom};

use crate::Command;
use crate::layout::LogAt;
use crate::run::{Measure, Run};
use crate::select::{Seen, Selection, place_at};
use crate::view::OnScreen;

/// Kept while these words are on the screen: other words begin without a mark.
pub struct Marks {
    /// Takes the keys once words are marked. Tab does not stop at it.
    focus: FocusHandle,
    selection: Option<Selection>,
    held: bool,
    /// Where the text stands in the window.
    place: Bounds<Pixels>,
}

impl Marks {
    fn new(cx: &mut Context<Marks>) -> Marks {
        Marks {
            focus: cx.focus_handle(),
            selection: None,
            held: false,
            place: Bounds::default(),
        }
    }

    /// The pointer in px of the design, from the text's upper left corner.
    fn at(&self, pointer: Point<Pixels>) -> (f32, f32) {
        let from = pointer - self.place.origin;
        (f32::from(from.x) / zoom(), f32::from(from.y) / zoom())
    }
}

/// All stretches of words from top to bottom. Those of the list of versions stand where it is scrolled to, `at`,
/// and can be pointed at only where they are seen.
pub fn seen(runs: &[Run], log: Option<&LogAt>, at: f32) -> Vec<Seen> {
    let whole = |run: &Run| Seen {
        run: run.clone(),
        from: run.y,
        to: run.y + run.style.ty.line,
    };
    let Some(log) = log else {
        return runs.iter().map(whole).collect();
    };
    let split = runs.partition_point(|r| r.block < log.block);
    let scrolled = log.runs.iter().map(|run| {
        let mut s = whole(run);
        let down = log.top - at;
        s.run.y += down;
        s.from = (s.from + down).max(log.top);
        s.to = (s.to + down).min(log.top + log.height);
        s
    });
    let above = runs[..split].iter().map(whole);
    above
        .chain(scrolled)
        .chain(runs[split..].iter().map(whole))
        .collect()
}

pub fn state(seen: &[Seen], window: &mut Window, cx: &mut App) -> Entity<Marks> {
    let mut words = DefaultHasher::new();
    seen.iter().for_each(|s| s.run.words.hash(&mut words));
    let id = ElementId::from(("text-marks", words.finish()));
    window.use_keyed_state(id, cx, |_, cx| Marks::new(cx))
}

/// Left edge and width of what is marked in each stretch of words, from its own left edge.
pub fn marked(
    marks: &Entity<Marks>,
    seen: &[Seen],
    kit: &Kit,
    window: &Window,
    cx: &App,
) -> Vec<Option<(f32, f32)>> {
    let Some(selection) = marks.read(cx).selection else {
        return vec![None; seen.len()];
    };
    let measure = OnScreen(kit, window);
    let mark = |(n, s): (usize, &Seen)| {
        let run = &s.run;
        let (from, to) = selection.marks(n, run)?;
        let right = measure.width(&run.words[..to], run.style.ty);
        let mut left = measure.width(&run.words[..from], run.style.ty);
        // the room to words before it on the line that are marked as well
        if from == 0
            && n > 0
            && let before = &seen[n - 1].run
            && before.y == run.y
            && selection.marks(n - 1, before).is_some()
        {
            left = before.x + before.width - run.x;
        }
        Some((left, right - left))
    };
    seen.iter().enumerate().map(mark).collect()
}

/// Makes the element that holds the words answer the pointer and Ctrl+C.
pub fn answers(page: Div, marks: Entity<Marks>, seen: Rc<Vec<Seen>>, cx: &App) -> Div {
    let focus = marks.read(cx).focus.clone();
    let watch = {
        let (marks, place, seen) = (marks.clone(), marks.clone(), seen.clone());
        canvas(
            move |bounds, _, cx| place.update(cx, |m, _| m.place = bounds),
            move |_, (), window, _| {
                clear_on_press(marks.clone(), window);
                follow_pointer(marks, seen, window);
            },
        )
        .absolute()
        .size_full()
    };
    page.child(watch)
        .track_focus(&focus)
        .on_mouse_down(MouseButton::Left, {
            let (marks, seen) = (marks.clone(), seen.clone());
            move |ev: &MouseDownEvent, window, cx| {
                let kit = Kit::of(cx);
                let measure = OnScreen(&kit, window);
                let (x, y) = marks.read(cx).at(ev.position);
                let Some(at) = place_at(&seen, &measure, x, y, true) else {
                    return;
                };
                marks.update(cx, |m, _| {
                    m.held = true;
                    match &mut m.selection {
                        Some(s) if ev.modifiers.shift => s.drag(&seen, at),
                        s => *s = Some(Selection::press(&seen, at, ev.click_count)),
                    }
                });
                window.refresh();
            }
        })
        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
            let marked = marks.read(cx).selection.filter(|s| !s.is_empty());
            match Command::of(&ev.keystroke) {
                Some(Command::Copy) => {
                    let Some(selection) = marked else { return };
                    let words = ClipboardItem::new_string(selection.copy(&seen));
                    cx.write_clipboard(ClipboardKind::Standard, words);
                }
                Some(Command::All) => marks.update(cx, |m, _| m.selection = Selection::all(&seen)),
                _ => return,
            }
            cx.stop_propagation();
            window.refresh();
        })
}

/// The next press anywhere in the window takes the mark away. With Shift it is made longer instead.
fn clear_on_press(marks: Entity<Marks>, window: &mut Window) {
    window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
        let marked = marks.read(cx).selection.is_some();
        if marked && phase.capture() && ev.button == MouseButton::Left && !ev.modifiers.shift {
            marks.update(cx, |m, _| m.selection = None);
            window.refresh();
        }
    });
}

fn follow_pointer(marks: Entity<Marks>, seen: Rc<Vec<Seen>>, window: &mut Window) {
    let up = marks.clone();
    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
        if !phase.capture() || !marks.read(cx).held {
            return;
        }
        if ev.pressed_button != Some(MouseButton::Left) {
            marks.update(cx, |m, _| m.held = false);
            return window.refresh();
        }
        let kit = Kit::of(cx);
        let (x, y) = marks.read(cx).at(ev.position);
        if let Some(to) = place_at(&seen, &OnScreen(&kit, window), x, y, false) {
            marks.update(cx, |m, _| {
                if let Some(s) = &mut m.selection {
                    s.drag(&seen, to);
                }
            });
            window.refresh();
        }
    });
    window.on_mouse_event(move |ev: &MouseUpEvent, phase, window, cx| {
        if phase.capture() && ev.button == MouseButton::Left && up.read(cx).held {
            up.update(cx, |m, _| m.held = false);
            window.refresh();
        }
    });
}
