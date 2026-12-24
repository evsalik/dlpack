//! How long a download still takes, for a line that is read and not watched: whole minutes that count down calmly.
use std::collections::VecDeque;

/// Seconds of download before anything is said.
const START: f64 = 10.0;
/// Seconds between two changes. Without news for longer than that the line stands still.
const CALM: f64 = 5.0;
/// The speed is the average of so many seconds, so a line that comes and goes gives one answer.
const WINDOW: f64 = 30.0;
/// So many minutes and more are not worth telling.
const A_DAY: u32 = 1440;

pub(super) struct TimeLeft {
    /// Seconds since the start and the bytes there were then.
    samples: VecDeque<(f64, i64)>,
    shown: Option<u32>,
    changed: f64,
    /// Since when the line has been clearly slower than what is shown.
    slower: Option<f64>,
}

impl TimeLeft {
    pub fn new(done: i64) -> TimeLeft {
        TimeLeft {
            samples: VecDeque::from([(0.0, done)]),
            shown: None,
            changed: 0.0,
            slower: None,
        }
    }

    /// Minutes left at `now` seconds, 0 for less than one. None while there is no telling: at the start, and after
    /// the line stood still, until it has run for a while again.
    pub fn at(&mut self, now: f64, done: i64, total: i64) -> Option<u32> {
        if self.samples.back().is_some_and(|last| now - last.0 > CALM) {
            self.samples.clear();
            self.shown = None;
            self.slower = None;
        }
        self.samples.push_back((now, done));
        while self.samples.len() > 2 && now - self.samples[1].0 >= WINDOW {
            self.samples.pop_front();
        }
        let (since, had) = self.samples[0];
        if now - since < START || (self.shown.is_some() && now - self.changed < CALM) {
            return self.shown.filter(|&n| n < A_DAY);
        }
        let speed = (done - had) as f64 / (now - since);
        let minutes = (total - done) as f64 / speed.max(1.0) / 60.0;
        let next = if minutes < 1.0 { 0 } else { minutes.round() as u32 };
        // it counts down. It goes up, in one step, only when the line has clearly been slower for a whole window
        let take = match self.shown {
            // (a line that would be gone again at once is not worth it)
            None => minutes * 60.0 >= CALM,
            Some(n) if minutes > f64::from(n.max(1)) * 1.25 + 0.5 => {
                now - *self.slower.get_or_insert(now) >= WINDOW
            }
            Some(n) => {
                self.slower = None;
                next < n
            }
        };
        if take {
            self.slower = None;
            self.shown = Some(next);
            self.changed = now;
        }
        self.shown.filter(|&n| n < A_DAY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOTAL: i64 = 1_083_481_028;

    /// Downloads at `speed(second)` bytes a second, reported four times a second; no report while it is 0.
    /// Gives what was shown and from when.
    fn run(speed: impl Fn(f64) -> f64) -> Vec<(f64, Option<u32>)> {
        let mut time = TimeLeft::new(0);
        let (mut now, mut done) = (0.0, 0.0);
        let mut out = vec![(0.0, None)];
        while done < TOTAL as f64 && now < 200_000.0 {
            now += 0.25;
            let more = speed(now) * 0.25;
            done += more;
            if more > 0.0 {
                let left = time.at(now, (done as i64).min(TOTAL), TOTAL);
                if out.last().unwrap().1 != left {
                    out.push((now, left));
                }
            }
        }
        out
    }

    fn values(seen: &[(f64, Option<u32>)]) -> Vec<Option<u32>> {
        seen.iter().map(|x| x.1).collect()
    }

    fn calm(seen: &[(f64, Option<u32>)]) {
        // (nothing at all may come at any time: the line stood still)
        for pair in seen.windows(2) {
            assert!(
                pair[1].1.is_none() || pair[1].0 - pair[0].0 >= CALM,
                "too soon: {seen:?}"
            );
        }
    }

    #[test]
    fn a_steady_line_counts_down_minute_by_minute() {
        let seen = run(|_| 4e6); // 271 s
        assert_eq!(values(&seen), [None, Some(4), Some(3), Some(2), Some(1), Some(0)]);
        calm(&seen);
        assert_eq!(values(&run(|_| 50e6)), [None, Some(0)]);
        assert_eq!(values(&run(|_| 100e6)), [None], "over before it could be read");
    }

    #[test]
    fn an_uneven_line_does_not_jump() {
        // fast and slow by turns, and a wobble all the time: about 2.2 MB a second, 8 minutes
        let seen = run(|t| if t % 8.0 < 4.0 { 4e6 } else { 0.4e6 } * (1.0 + 0.5 * (t * 3.0).sin()));
        calm(&seen);
        let shown: Vec<u32> = seen.iter().filter_map(|x| x.1).collect();
        assert!(shown.windows(2).all(|w| w[1] < w[0]), "{seen:?}");
        assert!(
            (6..=9).contains(&shown[0]) && shown.last() == Some(&0),
            "{seen:?}"
        );
    }

    #[test]
    fn a_line_that_becomes_slower_goes_up_and_then_stays() {
        let seen = run(|t| if t < 60.0 { 4e6 } else { 1e6 });
        calm(&seen);
        let shown: Vec<u32> = seen.iter().filter_map(|x| x.1).collect();
        let ups: Vec<_> = shown.windows(2).filter(|w| w[1] > w[0]).collect();
        assert!(
            ups.len() == 1 && (13..=15).contains(&ups[0][1]),
            "one step up: {seen:?}"
        );
    }

    #[test]
    fn a_stall_leaves_no_nonsense_behind() {
        let seen = run(|t| if (100.0..150.0).contains(&t) { 0.0 } else { 4e6 });
        calm(&seen);
        assert_eq!(
            values(&seen),
            [None, Some(4), Some(3), None, Some(3), Some(2), Some(1), Some(0)],
            "the pause is not part of the speed: {seen:?}"
        );
    }

    #[test]
    fn a_very_slow_line_is_said_as_it_is() {
        let seen = run(|_| 30e3); // ten hours
        calm(&seen);
        let shown: Vec<u32> = seen.iter().filter_map(|x| x.1).collect();
        assert!((595..=605).contains(&shown[0]), "{}", shown[0]);
        assert!(shown.windows(2).all(|w| w[1] < w[0]));
        let crawl = run(|_| 5e3);
        assert_eq!(
            crawl[1].1,
            Some(A_DAY - 1),
            "nothing before it is less than a day"
        );
    }
}
