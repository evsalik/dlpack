//! The two boxes for a picture size of one's own, under "Custom", why a typed number was not taken, and that
//! a size fits no screen of this PC.

use dlpack_kit::gpui::{AnyElement, SharedString, div, prelude::*};
use dlpack_kit::motion::{ARRIVE_DROP, WORD_MS, arrived};
use dlpack_kit::{
    ChoiceRow, Fade, INK, Key, NumberBox, NumberPair, Place, Type, col, text, words as read, z,
};
use dlpack_model::view::{ChoiceView, RowView, SizeView};
use dlpack_model::{Action, Side};
use dlpack_words::t;

use crate::row::{Draw, hint, part};

/// The boxes are this far below the row's top, and the row is this much taller with them.
const TOP: f32 = 46.0;
const ROOM: f32 = 44.0;
/// Between the boxes and the words on their left.
const GAP: f32 = 12.0;

/// The element id of the box for the width.
pub fn width_id(row: &dlpack_model::view::RowKey) -> dlpack_kit::gpui::ElementId {
    part(row, "width")
}

/// What stands beside the boxes: a refusal, or else that the size fits no screen. The model never has both.
fn said(size: &SizeView) -> Option<&String> {
    size.refused.as_ref().or(size.larger.as_ref())
}

impl Draw<'_> {
    pub fn choice_and_size(
        &mut self,
        row: &RowView,
        view: &ChoiceView,
        size: &SizeView,
    ) -> (f32, AnyElement) {
        let come = self.come(Key::new(&part(&row.key, "size")), size.shown);
        // asked for while the boxes are away, too: see `come`
        let key = Key::new(&part(&row.key, "refused"));
        let words = self.refusal(key, said(size).map(String::as_str));
        if !size.shown {
            let choice = self.choice_row(row, view);
            return (choice.tall(), choice.into_any_element());
        }
        let choice = self.choice_row(row, view);
        // choices with small words are higher than 32, and the boxes stand lower by that
        let more = choice.tall() - ChoiceRow::HEIGHT;
        let height = ChoiceRow::HEIGHT + more + ROOM;
        let choice = choice.height(height);
        let fade = Fade {
            share: self.fade.share * come,
            ..self.fade
        };
        let boxes = NumberPair::new(
            self.side(row, Side::Width, size),
            self.side(row, Side::Height, size),
        )
        .fade(fade);
        let width = NumberPair::width(self.window, self.cx);
        let top = TOP + more - (1.0 - come) * ARRIVE_DROP as f32;
        let mut all = div()
            .relative()
            .size_full()
            .child(choice)
            .child(div().absolute().right(z(0.0)).child(boxes).at(top));
        if let Some((words, _)) = words {
            all = all.child(div().right(z(width + GAP)).child(words).at(top + 5.0));
        }
        (height, all.into_any_element())
    }

    fn side(&self, row: &RowView, side: Side, size: &SizeView) -> NumberBox {
        let (id, name, given) = match side {
            Side::Width => (width_id(&row.key), t("Width"), &size.width),
            Side::Height => (part(&row.key, "height"), t("Height"), &size.height),
        };
        let (typing, done) = (self.send.clone(), self.send.clone());
        let mut number = NumberBox::new(id, given.clone())
            .called(name)
            .on_type(move |text, window, cx| {
                let text = text.to_string();
                typing(Action::Size { side, text }, window, cx);
            })
            .on_done(move |_, window, cx| done(Action::SizeDone(side), window, cx));
        if let Some(said) = said(size) {
            number = number.described(said.clone());
        }
        match hint(&row.hint) {
            Some(hint) => number.hint(hint),
            None => number,
        }
    }

    /// "480 to 16384 only", with its width. It comes in from the left when a number was refused.
    /// Ask for it in every picture, also without words.
    pub fn refusal(&mut self, key: Key, words: Option<&str>) -> Option<(AnyElement, f32)> {
        let since = self.kit.since_change(key, words.is_some() as u64);
        let words: SharedString = words?.to_string().into();
        let come = since.map_or(1.0, |ms| arrived(ms, 0.0, WORD_MS)) as f32;
        let fade = Fade {
            share: self.fade.share * come,
            ..self.fade
        };
        let width = self.kit.width(self.window, &words, Type::SMALL);
        let left = (1.0 - come) * -4.0;
        // read out when it comes: the keyboard is still in the box
        let told = read(("refused", 0usize), words.clone()).told();
        let drawn = text(words, Type::SMALL, fade.ink(col(INK)));
        let place = div()
            .relative()
            .child(told)
            .w(z(width))
            .h(z(Type::SMALL.line))
            .child(drawn.absolute().left(z(left)).top(z(0.0)));
        Some((place.into_any_element(), width))
    }
}
