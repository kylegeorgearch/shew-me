//! Saves copies of designs as PES files.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use super::task::{THREADS, Task, each};
use super::{Move, MoveReport, OnClash, Outcome, Transfer, claim, fill, is_taken, report};
use crate::library::lock;
use crate::{Library, examine, leftovers};

/// Where the converted copy of each design goes.
fn plan(designs: &[PathBuf], folder: &Path) -> Vec<Move> {
    designs
        .iter()
        .map(|design| {
            let mut name = design.file_stem().unwrap_or_default().to_owned();
            name.push(".pes");
            Move::alone(design, folder.join(name))
        })
        .collect()
}

/// The names that are already taken where converted designs would go.
pub fn conversion_clashes(designs: &[PathBuf], folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = plan(designs, folder)
        .iter()
        .filter(|item| is_taken(&item.to))
        .filter_map(|item| Some(item.to.file_name()?.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    names.dedup();
    names
}

impl Library {
    /// Saves a copy of each design as a PES file. The originals never change,
    /// and can be inside zip files. In the report, each copy counts as having
    /// moved from its original.
    pub fn convert(&self, designs: &[PathBuf], folder: &Path, on_clash: OnClash) -> MoveReport {
        let _job = lock(&self.shared.job);
        self.task.restart();
        self.task.expect(designs.len());
        let items = plan(designs, folder);

        // "Rose.dst" and "Rose.hus" both want to be "Rose.pes". Those that come
        // second wait for the rest, then get a number.
        let mut names = HashSet::new();
        let (first, mut second): (Vec<Move>, Vec<Move>) = items
            .into_iter()
            .partition(|item| names.insert(lowercase_name(item)));
        let task = &self.task;
        let mut outcomes = each(THREADS, &first, |item| {
            task.check().and_then(|()| convert(item, on_clash, task))
        });
        // If the name was already taken, the user's choice is for all of them.
        let skipped: HashSet<String> = first
            .iter()
            .zip(&outcomes)
            .filter(|(_, outcome)| matches!(outcome, Ok(Outcome::Skipped)))
            .map(|(item, _)| lowercase_name(item))
            .collect();
        second.retain(|item| !skipped.contains(&lowercase_name(item)));
        outcomes.extend(second.iter().map(|item| {
            task.check()
                .and_then(|()| convert(item, OnClash::KeepBoth, task))
        }));

        report(first.into_iter().chain(second).collect(), outcomes, |_| {})
    }
}

fn lowercase_name(item: &Move) -> String {
    item.to.to_string_lossy().to_lowercase()
}

fn convert(item: &Move, on_clash: OnClash, task: &Task) -> io::Result<Outcome> {
    let data = examine::as_pes(&item.from)?;
    let Some(places) = claim(item, on_clash)? else {
        return Ok(Outcome::Skipped);
    };
    let finished = fill(item, places, Transfer::Copy, |_, to| {
        // Saved under another name first, so half a file is never mistaken for
        // a design.
        let part = leftovers::part_of_file(to);
        let saved = save_and_check(&data, &part).and_then(|()| fs::rename(&part, to));
        if saved.is_err() {
            let _ = fs::remove_file(&part);
        }
        saved
    })?;
    task.finished_file();
    Ok(Outcome::Done(finished))
}

fn save_and_check(data: &[u8], to: &Path) -> io::Result<()> {
    let mut options = File::options();
    options.read(true).write(true).create(true).truncate(true);
    let mut file = options.open(to)?;
    file.write_all(data)?;
    file.sync_all()?;
    file.rewind()?;
    let mut saved = Vec::with_capacity(data.len());
    file.read_to_end(&mut saved)?;
    if saved != data {
        return Err(io::Error::other("the new file wasn't saved correctly"));
    }
    Ok(())
}
