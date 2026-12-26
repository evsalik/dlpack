//! Lists whose words come or change while the panel is open: they fade in, their label stays.

use std::hash::{DefaultHasher, Hash, Hasher};

use dlpack_kit::motion::arrived;
use dlpack_kit::{Key, Kit};
use dlpack_model::flow::{Block, Piece};
use dlpack_words::t;
use gpui::ElementId;

const MS: f64 = 180.0;

/// What has to change for the list of this label to fade in. `None` for a list that never does.
fn answer(block: &Block) -> Option<u64> {
    let Block::Say(say) = block else { return None };
    // the labels as the model says them
    match say.name.as_str() {
        // what Windows answered after "Add it" or "Remove"
        name if name == t("Start menu") => {
            let mut said = DefaultHasher::new();
            for piece in &say.body {
                if let Piece::Text(words) = piece {
                    words.hash(&mut said);
                }
            }
            Some(said.finish())
        }
        // what is possible is asked when the panel opens; a second answer takes the first one's place at once
        name if name == t("Backups") || name == t("Go back") => Some(u64::from(!say.body.is_empty())),
        _ => None,
    }
}

/// How far the list of the nth block has come, 0 to 1.
pub fn answered(kit: &Kit, nth: usize, block: &Block) -> f32 {
    let Some(what) = answer(block) else { return 1.0 };
    let key = Key::new(&ElementId::from(("text-answer", nth)));
    kit.since_change(key, what)
        .map_or(1.0, |ms| arrived(ms, 0.0, MS) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dlpack_model::flow::{Link, Say, SayKind};

    #[test]
    fn only_the_first_answer_and_a_new_word_of_windows_count() {
        let say = |name: &str, body: Vec<Piece>| answer(&Block::Say(Say::new(name, body)));
        let ways = |body| answer(&Block::Say(Say::new("Go back", body).kind(SayKind::Ways)));
        assert_ne!(ways(vec![]), ways(vec![Piece::text("a")]));
        assert_eq!(ways(vec![Piece::text("b")]), ways(vec![Piece::text("a")]));
        let menu = |words: &str, link: &str| {
            say(
                "Start menu",
                vec![Piece::text(words), Piece::link(Link::Menu, link)],
            )
        };
        assert_ne!(menu("in", "Remove"), menu("out", "Add it"));
        assert_eq!(menu("in", "Remove"), menu("in", "Remove"));
        assert_eq!(say("Updates", vec![Piece::text("a")]), None);
    }
}
