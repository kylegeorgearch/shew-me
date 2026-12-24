//! Finds designs that are the same as each other.

use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use shew_design::Fingerprint;

use crate::{FileStamp, Library, Outcome, ScanProgress, Summary};

/// What has to match for two designs to count as the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Sameness {
    /// The file type, stitching and colours.
    Colours,
    /// The file type and stitching. Colours can be different.
    Stitching,
    /// Only the stitching, and only roughly, because saving a design as another
    /// type of file changes it slightly.
    AnyType,
}

/// How far apart stitch counts can be in different types of file.
const STITCHES_APART: f64 = 0.02;

/// Tenths of a millimetre.
const SIZE_APART: i64 = 10;

const FINGERPRINT_APART: f64 = 0.06;

#[derive(Debug, Default)]
pub struct Duplicates {
    /// Designs that are the same as each other. Always at least two together.
    pub sets: Vec<Vec<(FileStamp, Outcome)>>,
    pub totals: Totals,
}

/// Counts everything, even if there were too many to return.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub sets: usize,
    /// How many could go, leaving one of each.
    pub extra: usize,
    pub extra_bytes: u64,
}

/// Just enough to compare designs, as there can be hundreds of thousands.
struct Candidate {
    file: FileStamp,
    stitches: usize,
    size: (i64, i64),
    looks: Looks,
}

enum Looks {
    /// For finding exact matches: everything else that has to be the same.
    Exact(u64),
    Rough(Box<Fingerprint>),
}

impl Candidate {
    fn new(
        file: FileStamp,
        summary: &Summary,
        fingerprint: Fingerprint,
        sameness: Sameness,
    ) -> Self {
        let looks = if sameness == Sameness::AnyType {
            Looks::Rough(Box::new(fingerprint))
        } else {
            let mut hasher = DefaultHasher::new();
            fingerprint.as_bytes().hash(&mut hasher);
            let extension = file.path.extension().unwrap_or_default();
            extension.to_ascii_lowercase().hash(&mut hasher);
            if sameness == Sameness::Colours {
                for colour in &summary.colours {
                    colour.hex.hash(&mut hasher);
                }
                summary.thread_changes.hash(&mut hasher);
            }
            Looks::Exact(hasher.finish())
        };
        Self {
            file,
            stitches: summary.stitches,
            size: (summary.width, summary.height),
            looks,
        }
    }
}

impl Library {
    /// Finds sets of designs that are the same, in a folder and every folder
    /// inside it. Returns as many whole sets as have up to `limit` designs.
    /// `None` means it was stopped, either by `report` returning false or by
    /// anything with a later `visit`.
    pub fn find_duplicates(
        &self,
        root: &Path,
        visit: u64,
        sameness: Sameness,
        limit: usize,
        mut report: impl FnMut(ScanProgress) -> bool,
    ) -> io::Result<Option<Duplicates>> {
        let mut candidates = Vec::new();
        let is_complete = self.scan(
            root,
            visit,
            |_| true,
            |found, progress| {
                candidates.extend(found.into_iter().filter_map(|found| {
                    let Outcome::Ready { summary } = &found.outcome else {
                        return None;
                    };
                    let fingerprint = found.fingerprint?;
                    Some(Candidate::new(found.file, summary, fingerprint, sameness))
                }));
                report(progress)
            },
        )?;
        if !is_complete {
            return Ok(None);
        }
        let sets = if sameness == Sameness::AnyType {
            let Some(sets) = roughly_same(&candidates, || self.is_visiting(visit)) else {
                return Ok(None);
            };
            sets
        } else {
            exactly_same(&candidates)
        };

        let mut duplicates = Duplicates::default();
        let mut shown = 0;
        for set in &sets {
            duplicates.totals.sets += 1;
            duplicates.totals.extra += set.len() - 1;
            let extra = set[1..].iter().map(|&index| candidates[index].file.size);
            duplicates.totals.extra_bytes += extra.sum::<u64>();
        }
        let shown: Vec<Vec<FileStamp>> = sets
            .into_iter()
            .take_while(|set| {
                shown += set.len();
                shown <= limit
            })
            .map(|set| {
                set.into_iter()
                    .map(|index| candidates[index].file.clone())
                    .collect()
            })
            .collect();
        duplicates.sets = self.with_outcomes(shown);
        Ok(Some(duplicates))
    }

    /// Looks up a folder at a time, as that's how they are remembered.
    fn with_outcomes(&self, sets: Vec<Vec<FileStamp>>) -> Vec<Vec<(FileStamp, Outcome)>> {
        let mut folders: HashMap<PathBuf, Vec<FileStamp>> = HashMap::new();
        for file in sets.iter().flatten() {
            let folder = file.path.parent().unwrap_or(Path::new("")).to_owned();
            folders.entry(folder).or_default().push(file.clone());
        }
        let mut outcomes: HashMap<PathBuf, Outcome> = folders
            .iter()
            .flat_map(|(folder, files)| self.look_at(folder, files))
            .map(|found| (found.file.path, found.outcome))
            .collect();
        sets.into_iter()
            .map(|set| {
                set.into_iter()
                    .filter_map(|file| {
                        let outcome = outcomes.remove(&file.path)?;
                        Some((file, outcome))
                    })
                    .collect()
            })
            .collect()
    }
}

/// Sets are in the order of their first design, and so are the designs in them.
fn exactly_same(candidates: &[Candidate]) -> Vec<Vec<usize>> {
    let mut places = HashMap::new();
    let mut sets: Vec<Vec<usize>> = Vec::new();
    for (index, candidate) in candidates.iter().enumerate() {
        let Looks::Exact(looks) = candidate.looks else {
            continue;
        };
        let place = *places
            .entry((candidate.stitches, candidate.size, looks))
            .or_insert(sets.len());
        if place == sets.len() {
            sets.push(Vec::new());
        }
        sets[place].push(index);
    }
    sets.retain(|set| set.len() > 1);
    sets
}

/// `None` if it was stopped.
fn roughly_same(candidates: &[Candidate], may_go_on: impl Fn() -> bool) -> Option<Vec<Vec<usize>>> {
    // In order of stitches, each only has to be compared with a few others.
    let mut order: Vec<usize> = (0..candidates.len()).collect();
    order.sort_by_key(|&index| (candidates[index].stitches, index));
    let mut sets: Vec<Vec<usize>> = Vec::new();
    // Sets that later designs could still belong to.
    let mut near: VecDeque<usize> = VecDeque::new();
    for (count, &index) in order.iter().enumerate() {
        if count % 1000 == 0 && !may_go_on() {
            return None;
        }
        let candidate = &candidates[index];
        let fewest = candidate.stitches as f64 * (1.0 - STITCHES_APART);
        // Always compared with the first in a set, so that a set can't drift.
        let first = |set: usize| &candidates[sets[set][0]];
        while near
            .front()
            .is_some_and(|&set| (first(set).stitches as f64) < fewest)
        {
            near.pop_front();
        }
        let same = near
            .iter()
            .copied()
            .find(|&set| is_roughly_same(first(set), candidate));
        if let Some(set) = same {
            sets[set].push(index);
        } else {
            near.push_back(sets.len());
            sets.push(vec![index]);
        }
    }
    sets.retain(|set| set.len() > 1);
    for set in &mut sets {
        set.sort_unstable();
    }
    sets.sort_unstable();
    Some(sets)
}

fn is_roughly_same(a: &Candidate, b: &Candidate) -> bool {
    let is_near = |a: i64, b: i64| (a - b).abs() <= SIZE_APART;
    let (Looks::Rough(left), Looks::Rough(right)) = (&a.looks, &b.looks) else {
        return false;
    };
    is_near(a.size.0, b.size.0)
        && is_near(a.size.1, b.size.1)
        && left.difference(right) <= FINGERPRINT_APART
}
