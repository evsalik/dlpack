//! A setup from the clipboard.

use dlpack_text::Command;
use gpui::{App, ClipboardKind, Div, KeyDownEvent, Stateful, Window, prelude::*};

/// The clipboard's text, for `Act::Paste(Some(..))`: the answer to `Effect::ReadClipboard`. Empty when there is
/// no text in it, and the panel then says so.
pub fn clipboard_text(cx: &App) -> String {
    cx.read_clipboard(ClipboardKind::Standard)
        .and_then(|item| item.text())
        .unwrap_or_default()
}

/// Ctrl+V anywhere in the window.
pub trait PasteAnywhere: Sized {
    /// For the window's outermost element (`kit::root`). `f` gets the clipboard's text: send
    /// `Action::Flow(Act::Paste(Some(text)))`. A box for typing comes first: it calls `cx.stop_propagation()`
    /// for the keys it takes.
    fn on_paste(self, f: impl Fn(&String, &mut Window, &mut App) + 'static) -> Self;
}

impl PasteAnywhere for Stateful<Div> {
    fn on_paste(self, f: impl Fn(&String, &mut Window, &mut App) + 'static) -> Self {
        self.on_key_down(move |ev: &KeyDownEvent, window, cx| {
            if !ev.is_held && Command::of(&ev.keystroke) == Some(Command::Paste) {
                cx.stop_propagation();
                f(&clipboard_text(cx), window, cx);
            }
        })
    }
}
