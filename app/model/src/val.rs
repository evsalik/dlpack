//! A value of a setting: a word or a number, as the page's JavaScript held them.

use serde::{Deserialize, Serialize};
use std::fmt;

/// What a setting is set to. Most are words ("brighter"); the mip bias, the voice volume and the field of view are
/// numbers.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum Val {
    Num(f64),
    Text(String),
}

impl Val {
    pub fn text(s: &str) -> Val {
        Val::Text(s.to_string())
    }

    /// The number, also of a word that is one ("4").
    pub fn num(&self) -> Option<f64> {
        match self {
            Val::Num(n) => Some(*n),
            Val::Text(t) => t.trim().parse().ok(),
        }
    }

    /// The word, None for a number.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Val::Text(t) => Some(t),
            Val::Num(_) => None,
        }
    }

    /// Whether both read the same: 4 and "4" do. The page compared choices this way wherever a value came out of
    /// the document.
    pub fn same(&self, other: &Val) -> bool {
        self.to_string() == other.to_string()
    }

    pub fn is(&self, word: &str) -> bool {
        matches!(self, Val::Text(t) if t == word)
    }
}

/// As JavaScript writes it: 4 for 4.0, 2.4 for 2.4.
impl fmt::Display for Val {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Val::Num(n) => write!(f, "{n}"),
            Val::Text(t) => f.write_str(t),
        }
    }
}

impl From<&str> for Val {
    fn from(s: &str) -> Val {
        Val::Text(s.to_string())
    }
}

impl From<String> for Val {
    fn from(s: String) -> Val {
        Val::Text(s)
    }
}

impl From<f64> for Val {
    fn from(n: f64) -> Val {
        Val::Num(n)
    }
}

impl From<i32> for Val {
    fn from(n: i32) -> Val {
        Val::Num(f64::from(n))
    }
}
