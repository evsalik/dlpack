//! What no run of the page shows: where the focus goes, answers that differ from the one before, and the finished
//! screen's and the practice folder's part, which wait for other areas.

use super::*;
use crate::action::Action;
use crate::flow::engine::{Backups, Old, Remove};
use crate::flow::text::plain;
use crate::flow::{Act, Block};

fn can() -> GoingBack {
    GoingBack {
        undo: Some(Undo {
            what: "install".into(),
            when: "2026-12-24_03-12-05".into(),
            pack: "6.6.1".into(),
            to: "6.6.0".into(),
            ..Undo::default()
        }),
        remove: Some(Remove {
            own: 2,
            ..Remove::default()
        }),
        backups: Backups {
            count: 4,
            old: Some(Old {
                count: 1,
                names: vec!["2026-10-05_18-30-11".into()],
                ..Old::default()
            }),
            ..Backups::default()
        },
    }
}

fn act(m: &mut Model, act: Act) -> Vec<Effect> {
    m.apply(Action::Flow(act))
}

fn says(m: &mut Model, back: Option<GoingBack>) -> Vec<Effect> {
    let look = m.flow.back.looks;
    let back = back.map(Box::new);
    act(m, Act::Back { look, back })
}

/// The versions panel is open and the engine has answered.
fn versions() -> Model {
    let mut m = Model::new();
    m.flow.back.year = 2026;
    m.apply(Action::Toggle(Panel::About));
    says(&mut m, Some(can()));
    m
}

#[test]
fn the_focus_goes_to_cancel_and_back_to_the_link() {
    for (link, what) in [
        (Link::Back, What::Undo),
        (Link::Out, What::Remove),
        (Link::Tidy, What::Clean),
    ] {
        let mut m = versions();
        let fx = act(&mut m, Act::Link(link));
        assert_eq!(m.flow.back.ask.as_ref().map(|q| q.what), Some(what));
        assert!(fx.contains(&Effect::Cue(Cue::Heading)));
        assert!(fx.contains(&Effect::Focus(Focus::Link(Link::Stay))));
        let fx = act(&mut m, Act::Escape);
        assert_eq!((m.flow.state, m.ui.open), (State::Ready, Some(Panel::About)));
        assert!(fx.contains(&Effect::Focus(Focus::Link(link))));
    }
}

#[test]
fn what_was_asked_is_what_is_done() {
    // the versions panel's own look answers when the question is there already, and says something else
    for later in [None, Some(GoingBack::default())] {
        let mut m = versions();
        m.apply(Action::Toggle(Panel::About));
        m.apply(Action::Toggle(Panel::About));
        act(&mut m, Act::Link(Link::Tidy));
        let asked = m.view().main;
        says(&mut m, later);
        assert_eq!(m.view().main, asked);
        let fx = act(&mut m, Act::Go);
        assert_eq!(fx, [Effect::Clean(vec!["2026-10-05_18-30-11".into()])]);
    }
}

#[test]
fn the_wait_was_called_off_elsewhere() {
    let mut m = versions();
    act(&mut m, Act::Link(Link::Back));
    act(&mut m, Act::Go);
    let run = m.flow.run;
    act(&mut m, Act::GameClosed { run, closed: false });
    assert_eq!((m.flow.state, m.ui.open), (State::Ready, Some(Panel::About)));
    assert!(!m.flow.back.running);
}

#[test]
fn the_bar_never_goes_back() {
    let mut m = versions();
    act(&mut m, Act::Link(Link::Out));
    act(&mut m, Act::Go);
    let run = m.flow.run;
    act(&mut m, Act::GameClosed { run, closed: true });
    for (share, shown) in [(0.4, 0.4), (0.2, 0.4), (0.9, 0.9)] {
        let step = Step {
            name: "Making a copy".into(),
            share,
            left: None,
        };
        act(&mut m, Act::Step { run, step });
        let bar = &m.flow.start.bar;
        assert_eq!(
            (bar.share, bar.label.clone(), bar.ms),
            (Some(shown), percent(shown), 300)
        );
    }
}

#[test]
fn the_finished_screen_says_that_it_cannot_be_undone() {
    let blocked = |why: &str| {
        let mut back = can();
        if let Some(u) = &mut back.undo {
            u.blocked = why.to_string();
        }
        Some(back)
    };
    for (back, said) in [
        (None, "This can't be undone."),
        (Some(GoingBack::default()), "This can't be undone."),
        (blocked("Its backup is gone."), "Its backup is gone."),
    ] {
        let mut m = Model::new();
        turn_to(&mut m, State::Done, Some(Panel::Done), &mut Vec::new());
        act(&mut m, Act::Link(Link::Back));
        says(&mut m, back);
        assert_eq!(m.flow.state, State::Done);
        assert_eq!(m.flow.back.undone.as_deref(), Some(said));
        act(&mut m, Act::Link(Link::Again));
        assert_eq!(m.flow.back.undone, None);
    }
}

#[test]
fn a_practice_folder_has_a_quiet_line_of_its_own() {
    let mut m = versions();
    m.pack.practice = true;
    act(&mut m, Act::Link(Link::Back));
    act(&mut m, Act::Go);
    let run = m.flow.run;
    act(&mut m, Act::GameClosed { run, closed: true });
    assert_eq!(
        plain(&m.view().main.sub),
        "A practice copy. Your game is not touched."
    );
}

#[test]
fn steam_answers_only_the_removal_that_asked() {
    let mut m = Model::new();
    let went = Went {
        what: What::Remove,
        u: None,
        kept: false,
        notes: Vec::new(),
        check: true,
        asked: false,
        steam: String::new(),
    };
    m.flow.back.went = Some(went.clone());
    assert_eq!(act(&mut m, Act::Link(Link::Steam)), [Effect::SteamCheck]);
    m.flow.back.went = Some(went);
    act(&mut m, Act::SteamChecked(String::new()));
    let Some(Block::Say(row)) = words::went(&m).first().cloned() else {
        panic!("no row about Steam");
    };
    assert!(plain(&row.body).starts_with("Let Steam check the game files"));
}

#[test]
fn nothing_breaks_without_a_question() {
    let mut m = Model::new();
    let links = [Link::Stay, Link::Own, Link::Steam];
    for x in links.map(Act::Link).into_iter().chain([
        Act::Cleaned(Cleaned::default()),
        Act::SteamChecked("no".into()),
        Act::Go,
    ]) {
        act(&mut m, x);
    }
    for (state, panel) in [(State::Ask, Panel::Ask), (State::Went, Panel::Went)] {
        turn_to(&mut m, state, Some(panel), &mut Vec::new());
        m.view();
        act(&mut m, Act::Go);
    }
}

/// What the question about a removal says of the player's mods, and the number at the switch.
fn of_mods(m: &Model) -> (Option<String>, Option<String>) {
    let mut said = None;
    let mut note = None;
    for block in words::ask(m) {
        match block {
            Block::Say(row) if row.name == "Your mods" => said = Some(plain(&row.body)),
            Block::Switch(row) => note = Some(row.note),
            _ => {}
        }
    }
    (said, note)
}

#[test]
fn the_question_says_what_becomes_of_the_mods_the_install_switched_off() {
    for (own, back, kept, gone) in [
        (2, 0, "They stay and keep loading", "They go to the backup too"),
        (
            2,
            1,
            "They stay, and those the install switched off come back",
            "They go to the backup too",
        ),
        (
            0,
            2,
            "Those the install switched off come back",
            "They stay in the backup",
        ),
    ] {
        let mut m = Model::new();
        m.apply(Action::Toggle(Panel::About));
        let remove = Remove {
            own,
            back,
            ..Remove::default()
        };
        says(
            &mut m,
            Some(GoingBack {
                remove: Some(remove),
                ..can()
            }),
        );
        act(&mut m, Act::Link(Link::Out));
        let number = Some((own + back).to_string());
        assert_eq!(of_mods(&m), (Some(kept.into()), number.clone()));
        act(&mut m, Act::Link(Link::Own));
        assert_eq!(of_mods(&m), (Some(gone.into()), number));
        // and the finished screen
        act(&mut m, Act::Link(Link::Own));
        act(&mut m, Act::Go);
        let run = m.flow.run;
        act(&mut m, Act::GameClosed { run, closed: true });
        let reply = Reply {
            ok: true,
            ..Reply::default()
        };
        act(
            &mut m,
            Act::WentBack {
                run,
                reply: Box::new(reply),
                setup: None,
            },
        );
        assert!(m.flow.back.went.as_ref().is_some_and(|w| w.kept), "{own} {back}");
    }
}
