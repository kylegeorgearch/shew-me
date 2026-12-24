//! Sharing long jobs between threads, and following or cancelling them.

use std::io;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use serde::Serialize;

/// Each file means several short waits for the drive and for antivirus checks.
/// Doing a few at once overlaps the waits. Eight was only slightly faster than
/// four, which leaves more room for everything else on a slower computer.
pub(crate) const THREADS: usize = 4;

/// How a long job is getting on. Can be used from any thread.
#[derive(Debug, Default)]
pub struct Task {
    is_cancelled: AtomicBool,
    done: AtomicUsize,
    total: AtomicUsize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Progress {
    /// Files finished so far.
    pub done: usize,
    /// Zero until it's known, or if the job is too quick to need counting.
    pub total: usize,
}

impl Task {
    /// Gets ready for a new job.
    pub fn restart(&self) {
        self.is_cancelled.store(false, Ordering::Relaxed);
        self.done.store(0, Ordering::Relaxed);
        self.total.store(0, Ordering::Relaxed);
    }

    /// Asks the job to stop. The file being copied is finished first.
    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::Relaxed);
    }

    pub fn progress(&self) -> Progress {
        Progress {
            done: self.done.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn expect(&self, files: usize) {
        self.total.fetch_add(files, Ordering::Relaxed);
    }

    pub(crate) fn finished_file(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    /// Fails if the job has been cancelled.
    pub(crate) fn check(&self) -> io::Result<()> {
        if self.is_cancelled.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        Ok(())
    }
}

/// Does the same thing to every item, several at once. The results are in the
/// same order as the items.
pub(crate) fn each<T: Sync, R: Send>(
    threads: usize,
    items: &[T],
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else { break };
                    let result = work(item);
                    results.lock().unwrap().push((index, result));
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_unstable_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}

/// Like `each`, but stops at the first failure and returns it.
pub(crate) fn try_each<T: Sync>(
    items: &[T],
    work: impl Fn(&T) -> io::Result<()> + Sync,
) -> io::Result<()> {
    let failure = Mutex::new(None);
    let has_failed = AtomicBool::new(false);
    each(THREADS, items, |item| {
        if has_failed.load(Ordering::Relaxed) {
            return;
        }
        if let Err(error) = work(item) {
            has_failed.store(true, Ordering::Relaxed);
            failure.lock().unwrap().get_or_insert(error);
        }
    });
    failure.into_inner().unwrap().map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_results_in_order() {
        let items: Vec<usize> = (0..500).collect();
        let doubled = each(THREADS, &items, |item| item * 2);
        assert_eq!(doubled, (0..1000).step_by(2).collect::<Vec<_>>());
        assert!(each(THREADS, &[] as &[usize], |item| *item).is_empty());
    }

    #[test]
    fn stops_after_a_failure() {
        let items: Vec<usize> = (0..10_000).collect();
        let count = AtomicUsize::new(0);
        let result = try_each(&items, |&item| {
            count.fetch_add(1, Ordering::Relaxed);
            if item == 5 {
                return Err(io::Error::other("five"));
            }
            std::thread::sleep(std::time::Duration::from_micros(50));
            Ok(())
        });
        assert_eq!(result.unwrap_err().to_string(), "five");
        assert!(count.into_inner() < items.len());
    }
}
