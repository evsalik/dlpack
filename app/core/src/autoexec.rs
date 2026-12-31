//! autoexec.cfg (L590-678): the pack's lines in a marked block, then the player's own lines, so theirs win.
use crate::ps::{self, lower_inv};
use regex_lite::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

pub const AUTO_START: &str =
    "// >>> Deadlock pack start (managed by the installer; replaced on every upgrade)";
pub const AUTO_END: &str = "// <<< Deadlock pack end";

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("regex"));
static BIND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^bind\s+"?mwheeldown"?(\s|$)"#).expect("regex"));

/// The two lines of the game's hero icon sizes on the minimap, others and your own. The game's own are 7 and 12.
static ICONS: [(&str, [&str; 2]); 2] = [
    (
        "small",
        [
            "citadel_minimap_player_width 5.5",
            "citadel_minimap_local_player_width 10",
        ],
    ),
    (
        "large",
        [
            "citadel_minimap_player_width 9",
            "citadel_minimap_local_player_width 14",
        ],
    ),
];
static ICON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^"?citadel_minimap_(local_)?player_width"?(\s|$)"#).expect("regex"));
const ICON_MARK: &str = "// replaced by the pack's hero icon size: ";

/// What the pack's block has of the hero icons: "small", "large", or "game" for neither. A player's own lines say
/// nothing here: the row is what the pack writes.
pub fn icons_in_block(text: Option<&str>) -> &'static str {
    let mut inside = false;
    let mut block = String::new();
    for l in ps::split_lines(text.unwrap_or_default()) {
        let t = ps::trim(l);
        if t.starts_with("// >>> Deadlock pack start") {
            inside = true;
        } else if t.starts_with("// <<< Deadlock pack end") {
            inside = false;
        } else if inside {
            block.push_str(l);
            block.push('\n');
        }
    }
    ICONS
        .iter()
        .find(|(_, lines)| lines.iter().all(|l| has_line(Some(&block), l)))
        .map_or("game", |i| i.0)
}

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

/// Has the pack's block.
pub fn has_block(text: &str) -> bool {
    text.contains("// >>> Deadlock pack start")
}

/// The file without the pack: the player's own lines, with a line back that the pack's bind had replaced. `before`:
/// the file as it was before the pack. Where nothing of the player's has changed since, that is the answer; else a
/// line of theirs that the pack had taken over into its block stands first. "" when nothing is left.
pub fn without_pack(text: &str, before: Option<&str>) -> String {
    let lines = |t: &str| -> Vec<String> {
        let own = merge("", Some(t), false, "", "game").text;
        ps::split_lines(&own)
            .into_iter()
            .skip(2)
            .skip_while(|l| ps::trim(l).is_empty())
            .map(String::from)
            .collect()
    };
    let folded = |l: &String| ps::fold(&key(l));
    let filled = |l: &&String| !ps::trim(l).is_empty();
    let mut own = lines(text);
    if let Some(before) = before {
        let mut block: HashSet<String> = HashSet::new();
        let mut inside = false;
        for l in ps::split_lines(text) {
            let t = ps::trim(l);
            if t.starts_with("// >>> Deadlock pack start") {
                inside = true;
            } else if t.starts_with("// <<< Deadlock pack end") {
                inside = false;
            // never taken over from the player: theirs stands commented out meanwhile
            } else if inside && !ICON.is_match(t) {
                block.insert(ps::fold(&key(l)));
            }
        }
        let (taken, theirs): (Vec<String>, Vec<String>) = lines(before)
            .into_iter()
            .filter(|l| filled(&l))
            .partition(|l| block.contains(&folded(l)));
        if own
            .iter()
            .filter(filled)
            .map(folded)
            .eq(theirs.iter().map(folded))
        {
            return before.to_string();
        }
        own.splice(0..0, taken);
    }
    if own.iter().filter(filled).count() == 0 {
        return String::new();
    }
    while own.last().is_some_and(|l| ps::trim(l).is_empty()) {
        own.pop();
    }
    own.join("\r\n") + "\r\n"
}

/// The file from before the pack, whole, and below it the lines added since.
pub fn before_and_since(before: &str, since: &str) -> String {
    if since.is_empty() {
        return before.to_string();
    }
    let end = if before.is_empty() || before.ends_with('\n') {
        ""
    } else {
        "\r\n"
    };
    format!("{before}{end}{since}")
}

pub struct Merged {
    pub text: String,
    pub own_count: usize,
    pub replaced: Vec<String>,
}

/// Merge-Autoexec (L620).
/// `icons`: "small" or "large" writes the hero icon sizes, anything else writes nothing of them.
pub fn merge(
    pack_text: &str,
    user_text: Option<&str>,
    bind_on: bool,
    bind_line: &str,
    icons: &str,
) -> Merged {
    let mut pack: Vec<&str> = if pack_text.is_empty() {
        Vec::new()
    } else {
        ps::split_lines(pack_text)
    };
    while pack.last().is_some_and(|l| ps::trim(l).is_empty()) {
        pack.pop();
    }
    let bind = bind_on && !bind_line.is_empty();
    let icons = ICONS.iter().find(|i| i.0 == icons).map(|i| i.1);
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
        // the player's own sizes: commented out while the pack writes its own, back when it doesn't
        if icons.is_none()
            && let Some(theirs) = t.strip_prefix(ICON_MARK)
        {
            own.push(theirs.to_string());
            continue;
        }
        if icons.is_some() && ICON.is_match(t) {
            own.push(format!("{ICON_MARK}{t}"));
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
    if let Some(lines) = icons {
        out.extend(["", "// hero icons on the minimap"]);
        out.extend(lines);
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
    fn the_file_without_the_pack() {
        let bind = "bind \"mwheeldown\" \"x\"";
        let before = "// mine\nfps_max 0\n\n\nbind mwheeldown +jump\nmine 1";
        let with = |own: &str| merge("fps_max 0\r\npack 1\r\n", Some(own), true, bind, "game").text;
        // nothing of the player's has changed: their file as it was, to the byte
        assert_eq!(without_pack(&with(before), Some(before)), before);
        // a line of theirs is new: their lines, and the one the pack also had
        let more = with(before) + "mine 2\r\n";
        assert_eq!(
            without_pack(&more, Some(before)),
            "fps_max 0\r\n// mine\r\n\r\nbind mwheeldown +jump\r\nmine 1\r\nmine 2\r\n"
        );
        assert_eq!(without_pack(&with(""), None), "");
        assert_eq!(without_pack(&with("mine 1"), None), "mine 1\r\n");
    }

    #[test]
    fn keeps_own_lines_below_the_block() {
        let old = "// >>> Deadlock pack start x\r\nfps_max 1\r\n// <<< Deadlock pack end\r\n\r\n\r\nmine 1\r\nfps_max  0\r\nbind mwheeldown +jump\r\n";
        let m = merge(
            "fps_max 0\r\n\r\n",
            Some(old),
            true,
            "bind \"mwheeldown\" \"x\"",
            "game",
        );
        assert!(m.text.ends_with("// <<< Deadlock pack end\r\n\r\nmine 1\r\n// replaced by the pack bind: bind mwheeldown +jump\r\n"));
        assert_eq!((m.own_count, m.replaced.len()), (2, 1));
    }

    const PACK: &str = "fps_max 0\r\n";

    fn with(own: Option<&str>, icons: &str) -> String {
        merge(PACK, own, false, "", icons).text
    }

    #[test]
    fn hero_icons_are_written_only_when_picked_and_leave_no_line() {
        let plain = with(None, "game");
        assert!(!plain.contains("citadel_minimap"), "{plain}");
        // an empty word, as an app before this had it: nothing either
        assert_eq!(with(None, ""), plain);
        for (pick, others, yours) in [("small", "5.5", "10"), ("large", "9", "14")] {
            let t = with(Some(&plain), pick);
            assert!(
                t.contains(&format!("\r\ncitadel_minimap_player_width {others}\r\n")),
                "{t}"
            );
            assert!(
                t.contains(&format!("\r\ncitadel_minimap_local_player_width {yours}\r\n")),
                "{t}"
            );
            assert_eq!(icons_in_block(Some(&t)), pick);
            // installed again, then back
            assert_eq!(with(Some(&t), pick), t);
            assert_eq!(with(Some(&t), "game"), plain);
        }
        assert_eq!(icons_in_block(Some(&plain)), "game");
    }

    #[test]
    fn the_players_own_icon_sizes_come_back() {
        // one line of theirs is the very line the pack writes
        for before in [
            "mine 1\r\ncitadel_minimap_player_width 5.5\r\nCITADEL_minimap_local_player_width  11\r\n",
            "citadel_minimap_player_width 8\r\n",
        ] {
            assert_eq!(icons_in_block(Some(before)), "game");
            let kept = with(Some(before), "game");
            for l in before.lines() {
                assert!(kept.contains(&format!("\r\n{l}\r\n")), "{kept}");
            }
            let small = with(Some(&kept), "small");
            assert_eq!(icons_in_block(Some(&small)), "small");
            // theirs would come after the pack's and win
            let after = small.split(AUTO_END).nth(1).unwrap();
            assert!(after.lines().all(|l| !l.starts_with("citadel")), "{small}");
            assert_eq!(with(Some(&small), "game"), kept);
            assert_eq!(without_pack(&small, Some(before)), before);
            // without the file from before, their lines all the same
            let left = without_pack(&small, None);
            for l in before.lines() {
                assert!(left.contains(l) && !left.contains("replaced by"), "{left}");
            }
        }
    }
}
