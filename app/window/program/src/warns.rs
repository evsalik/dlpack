//! Orange, in the real window with the real model: the word behind a value that is highly not recommended has it
//! for as long as that value is what counts, and nothing else has it at any time.

use dlpack_kit::gpui::{self, TestAppContext, VisualTestContext};
use dlpack_kit::{Kit, TextBox, watch_text};
use dlpack_model::flow::{Act, Link};
use dlpack_model::{Action, Effect, GraphicsPart, Model, Panel};
use serde_json::{Value, json};

use crate::asks::{open, settle};

const WORD: &str = "Barely playable";

/// A PC with this draw distance in the game. Under 4500 the pack marks it. "Kill sounds" is new in the pack.
fn model(inside: &str) -> Model {
    let setup = include_str!("../../../model/tests/setups/installed-1080.json");
    let mut setup: Value = serde_json::from_str(setup).expect("a setup");
    setup["exact"] = json!([{"id": "farz", "line": "r_farz", "from": 3500, "to": 12000, "step": 100,
        "codeFrom": 6000, "at": {"6000": 6000}, "last": "default"}]);
    setup["risky"] = json!([{"id": "farz", "below": 4500, "word": WORD, "tip": "Streets go missing."}]);
    setup["choices"]["farz"] = json!(inside);
    setup["whatsNew"] = json!([{"name": "Kill sounds", "version": "1", "lines": ["A sound for a kill."]}]);
    let had = setup["choices"]["mods"]
        .as_object_mut()
        .expect("the mods in the game");
    had.remove("Kill sounds").expect("the mod");
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: serde_json::from_value(setup).expect("the engine's setup"),
        picks: None,
    });
    model
}

fn link(link: Link) -> Action {
    Action::Flow(Act::Link(link))
}

/// Pasted: the picks of this model, as "Copy setup" gives them.
fn paste(mut from: Model) -> Action {
    from.apply(Action::Toggle(Panel::Full));
    let mut effects = from.apply(link(Link::Copy)).into_iter();
    let code = effects.find_map(|effect| match effect {
        Effect::Copy { text, .. } => Some(text),
        _ => None,
    });
    Action::Flow(Act::Paste(Some(code.expect("a setup code"))))
}

/// The words of the last picture that have a warm colour.
fn orange(drawn: &[TextBox]) -> Vec<&str> {
    let warm = |[r, g, b, _]: [f32; 4]| r >= g && r > b + 0.16;
    let them = drawn.iter().filter(|text| warm(text.colour));
    them.map(|text| text.words.as_str()).collect()
}

/// Goes through the window step by step. After each of them these words are on the screen, orange or not, and
/// nothing else is orange.
fn go(model: Model, steps: &[(Action, &str, bool)], cx: &mut TestAppContext) {
    watch_text();
    let (frame, mut cx) = open(model, cx);
    let cx: &mut VisualTestContext = &mut cx;
    for (step, words, warns) in steps {
        cx.update(|_, cx| frame.update(cx, |frame, cx| frame.act(step.clone(), cx)));
        settle(cx);
        let drawn = cx.update(|_, cx| Kit::of(cx).text_boxes());
        let there = drawn.iter().any(|text| text.words == *words);
        assert!(there, "no \"{words}\" after {step:?}");
        let wanted = if *warns { vec![*words] } else { Vec::new() };
        assert_eq!(orange(&drawn), wanted, "after {step:?}");
    }
}

#[gpui::test]
fn it_comes_and_goes_with_a_value_that_is_picked(cx: &mut TestAppContext) {
    let farz = Action::Exact {
        id: "farz".into(),
        place: 0,
    };
    let steps = [
        (Action::Toggle(Panel::Graphics), "Resolution", false),
        (Action::Part(GraphicsPart::Detail), "Draw distance", false),
        (farz, "3500", false),
        (Action::Toggle(Panel::Full), WORD, true),
        (link(Link::Only), WORD, true),
        (link(Link::Reset), "Your old picks", false),
        (link(Link::Undo), WORD, true),
        (Action::Flow(Act::Go), WORD, true),
        (link(Link::Rec(0)), "As recommended", false),
        (link(Link::Rec(0)), WORD, true),
    ];
    go(model("6000"), &steps, cx);
}

#[gpui::test]
fn it_goes_with_a_value_that_leaves_the_game(cx: &mut TestAppContext) {
    let steps = [
        (
            Action::Toggle(Panel::Full),
            "Your game already has all of this",
            false,
        ),
        (link(Link::Rest), WORD, true),
        (paste(model("6000")), "This setup changes", false),
        (link(Link::Use), "Picked. Now press Install", false),
        (Action::Toggle(Panel::Full), "This install changes", false),
        (paste(model("=3500")), WORD, true),
        (Action::Toggle(Panel::Changes), "New", false),
    ];
    go(model("=3500"), &steps, cx);
}
