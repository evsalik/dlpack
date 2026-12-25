//! "Only my changes" switched on or off: a category that stays glides to its new place under its name, and the
//! values come in the way the panels' other lists do.

use std::collections::HashMap;

use dlpack_kit::motion::{Bez, arrived};
use dlpack_kit::{Key, Kit};
use dlpack_model::flow::Block;
use gpui::ElementId;

/// As long as a list's words take to fade in.
const MS: f64 = 180.0;

/// The name of each block that is a row: its label, and which row of that label it is.
fn rows(blocks: &[Block]) -> Vec<Option<String>> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut out = Vec::with_capacity(blocks.len());
    for block in blocks {
        out.push(match block {
            Block::Say(say) => {
                let n = seen.entry(&say.name).or_default();
                *n += 1;
                Some(format!("{} {}", say.name, *n - 1))
            }
            _ => None,
        });
    }
    out
}

/// The links under the list have no name: each goes as far as the row above it does.
fn carried(blocks: &[Block], mut down: Vec<f32>) -> Vec<f32> {
    for (n, block) in blocks.iter().enumerate().skip(1) {
        if matches!(block, Block::Say(say) if say.name.is_empty()) {
            down[n] = down[n - 1];
        }
    }
    down
}

/// Where each block is drawn beside its place, down, and how far the values have faded in. `tops` are the places.
/// Only a list with the switch over it moves. After a key everything is there at once, as everywhere.
pub(crate) fn switching(kit: &Kit, blocks: &[Block], tops: &[(f32, f32)]) -> (Vec<f32>, f32) {
    let Some(on) = blocks.iter().find_map(|b| match b {
        Block::Mine(bar) => Some(bar.on),
        _ => None,
    }) else {
        return (vec![0.0; blocks.len()], 1.0);
    };
    let down = rows(blocks)
        .into_iter()
        .zip(tops)
        .map(|(row, (top, _))| {
            row.map_or(0.0, |row| {
                let key = Key::new(&ElementId::Name(format!("text-row {row}").into()));
                kit.tween(key, *top, MS, Bez::EASE, kit.keys()) - top
            })
        })
        .collect();
    let down = carried(blocks, down);
    let since = kit.since_change(Key::from("text-only"), u64::from(on));
    let come = since.map_or(1.0, |ms| arrived(ms, 0.0, MS) as f32);
    (down, come)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dlpack_model::flow::Say;

    fn say(name: &str) -> Block {
        Block::Say(Say::new(name, Vec::new()))
    }

    /// A category is followed by its name, and its second one (among the old picks) is another row.
    #[test]
    fn each_row_is_known_by_its_name_and_which_of_that_name_it_is() {
        let lead = Block::Lead {
            text: "Your old picks".to_string(),
            link: None,
        };
        let keys = rows(&[say("Map"), say(""), lead, say("Map")]);
        let want = [Some("Map 0"), Some(" 0"), None, Some("Map 1")];
        assert_eq!(keys, want.map(|k| k.map(str::to_string)));
    }
    /// "Put everything back" has no name: it rides with the row above, or that row would glide over it.
    #[test]
    fn a_row_without_a_label_rides_with_the_one_above() {
        let blocks = [say("Map"), say("Graphics"), say("")];
        assert_eq!(carried(&blocks, vec![5.0, 90.0, 0.0]), [5.0, 90.0, 90.0]);
    }
}
