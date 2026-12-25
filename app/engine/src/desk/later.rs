/// What is due at a time, on the window's clock.
pub(super) struct Later<T> {
    /// The time, ms, and what is due then, the earliest first. Of two at the same time the older one is first.
    due: Vec<(u64, T)>,
}

impl<T> Later<T> {
    pub fn new() -> Later<T> {
        Later { due: Vec::new() }
    }

    pub fn add(&mut self, at: u64, what: T) {
        let place = self.due.partition_point(|(t, _)| *t <= at);
        self.due.insert(place, (at, what));
    }

    /// The next one that is due by `now`.
    pub fn take(&mut self, now: u64) -> Option<T> {
        (self.next()? <= now).then(|| self.due.remove(0).1)
    }

    /// When the next one is due.
    pub fn next(&self) -> Option<u64> {
        self.due.first().map(|(at, _)| *at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_due_comes_in_order_and_not_before() {
        let mut later = Later::new();
        for (at, what) in [(30, "third"), (10, "first"), (30, "fourth"), (20, "second")] {
            later.add(at, what);
        }
        assert_eq!((later.next(), later.take(9)), (Some(10), None));
        let mut all = Vec::new();
        while let Some(what) = later.take(30) {
            all.push(what);
        }
        assert_eq!(all, ["first", "second", "third", "fourth"]);
        assert_eq!(later.next(), None);
    }
}
