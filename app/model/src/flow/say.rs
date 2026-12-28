//! Small words many texts need: numbers as the page wrote them, counts, sizes, days, and the answers of the two
//! "Copy" links.

use super::{Copied, Flow, Timer};
use crate::action::Effect;
use crate::model::Model;
use dlpack_words::{Lang, t, tf};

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

/// "On" and "Off" inside a sentence. It takes the English word: translate what comes out.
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
    match (what, n == 1) {
        ("backup", true) => tf!("{n} backup", n = n),
        ("backup", false) => tf!("{n} backups", n = n),
        ("change", true) => tf!("{n} change", n = n),
        ("change", false) => tf!("{n} changes", n = n),
        ("mod", true) => tf!("{n} mod", n = n),
        ("mod", false) => tf!("{n} mods", n = n),
        (_, one) => format!("{n} {what}{}", if one { "" } else { "s" }),
    }
}

/// A number with decimals as the language writes it: Russian has a comma.
pub fn decimals(n: String) -> String {
    match dlpack_words::lang() {
        Lang::En => n,
        Lang::Ru => n.replace('.', ","),
    }
}

/// Bytes as "12 MB" (never less than 1) or "1.4 GB".
pub fn room(bytes: u64) -> String {
    let b = bytes as f64;
    if b < 9.995e8 {
        tf!("{size} MB", size = js_round(b / 1e6).max(1.0))
    } else {
        tf!("{size} GB", size = decimals(to_fixed(b / 1e9, 1)))
    }
}

/// JavaScript's `Math.round`: a half goes up.
pub fn js_round(n: f64) -> f64 {
    // not `(n + 0.5).floor()`: the sum of the number just below 0.5 and 0.5 is already 1
    let down = n.floor();
    if n - down < 0.5 { down } else { down + 1.0 }
}

/// A share as a whole percent, "42%".
pub fn percent(share: f64) -> String {
    format!("{}%", js_round(share * 100.0))
}

/// A fraction as sign and number: 0.042 is ("+", "4.2"), −0.12 is ("−", "12"). One decimal below 9.95, and no
/// ".0". In Russian with a comma.
pub fn pct(x: f64) -> (&'static str, String) {
    let n = x.abs() * 100.0;
    let text = to_fixed(n, if n < 9.95 { 1 } else { 0 }).replacen(".0", "", 1);
    (if x < 0.0 { "\u{2212}" } else { "+" }, decimals(text))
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

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Short, as they stand behind the number of a day.
const MONTHS_RU: [&str; 12] = [
    "янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
];

/// "2026-12-24_03-12-05", the name of a backup's folder, as "24 Dec". With the year when it is not `this_year`.
pub fn day_in(t: &str, this_year: i32) -> String {
    day_of(t, this_year, dlpack_words::lang())
}

fn day_of(t: &str, this_year: i32, lang: Lang) -> String {
    let mut parts = t.split(|c: char| !c.is_ascii_digit());
    let y: i32 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let m: usize = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let d: u32 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let months = match lang {
        Lang::En => &MONTHS,
        Lang::Ru => &MONTHS_RU,
    };
    let month = m
        .checked_sub(1)
        .and_then(|i| months.get(i))
        .copied()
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
                if *n > 1 {
                    tf!("{kind} ({n} files)", kind = t(kind), n = n)
                } else {
                    tf!("{kind} ({n} file)", kind = t(kind), n = n)
                }
            }
        })
        .collect()
}

/// A mod without a name of its own as it is shown by itself: "HUD, 3 files". Any other name stays.
pub fn file_name(name: &str) -> String {
    if dlpack_words::lang() == Lang::En {
        return name.to_string();
    }
    let Some((kind, n)) = kind_of(name) else {
        return name.to_string();
    };
    // " 2" tells two of a kind apart
    let second = name
        .rsplit_once(' ')
        .filter(|(before, _)| before.ends_with(" file") || before.ends_with(" files"))
        .map_or(String::new(), |(_, second)| format!(" {second}"));
    let said = if n > 1 {
        tf!("{kind}, {n} files", kind = t(&kind), n = n)
    } else {
        tf!("{kind}, {n} file", kind = t(&kind), n = n)
    };
    said + &second
}

/// The names behind each entry of [`kinds`], in its order.
pub(crate) fn kind_members(names: &[&String]) -> Vec<Vec<String>> {
    let mut out: Vec<(Option<String>, Vec<String>)> = Vec::new();
    for &name in names {
        let kind = kind_of(name).map(|k| k.0);
        match out.iter_mut().find(|(k, _)| k.is_some() && *k == kind) {
            Some((_, l)) => l.push(name.clone()),
            None => out.push((kind, vec![name.clone()])),
        }
    }
    out.into_iter().map(|x| x.1).collect()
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
    /// The number of each link's newest answer: setup, details, the versions panel's details.
    pub newest: [u64; 3],
}

impl Labels {
    /// The words in a link's place and the number of its newest answer.
    fn of(&mut self, what: Copied) -> (&mut Option<String>, &mut u64) {
        let [a, b, c] = &mut self.newest;
        match what {
            Copied::Setup => (&mut self.setup, a),
            Copied::Details => (&mut self.details, b),
            Copied::UpdateDetails => (&mut self.update_details, c),
        }
    }
}

impl Flow {
    /// The words of a "Copy" link right now.
    pub fn copy_label(&self, what: Copied) -> &str {
        let l = &self.memory.labels;
        // the answers are kept in English and said in the language of the moment
        match what {
            Copied::Setup => l.setup.as_deref().map_or_else(|| t("Copy setup"), t),
            Copied::Details => l.details.as_deref().map_or_else(|| t("Copy details"), t),
            Copied::UpdateDetails => l.update_details.as_deref().map_or_else(|| t("Copy details"), t),
        }
    }
}

/// "Copy details", for somebody who helps: what the window says goes to the engine, which adds the rest.
pub(crate) fn details(model: &mut Model, what: Copied, fx: &mut Vec<Effect>) {
    let said = match what {
        Copied::UpdateDetails => model.flow.update.up.why.clone().unwrap_or_default(),
        _ => {
            // the report is in English whatever the window says
            let lang = dlpack_words::lang();
            dlpack_words::set(Lang::En);
            let words = super::start::words(model);
            dlpack_words::set(lang);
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
    let serial = l.serial;
    let (text, ms) = match (what, ok) {
        (Copied::Setup, true) => ("Copied", 1500),
        (Copied::Setup, false) => ("Not copied", 1500),
        (_, true) => ("Copied", 2000),
        (_, false) => ("Could not copy", 4000),
    };
    let (slot, newest) = l.of(what);
    *slot = Some(text.to_string());
    *newest = serial;
    fx.push(Effect::After {
        ms,
        act: Box::new(super::Act::Timer(Timer::Label(what, serial))),
    });
}

/// A link says "Copy" again, unless it has answered anew since.
pub(crate) fn label_due(model: &mut Model, what: Copied, serial: u64, _fx: &mut Vec<Effect>) {
    let (slot, newest) = model.flow.memory.labels.of(what);
    if *newest == serial {
        *slot = None;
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
        assert_eq!(points(0.0994), "+9.9%");
        assert_eq!(points(0.0995), "+10%");
        assert_eq!(points(0.0445), "+4.5%");
        assert_eq!(points(-0.0255), "\u{2212}2.5%");
        assert_eq!(points(0.145), "+14%");
        assert_eq!(points(0.125), "+13%");
        assert_eq!(points(0.0004), "+0%");
        assert_eq!(js_round(0.499_999_999_999_999_94), 0.0);
        assert_eq!(js_round(-0.5), 0.0);
        assert_eq!(js_round(-1.5), -1.0);
        assert_eq!(percent(0.425), "43%");
        assert_eq!(room(400_000), "1 MB");
        assert_eq!(room(999_400_000), "999 MB");
        assert_eq!(room(1_440_000_000), "1.4 GB");
    }

    #[test]
    fn every_copy_link_has_its_own_time() {
        let mut m = Model::new();
        let (mut fx, d, u) = (Vec::new(), Copied::Details, Copied::UpdateDetails);
        copied(&mut m, d, true, &mut fx);
        copied(&mut m, u, false, &mut fx);
        copied(&mut m, u, true, &mut fx);
        assert_eq!(m.flow.copy_label(d), "Copied");
        // the first answer's time is over, the other link's answers do not hold it up
        label_due(&mut m, d, 1, &mut fx);
        assert_eq!(m.flow.copy_label(d), "Copy details");
        // an older answer's time does not take the newer answer away
        label_due(&mut m, u, 2, &mut fx);
        assert_eq!(m.flow.copy_label(u), "Copied");
        label_due(&mut m, u, 3, &mut fx);
        assert_eq!(m.flow.copy_label(u), "Copy details");
    }

    #[test]
    fn days() {
        assert_eq!(day_in("2026-12-24_03-12-05", 2026), "24 Dec");
        assert_eq!(day_in("2025-01-04_03-12-05", 2026), "4 Jan 2025");
        assert_eq!(time_in("2026-12-24_03-12-05", 2026), "24 Dec, 03:12");
        assert_eq!(day_of("2025-05-04_03-12-05", 2026, Lang::Ru), "4 мая 2025");
    }

    #[test]
    fn mods_without_a_name_are_counted_by_kind() {
        let l = ["HUD, 3 files", "Souls", "HUD, 3 files 2", "Map, 1 file"];
        assert_eq!(kinds(&l), ["HUD (6 files)", "Souls", "Map (1 file)"]);
    }
}
