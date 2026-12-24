//! Looks at every design in a folder and all the folders inside it.

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use shew_design::Fingerprint;

use crate::examine::look;
use crate::library::{lock, threads};
use crate::task::each;
use crate::{FileStamp, Library, Outcome, is_in_archive, is_unplugged, list};

/// Few enough that it soon stops when asked to.
const AT_ONCE: usize = 64;

const REPORT_EVERY: Duration = Duration::from_millis(150);

/// A design, and what is in it.
pub struct Found {
    pub file: FileStamp,
    pub outcome: Outcome,
    pub fingerprint: Option<Fingerprint>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub folders: usize,
    pub designs: usize,
    /// Folders that couldn't be opened.
    pub unopened: usize,
}

impl Library {
    /// Passes every wanted design to `report`, a few at a time, reading any that
    /// aren't known yet. `wants` is given the path from `root`, so that designs
    /// can be ruled out before they are read.
    ///
    /// Ends early if `report` returns false, or once anything with a later
    /// `visit` is opened. Returns whether it got to the end.
    pub fn scan(
        &self,
        root: &Path,
        visit: u64,
        wants: impl Fn(&Path) -> bool,
        mut report: impl FnMut(Vec<Found>, ScanProgress) -> bool,
    ) -> io::Result<bool> {
        if !self.start_visit(visit) {
            return Ok(false);
        }
        // So that a missing folder is an error, not an empty result.
        list(root)?;
        let mut progress = ScanProgress::default();
        let mut found = Vec::new();
        let mut reported = Instant::now();
        let mut folders = vec![root.to_owned()];
        while let Some(folder) = folders.pop() {
            let Ok(contents) = list(&folder) else {
                if is_unplugged(root) {
                    return Err(io::ErrorKind::NotFound.into());
                }
                progress.unopened += 1;
                continue;
            };
            progress.folders += 1;
            // The last one is next, so this keeps them in order. Links could go
            // round in circles.
            let inside = contents.folders.into_iter().rev();
            folders.extend(inside.map(|folder| folder.path).filter(|path| {
                is_in_archive(path)
                    || std::fs::symlink_metadata(path).is_ok_and(|metadata| !metadata.is_symlink())
            }));

            let total = contents.designs.len();
            let wanted: Vec<_> = contents
                .designs
                .into_iter()
                .filter(|file| wants(file.path.strip_prefix(root).unwrap_or(&file.path)))
                .collect();
            progress.designs += total - wanted.len();
            for files in wanted.chunks(AT_ONCE) {
                if !self.is_visiting(visit) {
                    return Ok(false);
                }
                found.extend(self.look_at(&folder, files));
                progress.designs += files.len();
                if reported.elapsed() >= REPORT_EVERY {
                    if !report(std::mem::take(&mut found), progress) {
                        return Ok(false);
                    }
                    reported = Instant::now();
                }
            }
            if !self.is_visiting(visit) {
                return Ok(false);
            }
            if reported.elapsed() >= REPORT_EVERY {
                if !report(std::mem::take(&mut found), progress) {
                    return Ok(false);
                }
                reported = Instant::now();
            }
        }
        if is_unplugged(root) {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(report(found, progress))
    }

    /// Stops a scan, if it started before `visit`.
    pub fn stop_scan(&self, visit: u64) {
        self.start_visit(visit);
    }

    /// Reads any designs that aren't known yet. Their pictures are left until
    /// they are needed, as drawing takes far longer than reading.
    pub(crate) fn look_at(&self, folder: &Path, files: &[FileStamp]) -> Vec<Found> {
        let known = lock(&self.shared.cache).known(folder, files);
        let unknown: Vec<_> = files
            .iter()
            .zip(&known)
            .filter(|(_, known)| known.is_none())
            .map(|(file, _)| file)
            .collect();
        let mut read = each(threads(), &unknown, |file| look(&file.path)).into_iter();
        files
            .iter()
            .zip(known)
            .filter_map(|(file, known)| {
                let (outcome, fingerprint) = match known {
                    Some(known) => known,
                    None => match read.next()? {
                        Ok(examined) => {
                            lock(&self.shared.cache).remember(file, &examined);
                            (examined.outcome, examined.fingerprint)
                        }
                        Err(_) => (Outcome::unopened(), None),
                    },
                };
                Some(Found {
                    file: file.clone(),
                    outcome,
                    fingerprint,
                })
            })
            .collect()
    }
}
