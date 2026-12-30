//! Finds designs that are the same as each other.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use shew_design::{Fingerprint, Look};

use crate::drives::is_unplugged;
use crate::examine::appearance;
use crate::library::threads;
use crate::task::each;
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
    /// What they look like without their colours. The file type can be
    /// different, and so can some of the stitches.
    #[serde(rename_all = "camelCase")]
    Looks { stitches_apart: usize },
}

/// Tenths of a millimetre.
const SIZE_APART: i64 = 10;

/// Rules out most designs before comparing pictures, which takes far longer. The
/// same design saved in different ways is rarely further apart than this.
const FINGERPRINT_APART: f64 = 0.15;

/// How different two pictures of the same design can be. Among about 60,000 real
/// designs, this found 19 in 20 of the pairs with the same name, and mixed up
/// fewer than 1 in 1,000 of those that only differed by a letter.
const LOOKS_APART: f32 = 0.18;

/// Few enough pictures that it soon stops when asked to.
const AT_ONCE: usize = 256;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DuplicatesProgress {
    pub looked: ScanProgress,
    /// Pictures of designs made so far, after looking everywhere.
    pub pictures: usize,
    /// How many there will be. Zero until it's known.
    pub total_pictures: usize,
}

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
        let looks = if matches!(sameness, Sameness::Looks { .. }) {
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
        mut report: impl FnMut(DuplicatesProgress) -> bool,
    ) -> io::Result<Option<Duplicates>> {
        let mut candidates = Vec::new();
        let mut looked = ScanProgress::default();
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
                looked = progress;
                report(DuplicatesProgress {
                    looked,
                    ..DuplicatesProgress::default()
                })
            },
        )?;
        if !is_complete {
            return Ok(None);
        }
        let sets = if let Sameness::Looks { stitches_apart } = sameness {
            let mut comparison = Comparison {
                candidates: &candidates,
                stitches_apart,
                report: |pictures, total_pictures| {
                    let progress = DuplicatesProgress {
                        looked,
                        pictures,
                        total_pictures,
                    };
                    self.is_visiting(visit) && report(progress)
                },
            };
            let Some(sets) = comparison.sets() else {
                return Ok(None);
            };
            // Without this, designs it couldn't draw would just be left out.
            if is_unplugged(root) {
                return Err(io::ErrorKind::NotFound.into());
            }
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

/// Finds designs that look the same, by comparing pictures of them.
struct Comparison<'a, Report> {
    candidates: &'a [Candidate],
    /// How many stitches there can be between the first of a set and the rest.
    stitches_apart: usize,
    /// Given how many pictures there are so far, and in all. Returns whether to
    /// carry on.
    report: Report,
}

impl<R: FnMut(usize, usize) -> bool> Comparison<'_, R> {
    /// `None` if it was stopped.
    fn sets(&mut self) -> Option<Vec<Vec<usize>>> {
        let copies = self.copies();
        let needed = self.with_others_near(&copies)?;
        // Which set each is in, by the place of the first design in it.
        let mut firsts: Vec<usize> = (0..copies.len()).collect();
        let mut nearby = Nearby::default();
        // Only of the first in each set, and only while others could match it, so
        // that they don't all have to fit in memory.
        let mut looks: HashMap<usize, Look> = HashMap::new();
        let mut pictures = 0;
        for some in needed.chunks(AT_ONCE) {
            let fewest = self.candidates[copies[some[0]][0]].stitches;
            looks.retain(|&first, _| {
                fewest - self.candidates[copies[first][0]].stitches <= self.stitches_apart
            });
            let found = each(threads(), some, |&place| {
                appearance(&self.candidates[copies[place][0]].file.path)
            });
            for (&place, look) in some.iter().zip(found) {
                let Some(look) = look else {
                    continue;
                };
                let candidate = &self.candidates[copies[place][0]];
                // Never compared with the rest of a set, so that a set can't
                // drift.
                let closest = nearby
                    .to(candidate, self.stitches_apart)
                    .filter_map(|first| Some((look.difference(looks.get(&first)?), first)))
                    .filter(|&(difference, _)| difference <= LOOKS_APART)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, first)) = closest {
                    firsts[place] = first;
                } else {
                    looks.insert(place, look);
                    nearby.add(place, candidate);
                }
            }
            pictures += some.len();
            if !(self.report)(pictures, needed.len()) {
                return None;
            }
        }

        let mut sets: Vec<Vec<usize>> = vec![Vec::new(); copies.len()];
        for (copies, first) in copies.into_iter().zip(firsts) {
            sets[first].extend(copies);
        }
        sets.retain(|set| set.len() > 1);
        for set in &mut sets {
            set.sort_unstable();
        }
        sets.sort_unstable();
        Some(sets)
    }

    /// Puts designs with exactly the same stitching together, so that only one
    /// of them needs a picture. Those with the fewest stitches come first.
    fn copies(&self) -> Vec<Vec<usize>> {
        let mut order: Vec<usize> = (0..self.candidates.len()).collect();
        order.sort_by_key(|&index| (self.candidates[index].stitches, index));
        let mut places = HashMap::new();
        let mut copies: Vec<Vec<usize>> = Vec::new();
        for index in order {
            let candidate = &self.candidates[index];
            let Looks::Rough(fingerprint) = &candidate.looks else {
                continue;
            };
            let same = (candidate.stitches, candidate.size, fingerprint.as_bytes());
            let place = *places.entry(same).or_insert(copies.len());
            if place == copies.len() {
                copies.push(Vec::new());
            }
            copies[place].push(index);
        }
        copies
    }

    /// Those that could be the same as any other, going by what is already known
    /// about them. `None` if it was stopped.
    fn with_others_near(&mut self, copies: &[Vec<usize>]) -> Option<Vec<usize>> {
        let mut nearby = Nearby::default();
        let mut has_others = vec![false; copies.len()];
        for (place, copies) in copies.iter().enumerate() {
            if place % 1000 == 0 && !(self.report)(0, 0) {
                return None;
            }
            let candidate = &self.candidates[copies[0]];
            for other in nearby.to(candidate, self.stitches_apart) {
                has_others[place] = true;
                has_others[other] = true;
            }
            nearby.add(place, candidate);
        }
        Some(
            (0..copies.len())
                .filter(|&place| has_others[place])
                .collect(),
        )
    }
}

/// Designs by their size, so that each only has to be compared with a few
/// others. They have to be added in order of their stitches.
#[derive(Default)]
struct Nearby<'a>(HashMap<(i64, i64), Vec<(usize, &'a Candidate)>>);

impl<'a> Nearby<'a> {
    fn square(candidate: &Candidate) -> (i64, i64) {
        let (width, height) = candidate.size;
        (width / SIZE_APART, height / SIZE_APART)
    }

    fn add(&mut self, place: usize, candidate: &'a Candidate) {
        let square = self.0.entry(Self::square(candidate)).or_default();
        square.push((place, candidate));
    }

    /// The places of those that could be the same as this one.
    fn to(&self, this: &Candidate, stitches_apart: usize) -> impl Iterator<Item = usize> {
        let (x, y) = Self::square(this);
        (x - 1..=x + 1)
            .flat_map(move |x| (y - 1..=y + 1).map(move |y| (x, y)))
            .filter_map(|square| self.0.get(&square))
            .flat_map(move |others| {
                let near = others.iter().rev();
                near.take_while(move |(_, other)| this.stitches - other.stitches <= stitches_apart)
            })
            .filter(move |(_, other)| could_be_same(this, other))
            .map(|&(place, _)| place)
    }
}

fn could_be_same(a: &Candidate, b: &Candidate) -> bool {
    let is_near = |a: i64, b: i64| (a - b).abs() <= SIZE_APART;
    let (Looks::Rough(left), Looks::Rough(right)) = (&a.looks, &b.looks) else {
        return false;
    };
    is_near(a.size.0, b.size.0)
        && is_near(a.size.1, b.size.1)
        && left.difference(right) <= FINGERPRINT_APART
}
