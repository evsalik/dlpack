//! The work that is done one after the other, on a thread of its own, in the order in which it was asked for: what
//! reads or changes this PC. A new pack that is being read is so the one that an install after it installs, and what
//! was picked last is kept before the app closes.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Sender, channel};

type Job = Box<dyn FnOnce() + Send>;

#[derive(Clone)]
pub(super) struct Line(Sender<Job>);

impl Line {
    pub fn new() -> Line {
        let (line, jobs) = channel::<Job>();
        // it ends when the desk is gone and everything asked for is done
        std::thread::spawn(move || {
            for job in jobs {
                // the engine's calls catch their crashes; should anything else fall over, the next job still runs
                let _ = catch_unwind(AssertUnwindSafe(job));
            }
        });
        Line(line)
    }

    pub fn push(&self, job: impl FnOnce() + Send + 'static) {
        let _ = self.0.send(Box::new(job));
    }
}
