//! Reads designs in the background, most urgent first.

use std::collections::{HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};

use crate::cache::today;
use crate::moving::{copy_files, move_files, undo_copies};
use crate::task::{Progress, Task};
use crate::{Cache, Contents, FileStamp, Move, MoveReport, OnClash, Outcome, examine, list};
use crate::{clutter, leftovers};

/// Reading more at once than this mostly makes the drive the bottleneck.
const MAX_THREADS: usize = 8;

/// Called from a background thread each time a design has been read.
type Report = Arc<dyn Fn(PathBuf, Outcome) + Send + Sync>;

pub struct Library {
    pub(crate) shared: Arc<Shared>,
    /// The job in progress. There is only ever one.
    pub(crate) task: Task,
    /// What the clean-up tool last found.
    pub(crate) clutter: Mutex<clutter::Found>,
    /// The latest turn at counting designs. Any others stop.
    pub(crate) counting: AtomicU64,
}

pub(crate) struct Shared {
    pub(crate) cache: Mutex<Cache>,
    queue: Mutex<Queue>,
    changed: Condvar,
    /// Held while files are being changed. One job at a time.
    job: Mutex<()>,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<FileStamp>,
    report: Option<Report>,
    /// The most recent visit to a folder.
    visit: u64,
    is_closed: bool,
}

impl Library {
    pub fn new(cache: Cache) -> Self {
        let shared = Arc::new(Shared {
            cache: Mutex::new(cache),
            queue: Mutex::default(),
            changed: Condvar::new(),
            job: Mutex::default(),
        });
        for _ in 0..threads() {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || shared.work());
        }
        Self {
            shared,
            task: Task::default(),
            clutter: Mutex::default(),
            counting: AtomicU64::default(),
        }
    }

    /// Lists a folder, with what is already known about each design. The rest
    /// are read in the background and passed to `report`. Reading for any
    /// folder opened earlier stops.
    ///
    /// `visit` must go up each time. Requests can arrive out of order, and an
    /// old one must not take over from the folder now on screen.
    pub fn open(
        &self,
        folder: &Path,
        visit: u64,
        report: impl Fn(PathBuf, Outcome) + Send + Sync + 'static,
    ) -> io::Result<(Contents, Vec<Option<Outcome>>)> {
        let mut contents = list(folder)?;
        self.clear(std::mem::take(&mut contents.leftovers));
        let known = lock(&self.shared.cache).outcomes(folder, &contents.designs);
        let waiting = contents
            .designs
            .iter()
            .zip(&known)
            .filter(|(_, outcome)| outcome.is_none())
            .map(|(design, _)| design.clone())
            .collect();
        let mut queue = lock(&self.shared.queue);
        if visit > queue.visit {
            queue.visit = visit;
            queue.waiting = waiting;
            queue.report = Some(Arc::new(report));
            self.shared.changed.notify_all();
        }
        Ok((contents, known))
    }

    /// Clears up unfinished copies in the background, unless something is being
    /// copied now, as they could belong to that.
    fn clear(&self, leftovers: Vec<PathBuf>) {
        if leftovers.is_empty() {
            return;
        }
        let shared = Arc::clone(&self.shared);
        std::thread::spawn(move || {
            if let Ok(_job) = shared.job.try_lock() {
                leftovers.iter().for_each(|path| leftovers::clear(path));
            }
        });
    }

    /// Anything that changes files must hold on to this until it finishes. It
    /// waits for any other job first.
    pub(crate) fn start_job(&self) -> MutexGuard<'_, ()> {
        let job = lock(&self.shared.job);
        self.task.restart();
        job
    }

    /// Whether files are being changed.
    pub fn is_busy(&self) -> bool {
        matches!(self.shared.job.try_lock(), Err(TryLockError::WouldBlock))
    }

    /// Stops reading the open folder, to do something else instead. False if
    /// something later has already started.
    pub(crate) fn start_visit(&self, visit: u64) -> bool {
        let mut queue = lock(&self.shared.queue);
        if visit <= queue.visit {
            return false;
        }
        queue.visit = visit;
        queue.waiting.clear();
        queue.report = None;
        true
    }

    /// Whether nothing later has started.
    pub(crate) fn is_visiting(&self, visit: u64) -> bool {
        lock(&self.shared.queue).visit == visit
    }

    /// Reads these designs before any others that are waiting.
    pub fn prioritise(&self, paths: &HashSet<PathBuf>) {
        let mut queue = lock(&self.shared.queue);
        let (mut first, rest): (VecDeque<_>, VecDeque<_>) = queue
            .waiting
            .drain(..)
            .partition(|file| paths.contains(&file.path));
        first.extend(rest);
        queue.waiting = first;
    }

    /// Notes which designs have just been on screen, so their thumbnails stay.
    pub fn viewed(&self, paths: &[PathBuf]) {
        lock(&self.shared.cache).viewed(paths, today());
    }

    /// Moves or renames files and folders, never overwriting anything.
    pub fn move_files(&self, moves: Vec<Move>, on_clash: OnClash) -> MoveReport {
        let _job = self.start_job();
        self.move_now(moves, on_clash)
    }

    /// Like `move_files`, but as part of a job that has already started.
    pub(crate) fn move_now(&self, moves: Vec<Move>, on_clash: OnClash) -> MoveReport {
        move_files(moves, on_clash, &self.task, |item| {
            let cache = lock(&self.shared.cache);
            if item.to.is_dir() {
                cache.folder_moved(&item.from, &item.to);
            } else {
                cache.file_moved(&item.from, &item.to);
            }
        })
    }

    /// Copies files and folders, never overwriting anything.
    pub fn copy_files(&self, copies: Vec<Move>, on_clash: OnClash) -> MoveReport {
        let _job = self.start_job();
        copy_files(copies, on_clash, &self.task, |item| {
            let cache = lock(&self.shared.cache);
            if item.to.is_dir() {
                cache.folder_copied(&item.from, &item.to);
            } else {
                cache.file_copied(&item.from, &item.to);
            }
        })
    }

    /// Removes copies that are still the same as their originals.
    pub fn undo_copies(&self, copies: Vec<Move>) -> MoveReport {
        let _job = self.start_job();
        undo_copies(copies, &self.task)
    }

    /// How the current copy or move is getting on.
    pub fn progress(&self) -> Progress {
        self.task.progress()
    }

    /// Stops the current copy or move. Whatever is unfinished stays where it was.
    pub fn cancel(&self) {
        self.task.cancel();
    }

    /// The design's thumbnail as a PNG, or `None` if there is nothing to draw.
    pub fn thumbnail(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
        let file = FileStamp::of(path)?;
        let known = lock(&self.shared.cache).thumbnail(&file);
        if known.is_some() {
            return Ok(known);
        }
        let examined = examine(path)?;
        lock(&self.shared.cache).remember(&file, &examined);
        Ok(examined.thumbnail)
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        lock(&self.shared.queue).is_closed = true;
        self.shared.changed.notify_all();
    }
}

impl Shared {
    fn work(&self) {
        while let Some((file, report)) = self.next() {
            let outcome = match examine(&file.path) {
                Ok(examined) => {
                    lock(&self.cache).remember(&file, &examined);
                    examined.outcome
                }
                Err(_) => Outcome::unopened(),
            };
            report(file.path, outcome);
        }
    }

    /// Waits for the next design. `None` means the library has closed.
    fn next(&self) -> Option<(FileStamp, Report)> {
        let mut queue = lock(&self.queue);
        loop {
            if queue.is_closed {
                return None;
            }
            if let Some(report) = queue.report.clone()
                && let Some(file) = queue.waiting.pop_front()
            {
                return Some((file, report));
            }
            queue = self
                .changed
                .wait(queue)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// How many designs to read at once. Leaves a core free to keep the window
/// responsive.
pub(crate) fn threads() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |cores| cores.get() - 1)
        .clamp(1, MAX_THREADS)
}

/// Carries on if another thread panicked while holding the lock. The cache and
/// queue are never left half changed.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
