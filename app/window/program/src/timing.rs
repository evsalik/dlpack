//! `--timing <file>`: when the window made its pictures, for the test on a real screen. A film of the screen shows
//! which refreshes brought nothing new, but not whose fault that was: the window came late with a picture, or it
//! was in time and Windows did not show it.
//!
//! One line of JSON for each movement, written once everything stands still:
//!
//! ```text
//! {"at": 1798146000123.4, "began": [0.0, 6.1, 12.2], "took": [2.1, 1.9, 2.0]}
//! ```
//!
//! `at` is the first picture's beginning in ms since 1970, `began` the beginning of each picture in ms after that,
//! `took` how long it was in the making, until it was handed to Windows.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub struct Timing {
    file: File,
    movement: Option<Movement>,
}

struct Movement {
    /// ms since 1970.
    at: f64,
    first: Instant,
    began: Vec<f64>,
    took: Vec<f64>,
}

fn ms(from: Instant, to: Instant) -> f64 {
    let ms = to.saturating_duration_since(from).as_secs_f64() * 1000.0;
    (ms * 100.0).round() / 100.0
}

impl Timing {
    /// None if the file cannot be written: the window opens without it.
    pub fn new(file: &Path) -> Option<Timing> {
        let file = File::create(file).ok()?;
        Some(Timing { file, movement: None })
    }

    /// A picture was made from `began` to `ended`. `moving`: more will follow by themselves.
    pub fn picture(&mut self, began: Instant, ended: Instant, moving: bool) {
        let movement = self.movement.get_or_insert_with(|| {
            let ago = ended.saturating_duration_since(began);
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
            Movement {
                at: now.saturating_sub(ago).as_secs_f64() * 1000.0,
                first: began,
                began: Vec::new(),
                took: Vec::new(),
            }
        });
        movement.began.push(ms(movement.first, began));
        movement.took.push(ms(began, ended));
        // while something moves nothing is written: that would take time from the next picture
        if !moving && let Some(Movement { at, began, took, .. }) = self.movement.take() {
            let line = serde_json::json!({ "at": at, "began": began, "took": took });
            let _ = writeln!(self.file, "{line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_movement_is_one_line_written_when_it_has_ended() {
        let path = std::env::temp_dir().join(format!("dlpack-timing-{}.txt", std::process::id()));
        let mut timing = Timing::new(&path).unwrap();
        let read = || std::fs::read_to_string(&path).unwrap();
        let start = Instant::now();
        let at = |us: u64| start + Duration::from_micros(us);
        timing.picture(at(0), at(2000), true);
        timing.picture(at(6060), at(8160), true);
        assert_eq!(read(), "");
        timing.picture(at(12120), at(13120), false);
        timing.picture(at(900_000), at(901_500), false);
        let lines: Vec<serde_json::Value> = read()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["began"], serde_json::json!([0.0, 6.06, 12.12]));
        assert_eq!(lines[0]["took"], serde_json::json!([2.0, 2.1, 1.0]));
        assert_eq!(lines[1]["began"], serde_json::json!([0.0]));
        assert!(lines[0]["at"].as_f64().unwrap() > 1.7e12);
    }
}
