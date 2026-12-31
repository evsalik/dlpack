//! video.txt (L531-584). Setting names are case-sensitive where the script keeps them in an ordered dictionary.
use crate::ps::{self, fold};
use regex_lite::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

pub static LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^(\s*)"([^"]+)"(\s+)"([^"]*)"(.*)$"#).expect("regex"));

/// An ordered dictionary with case-sensitive keys, as .NET's OrderedDictionary.
#[derive(Debug, Clone, Default)]
pub struct Values(Vec<(String, String)>);

impl Values {
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e.1 = value,
            None => self.0.push((key, value)),
        }
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// Read-VideoTxt (L531).
pub fn read(text: Option<&str>) -> Values {
    let mut out = Values::default();
    for line in ps::split_lines(text.unwrap_or_default()) {
        if let Some(m) = LINE.captures(line) {
            out.set(&m[2], &m[4]);
        }
    }
    out
}

/// Merge-VideoTxt (L542): the pack's file with values replaced or added and some lines dropped.
pub fn merge(pack: &str, set: &Values, remove: &[String]) -> String {
    let nl = if pack.contains("\r\n") { "\r\n" } else { "\n" };
    let removed: HashSet<String> = remove.iter().filter(|r| !r.is_empty()).map(|r| fold(r)).collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for line in ps::split_lines(pack) {
        let Some(m) = LINE.captures(line) else {
            out.push(line.to_string());
            continue;
        };
        let key = &m[2];
        if removed.contains(&fold(key)) {
            continue;
        }
        match set.get(key) {
            Some(v) => {
                seen.insert(fold(key));
                out.push(format!("{}\"{}\"{}\"{}\"{}", &m[1], key, &m[3], v, &m[5]));
            }
            None => out.push(line.to_string()),
        }
    }
    let at = out
        .iter()
        .position(|l| LINE.captures(l).is_some_and(|m| ps::eq_ci(&m[2], "Version")))
        .or_else(|| out.iter().position(|l| ps::trim(l) == "{"))
        .map_or(out.len(), |i| i + 1);
    let extra: Vec<String> = set
        .iter()
        .filter(|(k, _)| !seen.contains(&fold(k)) && !removed.contains(&fold(k)))
        .map(|(k, v)| format!("\t\"{k}\"\t\t\"{v}\""))
        .collect();
    out.splice(at..at, extra);
    out.join(nl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_in_place_and_adds_after_version() {
        let pack = "\"video.cfg\"\r\n{\r\n\t\"Version\"\t\t\"15\"\r\n\t\"a\"\t\t\"1\"\r\n\t\"gone\"\t\t\"1\"\r\n}\r\n";
        let mut set = Values::default();
        set.set("a", "2");
        set.set("new", "3");
        let out = merge(pack, &set, &["Gone".into()]);
        assert_eq!(
            out,
            "\"video.cfg\"\r\n{\r\n\t\"Version\"\t\t\"15\"\r\n\t\"new\"\t\t\"3\"\r\n\t\"a\"\t\t\"2\"\r\n}\r\n"
        );
    }

    #[test]
    fn a_file_without_a_version_line_gets_added_lines_right_after_the_bracket() {
        let pack = "\"video.cfg\"\n{\n\t\"a\"\t\t\"1\"\n}\n";
        let mut set = Values::default();
        set.set("new", "3");
        assert_eq!(
            merge(pack, &set, &[]),
            "\"video.cfg\"\n{\n\t\"new\"\t\t\"3\"\n\t\"a\"\t\t\"1\"\n}\n"
        );
    }
}
