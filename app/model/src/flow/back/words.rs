//! What going back says: the two rows of the versions panel, the three questions, and the screen after an undo or
//! a removal (the page's `waysIn`, `ASK`, `ownText`, `wentWords`, `wentPanel`, `steamRow`).

use super::{Known, What};
use crate::flow::engine::{Remove, Undo};
use crate::flow::say::{count, day_in, room, time_in};
use crate::flow::start::Words;
use crate::flow::{Block, ButtonView, Link, Piece, Say, SayKind, SwitchRow};
use crate::model::Model;
use dlpack_words::{t, tc, tf};

/// The two rows "Go back" and "Backups" at the top of the versions panel. What is possible is asked when the panel
/// opens and takes a moment: their room is there before the answer.
pub(crate) fn ways(model: &Model) -> Vec<Block> {
    let (backups, go) = ways_in(model);
    vec![
        Block::Say(Say::new(t("Go back"), go).kind(SayKind::Ways)),
        Block::Say(Say::new(t("Backups"), backups).kind(SayKind::Ways)),
    ]
}

fn ways_in(model: &Model) -> (Vec<Piece>, Vec<Piece>) {
    let back = &model.flow.back;
    if model.first().is_some() || back.early {
        let not_yet = t("Possible once the mods are here.");
        return (Vec::new(), vec![Piece::text(not_yet)]);
    }
    let found = match &back.known {
        Known::Unasked => return (Vec::new(), Vec::new()),
        Known::Unreadable => {
            return (
                vec![Piece::link(Link::Backup, t("Open folder"))],
                vec![Piece::text(t("That could not be read just now."))],
            );
        }
        Known::Is(found) => found,
    };
    let b = &found.backups;
    let mut said = if b.count > 0 {
        format!("{}, {}", count(b.count, "backup"), room(b.bytes))
    } else {
        t("None yet").to_string()
    };
    if !back.tidied.is_empty() {
        said.push_str(". ");
        said.push_str(&back.tidied);
    }
    let mut links = Vec::new();
    if b.count > 0 {
        links.push(Piece::link(Link::Backup, t("Open folder")));
    }
    if b.old.is_some() {
        links.push(Piece::link(Link::Tidy, t("Clean up")));
    }
    if !links.is_empty() {
        said.push(' ');
    }
    let mut backups = vec![Piece::text(said)];
    for (i, link) in links.into_iter().enumerate() {
        if i > 0 {
            backups.push(Piece::text(" "));
        }
        backups.push(link);
    }
    let mut go = Vec::new();
    if let Some(u) = &found.undo {
        go.push(Piece::Line(if u.blocked.is_empty() {
            let name = if u.what == "removal" {
                t("Undo the removal")
            } else {
                t("Undo the last install")
            };
            vec![
                Piece::link(Link::Back, name),
                Piece::text(" "),
                Piece::Soft(time_in(&u.when, back.year)),
            ]
        } else {
            vec![Piece::text(t(&u.blocked))]
        }));
    }
    if found.remove.is_some() {
        let out = Piece::link(Link::Out, t("Remove everything"));
        go.push(Piece::Line(vec![out]));
    }
    if go.is_empty() {
        go.push(Piece::text(t("Nothing of the pack is in the game.")));
    }
    (backups, go)
}

/// The heading, the line and the button of a question. The line ends with "Cancel".
pub(crate) fn ask_words(model: &Model) -> Words {
    let back = &model.flow.back;
    let Some(ask) = &back.ask else {
        return Words::default();
    };
    let (heading, line, button) = match ask.what {
        What::Undo => {
            let (what, when) = ask.back.undo.as_ref().map_or(("", ""), |u| (&u.what, &u.when));
            let heading = if what == "removal" {
                t("Undo the removal?")
            } else {
                t("Undo the last install?")
            };
            (
                heading.to_string(),
                tf!("From {when}", when = time_in(when, back.year)),
                t("Undo"),
            )
        }
        What::Remove => (
            t("Remove everything?").to_string(),
            t("The whole pack leaves the game").to_string(),
            tc("everything", "Remove"),
        ),
        What::Clean => {
            let (n, bytes) = ask
                .back
                .backups
                .old
                .as_ref()
                .map_or((0, 0), |o| (o.count, o.bytes));
            (
                // Russian says these in another case than a count that stands alone
                if n == 1 {
                    tf!("Delete {n} old backup?", n = n)
                } else {
                    tf!("Delete {n} old backups?", n = n)
                },
                tf!("Frees {room}", room = room(bytes)),
                if ask.busy { t("Deleting") } else { t("Delete") },
            )
        }
    };
    Words {
        heading,
        sub: vec![Piece::text(line + " "), Piece::link(Link::Stay, t("Cancel"))],
        button: ButtonView {
            label: button.to_string(),
            ..ButtonView::default()
        },
    }
}

/// The question's panel: what goes and what stays.
pub(crate) fn ask(model: &Model) -> Vec<Block> {
    let back = &model.flow.back;
    let Some(ask) = &back.ask else {
        return Vec::new();
    };
    let says = match ask.what {
        What::Undo => undo(&ask.back.undo.clone().unwrap_or_default()),
        What::Remove => return remove(&ask.back.remove.clone().unwrap_or_default(), ask.own),
        What::Clean => {
            let b = &ask.back.backups;
            let o = b.old.clone().unwrap_or_default();
            let goes = if o.names.len() < 9 {
                o.names
                    .iter()
                    .map(|t| Piece::Day(time_in(t, back.year)))
                    .collect()
            } else {
                vec![Piece::text(tf!(
                    "{n} backups from {first} to {last}",
                    n = o.count,
                    first = day_in(&o.first, back.year),
                    last = day_in(&o.last, back.year)
                ))]
            };
            let stay = b.count.saturating_sub(o.count);
            vec![
                Say::new(t("Goes"), goes),
                Say::text(
                    t("Stays"),
                    tf!("The first backup and the newest ones, {stay} in all", stay = stay),
                ),
                Say::new(
                    t("Folder"),
                    vec![
                        Piece::text(&b.dir),
                        Piece::Line(vec![Piece::text(t("Nothing else in there is touched"))]),
                    ],
                ),
            ]
        }
    };
    blocks(says)
}

fn blocks(says: Vec<Say>) -> Vec<Block> {
    says.into_iter().map(Block::Say).collect()
}

/// What an undo takes out and what comes back for it.
fn undo(u: &Undo) -> Vec<Say> {
    let out = u.what == "removal";
    let same = !u.pack.is_empty() && u.pack == u.to;
    let to = (!u.to.is_empty()).then(|| tf!("Pack {pack}", pack = u.to));
    let mut says = Vec::new();
    if !out {
        says.push(Say::text(
            t("Goes out"),
            if same {
                t("Your picks from that install").to_string()
            } else if u.pack.is_empty() {
                t("What that install put in").to_string()
            } else {
                tf!("Pack {pack}", pack = u.pack)
            },
        ));
    }
    says.push(Say::text(
        t("Comes back"),
        if out {
            let what = to.as_deref().unwrap_or_else(|| t("The pack"));
            tf!("{to}, with your picks", to = what)
        } else if same {
            tf!("Your picks from before, still with pack {pack}", pack = u.to)
        } else if u.first {
            t("The game without the pack").to_string()
        } else if let Some(to) = to {
            tf!("{to}, with your picks from then", to = to)
        } else {
            t("What was in the game before").to_string()
        },
    ));
    if !u.changed.is_empty() {
        let files = u.changed.join(", ");
        says.push(Say::text(
            t("Changed since"),
            if u.changed.len() > 1 {
                tf!("{files}. What they hold now goes to the backup.", files = files)
            } else {
                tf!("{files}. What it holds now goes to the backup.", files = files)
            },
        ));
    }
    if !u.stays.is_empty() {
        let lines = u.stays.iter().map(|x| Piece::Line(vec![Piece::text(t(x))]));
        says.push(Say::new(t("Not undone"), lines.collect()));
    }
    says
}

/// What a removal takes out, with the switch for the player's own mods when there are any.
fn remove(r: &Remove, own: bool) -> Vec<Block> {
    let mut says = vec![Say::text(
        t("Goes out"),
        if r.mods > 0 {
            let mods = count(r.mods, "mod");
            tf!("{mods} and all settings of the pack", mods = mods)
        } else {
            t("All settings of the pack").to_string()
        },
    )];
    if r.sol > 0 {
        let back = if r.sol_back {
            t("The saved download can bring them back.")
        } else {
            t("Getting them back means a new download.")
        };
        says.push(Say::text(
            "Project Sol",
            tf!(
                "Its maps, {room}, are not copied. {back}",
                room = room(r.sol),
                back = back
            ),
        ));
    }
    if r.autoexec_back {
        says.push(Say::text(t("Stays"), t("Your keybinds")));
        says.push(Say::text(
            t("Comes back"),
            t("Your autoexec.cfg from before the pack"),
        ));
    } else {
        says.push(Say::text(
            t("Stays"),
            t("Your keybinds and your own lines in autoexec.cfg"),
        ));
    }
    let theirs = r.own + r.back;
    if theirs > 0 {
        // (those the install switched off are in the backup already)
        let mods = match (own, r.own > 0, r.back > 0) {
            (true, true, false) => t("They stay and keep loading"),
            (true, true, true) => t("They stay, and those the install switched off come back"),
            (true, false, _) => t("Those the install switched off come back"),
            (false, true, _) => t("They go to the backup too"),
            (false, false, _) => t("They stay in the backup"),
        };
        says.push(Say::text(t("Your mods"), mods));
    }
    says.push(Say::text(
        t("Backup"),
        tf!(
            "A copy of about {room} is made first, so you can undo this",
            room = room(r.size)
        ),
    ));
    let mut out = blocks(says);
    if theirs > 0 {
        out.push(Block::Switch(SwitchRow {
            label: t("Keep your own mods").to_string(),
            note: theirs.to_string(),
            on: own,
            act: Link::Own,
        }));
    }
    out
}

/// The heading, the line and the button after an undo or a removal.
pub(crate) fn went_words(model: &Model) -> Words {
    let Some(went) = &model.flow.back.went else {
        return Words::default();
    };
    let (heading, line) = if went.what == What::Remove {
        (
            t("The pack is out"),
            if went.kept {
                t("Only your own mods load now").to_string()
            } else if went.check {
                t("One step left: let Steam check the files").to_string()
            } else {
                t("The game is as Valve ships it").to_string()
            },
        )
    } else {
        let u = went.u.clone().unwrap_or_default();
        (
            t("Undone"),
            if u.what == "removal" {
                t("The pack is back in your game").to_string()
            } else if u.first {
                t("The game is as it was before the pack").to_string()
            } else if !u.to.is_empty() && u.to != u.pack {
                // an install that only changed picks brought no pack, so none comes back (the page named it)
                tf!("Your game has pack {pack} again", pack = u.to)
            } else {
                t("Your game is as it was before").to_string()
            },
        )
    };
    Words {
        heading: heading.to_string(),
        sub: vec![Piece::text(line)],
        button: ButtonView {
            label: t("Close").to_string(),
            ..ButtonView::default()
        },
    }
}

/// The screen after an undo or a removal: what the engine noted, Steam's own check after a removal, the backup,
/// and the way on.
pub(crate) fn went(model: &Model) -> Vec<Block> {
    let back = &model.flow.back;
    let Some(went) = &back.went else {
        return Vec::new();
    };
    let removed = went.what == What::Remove;
    let mut out = Vec::new();
    if !went.notes.is_empty() {
        out.push(Block::Facts {
            parts: vec![vec![Piece::text(
                went.notes.iter().map(|n| t(n)).collect::<Vec<_>>().join(" "),
            )]],
            end: false,
        });
    }
    if removed {
        // Steam's own check only ever starts with a press of this link. check: nothing shows that the gameinfo.gi
        // put in is the one of the installed game version
        let first = if !went.steam.is_empty() {
            Piece::text(t(&went.steam))
        } else if went.check {
            Piece::link(Link::Steam, t("Let Steam check the game files"))
        } else {
            Piece::link(Link::Steam, t("Let Steam check the game files too"))
        };
        let mut line = if went.check {
            t("gameinfo.gi may be from an older version of the game. Steam then puts the right one in")
        } else {
            t("Steam puts changed game files back")
        }
        .to_string();
        line.push_str(t(". It may take a few minutes."));
        if went.kept {
            line.push_str(t(" Your own mods stop loading then."));
        }
        let name = if went.check {
            t("Recommended")
        } else {
            t("Optional")
        };
        let body = vec![first, Piece::Line(vec![Piece::text(line)])];
        out.push(Block::Say(Say::new(name, body).kind(SayKind::Ways)));
    }
    let on = if !removed {
        Piece::link(Link::Again, t("Change something"))
    } else if let Some(said) = &back.undone {
        Piece::text(t(said))
    } else {
        Piece::link(Link::Back, t("Undo"))
    };
    out.push(Block::Facts {
        parts: vec![vec![on], vec![Piece::link(Link::Backup, t("Open backup"))]],
        end: !removed && went.notes.is_empty(),
    });
    out
}
