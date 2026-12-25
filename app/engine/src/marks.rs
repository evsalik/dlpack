//! `--marks <file>`: when each step of a start and of an install happened, to see on a real PC where the time goes.
//! Without the flag every call here does nothing.
//!
//! One line of JSON for each step, written at once:
//!
//! ```text
//! {"mark":"main","ms":0.0,"at":1798146000123.4}
//! {"mark":"read: setup","ms":41.7}
//! ```
//!
//! `ms` counts from the first line, which is the start of `main`; `at` is that moment in ms since 1970, so that whoever
//! started the program can tell how long Windows took until then.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Marks {
    file: Mutex<File>,
    began: Instant,
}

static MARKS: OnceLock<Marks> = OnceLock::new();

/// Writes the marks of this run into `file`. `began`: when `main` began. A file that cannot be written means no marks.
pub fn open(file: &Path, began: Instant) {
    let Ok(file) = File::create(file) else { return };
    let marks = Marks {
        file: Mutex::new(file),
        began,
    };
    if MARKS.set(marks).is_ok() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let at = now.saturating_sub(began.elapsed()).as_secs_f64() * 1000.0;
        write(&serde_json::json!({ "mark": "main", "ms": 0.0, "at": at }));
    }
}

pub fn on() -> bool {
    MARKS.get().is_some()
}

/// This step is now.
pub fn mark(name: &str) {
    if let Some(marks) = MARKS.get() {
        let ms = (marks.began.elapsed().as_secs_f64() * 100_000.0).round() / 100.0;
        write(&serde_json::json!({ "mark": name, "ms": ms }));
    }
}

fn write(line: &serde_json::Value) {
    if let Some(marks) = MARKS.get()
        && let Ok(mut file) = marks.file.lock()
    {
        let _ = writeln!(file, "{line}");
    }
}
