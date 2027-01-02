//! The drawer under a row with a proven stretch of numbers: a slider with its labels and a number box. A
//! press on the picked choice opens and shuts it. Which row is open and what stands in the drawer is the
//! model's (`TuneView`).

use dlpack_kit::gpui::{AnyElement, ElementId, SharedString, div, prelude::*};
use dlpack_kit::{
    Best, Fade, GentlePanel, INK, Key, LIGHT_HOVER, Label, NumberBox, Slider, Type, col, row_light, spot,
    text, words, z,
};
use dlpack_model::Action;
use dlpack_model::view::{ChoiceView, RowView, TuneView};

use crate::ROW;
use crate::row::{Draw, hint, id, part};

/// The drawer's height under its row.
pub(crate) const DRAWER: f32 = 62.0;
const TRACK: f32 = 416.0;
const BOX: f32 = 64.0;
/// The drawer's panel reaches this far beside the row, as the light does, or a focus ring at either end
/// would be cut.
const OUT: f32 = 10.0;
/// The light of a row on the panel, as one colour: what the drawer's soft edge fades into.
const LIT: u32 = 0x2c2c2c;
/// Under the row's light, for the drawer's own parts.
const TOP: f32 = 9.0;
const BOX_TOP: f32 = 5.0;
const REFUSED_TOP: f32 = 40.0;
/// The light a row has in common with its drawer, as a part of the row's key.
pub const LIGHT: u64 = 0x5e03;

/// The drawer of one row in this picture.
pub(crate) struct Drawer {
    pub open: bool,
    /// The height it takes now.
    pub room: f32,
    /// Its panel, while any of it is there.
    pub element: Option<AnyElement>,
}

/// The element id of the knob of a row's drawer.
fn slide_id(row: &RowView) -> ElementId {
    part(&row.key, "slide")
}

/// The id of the panel of a row's drawer.
pub(crate) fn drawer_id(row: &RowView) -> ElementId {
    part(&row.key, "drawer")
}

/// Whether the drawer of this row is open.
pub(crate) fn is_open(row: &RowView) -> bool {
    match &row.control {
        dlpack_model::view::Control::Choice(view) => view.tune.as_ref().is_some_and(|tune| tune.open),
        _ => false,
    }
}

/// What the slider of a drawer says after its name and value, "recommended 6000": the rest of what the
/// model says about it.
fn after_value<'a>(said: &'a str, name: &str, value: &str) -> Option<&'a str> {
    said.strip_prefix(name)?
        .strip_prefix(", ")?
        .strip_prefix(value)?
        .strip_prefix(", ")
}

impl Draw<'_> {
    /// What a press on the picked choice of a row with a drawer does: opens it or shuts it. Opened by a
    /// key, the keyboard goes on to the knob.
    pub(crate) fn on_tune(
        &self,
        row: &RowView,
        tune: &TuneView,
        setting: &str,
    ) -> impl Fn(&usize, &mut dlpack_kit::gpui::Window, &mut dlpack_kit::gpui::App) + use<> {
        let (send, setting, knob, open) = (self.send.clone(), setting.to_string(), slide_id(row), tune.open);
        move |_, window, cx| {
            let kit = dlpack_kit::Kit::of(cx);
            send(Action::Tune(setting.clone()), window, cx);
            if !open && kit.keys() {
                kit.focus_handle(Key::new(&knob), cx).focus(window, cx);
            }
        }
    }

    /// The drawer of this row. None while the row has none and never had one. It has to be asked for in
    /// every drawing of the row: a drawer that shuts goes on without what the model said about it.
    pub(crate) fn drawer(&mut self, row: &RowView, view: &ChoiceView) -> Option<Drawer> {
        let last = self
            .window
            .use_keyed_state(part(&row.key, "tune"), self.cx, |_, _| None::<TuneView>);
        if let Some(tune) = &view.tune {
            last.update(self.cx, |last, _| *last = Some((**tune).clone()));
        }
        let tune = last.read(self.cx).clone()?;
        let open = view.tune.as_ref().is_some_and(|tune| tune.open);
        let id = drawer_id(row);
        let room = GentlePanel::room(&self.kit, &id, open, DRAWER);
        let element = (open || room > 0.0).then(|| self.panel(row, tune, open, id));
        Some(Drawer { open, room, element })
    }

    fn panel(&mut self, row: &RowView, tune: TuneView, open: bool, id: ElementId) -> AnyElement {
        let fade = self.fade.share;
        let refused: Option<(SharedString, f32)> = tune.refused.as_ref().map(|words| {
            let wide = self.kit.width(self.window, words, Type::NOTE);
            (words.clone().into(), wide)
        });
        let knob = slide_id(row);
        let boxed = part(&row.key, "box");
        let name: SharedString = row.name.clone().into();
        let value = match &tune.last_label {
            Some(last) if tune.at == tune.places => last.clone(),
            _ => tune.text.clone(),
        };
        let said = after_value(&tune.said, &row.name, &value).map(str::to_string);
        let number_hint = hint(&row.hint);
        let (slid, typing, typed) = (self.send.clone(), self.send.clone(), self.send.clone());
        let row_id = match &row.key {
            dlpack_model::view::RowKey::Setting(id) => id.clone(),
            _ => unreachable!("only a setting has a stretch"),
        };
        let panel = GentlePanel::new(id, DRAWER).open(open).behind(LIT);
        panel
            .content(move |reveal| {
                let fade = Fade::new(fade * reveal.alpha as f32, LIT);
                let places = tune.places + usize::from(tune.last);
                let mut slider = Slider::new(knob, places)
                    .width(TRACK)
                    .at(tune.at)
                    .page(10)
                    .lit(true)
                    .called(name.clone())
                    .value(value)
                    .ends(tune.min, tune.max)
                    .labels(tune.stops.iter().map(|stop| {
                        let label = Label::new(stop.place, stop.label.clone());
                        if stop.named { label } else { label.unnamed() }
                    }))
                    .labels_hidden(refused.is_some())
                    // the number of a name is caught when the drag comes near it
                    .catching(
                        tune.stops
                            .iter()
                            .filter(|stop| stop.named && stop.place < tune.places)
                            .map(|stop| stop.place),
                    )
                    .fade(fade);
                if tune.last {
                    slider = slider.apart(tune.span as f32);
                }
                // a recommended range is a stretch under the track
                let best = tune.marks.best.as_ref().map(|best| match best.to {
                    Some(to) => Best::Range(best.from as f32, to as f32),
                    // the slider itself hides the dot under its knob
                    None => Best::At(best.from as f32),
                });
                slider = slider.best(best).in_game(tune.marks.ring.map(|at| at as f32));
                if let Some(said) = said {
                    slider = slider.described(said);
                }
                let into = boxed.clone();
                let sent = row_id.clone();
                let slider = slider
                    .on_slide(move |place: &usize, window, cx| {
                        let (id, place) = (sent.clone(), *place);
                        slid(Action::Exact { id, place }, window, cx);
                    })
                    .on_digit(move |digit, window, cx| {
                        NumberBox::type_into(&into, digit.to_string(), window, cx);
                    });
                let mut number = NumberBox::new(boxed, tune.text.clone())
                    .width(BOX)
                    .escape_reverts()
                    .called(name)
                    .fade(fade)
                    .on_type(move |_, window, cx| typing(Action::FovTyping, window, cx))
                    .on_done(move |text, window, cx| {
                        let (id, text) = (row_id.clone(), text.to_string());
                        typed(Action::ExactTyped { id, text }, window, cx);
                    });
                if let Some(hint) = number_hint {
                    number = number.hint(hint);
                }
                if let Some((words, _)) = &refused {
                    number = number.described(words.clone());
                }
                let mut all = div()
                    .relative()
                    .flex_none()
                    .w(z(ROW + 2.0 * OUT))
                    .h(z(DRAWER))
                    .child(spot(OUT, TOP, slider))
                    .child(spot(OUT + ROW - BOX, BOX_TOP, number));
                if let Some((said, wide)) = refused {
                    let place = div()
                        .relative()
                        .w(z(wide))
                        .h(z(Type::NOTE.line))
                        // read out when it comes: the keyboard may still be in the box
                        .child(words(("tune-refused", 0usize), said.clone()).told())
                        .child(text(said, Type::NOTE, fade.ink(col(INK))));
                    all = all.child(spot(OUT + ROW - wide, REFUSED_TOP, place));
                }
                all
            })
            .into_any_element()
    }

    /// A row with its drawer under it, both in one light. `tall` is the row's height without the drawer
    /// and `whole` with what stands under the drawer, the explanation.
    pub(crate) fn with_drawer(
        &mut self,
        row: &RowView,
        drawer: Drawer,
        content: AnyElement,
        tall: f32,
        whole: f32,
    ) -> (f32, AnyElement) {
        let Drawer { open, room, element } = drawer;
        let height = whole + room;
        let key = Key::new(&id(&row.key));
        let there = open || room > 0.0;
        let pointed = (self.kit.hovered(key) || row.lit) && !self.kit.rolling();
        let strength = self
            .kit
            .fade(key.part(LIGHT), if there || pointed { 1.0 } else { 0.0 });
        let mut all = div()
            .relative()
            .w(z(ROW))
            .h(dlpack_kit::tall(height))
            .child(row_light(
                strength * LIGHT_HOVER * self.fade.share,
                1.0,
                height - 2.0,
                ROW,
            ))
            .child(content);
        if let Some(element) = element {
            let panel = div().w(z(ROW + 2.0 * OUT)).child(element);
            all = all.child(spot(-OUT, tall, panel));
        }
        (height, all.into_any_element())
    }
}

/// One drawer at a time: when another opens in this very drawing, the one that shuts gives its height to
/// it, so that the window does not jump.
pub(crate) fn one_for_another(
    rows: &[RowView],
    kit: &dlpack_kit::Kit,
    window: &mut dlpack_kit::gpui::Window,
    cx: &mut dlpack_kit::gpui::App,
) {
    let open = rows.iter().find(|row| is_open(row)).map(drawer_id);
    let last = window.use_keyed_state("settings-drawer", cx, |_, _| None::<ElementId>);
    let was = last.update(cx, |last, _| std::mem::replace(last, open.clone()));
    if let (Some(was), Some(open)) = (was, open)
        && was != open
    {
        kit.make_room(Key::new(&was));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slider_says_the_rest_of_what_the_model_says() {
        let said = "Draw distance, 7500, recommended 6000";
        assert_eq!(
            after_value(said, "Draw distance", "7500"),
            Some("recommended 6000")
        );
        assert_eq!(after_value("Draw distance, 7500", "Draw distance", "7500"), None);
        // a name with a comma of its own
        let said = "One, two, Game's own, recommended 1";
        assert_eq!(after_value(said, "One, two", "Game's own"), Some("recommended 1"));
    }
}
