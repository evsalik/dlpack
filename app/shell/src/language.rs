//! The language of the window: what the player chose in the versions panel, else what Windows is set to.

use dlpack_words::Lang;
use std::path::Path;

/// Beside state.json.
const FILE: &str = "language.txt";

/// The choice kept in this folder. None: none was made.
pub fn kept(dir: &Path) -> Option<Lang> {
    Lang::from_code(&std::fs::read_to_string(dir.join(FILE)).ok()?)
}

pub fn keep(dir: &Path, lang: Lang) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(FILE), lang.code());
}

/// Russian where Windows shows itself in Russian, else English.
pub fn of_windows() -> Lang {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        // SAFETY: takes nothing and only answers
        let id = unsafe { GetUserDefaultUILanguage() };
        // the low ten bits name the language, the rest the country
        if id & 0x3ff == 0x19 {
            return Lang::Ru;
        }
    }
    Lang::En
}

/// The language to start in.
pub fn at_start(dir: Option<&Path>) -> Lang {
    dir.and_then(kept).unwrap_or_else(of_windows)
}
