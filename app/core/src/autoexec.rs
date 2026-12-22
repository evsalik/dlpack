//! autoexec.cfg (L590-678): the pack's lines in a marked block, then the player's own lines, so theirs win.
use crate::ps::{self, lower_inv};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

pub const AUTO_START: &str =
    "// >>> Deadlock pack start (managed by the installer; replaced on every upgrade)";
pub const AUTO_END: &str = "// <<< Deadlock pack end";

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("regex"));
static BIND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^bind\s+"?mwheeldown"?(\s|$)"#).expect("regex"));

/// ConvertTo-CfgKey.
fn key(line: &str) -> String {
    lower_inv(&SPACES.replace_all(ps::trim(line), " "))
}

/// Test-CfgHasLine (L596).
pub fn has_line(text: Option<&str>, line: &str) -> bool {
    match text {
        Some(t) if !t.is_empty() && !line.is_empty() => {
            let want = key(line);
            ps::split_lines(t).iter().any(|l| key(l) == want)
        }
        _ => false,
    }
}

pub struct Merged {
    pub text: String,
    pub own_count: usize,
    pub replaced: Vec<String>,
}

/// Merge-Autoexec (L620).
pub fn merge(pack_text: &str, user_text: Option<&str>, bind_on: bool, bind_line: &str) -> Merged {
    let mut pack: Vec<&str> = if pack_text.is_empty() {
        Vec::new()
    } else {
        ps::split_lines(pack_text)
    };
    while pack.last().is_some_and(|l| ps::trim(l).is_empty()) {
        pack.pop();
    }
    let bind = bind_on && !bind_line.is_empty();
    let mut pack_keys: HashSet<String> = pack
        .iter()
        .filter(|l| !ps::trim(l).is_empty())
        .map(|l| ps::fold(&key(l)))
        .collect();
    if bind {
        pack_keys.insert(ps::fold(&key(bind_line)));
    }
    let mut own: Vec<String> = Vec::new();
    let mut replaced = Vec::new();
    let mut in_block = false;
    // without an end line (edited by hand) nothing after the start line may be thrown away
    let has_end = user_text.is_some_and(|t| t.contains("// <<< Deadlock pack end"));
    for l in ps::split_lines(user_text.filter(|t| !t.is_empty()).unwrap_or_default()) {
        if user_text.is_none_or(str::is_empty) {
            break;
        }
        let t = ps::trim(l);
        if t.starts_with("// >>> Deadlock pack start") {
            in_block = has_end;
            continue;
        }
        if t.starts_with("// <<< Deadlock pack end") {
            in_block = false;
            continue;
        }
        if in_block {
            continue;
        }
        if t.is_empty() {
            if own.last().is_some_and(|x| !x.is_empty()) {
                own.push(String::new());
            }
            continue;
        }
        if pack_keys.contains(&ps::fold(&key(l))) {
            continue;
        }
        // the bind is no longer wanted: give the player their own line back
        if !bind_on && let Some(theirs) = t.strip_prefix("// replaced by the pack bind: ") {
            own.push(theirs.to_string());
            continue;
        }
        if bind_on && BIND.is_match(t) {
            replaced.push(t.to_string());
            own.push(format!("// replaced by the pack bind: {t}"));
            continue;
        }
        own.push(l.to_string());
    }
    while own.last().is_some_and(String::is_empty) {
        own.pop();
    }
    let own_count = own.iter().filter(|l| !ps::trim(l).is_empty()).count();
    let mut out: Vec<&str> = vec![AUTO_START];
    out.extend(&pack);
    if bind {
        out.extend(["", "// mouse wheel down: instant air dash + bhop", bind_line]);
    }
    out.push(AUTO_END);
    if !own.is_empty() {
        out.push("");
        out.extend(own.iter().map(String::as_str));
    }
    Merged {
        text: out.join("\r\n") + "\r\n",
        own_count,
        replaced,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_own_lines_below_the_block() {
        let old = "// >>> Deadlock pack start x\r\nfps_max 1\r\n// <<< Deadlock pack end\r\n\r\n\r\nmine 1\r\nfps_max  0\r\nbind mwheeldown +jump\r\n";
        let m = merge("fps_max 0\r\n\r\n", Some(old), true, "bind \"mwheeldown\" \"x\"");
        assert!(m.text.ends_with("// <<< Deadlock pack end\r\n\r\nmine 1\r\n// replaced by the pack bind: bind mwheeldown +jump\r\n"));
        assert_eq!((m.own_count, m.replaced.len()), (2, 1));
    }
}
