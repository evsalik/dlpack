//! What the library calls a mod of the player's own and says it does (core/src/own.rs), in the window's language.
//! The library's words are English and stay so there, in the log and in the report; here they are taken apart again
//! for the screen. A sentence that is not one of the library's is left as it is.

use crate::own::Shown;
use dlpack_words::{Lang, lang, t, tc, tf};

/// The line under a mod's name, as own.rs puts it together: "{several}{first}, {pak}".
fn about(line: &str) -> String {
    const SEVERAL: &str = "Several mods in one. ";
    let (several, line) = match line.strip_prefix(SEVERAL) {
        Some(rest) => (t(SEVERAL), rest),
        None => ("", line),
    };
    match line.rsplit_once(", pak") {
        Some((first, number)) => format!("{several}{}, pak{number}", said(first)),
        None => format!("{several}{line}"),
    }
}

/// The part of that line before the number.
fn said(first: &str) -> String {
    if let Some(of) = first.strip_prefix("From GameBanana. ") {
        return tf!("From GameBanana. {kinds}", kinds = kinds(of));
    }
    if let Some((author, of)) = first.strip_prefix("By ").and_then(|by| by.rsplit_once(". ")) {
        return tf!("By {author}. {kinds}", author = author, kinds = kinds(of));
    }
    if let Some(what) = first.strip_suffix(". No name in the file") {
        return tf!("{does}. No name in the file", does = does(what));
    }
    does(first)
}

/// "Skin", or "Skin and effects".
fn kinds(of: &str) -> String {
    match of.split_once(" and ") {
        Some((a, b)) => {
            // the second one stands small, as in the library's line
            let b = match b {
                "HUD" => b.to_string(),
                _ => kind(&capital(b)).to_lowercase(),
            };
            tf!("{a} and {b}", a = kind(a), b = b)
        }
        None => kind(of).to_string(),
    }
}

fn kind(word: &str) -> &str {
    tc("kind", word)
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

/// A part of the HUD, "health bars".
fn part(word: &str) -> &str {
    tc("hud", word)
}

/// "model, weapon and effects", each word in the other language.
fn list(words: &str) -> String {
    let (start, last) = words.rsplit_once(" and ").unwrap_or(("", words));
    let start = start.split(", ").filter(|w| !w.is_empty());
    let all: Vec<&str> = start.chain([last]).map(|w| tc("hero", w)).collect();
    all.join(", ")
}

/// What the mod does.
fn does(what: &str) -> String {
    if let Some(heroes) = what
        .strip_prefix("Changes how ")
        .and_then(|w| w.strip_suffix(" and others look"))
        && let Some((a, b)) = heroes.split_once(", ")
    {
        return tf!("Changes how {a}, {b} and others look", a = a, b = b);
    }
    // the hero's name has no apostrophe after it in the other language
    if let Some(rest) = what.strip_prefix("Changes ")
        && let Some((hero, parts)) = rest.split_once("'s ").or_else(|| rest.split_once("' "))
    {
        return tf!("Changes {hero}'s {parts}", hero = hero, parts = list(parts));
    }
    if let Some(of) = what.strip_prefix("Changes the HUD and ") {
        let of = tc("kind", &capital(of)).to_lowercase();
        return tf!("Changes the HUD and {other}", other = of);
    }
    // "Changes the map" and the like are whole lines of the table
    let whole = t(what);
    if whole != what {
        return whole.to_string();
    }
    if let Some(parts) = what.strip_prefix("Changes the ") {
        if let Some((two, _)) = parts.split_once(" and more")
            && let Some((a, b)) = two.split_once(", the ")
        {
            return tf!("Changes the {a}, the {b} and more", a = part(a), b = part(b));
        }
        if let Some((a, b)) = parts.split_once(" and the ") {
            return tf!("Changes the {a} and the {b}", a = part(a), b = part(b));
        }
        return tf!("Changes the {a}", a = part(parts));
    }
    // a mod of files that say nothing is told by their kinds
    kinds(what)
}

/// The name of a mod that has none of its own: "Wraith skin", "HUD mod".
fn title(name: &str) -> String {
    let whole = t(name);
    if whole != name {
        return whole.to_string();
    }
    if let Some(n) = name
        .strip_prefix("Skins for ")
        .and_then(|n| n.strip_suffix(" heroes"))
    {
        return tf!("Skins for {n} heroes", n = n);
    }
    if let Some(heroes) = name.strip_prefix("Skins for ") {
        let heroes = heroes.replace(" and ", ", ");
        return tf!("Skins for {heroes}", heroes = heroes);
    }
    if let Some(n) = name
        .strip_prefix("Mod with ")
        .and_then(|n| n.strip_suffix(" files").or_else(|| n.strip_suffix(" file")))
    {
        return tf!("Mod with {n} files", n = n);
    }
    if let Some(hero) = name.strip_suffix(" skin") {
        return tf!("{hero} skin", hero = hero);
    }
    if let Some(hero) = name.strip_suffix(" effects") {
        return tf!("{hero} effects", hero = hero);
    }
    if let Some(of) = name.strip_suffix(" mod") {
        // "Health bar mod" stands for the health bars
        let of = match of {
            "Health bar" => "health bars".to_string(),
            _ => of.to_ascii_lowercase(),
        };
        return tf!("{part} mod", part = part(&of));
    }
    name.to_string()
}

/// How a mod is shown, for the screen. A name the player typed, one from the list of names or one from inside the
/// file is the mod's own and stays.
pub fn shown(mut shown: Shown) -> Shown {
    if lang() == Lang::En {
        return shown;
    }
    if shown.source == "none" {
        shown.title = title(&shown.title);
    }
    shown.about = about(&shown.about);
    shown
}
