//! `ConvertTo-Json` as Windows PowerShell 5.1 writes it, for the two records the script keeps in the game folder.
use serde_json::Value;

/// The text of `value`, lines ending in CRLF, without a final line end.
pub fn to_json(value: &Value) -> String {
    #[cfg(feature = "test-hooks")]
    if super::hooks::powershell7() {
        // PowerShell 7, which the tests run on away from Windows, indents by two and keeps empty lists on a line.
        let text = serde_json::to_string_pretty(value).unwrap_or_default();
        return if cfg!(windows) {
            text.replace('\n', "\r\n")
        } else {
            text
        };
    }
    let mut out = String::new();
    put(&mut out, value, 0);
    out
}

fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            '<' | '>' | '&' | '\'' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", u32::from(c)))
            }
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn line(out: &mut String, indent: usize) {
    out.push_str("\r\n");
    out.extend(std::iter::repeat_n(' ', indent));
}

fn empty(out: &mut String, open: char, close: char, column: usize) {
    out.push(open);
    out.push_str("\r\n");
    line(out, column);
    out.push(close);
}

/// `column` is where the value starts; its members are indented four more.
fn put(out: &mut String, value: &Value, column: usize) {
    let inner = column + 4;
    match value {
        // of an empty list or object Windows PowerShell leaves the line between the brackets without any spaces
        Value::Object(o) if o.is_empty() => empty(out, '{', '}', column),
        Value::Array(a) if a.is_empty() => empty(out, '[', ']', column),
        Value::Object(o) => {
            out.push('{');
            line(out, inner);
            for (i, (k, v)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                    line(out, inner);
                }
                let mut key = String::new();
                string(&mut key, k);
                out.push_str(&key);
                out.push_str(":  ");
                put(out, v, inner + key.encode_utf16().count() + 3);
            }
            line(out, column);
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            line(out, inner);
            for (i, v) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                    line(out, inner);
                }
                put(out, v, inner);
            }
            line(out, column);
            out.push(']');
        }
        Value::String(s) => string(out, s),
        other => out.push_str(&other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn indents_like_windows_powershell() {
        let v = json!({"note": "a's <b>", "graphics": {"textures": "min"}, "records": [], "list": [{"pos": 5}], "off": false});
        let want = [
            "{",
            "    \"note\":  \"a\\u0027s \\u003cb\\u003e\",",
            "    \"graphics\":  {",
            "                     \"textures\":  \"min\"",
            "                 },",
            "    \"records\":  [",
            "",
            "                ],",
            "    \"list\":  [",
            "                 {",
            "                     \"pos\":  5",
            "                 }",
            "             ],",
            "    \"off\":  false",
            "}",
        ]
        .join("\r\n");
        assert_eq!(to_json(&v), want);
    }

    /// The map record of a Project Sol install without the Low detail map, byte for byte as Windows PowerShell 5.1
    /// writes it: 1124 bytes, and nothing on the two lines inside the empty lists.
    #[test]
    fn empty_lists_in_the_map_record_as_windows_powershell_writes_them() {
        let map = |bytes: u32, md5: &str| json!({"sol": "1.2", "bytes": bytes, "origMd5": md5, "origBytes": bytes, "patch": "", "records": []});
        let v = json!({
            "note": "Written by the Deadlock Pack installer: Project Sol maps it installed, and what it changed in them.",
            "sol": "1.2",
            "maps": {
                "dl_midtown": map(69392, "72A93294191DD2A2891B080094A92721"),
                "dl_hideout": map(47424, "3DD2142FB685BD04516FDEB8BECC003D"),
            },
        });
        let want = [
            "{",
            "    \"note\":  \"Written by the Deadlock Pack installer: Project Sol maps it installed, and what it changed in them.\",",
            "    \"sol\":  \"1.2\",",
            "    \"maps\":  {",
            "                 \"dl_midtown\":  {",
            "                                    \"sol\":  \"1.2\",",
            "                                    \"bytes\":  69392,",
            "                                    \"origMd5\":  \"72A93294191DD2A2891B080094A92721\",",
            "                                    \"origBytes\":  69392,",
            "                                    \"patch\":  \"\",",
            "                                    \"records\":  [",
            "",
            "                                                ]",
            "                                },",
            "                 \"dl_hideout\":  {",
            "                                    \"sol\":  \"1.2\",",
            "                                    \"bytes\":  47424,",
            "                                    \"origMd5\":  \"3DD2142FB685BD04516FDEB8BECC003D\",",
            "                                    \"origBytes\":  47424,",
            "                                    \"patch\":  \"\",",
            "                                    \"records\":  [",
            "",
            "                                                ]",
            "                                }",
            "             }",
            "}",
        ]
        .join("\r\n")
            + "\r\n";
        let text = to_json(&v) + "\r\n";
        assert_eq!(text, want);
        assert_eq!(text.len(), 1124);
    }

    #[test]
    fn empty_objects_and_nested_empty_lists() {
        assert_eq!(to_json(&json!({})), "{\r\n\r\n}");
        assert_eq!(to_json(&json!([])), "[\r\n\r\n]");
        let v = json!({"graphics": {}, "list": [[]]});
        let want = [
            "{",
            "    \"graphics\":  {",
            "",
            "                 },",
            "    \"list\":  [",
            "                 [",
            "",
            "                 ]",
            "             ]",
            "}",
        ]
        .join("\r\n");
        assert_eq!(to_json(&v), want);
    }
}
