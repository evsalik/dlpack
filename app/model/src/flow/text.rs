//! Text as the window shows it above and instead of the rows: words, the white and the grey ones among them, links,
//! and the lists of the text panels. No markup: a window draws each piece in its own way.

use super::{Link, Look};
use crate::view::Panel;
use dlpack_words::t;
use serde::{Deserialize, Serialize};

/// A link in a text. A press on it is `Action::Flow(Act::Link(act))`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LinkPiece {
    pub label: String,
    pub act: Link,
    /// For the links that open a panel ("3 changes from recommended", "What's new"): whether it is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
}

impl LinkPiece {
    /// [`Link::look`], but "Try again" after a paste that held no setup carries no sign.
    pub fn look(&self) -> Look {
        match self.act {
            Link::Paste if self.label != t("Paste setup") => Look::Does(None),
            act => act.look(),
        }
    }
}

/// One piece of a line of text.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Piece {
    /// Plain words. Spaces at its ends count: they stand between it and its neighbours.
    Text(String),
    /// White among grey: the value in a list.
    Strong(String),
    /// Small and grey: a time behind a link, a version behind a name.
    Soft(String),
    /// A number that comes in from below or above when it changes ("3" changes, "+49%").
    Tick(String),
    Link(LinkPiece),
    /// Pieces that are never broken over two lines: a version with its hyphen, links that belong together.
    One(Vec<Piece>),
    /// A name with its value in a list ("Resolution **1920×1080**"). Chips stand side by side.
    Chip(Chip),
    /// Pieces on a line of their own.
    Line(Vec<Piece>),
    /// A day and time in a list of backups ("24 Dec, 03:12").
    Day(String),
    /// The warning word behind a value that is highly not recommended ("Barely playable").
    Warn(String),
    /// The line ends here.
    Break,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Chip {
    /// On a line of its own, as wide as the list.
    pub line: bool,
    /// One of many "from … to …": they stand in columns.
    pub from: bool,
    pub pieces: Vec<Piece>,
}

impl Piece {
    pub fn text(t: impl Into<String>) -> Piece {
        Piece::Text(t.into())
    }

    pub fn strong(t: impl Into<String>) -> Piece {
        Piece::Strong(t.into())
    }

    pub fn link(act: Link, label: impl Into<String>) -> Piece {
        Piece::Link(LinkPiece {
            label: label.into(),
            act,
            expanded: None,
        })
    }

    /// A chip on a line of its own (the page's `kv line`).
    pub fn row(pieces: Vec<Piece>) -> Piece {
        Piece::Chip(Chip {
            line: true,
            from: false,
            pieces,
        })
    }

    /// A chip beside the others (the page's `kv`).
    pub fn chip(pieces: Vec<Piece>) -> Piece {
        Piece::Chip(Chip {
            line: false,
            from: false,
            pieces,
        })
    }
}

/// The words of pieces as one text, links by their label: what a screen reader says. A link stands apart from the
/// words around it, as it does on the screen, where the space is not a letter.
pub fn plain(pieces: &[Piece]) -> String {
    let mut out = String::new();
    put(pieces, &mut out);
    out
}

fn put(pieces: &[Piece], out: &mut String) {
    // the link before asks for a space when a word follows
    let mut link = false;
    for p in pieces {
        let from = out.len();
        match p {
            Piece::Text(t) | Piece::Strong(t) | Piece::Soft(t) | Piece::Tick(t) | Piece::Day(t) => {
                out.push_str(t)
            }
            Piece::Warn(t) => {
                // it stands apart on the screen
                if out.chars().next_back().is_some_and(|c| !c.is_whitespace()) {
                    out.push(' ');
                }
                out.push_str(t)
            }
            Piece::Link(l) => out.push_str(&l.label),
            Piece::One(l) | Piece::Line(l) => put(l, out),
            Piece::Chip(c) => put(&c.pieces, out),
            Piece::Break => out.push('\n'),
        }
        let is_link = matches!(p, Piece::Link(_));
        let word = out[from..].chars().next().is_some_and(char::is_alphanumeric);
        let after = out[..from]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace() && c != '(');
        if after && (is_link || link && word) {
            out.insert(from, ' ');
        }
        link = is_link;
    }
}

/// How a label with its text is set.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SayKind {
    #[default]
    Plain,
    /// Links side by side under a list ("Use this setup", "Leave it").
    Pair,
    /// Picks that were set aside: dimmed.
    Past,
    /// The rows "Backups" and "Go back", whose text comes a moment after the panel.
    Ways,
}

/// A label on the left and what belongs to it on the right (the page's `say`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Say {
    /// "" for a row without a label.
    pub name: String,
    /// Small behind the name: the version in a changelog.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    pub body: Vec<Piece>,
    pub kind: SayKind,
    /// "Take me there", under the label: the way to the tab of what the list holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub go: Option<LinkPiece>,
}

impl Say {
    pub fn new(name: impl Into<String>, body: Vec<Piece>) -> Say {
        Say {
            name: name.into(),
            body,
            ..Say::default()
        }
    }

    /// A label with one plain text.
    pub fn text(name: impl Into<String>, text: impl Into<String>) -> Say {
        Say::new(name, vec![Piece::Text(text.into())])
    }

    pub fn go(mut self, link: LinkPiece) -> Say {
        self.go = Some(link);
        self
    }

    pub fn kind(mut self, kind: SayKind) -> Say {
        self.kind = kind;
        self
    }
}

/// One thing in a panel of text, top to bottom.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Block {
    /// A small heading over what follows ("This install changes"). The news after an update carries "Close".
    Lead {
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        link: Option<LinkPiece>,
    },
    Say(Say),
    /// A value that is highly not recommended, in the question before an install.
    Risk(RiskRow),
    /// One line of a changelog, as the news after an update lists them.
    Item(String),
    /// The switch "Only my changes" over "Full list", with the words on its left.
    Mine(MineBar),
    /// A mod in "What's new": its name, its version, "New" for one the game does not have, and its own lines.
    News(NewsView),
    /// A line of short facts side by side ("12 mods in place", "Your 2 own mods kept"). `end`: the last line of a
    /// panel, with its links.
    Facts {
        parts: Vec<Vec<Piece>>,
        end: bool,
    },
    /// The finished screen: the big figure and the bars.
    Gain(GainView),
    /// A row that is a switch ("Keep your own mods").
    Switch(SwitchRow),
    /// The changelogs in the versions panel. `scrolls`: "Earlier versions" was pressed, the list scrolls in the
    /// room it had and the window keeps its height.
    Log {
        scrolls: bool,
        rows: Vec<Say>,
        #[serde(skip_serializing_if = "Option::is_none")]
        more: Option<LinkPiece>,
    },
}

/// The lit row of the question before an install.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct RiskRow {
    /// Which row of the question: `Link::Rec` of it takes the recommended value, or the marked one again.
    pub n: u16,
    pub name: String,
    pub value: String,
    /// "+6% FPS", "" for none.
    pub fps: String,
    /// The warning word, "As recommended" once the recommended value is picked.
    pub word: String,
    /// The sentence under it.
    pub text: String,
    /// "Use 6000", "Back to 3500". "" where the pack recommends nothing there.
    pub plate: String,
    /// The recommended value is picked: the row is not lit.
    pub calm: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct MineBar {
    /// What the list under it holds.
    pub text: String,
    /// Beside the switch.
    pub label: String,
    pub on: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct NewsView {
    pub name: String,
    /// "v1.4", or the pack's version.
    pub version: String,
    /// The game does not have this mod yet.
    pub new: bool,
    pub lines: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SwitchRow {
    pub label: String,
    /// Small behind the label.
    pub note: String,
    pub on: bool,
    pub act: Link,
}

/// Which way the figure of the finished screen points.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Trend {
    /// In the accent: this install has added FPS.
    #[default]
    More,
    /// White: FPS is as before.
    Same,
    /// White: a loss.
    Less,
}

/// The finished screen's figure and bars (the page's `gained`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct GainView {
    pub trend: Trend,
    /// "+" or "−" (U+2212).
    pub sign: String,
    /// The number without sign and percent, "4.2": what this install changed. It counts up when the screen comes.
    /// "" when it changed nothing: then there is no number, no sign and no `words`, and `beside` stands in the
    /// figure's place.
    pub figure: String,
    /// Under the figure: "FPS from this install", and "Slowest moments +3%" on a second line when that is known.
    pub words: Vec<Piece>,
    /// "FPS is as before", when there is no figure. Empty with one.
    pub beside: Vec<Piece>,
    pub bars: Vec<BarView>,
    /// "and 3 more", when not every line has room.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub more: Option<String>,
    /// Where the figures come from, under the bars.
    pub source: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct BarView {
    pub name: String,
    /// Small behind the name: "on", "off", "updated", "from low to high".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word: Option<String>,
    /// The bar's length, 0 to 1 of the longest one. None: no figure, no bar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
    /// "+2.1%", "about +1%".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub figure: Option<String>,
    /// A loss: white.
    pub less: bool,
}

/// A panel of text instead of rows: full, plan, changes, paste, about, news, done, ask, went.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TextPanel {
    pub panel: Panel,
    pub blocks: Vec<Block>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::Link;

    #[test]
    fn links_stand_apart_in_plain_words() {
        let (log, details) = (
            Piece::link(Link::Log, "Open log"),
            Piece::link(Link::Details, "Copy details"),
        );
        let line = [
            Piece::text("Close Deadlock, then try again. "),
            log.clone(),
            details.clone(),
        ];
        assert_eq!(
            plain(&line),
            "Close Deadlock, then try again. Open log Copy details"
        );
        let line = [
            Piece::text("Usual after a game update. Install puts it back."),
            log.clone(),
            Piece::text("."),
        ];
        assert_eq!(
            plain(&line),
            "Usual after a game update. Install puts it back. Open log."
        );
        let line = [log, Piece::text("or"), Piece::One(vec![details])];
        assert_eq!(plain(&line), "Open log or Copy details");
    }
}
