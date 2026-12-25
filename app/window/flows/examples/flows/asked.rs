//! The questions before something is taken back or deleted, and what stands there afterwards.

use dlpack_model::flow::{
    Block, ButtonView, Link, MainView, Piece, Say, SayKind, State, SwitchRow, TextPanel,
};
use dlpack_model::view::Panel;

pub const NAMES: [&str; 14] = [
    "undo",
    "undo-changed",
    "remove",
    "remove-own",
    "remove-own-off",
    "clean",
    "clean-many",
    "undone",
    "undone-noted",
    "removed",
    "removed-own",
    "removed-check",
    "removed-own-check",
    "steam",
];

fn screen(state: State, heading: &str, sub: Vec<Piece>, button: &str, blocks: Vec<Block>) -> MainView {
    let panel = if state == State::Ask {
        Panel::Ask
    } else {
        Panel::Went
    };
    MainView {
        state,
        heading: heading.into(),
        sub,
        button: ButtonView {
            label: button.into(),
            ..ButtonView::default()
        },
        panel: Some(TextPanel { panel, blocks }),
        ..MainView::default()
    }
}

fn ask(heading: &str, line: &str, button: &str, blocks: Vec<Block>) -> MainView {
    let sub = vec![Piece::text(format!("{line} ")), Piece::link(Link::Stay, "Cancel")];
    screen(State::Ask, heading, sub, button, blocks)
}

fn went(heading: &str, line: &str, blocks: Vec<Block>) -> MainView {
    screen(State::Went, heading, vec![Piece::text(line)], "Close", blocks)
}

fn say(name: &str, text: &str) -> Block {
    Block::Say(Say::text(name, text))
}

fn undo(more: Vec<Block>) -> MainView {
    let mut blocks = vec![
        say("Goes out", "Pack 6.5.0-beta.8"),
        say("Comes back", "Pack 6.4.0, with your picks from then"),
    ];
    blocks.extend(more);
    ask("Undo the last install?", "From 24 Dec, 03:12", "Undo", blocks)
}

fn remove(own: Option<bool>) -> MainView {
    let mut blocks = vec![say("Goes out", "18 mods and all settings of the pack")];
    if own == Some(false) {
        let maps = "Its maps, 2.1 GB, are not copied. The saved download can bring them back.";
        blocks.push(say("Project Sol", maps));
    }
    blocks.push(say("Stays", "Your keybinds and your own lines in autoexec.cfg"));
    if let Some(on) = own {
        let mods = if on {
            "They stay and keep loading"
        } else {
            "They go to the backup too"
        };
        blocks.push(say("Your mods", mods));
    }
    let copy = "A copy of about 56 MB is made first, so you can undo this";
    blocks.push(say("Backup", copy));
    if let Some(on) = own {
        blocks.push(Block::Switch(SwitchRow {
            label: "Keep your own mods".into(),
            note: "3".into(),
            on,
            act: Link::Own,
        }));
    }
    ask(
        "Remove everything?",
        "The whole pack leaves the game",
        "Remove",
        blocks,
    )
}

fn clean(heading: &str, line: &str, goes: Vec<Piece>) -> MainView {
    let folder = vec![
        Piece::text("A:\\People\\Ann\\Documents\\DeadlockPack backup"),
        Piece::Line(vec![Piece::text("Nothing else in there is touched")]),
    ];
    let blocks = vec![
        Block::Say(Say::new("Goes", goes)),
        say("Stays", "The first backup and the newest ones, 6 in all"),
        Block::Say(Say::new("Folder", folder)),
    ];
    ask(heading, line, "Delete", blocks)
}

fn ways(on: Piece, end: bool) -> Block {
    let backup = Piece::link(Link::Backup, "Your old files are in the backup");
    Block::Facts {
        parts: vec![vec![backup], vec![on]],
        end,
    }
}

/// `steam`: what became of Steam's own check. `check`: it is needed. `own`: own mods are still there.
fn removed(steam: &str, check: bool, own: bool) -> MainView {
    let first = match (steam, check) {
        ("", true) => Piece::link(Link::Steam, "Let Steam check the game files"),
        ("", false) => Piece::link(Link::Steam, "Let Steam check the game files too"),
        _ => Piece::text(steam),
    };
    let mut line = String::from(if check {
        "gameinfo.gi may be from an older version of the game. Steam then puts the right one in"
    } else {
        "Steam puts changed game files back"
    });
    line.push_str(". It may take a few minutes.");
    if own {
        line.push_str(" Your own mods stop loading then.");
    }
    let name = if check { "Recommended" } else { "Optional" };
    let body = vec![first, Piece::Line(vec![Piece::text(line)])];
    let under = match (own, check) {
        (true, _) => "Only your own mods load now",
        (_, true) => "One step left: let Steam check the files",
        _ => "The game is as Valve ships it",
    };
    let blocks = vec![
        Block::Say(Say::new(name, body).kind(SayKind::Ways)),
        ways(Piece::link(Link::Back, "Undo"), false),
    ];
    went("The pack is out", under, blocks)
}

pub fn view(name: &str) -> Option<MainView> {
    let again = || Piece::link(Link::Again, "Change something");
    let undone = |blocks| went("Undone", "Your game has pack 6.4.0 again", blocks);
    Some(match name {
        "undo" => undo(Vec::new()),
        "undo-changed" => {
            let line = |t: &str| Piece::Line(vec![Piece::text(t)]);
            let stays = vec![
                line(
                    "Project Sol's maps stay as they are now. To get the old ones back, pick them and press Install.",
                ),
                line("Deadlock was updated since, so the game's own gameinfo.gi stays."),
            ];
            undo(vec![
                say(
                    "Changed since",
                    "autoexec.cfg, video.txt. What they hold now goes to the backup.",
                ),
                Block::Say(Say::new("Not undone", stays)),
            ])
        }
        "remove" => remove(None),
        "remove-own" => remove(Some(true)),
        "remove-own-off" => remove(Some(false)),
        "clean" => {
            let days = [
                "11 Dec, 21:15",
                "13 Dec, 10:02",
                "14 Dec, 18:40",
                "17 Dec, 23:05",
                "18 Dec, 08:00",
                "20 Dec, 00:07",
            ];
            let days = days.iter().map(|d| Piece::Day((*d).into())).collect();
            clean("Delete 6 old backups?", "Frees 336 MB", days)
        }
        "clean-many" => clean(
            "Delete 40 old backups?",
            "Frees 2.2 GB",
            vec![Piece::text("40 backups from 1 Nov to 20 Dec")],
        ),
        "undone" => undone(vec![ways(again(), true)]),
        "undone-noted" => {
            let note = "video.txt was in use and is as it was. Close Deadlock and undo again to put it back.";
            let note = Block::Facts {
                parts: vec![vec![Piece::text(note)]],
                end: false,
            };
            undone(vec![note, ways(again(), false)])
        }
        "removed" => removed("", false, false),
        "removed-own" => removed("", false, true),
        "removed-check" => removed("", true, false),
        "removed-own-check" => removed("", true, true),
        "steam" => removed("Steam is checking now. You can close this app.", false, false),
        _ => return None,
    })
}
