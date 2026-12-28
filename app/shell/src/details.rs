//! "Copy details": what somebody needs who helps with a problem, as a short text for a chat. The versions, what the
//! window said, the reason behind it and the log of the last install, undo or removal. Who the player is stays out of
//! it: see `Names`.
use crate::Mods;
use crate::run::LOG_NAME;
use crate::setup::Session;
use crate::trouble;
use dlpack_core::{install, ps};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What changes the game. In the log each begins with a line of its own: "Install started.", after the time.
pub const INSTALL: &str = "Install";
pub const UNDO: &str = "Undo";
pub const REMOVAL: &str = "Removal";
const LOG_LINES: usize = 25;
const REASON_LINES: usize = 6;
const LONGEST: usize = 400;

/// The names that must not leave this PC, as Windows gives them.
#[derive(Clone, Debug, Default)]
pub struct Names {
    /// The user's own folder, with the whole path.
    pub profile: String,
    pub user: String,
    pub computer: String,
}

/// What a piece of text became: still to be looked at, or a stand-in that no later rule may touch.
#[derive(Debug)]
enum Piece {
    Text(Vec<char>),
    Done(&'static str),
}

fn slash(c: char) -> bool {
    matches!(c, '\\' | '/')
}

fn same(a: char, b: char) -> bool {
    a == b || (slash(a) && slash(b)) || a.to_lowercase().eq(b.to_lowercase())
}

/// The end of a name in a path: a slash, a quote, or what no Windows name may hold.
fn ends_name(c: char) -> bool {
    slash(c) || c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

/// Where `needle` is in `text`: one slash in it stands for one or more of either kind.
fn at(text: &[char], from: usize, needle: &[char]) -> Option<usize> {
    let mut i = from;
    for &n in needle {
        if !text.get(i).is_some_and(|&c| same(c, n)) {
            return None;
        }
        i += 1;
        while slash(n) && text.get(i).is_some_and(|&c| slash(c)) {
            i += 1;
        }
    }
    Some(i)
}

/// Replaces what `rule` finds: it is asked at every position and answers with where the match ends.
fn replace(
    pieces: Vec<Piece>,
    with: &'static str,
    rule: impl Fn(&[char], usize) -> Option<(usize, usize)>,
) -> Vec<Piece> {
    let mut out = Vec::new();
    for piece in pieces {
        let Piece::Text(text) = piece else {
            out.push(piece);
            continue;
        };
        let (mut done, mut i) = (0, 0);
        while i < text.len() {
            match rule(&text, i) {
                Some((start, end)) if end > start && start >= done => {
                    if start > done {
                        out.push(Piece::Text(text[done..start].to_vec()));
                    }
                    out.push(Piece::Done(with));
                    (done, i) = (end, end);
                }
                _ => i += 1,
            }
        }
        if done < text.len() {
            out.push(Piece::Text(text[done..].to_vec()));
        }
    }
    out
}

/// Nothing that belongs to a word: the ends of a text count too.
fn edge(c: Option<&char>) -> bool {
    c.is_none_or(|c| !c.is_alphanumeric())
}

fn before(text: &[char], i: usize) -> Option<&char> {
    i.checked_sub(1).and_then(|i| text.get(i))
}

/// A user's or computer's name. A long one is found inside other words too (a folder "name-backup2"), a short one
/// only as a word, and one of one or two letters only as a part of a path: anything else would shred the text.
fn name_rule(name: &str) -> impl Fn(&[char], usize) -> Option<(usize, usize)> {
    let name: Vec<char> = name.trim().chars().collect();
    move |text, i| {
        if name.is_empty() {
            return None;
        }
        let end = at(text, i, &name)?;
        let left = before(text, i);
        // digits may follow or stand before a word
        let word = |c: Option<&char>| edge(c) || c.is_some_and(|c| c.is_ascii_digit());
        let good = match name.len() {
            1 | 2 => left.is_some_and(|&c| slash(c)) && path_ends(text, end),
            3 | 4 => word(left) && word(text.get(end)),
            _ => true,
        };
        good.then_some((i, end))
    }
}

/// The short name Windows gives a folder whose name is long or has a space in it: MHOLMQ~1.
fn short_rule(name: &str) -> impl Fn(&[char], usize) -> Option<(usize, usize)> {
    let start: Vec<char> = name
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .take(6)
        .collect();
    move |text, i| {
        // only a very short one could be the end of another word
        if start.is_empty() || (start.len() < 4 && !edge(before(text, i))) {
            return None;
        }
        let tilde = at(text, i, &start).filter(|&t| text.get(t) == Some(&'~'))?;
        let digits = text[tilde + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        (digits > 0).then_some((i, tilde + 1 + digits))
    }
}

/// Whether a path can end here: nothing of the name goes on. A space can be a part of it (Ann Lee).
fn path_ends(text: &[char], end: usize) -> bool {
    let Some(rest) = text.get(end..).filter(|r| !r.is_empty()) else {
        return true;
    };
    let next = rest.iter().find(|&&c| ends_name(c));
    ends_name(rest[0])
        || (matches!(rest[0], '\'' | ' ' | ',' | ';' | ')') && !next.is_some_and(|&c| slash(c)))
}

/// The name after a folder that only holds names, as Users\ does. Without a slash behind it, it is taken to end at
/// the closing quote or else at a space, because a sentence may go on there.
fn name_after(text: &[char], i: usize, folder: &str) -> Option<(usize, usize)> {
    let folder: Vec<char> = folder.chars().collect();
    let start = at(text, i, &folder)?;
    let rest = &text[start..];
    let len = rest.iter().position(|&c| ends_name(c)).unwrap_or(rest.len());
    let len = if rest.get(len).is_some_and(|&c| slash(c)) {
        len
    } else {
        let quote = (0..len).find(|&i| rest[i] == '\'' && edge(rest.get(i + 1)));
        let space = rest[..len]
            .iter()
            .position(|c| matches!(c, ' ' | ',' | ';' | ')'));
        quote.or(space).unwrap_or(len)
    };
    (len > 0).then_some((start, start + len))
}

fn is_word(text: &[char], word: &str) -> bool {
    text.len() == word.chars().count() && text.iter().zip(word.chars()).all(|(&a, b)| same(a, b))
}

impl Names {
    /// Those of this PC.
    pub fn here() -> Names {
        let var = |names: [&str; 2]| {
            let found = names
                .iter()
                .find_map(|n| std::env::var(n).ok().filter(|v| !v.is_empty()));
            found.unwrap_or_default()
        };
        Names {
            profile: var(["USERPROFILE", "HOME"]),
            user: var(["USERNAME", "USER"]),
            computer: var(["COMPUTERNAME", "HOSTNAME"]),
        }
    }

    /// `text` without them, whatever the letter case and the slashes.
    pub fn scrub(&self, text: &str) -> String {
        let mut pieces = vec![Piece::Text(text.chars().collect())];
        let profile = self.profile.trim_end_matches(slash);
        // the last part of the folder's path: it can differ from the name the user signs in with
        let folder = profile.rsplit(slash).next().unwrap_or_default();
        if !folder.is_empty() && profile.contains(slash) {
            let whole: Vec<char> = profile.chars().collect();
            pieces = replace(pieces, "%USERPROFILE%", |text, i| {
                // Ann's folder is not the start of Anna's, nor of Ann.PC
                at(text, i, &whole)
                    .filter(|&end| path_ends(text, end))
                    .map(|end| (i, end))
            });
        }
        // whoever else has an account here, and this user where the path is spelt with the short name
        pieces = replace(pieces, "<user>", |text, i| {
            let (start, end) = name_after(text, i, r"\Users\").or_else(|| name_after(text, i, "/home/"))?;
            let own: Vec<char> = folder.chars().collect();
            let end = at(text, start, &own).map_or(end, |own| own.max(end));
            let shared = ["Public", "Default", "All Users"];
            (!shared.iter().any(|s| is_word(&text[start..end], s))).then_some((start, end))
        });
        // the account numbers of Steam: the folder, and the long number that means the same
        pieces = replace(pieces, "<id>", |text, i| {
            let (start, end) = name_after(text, i, r"userdata\")?;
            text[start..end]
                .iter()
                .all(char::is_ascii_digit)
                .then_some((start, end))
        });
        pieces = replace(pieces, "<id>", |text, i| {
            let long: Vec<char> = "7656119".chars().collect();
            let end = i + 17;
            (at(text, i, &long).is_some()
                && edge(before(text, i))
                && edge(text.get(end))
                && text.get(i..end)?.iter().all(char::is_ascii_digit))
            .then_some((i, end))
        });
        // the PC's name in the name of the list of an install, an undo or a removal that was cut off, however short
        // it is
        for list in ["unfinished ", "installing "] {
            pieces = replace(pieces, "<computer>", |text, i| {
                let (start, end) = name_after(text, i, list)?;
                let json: Vec<char> = ".json".chars().collect();
                let end = (start..end).find(|&e| at(text, e, &json).is_some())?;
                Some((start, end))
            });
        }
        // a company's name is a part of its OneDrive folder's
        pieces = replace(pieces, "<name>", |text, i| name_after(text, i, r"\OneDrive - "));
        // the longest first: a computer is often named after its user
        let mut names = [
            ("<computer>", self.computer.as_str()),
            ("<user>", self.user.as_str()),
            ("<user>", folder),
        ];
        names.sort_by_key(|(_, name)| std::cmp::Reverse(name.chars().count()));
        for (stand_in, name) in names {
            pieces = replace(pieces, stand_in, name_rule(name));
            pieces = replace(pieces, stand_in, short_rule(name));
        }
        pieces
            .into_iter()
            .map(|p| match p {
                Piece::Text(text) => text.into_iter().collect(),
                Piece::Done(with) => with.to_string(),
            })
            .collect()
    }
}

/// Windows' name and build from what the registry says. It calls Windows 11 "Windows 10" there.
pub fn windows_name(product: &str, release: &str, build: &str, update: Option<u32>) -> String {
    let number: u32 = build.parse().unwrap_or(0);
    let name = match product.strip_prefix("Windows 10") {
        Some(rest) if number >= 22000 => format!("Windows 11{rest}"),
        _ if product.is_empty() => "Windows".to_string(),
        _ => product.to_string(),
    };
    let release = if release.is_empty() {
        String::new()
    } else {
        format!(" {release}")
    };
    let build = if build.is_empty() { "unknown" } else { build };
    let update = update.map(|u| format!(".{u}")).unwrap_or_default();
    format!("{name}{release}, build {build}{update}")
}

#[cfg(windows)]
pub fn windows() -> String {
    let key = windows_registry::LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let Ok(key) = key else {
        return "Windows, unknown version".into();
    };
    let text = |name| key.get_string(name).unwrap_or_default();
    windows_name(
        &text("ProductName"),
        &text("DisplayVersion"),
        &text("CurrentBuild"),
        key.get_u32("UBR").ok(),
    )
}

#[cfg(not(windows))]
pub fn windows() -> String {
    "Windows version unknown".into()
}

/// The log's lines of the last install, undo or removal, at most `most` of them, and which of the three it was. A log
/// from before they were marked with a line of their own gives its last lines.
pub fn last_run(log: &str, most: usize) -> (&'static str, Vec<&str>) {
    let lines: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
    let started = |line: &str| {
        [INSTALL, UNDO, REMOVAL]
            .into_iter()
            .find(|what| line.contains(&format!("{what} started.")))
    };
    let start = lines.iter().rposition(|l| started(l).is_some()).unwrap_or(0);
    let last = &lines[start..];
    let what = last.first().and_then(|l| started(l)).unwrap_or(INSTALL);
    (what, last[last.len().saturating_sub(most)..].to_vec())
}

fn cut(line: &str) -> String {
    if line.chars().count() <= LONGEST {
        return line.to_string();
    }
    line.chars().take(LONGEST).chain("...".chars()).collect()
}

/// The pack version in the game, or why there is none to name.
pub(crate) fn in_game(session: &Session) -> String {
    match &session.ctx {
        None => "no game folder".into(),
        Some(ctx) if ctx.first_install => "none".into(),
        Some(ctx) => Some(session.pack_in_game(ctx))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "not known".into()),
    }
}

/// The text for the clipboard. `said` is what the window says.
pub fn text(mods: &Mods, said: &str) -> String {
    let names = Names::here();
    let clean = |text: &str| cut(&names.scrub(text));
    let facts = mods.with(|s| {
        let game = s
            .game
            .as_ref()
            .map_or_else(|| "not found".into(), |g| ps::show(g));
        let log = ps::read_text(&s.env.backup_root.join(LOG_NAME)).unwrap_or_default();
        (
            s.pack.version.clone(),
            in_game(s),
            game,
            ps::show(&s.env.backup_root),
            log,
        )
    });
    let mut out = vec![format!("Deadlock Pack {VERSION}, details of a problem")];
    let mut log = String::new();
    match facts {
        Ok(Some((pack, in_game, game, backup, text))) => {
            out.push(format!("Pack: {pack}, in the game: {in_game}"));
            out.push(format!("Game folder: {}", clean(&game)));
            out.push(format!("Backup folder: {}", clean(&backup)));
            log = text;
        }
        Ok(None) => out.push("Pack: not downloaded yet".into()),
        Err(_) => out.push("Pack: could not be read".into()),
    }
    let practice = if mods.options.sandbox.is_some() {
        ", a practice copy"
    } else {
        ""
    };
    out.push(format!("PC: {}{practice}", windows()));
    out.push(format!("Time: {}", install::log_time()));
    let said = said.trim();
    if !said.is_empty() {
        out.extend([String::new(), format!("The window said: {}", clean(said))]);
    }
    if let Some(reason) = trouble::reason(said).filter(|r| !said.contains(r.trim())) {
        out.push("The reason:".into());
        let lines = reason.lines().map(str::trim).filter(|l| !l.is_empty());
        out.extend(lines.take(REASON_LINES).map(clean));
    }
    // some way under 40 lines, whatever the reason was
    let (what, lines) = last_run(&log, LOG_LINES.min(38 - out.len()));
    if !lines.is_empty() {
        out.extend([
            String::new(),
            format!("The last {} in the log:", what.to_lowercase()),
        ]);
        out.extend(lines.into_iter().map(clean));
    }
    out.join("\n")
}
