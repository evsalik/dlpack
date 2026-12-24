//! Small words many texts need: numbers as the page wrote them, counts, sizes, days, and the answers of the two
//! "Copy" links.

use super::{Copied, Flow, Timer};
use crate::action::Effect;
use crate::model::Model;

/// A number with a fixed count of decimals, as JavaScript's `toFixed` writes it: an exact half goes away from 0.
pub fn to_fixed(n: f64, digits: usize) -> String {
    let exact = format!("{:.60}", n.abs());
    let cut = exact.find('.').map_or(exact.len(), |dot| dot + 1 + digits);
    let rest = exact.get(cut..).unwrap_or("");
    let half = rest.starts_with('5') && rest[1..].bytes().all(|b| b == b'0');
    let n = if half {
        let scale = 10f64.powi(digits as i32);
        n.signum() * ((n.abs() * scale).floor() + 1.0) / scale
    } else {
        n
    };
    let text = format!("{n:.digits$}");
    // -0.04 with no decimals is "-0" in JavaScript
    text
}

/// How many UTF-16 units a text has: what JavaScript calls its length.
pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// "On" and "Off" inside a sentence.
pub fn low(t: &str) -> String {
    if t == "On" || t == "Off" {
        t.to_lowercase()
    } else {
        t.to_string()
    }
}

/// With a capital first letter: a switch's texts start small, because they mostly stand behind "On: ".
pub fn capital(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// "1 backup", "3 backups".
pub fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// Bytes as "12 MB" (never less than 1) or "1.4 GB".
pub fn room(bytes: u64) -> String {
    let b = bytes as f64;
    if b < 9.995e8 {
        format!("{} MB", js_round(b / 1e6).max(1.0))
    } else {
        format!("{} GB", to_fixed(b / 1e9, 1))
    }
}

/// JavaScript's `Math.round`: a half goes up.
pub fn js_round(n: f64) -> f64 {
    (n + 0.5).floor()
}

/// A share as a whole percent, "42%".
pub fn percent(share: f64) -> String {
    format!("{}%", js_round(share * 100.0))
}

/// A fraction as sign and number: 0.042 is ("+", "4.2"), −0.12 is ("−", "12"). One decimal below 9.95, and no
/// ".0".
pub fn pct(x: f64) -> (&'static str, String) {
    let n = x.abs() * 100.0;
    let text = to_fixed(n, if n < 9.95 { 1 } else { 0 }).replacen(".0", "", 1);
    (if x < 0.0 { "\u{2212}" } else { "+" }, text)
}

/// The same as one word, "+4.2%".
pub fn points(x: f64) -> String {
    let (sign, n) = pct(x);
    format!("{sign}{n}%")
}

/// Below this a change of FPS counts as none.
pub const FLAT: f64 = 0.0005;

pub fn flat(x: f64) -> bool {
    x.abs() < FLAT
}

const MONTHS: &str = "JanFebMarAprMayJunJulAugSepOctNovDec";

/// "2026-12-24_03-12-05", the name of a backup's folder, as "24 Dec". With the year when it is not `this_year`.
pub fn day_in(t: &str, this_year: i32) -> String {
    let mut parts = t.split(|c: char| !c.is_ascii_digit());
    let y: i32 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let m: usize = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let d: u32 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let month = m
        .checked_sub(1)
        .and_then(|i| MONTHS.get(i * 3..i * 3 + 3))
        .unwrap_or("");
    if y == this_year {
        format!("{d} {month}")
    } else {
        format!("{d} {month} {y}")
    }
}

/// The same with the time: "24 Dec, 03:12".
pub fn time_in(t: &str, this_year: i32) -> String {
    let parts: Vec<&str> = t.split(|c: char| !c.is_ascii_digit()).collect();
    let clock = parts
        .iter()
        .skip(3)
        .take(2)
        .copied()
        .collect::<Vec<_>>()
        .join(":");
    format!("{}, {clock}", day_in(t, this_year))
}

/// Mods without a name of their own are called "HUD, 3 files", the second one like it "HUD, 3 files 2". In a list
/// with commas: one "HUD (6 files)" for all of that kind.
pub fn kinds<S: AsRef<str>>(names: &[S]) -> Vec<String> {
    // (kind, files) in the order of the first of each kind; None for a mod with a name of its own
    let mut sums: Vec<(String, u64)> = Vec::new();
    let mut out: Vec<Result<String, usize>> = Vec::new();
    for name in names {
        match kind_of(name.as_ref()) {
            Some((kind, files)) => match sums.iter().position(|(k, _)| *k == kind) {
                Some(i) => sums[i].1 += files,
                None => {
                    sums.push((kind, files));
                    out.push(Err(sums.len() - 1));
                }
            },
            None => out.push(Ok(name.as_ref().to_string())),
        }
    }
    out.into_iter()
        .map(|x| match x {
            Ok(name) => name,
            Err(i) => {
                let (kind, n) = &sums[i];
                format!("{kind} ({n} file{})", if *n > 1 { "s" } else { "" })
            }
        })
        .collect()
}

/// "HUD, 3 files 2" is ("HUD", 3): the page's `/^(.+), (\d+) files?( \d+)?$/`.
fn kind_of(name: &str) -> Option<(String, u64)> {
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let mut head = name;
    if let Some((before, n)) = head.rsplit_once(' ')
        && digits(n)
        && (before.ends_with(" file") || before.ends_with(" files"))
    {
        head = before;
    }
    let head = head
        .strip_suffix(" files")
        .or_else(|| head.strip_suffix(" file"))?;
    // the greedy `.+` takes the last ", " that still leaves digits behind it
    let (kind, files) = head.rsplit_once(", ")?;
    if kind.is_empty() || !digits(files) {
        return None;
    }
    Some((kind.to_string(), files.parse().ok()?))
}

/// What the two "Copy" links say for a moment instead of their own words.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Labels {
    /// "Copied" or "Not copied", in place of "Copy setup".
    pub setup: Option<String>,
    /// "Copied" or "Could not copy", in place of "Copy details" under the heading.
    pub details: Option<String>,
    /// The same in the versions panel.
    pub update_details: Option<String>,
    /// Counts the answers, so that an older timer does not take a newer answer away.
    pub serial: u64,
}

impl Flow {
    /// The words of a "Copy" link right now.
    pub fn copy_label(&self, what: Copied) -> &str {
        let l = &self.memory.labels;
        match what {
            Copied::Setup => l.setup.as_deref().unwrap_or("Copy setup"),
            Copied::Details => l.details.as_deref().unwrap_or("Copy details"),
            Copied::UpdateDetails => l.update_details.as_deref().unwrap_or("Copy details"),
        }
    }
}

/// "Copy details", for somebody who helps: what the window says goes to the engine, which adds the rest.
pub(crate) fn details(model: &mut Model, what: Copied, fx: &mut Vec<Effect>) {
    let said = match what {
        Copied::UpdateDetails => model.flow.update.up.why.clone().unwrap_or_default(),
        _ => {
            let words = super::start::words(model);
            // the page took the first text of the line: what stands before its links
            let first = match words.sub.first() {
                Some(super::Piece::Text(t)) => t.trim().to_string(),
                _ => String::new(),
            };
            format!("{}. {first}", words.heading)
        }
    };
    fx.push(Effect::Details { what, said });
}

/// The answer stands in the link itself, which has room for the longest one, so nothing moves.
pub(crate) fn copied(model: &mut Model, what: Copied, ok: bool, fx: &mut Vec<Effect>) {
    let l = &mut model.flow.memory.labels;
    l.serial += 1;
    let (slot, text, ms) = match what {
        Copied::Setup => (&mut l.setup, if ok { "Copied" } else { "Not copied" }, 1500),
        Copied::Details => (
            &mut l.details,
            if ok { "Copied" } else { "Could not copy" },
            if ok { 2000 } else { 4000 },
        ),
        Copied::UpdateDetails => (
            &mut l.update_details,
            if ok { "Copied" } else { "Could not copy" },
            if ok { 2000 } else { 4000 },
        ),
    };
    *slot = Some(text.to_string());
    fx.push(Effect::After {
        ms,
        act: Box::new(super::Act::Timer(Timer::Label(what, l.serial))),
    });
}

pub(crate) fn label_due(model: &mut Model, what: Copied, serial: u64, _fx: &mut Vec<Effect>) {
    let l = &mut model.flow.memory.labels;
    if l.serial != serial {
        return;
    }
    match what {
        Copied::Setup => l.setup = None,
        Copied::Details => l.details = None,
        Copied::UpdateDetails => l.update_details = None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_the_page_wrote_them() {
        assert_eq!(to_fixed(2.5, 0), "3");
        assert_eq!(to_fixed(0.25, 1), "0.3");
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(9.95, 1), "9.9");
        assert_eq!(points(0.042), "+4.2%");
        assert_eq!(points(-0.12), "\u{2212}12%");
        assert_eq!(points(0.05), "+5%");
        assert_eq!(points(0.0), "+0%");
        assert_eq!(percent(0.425), "43%");
        assert_eq!(room(400_000), "1 MB");
        assert_eq!(room(999_400_000), "999 MB");
        assert_eq!(room(1_440_000_000), "1.4 GB");
    }

    #[test]
    fn days() {
        assert_eq!(day_in("2026-12-24_03-12-05", 2026), "24 Dec");
        assert_eq!(day_in("2025-01-04_03-12-05", 2026), "4 Jan 2025");
        assert_eq!(time_in("2026-12-24_03-12-05", 2026), "24 Dec, 03:12");
    }

    #[test]
    fn mods_without_a_name_are_counted_by_kind() {
        let l = ["HUD, 3 files", "Souls", "HUD, 3 files 2", "Map, 1 file"];
        assert_eq!(kinds(&l), ["HUD (6 files)", "Souls", "Map (1 file)"]);
    }
}
