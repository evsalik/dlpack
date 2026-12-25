//! The keys of the clipboard.

use gpui::Keystroke;

/// What Ctrl with a letter asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Copy,
    Paste,
    /// Ctrl+A: mark everything.
    All,
}

impl Command {
    /// The letters by their key, so that they work on a Russian keyboard too. Ctrl+Insert and Shift+Insert are
    /// Windows' older keys for the same.
    pub fn of(key: &Keystroke) -> Option<Command> {
        let m = key.modifiers;
        if m.alt || m.platform || m.control == m.shift {
            return None;
        }
        match (key.key.as_str(), m.control) {
            ("c" | "с" | "insert", true) => Some(Command::Copy),
            ("v" | "м", true) | ("insert", false) => Some(Command::Paste),
            ("a" | "ф", true) => Some(Command::All),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_clipboards_keys() {
        let of = |keys: &'static str| Command::of(&Keystroke::parse(keys).expect(keys));
        assert_eq!(of("ctrl-v"), Some(Command::Paste));
        assert_eq!(of("ctrl-м"), Some(Command::Paste));
        assert_eq!(of("shift-insert"), Some(Command::Paste));
        assert_eq!(of("ctrl-insert"), Some(Command::Copy));
        assert_eq!(of("ctrl-c"), Some(Command::Copy));
        assert_eq!(of("ctrl-a"), Some(Command::All));
        for other in ["v", "shift-v", "ctrl-alt-v", "ctrl-shift-v", "insert", "ctrl-x"] {
            assert_eq!(of(other), None, "{other}");
        }
    }
}
