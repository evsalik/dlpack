//! Where every piece of text of a panel stands, in px of the design. The numbers are those of the 1.3.x page.

use dlpack_kit::{ARCHIVO_500, ARCHIVO_600, Type};
use dlpack_model::flow::{
    Block, Chip, Link, LinkPiece, Look as Looks, MineBar, NewsView, Piece, Say, SayKind,
};
use dlpack_words::t;

use crate::flow::{Flow, open_lines};
use crate::look::kit_look;
use crate::run::{Ink, Measure, Run, Style};

/// The width of a panel's content.
pub const WIDTH: f32 = 504.0;
/// The column of the labels, and the room between it and the lists.
pub const LABEL_WIDTH: f32 = 104.0;
const LABEL_GAP: f32 = 16.0;
pub(crate) const BODY_LEFT: f32 = LABEL_WIDTH + LABEL_GAP;
const BODY_WIDTH: f32 = WIDTH - BODY_LEFT;

/// The lists' text.
pub const LIST: Type = Type {
    line: 20.0,
    ..Type::NOTE
};
/// A small heading over a part of a panel.
pub const LEAD: Type = Type {
    family: ARCHIVO_600,
    ..Type::BODY
};

/// The line of a mod's name in "What's new": the small version on the name's baseline makes it 1 px higher.
const NAME_HEIGHT: f32 = 23.0;
/// The word "New" behind the version.
const NEW: Type = Type {
    family: ARCHIVO_500,
    ..LIST
};

/// Between two values that stand side by side.
const APART: f32 = 18.0;
/// Between two plates, between words and a plate, and between words with an arrow and a plate.
const BESIDE_PLATE: f32 = 8.0;
const AFTER_WORDS: f32 = 14.0;
const BESIDE_ARROW: f32 = 16.0;
/// "Copy details" keeps the room of "Could not copy".
const DETAILS_WIDTH: f32 = 6.9 * 13.0;
/// "Change" stands behind the path when both fit, this far off.
const BEHIND_PATH: f32 = 14.0;
/// Over "Share" when a shut heading stands right above it: with that heading's 3 px, as far as a new block.
const BEFORE_SHARE: f32 = 14.0;
/// The versions keep at least this height.
const LOG_LEAST: f32 = 140.0;
/// How far the list of all versions reaches past the first earlier one when it opens.
const LOG_PAST: f32 = 26.0;
/// The row "Go back" has its two lines' room before the engine's answer is there.
const WAYS_HEIGHT: f32 = 48.0;

#[derive(Clone, Debug, PartialEq)]
pub struct LinkAt {
    pub act: Link,
    pub label: String,
    pub look: Looks,
    /// For what unfolds: whether it is open.
    pub expanded: Option<bool>,
}

/// The line with the switch "Only my changes".
const MINE_HEIGHT: f32 = 30.0;
/// The switch's size, and the room between its words and it (the kit's `Switch`).
const SWITCH_WIDTH: f32 = 34.0;
const SWITCH_GAP: f32 = 10.0;

/// Where the switch stands, and its words before it.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchAt {
    pub x: f32,
    pub y: f32,
    pub on: bool,
    pub label: String,
    pub label_x: f32,
    pub label_width: f32,
    pub block: usize,
}

/// A panel's text, laid out.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Laid {
    pub height: f32,
    pub runs: Vec<Run>,
    /// What [`Style::link`] counts.
    pub links: Vec<LinkAt>,
    /// Top and height of every block.
    pub blocks: Vec<(f32, f32)>,
    /// The versions, once "Earlier versions" was pressed.
    pub log: Option<LogAt>,
    pub switch: Option<SwitchAt>,
}

/// The list of all versions: it scrolls in the room that the newest two had.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct LogAt {
    pub block: usize,
    pub top: f32,
    pub height: f32,
    /// Everything in it, from its own top.
    pub runs: Vec<Run>,
    pub full: f32,
    /// How far it scrolls by itself when it opens: far enough to show the first earlier version.
    pub opens_at: f32,
}

/// Lays out the blocks from top to bottom. A block of a kind this crate does not draw takes no room.
pub fn lay_out(measure: &dyn Measure, blocks: &[Block]) -> Laid {
    let mut out = Setter {
        measure,
        laid: Laid::default(),
    };
    let mut led = false;
    for (n, block) in blocks.iter().enumerate() {
        let (top, first) = (out.laid.height, out.laid.runs.len());
        out.laid.height += match block {
            Block::Lead { text, link } => {
                let after_list = n > 0 && matches!(blocks[n - 1], Block::Say(_));
                led = true;
                out.lead(top, after_list, text, link.as_ref())
            }
            Block::Say(say) => {
                // the line about updates stands right above the versions
                let status = matches!(blocks.get(n + 1), Some(Block::Log { .. }));
                let tight = led || !(status || say.kind == SayKind::Ways || any_link(&say.body, &|_| true));
                let room = if tight { 4.0 } else { 5.0 };
                // "Share" right under a heading, with the rest folded away: it gets the room of a new block
                let closed = say.kind == SayKind::Pair
                    && n > 0
                    && matches!(blocks[n - 1], Block::Lead { link: Some(_), .. });
                let above = if closed { BEFORE_SHARE } else { room };
                above + out.say(top + above, say, status) + room
            }
            Block::Item(words) => 4.0 + out.item(top + 4.0, words) + 4.0,
            Block::Log { scrolls, rows, more } if *scrolls => out.all_versions(n, top, rows, more.as_ref()),
            Block::Log { rows, more, .. } => out.newest_versions(top, rows, more.as_ref()),
            Block::News(news) => 5.0 + out.news(top + 5.0, news) + 11.0,
            Block::Mine(bar) => out.mine(n, top, bar),
            _ => 0.0,
        };
        for run in &mut out.laid.runs[first..] {
            run.block = n;
        }
        out.laid.blocks.push((top, out.laid.height - top));
    }
    out.laid
}

fn any_link(pieces: &[Piece], is: &dyn Fn(Link) -> bool) -> bool {
    pieces.iter().any(|p| match p {
        Piece::Link(l) => is(l.act),
        Piece::One(l) | Piece::Line(l) => any_link(l, is),
        Piece::Chip(c) => any_link(&c.pieces, is),
        _ => false,
    })
}

/// Whether one of the blocks holds the link that does `act`.
pub fn holds_link(blocks: &[Block], act: Link) -> bool {
    blocks.iter().any(|b| match b {
        Block::Lead { link: Some(l), .. } | Block::Log { more: Some(l), .. } => l.act == act,
        Block::Say(say) => {
            say.go.as_ref().is_some_and(|l| l.act == act) || any_link(&say.body, &|a| a == act)
        }
        Block::Mine(_) => act == Link::Only,
        _ => false,
    })
}

struct Setter<'a> {
    measure: &'a dyn Measure,
    laid: Laid,
}

/// What decides how the pieces of a list look.
#[derive(Clone, Copy)]
struct Look {
    kind: SayKind,
    status: bool,
    ink: Ink,
}

impl Setter<'_> {
    fn lead(&mut self, top: f32, after_list: bool, words: &str, link: Option<&LinkPiece>) -> f32 {
        let room = if after_list { 13.0 } else { 5.0 };
        let mut width = WIDTH;
        if let Some(l) = link {
            let style = self.link_style(l, Type::BODY, Ink::Mid);
            let mut flow = Flow::new(self.measure, WIDTH);
            flow.piece(&l.label, style, 0.0);
            width -= flow.one_line();
            flow.lay(width, top + room, Type::BODY, &mut self.laid.runs);
        }
        let mut flow = Flow::new(self.measure, width);
        flow.words(words, plain(LEAD, Ink::Ink));
        let lines = flow.lay(0.0, top + room, LEAD, &mut self.laid.runs);
        room + lines.max(1) as f32 * LEAD.line + 3.0
    }

    /// One line of the news after an update. Returns the height without the room around it.
    fn item(&mut self, top: f32, words: &str) -> f32 {
        let mut flow = Flow::new(self.measure, WIDTH);
        flow.words(words, plain(Type::BODY, Ink::Ink));
        flow.lay(0.0, top, Type::BODY, &mut self.laid.runs) as f32 * Type::BODY.line
    }

    /// The changelogs, one under the other. Returns how far each one reaches.
    fn versions(&mut self, top: f32, rows: &[Say]) -> Vec<f32> {
        let mut y = top;
        let row = |say| {
            y += 5.0 + self.say(y + 5.0, say, false) + 5.0;
            y - top
        };
        rows.iter().map(row).collect()
    }

    fn newest_versions(&mut self, top: f32, rows: &[Say], more: Option<&LinkPiece>) -> f32 {
        let mut height = self.versions(top, rows).last().copied().unwrap_or(0.0);
        if let Some(l) = more {
            let link = Say::new("", vec![Piece::Link(l.clone())]);
            height += self.versions(top + height, &[link])[0];
        }
        height.max(LOG_LEAST)
    }

    /// The same height as before, with all versions in a list of their own.
    fn all_versions(&mut self, block: usize, top: f32, rows: &[Say], more: Option<&LinkPiece>) -> f32 {
        // the newest app and the newest pack still stand on top; then came the link
        let both = rows.len() > 1 && rows[0].name != rows[1].name;
        let newest = &rows[..rows.len().min(if both { 2 } else { 1 })];
        let link = 5.0 + LIST.line + 5.0;
        let outside = std::mem::take(&mut self.laid.runs);
        let height = (self.versions(0.0, newest).last().map_or(0.0, |h| h + link)).max(LOG_LEAST);
        self.laid.runs.clear();
        let mut ends = self.versions(0.0, rows);
        if let Some(l) = more {
            let from = ends.last().copied().unwrap_or(0.0);
            let link = Say::new("", vec![Piece::Link(l.clone())]);
            ends.push(from + self.versions(from, &[link])[0]);
        }
        let mut runs = std::mem::replace(&mut self.laid.runs, outside);
        runs.iter_mut().for_each(|r| r.block = block);
        let full = ends.last().copied().unwrap_or(0.0);
        let next = 2.min(ends.len().saturating_sub(1));
        let from = if next == 0 { 0.0 } else { ends[next - 1] };
        let high = ends.get(next).map_or(0.0, |end| end - from);
        let shows = from + high.min(height * 0.6) - height + LOG_PAST;
        self.laid.log = Some(LogAt {
            block,
            top,
            height,
            runs,
            full,
            opens_at: shows.max(0.0).min((full - height).max(0.0)),
        });
        height
    }

    /// A mod's name with its version, and what is new in it. Returns the height without the room around it.
    fn news(&mut self, top: f32, news: &NewsView) -> f32 {
        let mut name = Flow::new(self.measure, WIDTH);
        name.words(&news.name, plain(Type::NAME, Ink::Ink));
        name.margin(12.0);
        name.whole(|flow| flow.words(&news.version, plain(LIST, Ink::Mid)));
        if news.new {
            name.margin(12.0);
            name.whole(|flow| flow.words(t("New"), plain(NEW, Ink::Accent)));
        }
        let mut height = name.lay(0.0, top, Type::NAME, &mut self.laid.runs) as f32 * NAME_HEIGHT;
        let words = Style {
            selectable: true,
            ..plain(LIST, Ink::Mid)
        };
        for line in &news.lines {
            let mut flow = Flow::new(self.measure, WIDTH);
            flow.words(line, words);
            height += flow.lay(0.0, top + height, LIST, &mut self.laid.runs) as f32 * LIST.line;
        }
        height
    }

    /// What the list holds on the left, the switch and its words at the right end.
    fn mine(&mut self, block: usize, top: f32, bar: &MineBar) -> f32 {
        let label_width = self.measure.width(&bar.label, LIST);
        let x = WIDTH - SWITCH_WIDTH;
        let label_x = x - SWITCH_GAP - label_width;
        let mut flow = Flow::new(self.measure, label_x - APART);
        flow.words(&bar.text, plain(LIST, Ink::Mid));
        let lines = flow.lay(0.0, top, LIST, &mut self.laid.runs);
        self.laid.switch = Some(SwitchAt {
            x,
            y: top,
            on: bar.on,
            label: bar.label.clone(),
            label_x,
            label_width,
            block,
        });
        MINE_HEIGHT.max(lines as f32 * LIST.line + 10.0)
    }

    /// A label and its list. Returns the height without the room above and below.
    fn say(&mut self, top: f32, say: &Say, status: bool) -> f32 {
        let mut name = Flow::new(self.measure, LABEL_WIDTH);
        name.words(&say.name, plain(LIST, Ink::Mid));
        let mut label = name.lay(0.0, top, LIST, &mut self.laid.runs);
        if let Some(mark) = &say.mark {
            let mut flow = Flow::new(self.measure, LABEL_WIDTH);
            flow.words(mark, plain(LIST, Ink::Ink));
            let y = top + label as f32 * LIST.line;
            label += flow.lay(0.0, y, LIST, &mut self.laid.runs);
        }
        if let Some(go) = &say.go {
            let style = self.link_style(go, LIST, Ink::Mid);
            let mut flow = Flow::new(self.measure, LABEL_WIDTH);
            flow.piece(&go.label, style, 0.0);
            let y = top + label as f32 * LIST.line;
            label += flow.lay(0.0, y, LIST, &mut self.laid.runs);
        }
        let mut flow = Flow::new(self.measure, BODY_WIDTH);
        let look = Look {
            kind: say.kind,
            status,
            ink: Ink::Ink,
        };
        self.pieces(&mut flow, &say.body, look, true);
        let first = self.laid.runs.len();
        let lines = flow.lay(BODY_LEFT, top, LIST, &mut self.laid.runs);
        let opened = open_lines(&mut self.laid.runs[first..], top, LIST.line);
        let least = if say.kind == SayKind::Ways && say.name == t("Go back") {
            WAYS_HEIGHT
        } else {
            LIST.line
        };
        (lines as f32 * LIST.line + opened)
            .max(label as f32 * LIST.line)
            .max(least)
    }

    fn link_style(&mut self, l: &LinkPiece, ty: Type, ink: Ink) -> Style {
        let look = l.look();
        self.laid.links.push(LinkAt {
            act: l.act,
            label: l.label.clone(),
            look,
            expanded: l.expanded,
        });
        let drawn = kit_look(look);
        Style {
            ty: dlpack_kit::Link::words_type(drawn, ty),
            ink,
            link: Some(self.laid.links.len() - 1),
            extra: drawn.extra(),
            plate: matches!(look, Looks::Does(_)),
            selectable: false,
        }
    }

    /// Puts pieces into the flow. `outer`: they are the list itself, not a part of one of its pieces.
    fn pieces(&mut self, flow: &mut Flow, pieces: &[Piece], look: Look, outer: bool) {
        let words = Style {
            selectable: true,
            ..plain(LIST, look.ink)
        };
        let strong = Style {
            ink: if look.kind == SayKind::Past {
                Ink::Past
            } else {
                Ink::Ink
            },
            ..words
        };
        for (n, piece) in pieces.iter().enumerate() {
            let link_before = n > 0 && matches!(pieces[n - 1], Piece::Link(_));
            match piece {
                Piece::Text(t) | Piece::Tick(t) => flow.words(t, words),
                Piece::Strong(t) => flow.words(t, strong),
                Piece::Soft(t) => {
                    flow.margin(8.0);
                    let grey = Style {
                        ink: Ink::Mid,
                        ..words
                    };
                    flow.whole(|flow| flow.words(t, grey));
                }
                Piece::Warn(t) => {
                    flow.margin(8.0);
                    let warning = Style {
                        ink: Ink::Warning,
                        ..words
                    };
                    flow.whole(|flow| flow.words(t, warning));
                }
                Piece::Day(t) => {
                    flow.whole(|flow| flow.piece(t, words, 96.0));
                    flow.gap(APART);
                }
                Piece::One(l) => flow.whole(|flow| self.pieces(flow, l, look, false)),
                Piece::Line(l) => {
                    flow.end_line();
                    // what Steam's check does, under its link; the lines of "Go back" are the ways themselves
                    let under = look.kind == SayKind::Ways && !matches!(pieces[0], Piece::Line(_));
                    let ink = if under { Ink::Mid } else { look.ink };
                    self.pieces(flow, l, Look { ink, ..look }, false);
                    flow.end_line();
                }
                Piece::Break => flow.end_line(),
                Piece::Chip(c) => self.chip(flow, c, look),
                Piece::Link(l) => {
                    // "Change" stands behind the path, not under it
                    let behind = l.act == Link::Folder;
                    let alone = outer && !behind && look.kind != SayKind::Pair && look.kind != SayKind::Ways;
                    let before = match n.checked_sub(1).map(|m| &pieces[m]) {
                        Some(Piece::Link(prev)) => Some(Some(prev.look())),
                        Some(_) => Some(None),
                        None => None,
                    };
                    let room = match (before, l.look()) {
                        (Some(Some(Looks::Does(_))), Looks::Does(_)) => BESIDE_PLATE,
                        (Some(Some(_)), _) => BESIDE_ARROW,
                        _ => AFTER_WORDS,
                    };
                    if alone && !look.status {
                        flow.end_line();
                    } else if link_before {
                        flow.gap(room);
                    } else if behind && n > 0 {
                        flow.gap(BEHIND_PATH);
                    } else if look.kind == SayKind::Ways && outer && n > 0 {
                        flow.margin(AFTER_WORDS);
                    }
                    let ink = if look.status { Ink::Ink } else { Ink::Mid };
                    let style = self.link_style(l, LIST, ink);
                    let least = match l.act {
                        // its answer, "Copied", takes no less room
                        Link::Copy => self.measure.width(t("Copy setup"), LIST),
                        Link::Details | Link::UpdateDetails => DETAILS_WIDTH,
                        _ => 0.0,
                    };
                    flow.piece(&l.label, style, least);
                    if alone && !look.status {
                        flow.end_line();
                    }
                }
            }
        }
    }

    /// A name with its value: on a line of its own, or beside others and then in one piece.
    fn chip(&mut self, flow: &mut Flow, chip: &Chip, look: Look) {
        let look = Look {
            ink: Ink::Mid,
            ..look
        };
        if chip.line {
            flow.end_line();
            self.pieces(flow, &chip.pieces, look, false);
            flow.end_line();
            return;
        }
        flow.gap(APART);
        flow.words(" ", plain(LIST, Ink::Mid));
        let measure = self.measure;
        let mut put = |flow: &mut Flow| {
            for piece in &chip.pieces {
                if matches!(piece, Piece::Strong(_)) && !chip.from {
                    flow.margin(4.0);
                }
                self.pieces(flow, std::slice::from_ref(piece), look, false);
            }
        };
        let mut alone = Flow::new(measure, BODY_WIDTH);
        put(&mut alone);
        if alone.one_line() + APART > BODY_WIDTH {
            flow.end_line();
            put(flow);
            flow.end_line();
        } else {
            flow.whole(put);
            flow.after(APART);
        }
    }
}

fn plain(ty: Type, ink: Ink) -> Style {
    Style {
        ty,
        ink,
        link: None,
        extra: 0.0,
        plate: false,
        selectable: false,
    }
}
