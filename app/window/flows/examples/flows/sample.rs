//! Fixed views: what the model says in every state of the flows, as the 1.3.x page showed it with the project's
//! test host. Paths and names in them are made up.

use dlpack_model::flow::{ButtonView, Link, LinkPiece, MainView, Piece, State};

/// Every sample by its name, in the order the example leafs through them.
pub const NAMES: &[&str] = &[
    "getting",
    "nonet",
    "checking",
    "still-nonet",
    "lost",
    "lost-wrong",
    "ready",
    "changes",
    "installing",
    "left",
    "wait-mods",
    "wait-install",
    "wait-undo",
    "failed",
    "failed-details",
    "failed-undo",
    "nope",
    "undoing",
    "unreadable",
];

fn head(state: State, heading: &str, sub: Vec<Piece>, button: &str) -> MainView {
    MainView {
        state,
        heading: heading.into(),
        sub,
        button: ButtonView {
            label: button.into(),
            ..ButtonView::default()
        },
        tabs: matches!(state, State::Ready | State::Failed | State::Nope),
        ..MainView::default()
    }
}

fn say(t: &str) -> Vec<Piece> {
    vec![Piece::text(t)]
}

fn say_and(t: &str, act: Link, label: &str) -> Vec<Piece> {
    vec![Piece::text(t), Piece::link(act, label)]
}

/// A sentence and the ways out behind it.
fn broke(why: &str, help: Vec<Piece>) -> Vec<Piece> {
    vec![Piece::text(why), Piece::One(help)]
}

fn details() -> Piece {
    Piece::link(Link::Details, "Copy details")
}

fn at(mut main: MainView, share: f64) -> MainView {
    main.button.share = Some(share);
    main
}

fn plan(label: &str) -> Piece {
    Piece::Link(LinkPiece {
        label: label.into(),
        act: Link::Plan,
        expanded: Some(false),
    })
}

fn total(t: &str) -> Vec<Piece> {
    vec![Piece::text("about "), Piece::Tick(t.into()), Piece::text(" FPS")]
}

pub fn view(name: &str) -> Option<MainView> {
    use State::*;
    let quiet = "Keep Deadlock closed.";
    let then = |what: &str| format!("The {what} then starts by itself. ");
    Some(match name {
        "getting" => at(
            head(
                Getting,
                "Getting the mods",
                say("Only the first time, about 20 MB."),
                "5%",
            ),
            0.05,
        ),
        "nonet" => head(
            Nonet,
            "No connection",
            say("The first start needs one to get the mods."),
            "Try again",
        ),
        "checking" => {
            let mut main = view("nonet")?;
            main.button.label = "Checking".into();
            main.button.inert = true;
            main
        }
        "still-nonet" => MainView {
            heading: "Still no connection".into(),
            ..view("nonet")?
        },
        "lost" => head(
            Lost,
            "Deadlock not found",
            say("Choose the folder named Deadlock."),
            "Choose folder",
        ),
        "lost-wrong" => MainView {
            sub: say(
                "This folder has no Deadlock in it. Choose the one named Deadlock, in steamapps, common.",
            ),
            ..view("lost")?
        },
        "ready" => MainView {
            total: total("+52%"),
            total_tip: "Against the plain game".into(),
            ..head(
                Ready,
                "Ready to install",
                say("17 mods, recommended settings"),
                "Install",
            )
        },
        "changes" => MainView {
            total: total("\u{2212}2.6%"),
            total_tip: "Against your game as it is now. In all about +45% against the plain game".into(),
            ..head(
                Ready,
                "Your setup is ready",
                vec![plan("2 changes from recommended")],
                "Install",
            )
        },
        "installing" => at(head(Installing, "Writing settings", say(quiet), "65%"), 0.65),
        "left" => at(
            head(
                Installing,
                "Downloading Project Sol, the version for low settings",
                say("Keep Deadlock closed. About 3 min left."),
                "42%",
            ),
            0.42,
        ),
        "wait-mods" => MainView {
            waits: true,
            ..at(
                head(
                    Installing,
                    "Getting the last mods",
                    say_and(&then("install"), Link::Hold, "Install later"),
                    "62%",
                ),
                0.62,
            )
        },
        "wait-install" => MainView {
            waits: true,
            ..at(
                head(
                    Installing,
                    "Close Deadlock first",
                    say_and(&then("install"), Link::Hold, "Install later"),
                    "Waiting",
                ),
                0.0,
            )
        },
        "wait-undo" => MainView {
            back: true,
            sub: say_and(&then("undo"), Link::Hold, "Cancel"),
            ..view("wait-install")?
        },
        "failed" => head(
            Failed,
            "Nothing was changed",
            broke(
                "Close Deadlock, then try again. ",
                vec![Piece::link(Link::Log, "Open log")],
            ),
            "Try again",
        ),
        "failed-details" => head(
            Failed,
            "Nothing was changed",
            broke(
                "The app could not write to its backup folder. Windows' ransomware protection or OneDrive may be \
                 blocking it. Allow the app there, then try again. ",
                vec![Piece::link(Link::Log, "Open log"), details()],
            ),
            "Try again",
        ),
        "failed-undo" => head(
            Failed,
            "Not all files were put back",
            broke(
                "Some of your game's files are changed now. Close Deadlock and Steam, then undo this install. ",
                vec![Piece::link(Link::Back, "Undo this install"), details()],
            ),
            "Try again",
        ),
        "nope" => head(
            Nope,
            "Not all files were put back",
            broke(
                "Some of your game's files are changed now. Close Deadlock and Steam, then try again. The app puts \
                 your files back first. ",
                vec![Piece::link(Link::Backup, "Open backup"), details()],
            ),
            "Try again",
        ),
        "undoing" => MainView {
            back: true,
            ..at(head(Installing, "Taking out the pack", say(quiet), "60%"), 0.6)
        },
        "unreadable" => {
            let sub = vec![Piece::text("The list of mods is damaged. "), details()];
            let mut main = head(Ready, "The pack could not be read", sub, "");
            main.tabs = false;
            main.button.hidden = true;
            main
        }
        _ => return None,
    })
}
