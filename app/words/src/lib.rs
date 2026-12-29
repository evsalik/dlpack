//! The words of the window in a second language.
//!
//! The English line in the source is the key: `t("Install")` gives "Install", or its Russian line when Russian is
//! set. A line with values in it is a template, `tf!("about {fps} FPS", fps = x)`, so that the other language can
//! put them in another order. In a Russian line `{n} {мод|мода|модов}` takes the form that fits the number: of the
//! value called `n`, else of the last value before it.
//!
//! The tables are `ru/*.txt`: English, a tab, Russian. `\n` is a new line. A line that starts with `#` is a note.
//! A word that needs another Russian line in one place has a key `place::Word` and is asked for with `tc`.
//!
//! What is logged, copied into a report or compared by the program stays English: translate at the edge.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Ru,
}

impl Lang {
    /// "en" or "ru", as the command line and the kept choice write it.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        match code.trim() {
            "en" => Some(Lang::En),
            "ru" => Some(Lang::Ru),
            _ => None,
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::Ru,
        _ => Lang::En,
    }
}

const TABLES: &[&str] = &[
    include_str!("../ru/model.txt"),
    include_str!("../ru/flows.txt"),
    include_str!("../ru/full.txt"),
    include_str!("../ru/shell.txt"),
    include_str!("../ru/window.txt"),
    include_str!("../ru/pack.txt"),
];

/// Every line of the tables as (English, Russian).
pub fn lines() -> impl Iterator<Item = (String, String)> {
    TABLES.iter().flat_map(|t| t.lines()).filter_map(|line| {
        if line.starts_with('#') {
            return None;
        }
        let (en, ru) = line.split_once('\t')?;
        Some((unescape(en), unescape(ru)))
    })
}

fn unescape(s: &str) -> String {
    s.replace("\\n", "\n")
}

fn russian() -> &'static HashMap<String, String> {
    static RU: OnceLock<HashMap<String, String>> = OnceLock::new();
    RU.get_or_init(|| lines().collect())
}

/// The line in the language that is set; the English one where there is no other.
pub fn t(en: &str) -> &str {
    match lang() {
        Lang::En => en,
        Lang::Ru => russian().get(en).map_or(en, String::as_str),
    }
}

/// [`t`] for a word that is said differently in one place: the table's key is `place::Word`.
pub fn tc<'a>(place: &str, en: &'a str) -> &'a str {
    match lang() {
        Lang::En => en,
        Lang::Ru => match russian().get(&format!("{place}::{en}")) {
            Some(ru) => ru,
            None => t(en),
        },
    }
}

/// A template with its values put in. Use it through [`tf!`].
pub fn fill(template: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    // the number a form of a word goes by, where no value is called `n`
    let named = values
        .iter()
        .find(|(name, _)| *name == "n")
        .map(|(_, v)| v.as_str());
    let mut last = None;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            rest = &rest[open..];
            break;
        };
        let inside = &rest[open + 1..open + close];
        if let Some((_, value)) = values.iter().find(|(name, _)| *name == inside) {
            out.push_str(value);
            if number(value).is_some() {
                last = Some(value.as_str());
            }
        } else if inside.contains('|') {
            let n = named.or(last).or_else(|| {
                values
                    .iter()
                    .map(|(_, v)| v.as_str())
                    .find(|v| number(v).is_some())
            });
            out.push_str(form(n.and_then(number).unwrap_or(0), inside));
        } else {
            out.push_str(&rest[open..=open + close]);
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

fn number(s: &str) -> Option<u64> {
    s.parse().ok()
}

/// The form of a word for `n`: "мод|мода|модов" for 1, 2 and 5.
fn form(n: u64, forms: &str) -> &str {
    let mut all = forms.split('|');
    let one = all.next().unwrap_or("");
    let few = all.next().unwrap_or(one);
    let many = all.next().unwrap_or(few);
    match (n % 10, n % 100) {
        (_, 11..=14) => many,
        (1, _) => one,
        (2..=4, _) => few,
        _ => many,
    }
}

/// A template in the language that is set, with its values:
/// `tf!("{n} mods", n = count)`. The template is a literal, so that the test of the tables finds it.
#[macro_export]
macro_rules! tf {
    ($template:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::fill($crate::t($template), &[$((stringify!($name), $value.to_string())),+])
    };
}
