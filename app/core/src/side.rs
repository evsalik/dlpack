//! Work on several files at the same time, for what takes the processor or the disk a while and changes nothing the
//! others look at.
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// More of them only wait for the same disk.
const MOST: usize = 4;

/// `work` on each of `items`, several at a time. The answers are in the order of the items. This thread works too, so
/// it gets done also when Windows gives no more threads.
pub fn by_side<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let answers: Vec<Mutex<Option<R>>> = items.iter().map(|_| Mutex::new(None)).collect();
    each(items.len(), &|i| {
        let answer = work(&items[i]);
        *answers[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(answer);
    });
    let answers = answers.into_iter();
    // (none is missing: a crash has gone on in `each`)
    answers
        .filter_map(|a| a.into_inner().unwrap_or_else(|e| e.into_inner()))
        .collect()
}

/// `work` with every number below `count`. In the exe once, whatever the work is.
fn each(count: usize, work: &(dyn Fn(usize) + Sync)) {
    let next = AtomicUsize::new(0);
    let run = || {
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= count {
                break;
            }
            work(i);
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        let helpers: Vec<_> = (1..threads.min(MOST).min(count))
            .filter_map(|_| std::thread::Builder::new().spawn_scoped(s, run).ok())
            .collect();
        run();
        for h in helpers {
            // (a crash goes on here with its own words, as if this thread had done the work)
            if let Err(crash) = h.join() {
                std::panic::resume_unwind(crash);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_is_worked_on_once_and_answers_in_its_place() {
        let items: Vec<usize> = (0..100).collect();
        let count = AtomicUsize::new(0);
        let answers = by_side(&items, |n| {
            count.fetch_add(1, Ordering::Relaxed);
            // the first ones take the longest
            std::thread::sleep(std::time::Duration::from_micros(200 - *n as u64));
            n * 2
        });
        assert_eq!(answers, items.iter().map(|n| n * 2).collect::<Vec<_>>());
        assert_eq!(count.load(Ordering::Relaxed), 100);
        assert!(by_side(&[0usize; 0], |n| *n).is_empty());
    }

    #[test]
    fn a_crash_keeps_its_words() {
        let items: Vec<usize> = (0..20).collect();
        let crash = std::panic::catch_unwind(|| {
            by_side(&items, |n| {
                assert!(*n != 13, "the thirteenth");
            })
        });
        let words = crash.unwrap_err();
        assert_eq!(words.downcast_ref::<&str>(), Some(&"the thirteenth"));
    }
}
