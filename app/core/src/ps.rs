//! Small helpers that behave like the PowerShell 5.1 operations the script relies on.
use serde_json::Value;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};

/// `-eq` / `-ieq` on strings: case does not count.
pub fn eq_ci(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() {
        // nearly always, and it takes no memory: reading a PC asks it very often
        return a.eq_ignore_ascii_case(b);
    }
    a.to_lowercase() == b.to_lowercase()
}

/// Read-TextFile (L209): a BOM picks UTF-8, UTF-16 or UTF-32 and is dropped, else UTF-8; bad bytes become U+FFFD.
/// `None` when the path is not a file.
pub fn read_text(path: &Path) -> Option<String> {
    Some(read_text_bytes(path)?.0)
}

/// `Read-TextFile` (L222): the text, and whether the file is not UTF-8 (an ANSI file from an old Notepad) and was
/// read byte for byte, so that `encode` can write it back unchanged.
pub fn read_text_bytes(path: &Path) -> Option<(String, bool)> {
    if !path.is_file() {
        return None;
    }
    let b = std::fs::read(path).ok()?;
    let utf16 = b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]);
    if !utf16 && std::str::from_utf8(&b).is_err() {
        return Some((b.iter().map(|&c| char::from(c)).collect(), true));
    }
    Some((decode(&b), false))
}

/// `Write-TextFile`'s bytes (L236): UTF-8, or byte for byte for a file that was read that way and still can be.
pub fn encode(text: &str, byte_file: bool) -> Vec<u8> {
    if byte_file && text.chars().all(|c| u32::from(c) <= 0xFF) {
        text.chars().map(|c| c as u8).collect()
    } else {
        text.as_bytes().to_vec()
    }
}

pub fn decode(b: &[u8]) -> String {
    let utf16 = |b: &[u8], le: bool| {
        let u: Vec<u16> = b
            .chunks(2)
            .map(|c| {
                if c.len() < 2 {
                    0xFFFD
                } else if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16_lossy(&u)
    };
    let utf32 = |b: &[u8], le: bool| {
        b.chunks(4)
            .map(|c| match <[u8; 4]>::try_from(c) {
                Ok(a) => char::from_u32(if le {
                    u32::from_le_bytes(a)
                } else {
                    u32::from_be_bytes(a)
                })
                .unwrap_or('\u{FFFD}'),
                Err(_) => '\u{FFFD}',
            })
            .collect()
    };
    if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(r).into_owned()
    } else if let Some(r) = b.strip_prefix(&[0xFF, 0xFE, 0, 0]) {
        utf32(r, true)
    } else if let Some(r) = b.strip_prefix(&[0, 0, 0xFE, 0xFF]) {
        utf32(r, false)
    } else if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) {
        utf16(r, true)
    } else if let Some(r) = b.strip_prefix(&[0xFE, 0xFF]) {
        utf16(r, false)
    } else {
        String::from_utf8_lossy(b).into_owned()
    }
}

/// Join-Path: every `\` or `/` in `rel` is a separator, on any system.
pub fn pj(base: &Path, rel: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in rel.split(['\\', '/']).filter(|s| !s.is_empty()) {
        p.push(part);
    }
    p
}

/// The path as the script prints it.
pub fn show(p: &Path) -> String {
    p.display().to_string()
}

/// ConvertTo-Comparable (L231): "true"/"1", "false"/"0", and numbers compare by value.
pub fn comparable(v: &str) -> String {
    let s = v.trim().to_lowercase();
    match s.as_str() {
        "true" => return "1".into(),
        "false" => return "0".into(),
        _ => {}
    }
    // .NET Framework's float parse: digits, one point, exponent; not "nan", "inf" or hex.
    let plain = !s.is_empty()
        && s.chars().all(|c| c.is_ascii_digit() || "+-.e".contains(c))
        && s.chars().any(|c| c.is_ascii_digit());
    if plain
        && let Ok(d) = s.parse::<f64>()
        && d.is_finite()
    {
        return format!("{}", if d == 0.0 { 0.0 } else { d });
    }
    s
}

pub fn same_value(a: &str, b: &str) -> bool {
    comparable(a).to_lowercase() == comparable(b).to_lowercase()
}

/// `.Trim()` in .NET: Unicode white space.
pub fn trim(s: &str) -> &str {
    s.trim_matches(char::is_whitespace)
}

/// `-split "`r?`n"`.
pub fn split_lines(s: &str) -> Vec<&str> {
    s.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect()
}

/// The key `[StringComparer]::OrdinalIgnoreCase` compares by: each character upper-cased on its own.
pub fn fold(s: &str) -> String {
    // nearly every name is plain ASCII, and whole lists of game files come through here
    if s.is_ascii() {
        return s.to_ascii_uppercase();
    }
    s.chars()
        .map(|c| {
            let mut u = c.to_uppercase();
            match (u.next(), u.next()) {
                (Some(f), None) => f,
                _ => c,
            }
        })
        .collect()
}

/// `.ToLowerInvariant()`: one character at a time.
pub fn lower_inv(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    s.chars()
        .map(|c| {
            let mut l = c.to_lowercase();
            match (l.next(), l.next()) {
                (Some(f), None) => f,
                _ => c,
            }
        })
        .collect()
}

/// A case-insensitive dictionary that keeps insertion order. As in .NET, a key keeps the spelling it was first
/// added with and the last value wins.
#[derive(Clone, Debug)]
pub struct CiMap<V> {
    items: Vec<(String, V)>,
    index: HashMap<String, usize>,
}

/// A case-insensitive set of game paths that keeps insertion order.
pub type CiSet = CiMap<()>;

impl<V> Default for CiMap<V> {
    fn default() -> Self {
        CiMap {
            items: Vec::new(),
            index: HashMap::new(),
        }
    }
}

impl<V> CiMap<V> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn insert(&mut self, key: impl Into<String>, value: V) {
        let key = key.into();
        match self.index.entry(fold(&key)) {
            Entry::Occupied(e) => self.items[*e.get()].1 = value,
            Entry::Vacant(e) => {
                e.insert(self.items.len());
                self.items.push((key, value));
            }
        }
    }
    pub fn get(&self, key: &str) -> Option<&V> {
        self.index.get(&fold(key)).map(|&i| &self.items[i].1)
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        match self.index.get(&fold(key)) {
            Some(&i) => Some(&mut self.items[i].1),
            None => None,
        }
    }
    pub fn contains(&self, key: &str) -> bool {
        self.index.contains_key(&fold(key))
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.items.iter().map(|(k, v)| (k.as_str(), v))
    }
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.items.iter().map(|(k, _)| k.as_str())
    }
    /// How many keys are in both. (The index has them ready to compare: lists of game files are held against each
    /// other dozens of times.)
    pub fn shared<W>(&self, other: &CiMap<W>) -> usize {
        if self.len() > other.len() {
            return other.shared(self);
        }
        self.index.keys().filter(|k| other.index.contains_key(*k)).count()
    }
    /// Only the keys.
    pub fn into_set(self) -> CiSet {
        CiMap {
            items: self.items.into_iter().map(|(k, _)| (k, ())).collect(),
            index: self.index,
        }
    }
}

impl<V, K: Into<String>> FromIterator<(K, V)> for CiMap<V> {
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        let mut m = CiMap::new();
        for (k, v) in iter {
            m.insert(k, v);
        }
        m
    }
}

/// A property of a JSON object, by name without regard to case, as PowerShell finds it.
pub fn prop<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    let o = v.as_object()?;
    o.get(name)
        .or_else(|| o.iter().find(|(k, _)| eq_ci(k, name)).map(|(_, v)| v))
}

/// `[string]$x` for a value from JSON (missing and null give "").
pub fn str_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => if *b { "True" } else { "False" }.into(),
        Some(Value::Array(a)) => a.iter().map(|x| str_of(Some(x))).collect::<Vec<_>>().join(" "),
        Some(x) => x.to_string(),
    }
}

/// `[long]$x`. `None` where PowerShell would throw.
pub fn long_of(v: Option<&Value>) -> Option<i64> {
    match v {
        None | Some(Value::Null) => Some(0),
        Some(Value::Bool(b)) => Some(*b as i64),
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f.round_ties_even() as i64)),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() { Some(0) } else { t.parse().ok() }
        }
        _ => None,
    }
}

/// `if ($x)` for a value from JSON.
pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => match a.len() {
            0 => false,
            1 => truthy(a.first()),
            _ => true,
        },
        Some(Value::Object(_)) => true,
    }
}

/// `@($x)` for a value from JSON; missing and null give an empty list.
pub fn list(v: Option<&Value>) -> Vec<&Value> {
    match v {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a.iter().collect(),
        Some(x) => vec![x],
    }
}

#[derive(Clone, Debug)]
pub struct DirItem {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub len: u64,
}

/// `Get-ChildItem -Force` on Windows: folders first, then files, each in NTFS name order.
pub fn dir_items(dir: &Path) -> std::io::Result<Vec<DirItem>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let path = e.path();
        let meta = std::fs::metadata(&path).or_else(|_| e.metadata())?;
        out.push(DirItem {
            name: e.file_name().to_string_lossy().into_owned(),
            is_dir: meta.is_dir(),
            len: if meta.is_dir() { 0 } else { meta.len() },
            path,
        });
    }
    out.sort_by_cached_key(|i| (!i.is_dir, fold(&i.name).encode_utf16().collect::<Vec<u16>>()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_does_not_count_in_any_alphabet() {
        assert!(eq_ci("r_Shadows", "R_SHADOWS") && eq_ci("", "") && eq_ci("Игры", "ИГРЫ"));
        // one side may be plain where the other is not: this K is the sign for kelvin
        assert!(eq_ci("k", "\u{212a}") && eq_ci("\u{212a}", "K"));
        assert!(!eq_ci("a", "b") && !eq_ci("a", "ab") && !eq_ci("[", "{") && !eq_ci("a", "ä"));
    }

    #[test]
    fn compares_like_the_script() {
        assert!(same_value("true", "1") && same_value(" 2.0 ", "2") && same_value("ABC", "abc"));
        assert!(!same_value("0", "1") && !same_value("nan", "0"));
    }

    #[test]
    fn plain_names_take_a_shorter_way_to_the_same_letters() {
        let plain: String = (0..128u8).map(char::from).collect();
        let long = format!("{plain}Ä");
        assert_eq!(lower_inv(&long), lower_inv(&plain) + "ä");
        assert_eq!(fold(&long), fold(&plain) + "Ä");
    }

    #[test]
    fn counts_the_keys_two_lists_share() {
        let a: CiMap<u32> = [("a/B", 1), ("Größe", 2), ("c", 3)].into_iter().collect();
        let b: CiSet = ["A/b", "GRößE", "d", "e"].map(|k| (k, ())).into_iter().collect();
        assert_eq!((a.shared(&b), b.shared(&a), a.shared(&a)), (2, 2, 3));
        assert_eq!(a.shared(&CiSet::new()), 0);
        let set = a.into_set();
        assert_eq!(set.keys().collect::<Vec<_>>(), ["a/B", "Größe", "c"]);
        assert!(set.contains("C") && set.len() == 3);
    }
}
