//! Install was pressed while Deadlock runs: the wait until it is closed. The looking is done here and not by the
//! page, because Windows slows down the timers of a window that is covered or minimised, and here a game covers it.
use dlpack_core::install;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Between two looks at the running programs.
pub const EVERY: Duration = Duration::from_secs(2);

/// Is Deadlock running? A build for tests can be told so with a file: DLP_GAME_RUNNING names it, and while it is
/// there the game runs.
pub fn game_running() -> bool {
    #[cfg(feature = "test-server")]
    if let Some(file) = std::env::var_os("DLP_GAME_RUNNING") {
        return std::path::Path::new(&file).exists();
    }
    install::game_running()
}

/// The page numbers its waits, each higher than the one before. So calling one off also works when that gets here
/// before the wait itself, and it can never end a later one.
#[derive(Default)]
pub struct Waits {
    /// Every wait up to this one is called off.
    off: Mutex<u64>,
    changed: Condvar,
}

impl Waits {
    fn off(&self) -> MutexGuard<'_, u64> {
        self.off.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Ends wait `turn` and the ones before it, at once.
    pub fn stop(&self, turn: u64) {
        let mut off = self.off();
        *off = turn.max(*off);
        self.changed.notify_all();
    }

    /// Returns when the game is closed: true, or false when the wait was called off. Closed is what two looks in a
    /// row say, because the game writes its settings as it closes, and it may be starting again.
    pub fn closed(&self, turn: u64, every: Duration, running: &dyn Fn() -> bool) -> bool {
        let mut gone = false;
        loop {
            // called off between the last look and now: nothing may be installed any more
            if *self.off() >= turn {
                return false;
            }
            let runs = running();
            if !runs && gone {
                return *self.off() < turn;
            }
            gone = !runs;
            let next = Instant::now() + every;
            let mut off = self.off();
            while *off < turn {
                let left = next.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                off = self
                    .changed
                    .wait_timeout(off, left)
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::Arc;

    const SOON: Duration = Duration::from_millis(5);

    /// Answers the looks one after another, the last answer from then on. Also counts them.
    fn looks<'a>(answers: &'a [bool], asked: &'a Cell<usize>) -> impl Fn() -> bool + 'a {
        move || {
            let i = asked.replace(asked.get() + 1);
            answers[i.min(answers.len() - 1)]
        }
    }

    #[test]
    fn the_game_must_be_gone_twice_in_a_row() {
        for (answers, want) in [
            (&[false][..], 2),
            (&[true, false], 3),
            (&[true, true, true, false], 5),
            // closed and opened again
            (&[true, false, true, true, false], 6),
            (&[true, false, true, false, true, false], 7),
        ] {
            let asked = Cell::new(0);
            assert!(Waits::default().closed(1, SOON, &looks(answers, &asked)));
            assert_eq!(asked.get(), want, "{answers:?}");
        }
    }

    #[test]
    fn calling_off_ends_the_wait_at_once() {
        let waits = Arc::new(Waits::default());
        let there = waits.clone();
        let waiting =
            std::thread::spawn(move || (there.closed(1, Duration::from_secs(60), &|| true), Instant::now()));
        std::thread::sleep(Duration::from_millis(100));
        assert!(!waiting.is_finished());
        let asked = Instant::now();
        waits.stop(1);
        let (closed, at) = waiting.join().unwrap();
        assert!(!closed && at.duration_since(asked) < Duration::from_secs(5));
    }

    #[test]
    fn calling_off_ends_that_wait_and_no_later_one() {
        let waits = Waits::default();
        // it can get here before the wait does
        waits.stop(3);
        let asked = Cell::new(0);
        assert!(!waits.closed(2, SOON, &looks(&[false], &asked)));
        assert!(!waits.closed(3, SOON, &looks(&[false], &asked)));
        assert_eq!(asked.get(), 0);
        assert!(waits.closed(4, SOON, &looks(&[true, false], &asked)));
        // one that is late doesn't bring an earlier one back
        waits.stop(1);
        assert!(!waits.closed(3, SOON, &|| false));
    }

    #[test]
    fn calling_off_counts_while_the_last_look_is_taken() {
        let waits = Waits::default();
        let asked = Cell::new(0);
        let last_look = || {
            asked.set(asked.get() + 1);
            if asked.get() == 2 {
                waits.stop(1);
            }
            false
        };
        assert!(!waits.closed(1, SOON, &last_look));
        assert_eq!(asked.get(), 2);
    }
}
