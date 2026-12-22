//! CHANGELOG.txt as display blocks (Get-ChangelogBlocks): version lines, "Exact changes" headings and bullets
//! with their wrapped lines joined. Nothing is dropped.
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Block {
    /// "head", "sub" or "item".
    pub kind: &'static str,
    pub text: String,
    /// After the version number on a "head" line.
    pub rest: String,
    /// Indent depth, 0 to 2.
    pub level: u8,
    /// Under "Exact changes".
    pub exact: bool,
    /// The sign drawn before an item; empty for none.
    pub glyph: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Changelog {
    pub title: String,
    pub blocks: Vec<Block>,
}

/// The bullet's sign and the text after it, for lines like "- text" or "+ text".
fn bullet(line: &str) -> Option<(char, &str)> {
    let mut chars = line.chars();
    let sign = chars.next().filter(|c| matches!(c, '-' | '~' | '+' | '*'))?;
    let rest = chars.as_str();
    let text = rest.trim_start();
    (text.len() < rest.len()).then_some((sign, text))
}

fn is_exact_heading(line: &str) -> bool {
    let Some(head) = line.get(..13).filter(|h| h.eq_ignore_ascii_case("exact changes")) else {
        return false;
    };
    let rest = &line[head.len()..];
    if rest
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        return false;
    }
    // nothing after a colon
    rest.find(':').is_none_or(|i| i == rest.len() - 1)
}

pub fn blocks(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    // The indent of the item that a following, deeper line belongs to.
    let mut last: Option<usize> = None;
    let mut exact = false;
    let level_of = |level: u8, exact: bool| {
        if exact { level.saturating_sub(1) } else { level }
    };
    for raw in text.lines() {
        let line = raw.trim_end();
        if line.trim().is_empty() {
            last = None;
            continue;
        }
        let trimmed = line.trim_start();
        let indent = line.chars().count() - trimmed.chars().count();
        if indent > 0 && is_exact_heading(trimmed) {
            out.push(Block {
                kind: "sub",
                text: trimmed.trim_end_matches(':').to_string(),
                exact: true,
                ..Block::default()
            });
            exact = true;
            last = None;
            continue;
        }
        let mark = bullet(trimmed);
        if indent == 0 && mark.is_none() {
            let (version, rest) = trimmed.split_once(char::is_whitespace).unwrap_or((trimmed, ""));
            out.push(Block {
                kind: "head",
                text: version.to_string(),
                rest: rest.trim_start().to_string(),
                ..Block::default()
            });
            exact = false;
            last = None;
            continue;
        }
        let (level, sign, body) = match mark {
            Some((sign, body)) => (
                (if indent == 0 {
                    0
                } else if indent <= 4 {
                    1
                } else {
                    2
                }),
                Some(sign),
                body,
            ),
            None => {
                if last.is_some_and(|i| indent > i)
                    && let Some(item) = out.last_mut()
                {
                    item.text.push(' ');
                    item.text.push_str(trimmed);
                    continue;
                }
                (
                    (if indent <= 2 {
                        0
                    } else if indent <= 4 {
                        1
                    } else {
                        2
                    }),
                    None,
                    trimmed,
                )
            }
        };
        let glyph = match sign {
            Some(c @ ('+' | '~')) => c.to_string(),
            None if exact => String::new(),
            _ => "\u{2022}".to_string(),
        };
        out.push(Block {
            kind: "item",
            text: body.to_string(),
            level: level_of(level, exact),
            exact,
            glyph,
            ..Block::default()
        });
        last = Some(indent);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_bullets_and_exact_changes() {
        let log = "2.0 (1 May)\r\n- One thing that is\r\n  on two lines\r\n  Exact changes:\r\n    + a file\r\n        more of it\r\n    ~ installer: x\r\n  plain\r\n\r\n1.0\r\n* star\r\n  - deeper\r\n";
        let b = blocks(log);
        let seen: Vec<(&str, &str, u8, &str)> = b
            .iter()
            .map(|b| (b.kind, b.text.as_str(), b.level, b.glyph.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                ("head", "2.0", 0, ""),
                ("item", "One thing that is on two lines", 0, "\u{2022}"),
                ("sub", "Exact changes", 0, ""),
                ("item", "a file more of it", 0, "+"),
                ("item", "installer: x", 0, "~"),
                ("item", "plain", 0, ""),
                ("head", "1.0", 0, ""),
                ("item", "star", 0, "\u{2022}"),
                ("item", "deeper", 1, "\u{2022}"),
            ]
        );
        assert_eq!(b[0].rest, "(1 May)");
        assert!(blocks("").is_empty());
    }

    #[test]
    fn heading_needs_an_indent_and_nothing_after_the_colon() {
        assert!(is_exact_heading("Exact changes:"));
        assert!(is_exact_heading("exact changes (files):"));
        assert!(!is_exact_heading("Exact changes: none"));
        assert!(!is_exact_heading("Exact changesets"));
        assert!(!is_exact_heading("Exa"));
    }
}
