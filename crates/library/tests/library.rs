#[path = "../../design/tests/support/mod.rs"]
mod support;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use shew_library::{Cache, Library, OnClash, Outcome, Query, Sameness, plan, plan_copy};
use support::PesBuilder;

fn write_designs(folder: &Path, count: usize) {
    for number in 0..count {
        let design = PesBuilder::new("0020").colours(&[5]).stitch(50, 20);
        std::fs::write(folder.join(format!("{number}.pes")), design.build()).unwrap();
    }
}

/// Opens a folder and waits for every design that wasn't already known.
/// Returns how many were known, then the paths in the order they were read.
fn open(library: &Library, folder: &Path, visit: u64) -> (usize, Vec<PathBuf>) {
    let (sender, receiver) = mpsc::channel();
    let (_, known) = library
        .open(folder, visit, move |path, outcome| {
            assert!(matches!(outcome, Outcome::Ready { .. }));
            sender.send(path).unwrap();
        })
        .unwrap();
    let unknown = known.iter().filter(|outcome| outcome.is_none()).count();
    let read = (0..unknown)
        .map(|_| receiver.recv_timeout(Duration::from_secs(10)).unwrap())
        .collect();
    (known.len() - unknown, read)
}

#[test]
fn reads_each_design_once_then_remembers() {
    let folder = tempfile::tempdir().unwrap();
    write_designs(folder.path(), 40);
    let library = Library::new(Cache::in_memory());

    let (known, read) = open(&library, folder.path(), 1);
    assert_eq!(known, 0);
    assert_eq!(read.iter().collect::<HashSet<_>>().len(), 40);
    assert_eq!(open(&library, folder.path(), 2), (40, vec![]));
}

#[test]
fn reads_urgent_designs_first() {
    let folder = tempfile::tempdir().unwrap();
    write_designs(folder.path(), 400);
    let library = Library::new(Cache::in_memory());
    let (sender, receiver) = mpsc::channel();
    library
        .open(folder.path(), 1, move |path, _| sender.send(path).unwrap())
        .unwrap();
    let urgent = folder.path().join("399.pes");
    library.prioritise(&HashSet::from([urgent.clone()]));

    let position = (0..400)
        .map(|_| receiver.recv_timeout(Duration::from_secs(10)).unwrap())
        .position(|path| path == urgent)
        .unwrap();
    assert!(position < 300, "{position}");
}

#[test]
fn opening_another_folder_stops_reading_the_first() {
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write_designs(first.path(), 1000);
    write_designs(second.path(), 5);
    let library = Library::new(Cache::in_memory());
    let (sender, receiver) = mpsc::channel();
    library
        .open(first.path(), 1, move |path, _| sender.send(path).unwrap())
        .unwrap();
    assert_eq!(open(&library, second.path(), 2).1.len(), 5);
    drop(library);
    assert!(receiver.iter().count() < 1000);
}

#[test]
fn a_late_request_does_not_replace_a_newer_one() {
    let (old, new) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write_designs(old.path(), 5);
    write_designs(new.path(), 300);
    let library = Library::new(Cache::in_memory());
    let (sender, receiver) = mpsc::channel();
    library
        .open(new.path(), 2, move |path, _| sender.send(path).unwrap())
        .unwrap();
    library
        .open(old.path(), 1, |_, _| {
            panic!("nobody is looking at this folder")
        })
        .unwrap();
    for _ in 0..300 {
        receiver.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}

#[test]
fn draws_thumbnails_that_are_not_remembered() {
    let folder = tempfile::tempdir().unwrap();
    write_designs(folder.path(), 1);
    let library = Library::new(Cache::in_memory());
    let thumbnail = library.thumbnail(&folder.path().join("0.pes")).unwrap();
    assert!(thumbnail.unwrap().starts_with(b"\x89PNG"));
    assert_eq!(open(&library, folder.path(), 1).0, 1);
    assert!(library.thumbnail(&folder.path().join("gone.pes")).is_err());
}

#[test]
fn moved_designs_do_not_need_reading_again() {
    let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write_designs(from.path(), 3);
    let library = Library::new(Cache::in_memory());
    let (_, paths) = open(&library, from.path(), 1);

    let report = library.move_files(plan(&paths, to.path()), OnClash::Refuse);
    assert_eq!(report.moved.len(), 3);
    assert_eq!(open(&library, to.path(), 2), (3, vec![]));
    assert_eq!(open(&library, from.path(), 3), (0, vec![]));
}

#[test]
fn renames_designs_and_keeps_their_details() {
    let folder = tempfile::tempdir().unwrap();
    write_designs(folder.path(), 2);
    let library = Library::new(Cache::in_memory());
    open(&library, folder.path(), 1);

    let old = folder.path().join("0.pes");
    let renamed = library.rename(&old, "Rose").unwrap();
    assert_eq!(renamed.to, folder.path().join("Rose.pes"));
    assert!(!old.exists());
    assert_eq!(open(&library, folder.path(), 2), (2, vec![]));

    let taken = library.rename(&renamed.to, "1");
    assert_eq!(
        taken,
        Err("There is already something with this name.".to_owned())
    );
    assert!(library.rename(&renamed.to, "a/b").is_err());
    assert!(renamed.to.exists());
}

#[test]
fn renames_folders_and_keeps_details_of_everything_inside() {
    let root = tempfile::tempdir().unwrap();
    // The second name starts the same way, but isn't inside the first.
    let (old, other) = (root.path().join("Old"), root.path().join("Older"));
    let inner = old.join("inner");
    for folder in [&old, &other, &inner] {
        std::fs::create_dir(folder).unwrap();
        write_designs(folder, 2);
    }
    let library = Library::new(Cache::in_memory());
    for (visit, folder) in [&old, &other, &inner].into_iter().enumerate() {
        open(&library, folder, visit as u64 + 1);
    }
    assert!(library.rename(&old, "Older").is_err());

    // Folder names can have dots, which aren't extensions.
    let new = library.rename(&old, "New v1.5").unwrap().to;
    assert_eq!(new, root.path().join("New v1.5"));
    assert_eq!(open(&library, &new, 10), (2, vec![]));
    assert_eq!(open(&library, &new.join("inner"), 11), (2, vec![]));
    assert_eq!(open(&library, &other, 12), (2, vec![]));
}

#[test]
fn copied_designs_do_not_need_reading_again() {
    let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write_designs(from.path(), 3);
    let library = Library::new(Cache::in_memory());
    let (_, paths) = open(&library, from.path(), 1);

    let report = library.copy_files(plan_copy(&paths, to.path()), OnClash::Refuse);
    assert_eq!(report.moved.len(), 3);
    assert_eq!(open(&library, to.path(), 2), (3, vec![]));
    assert_eq!(open(&library, from.path(), 3), (3, vec![]));
}

#[test]
fn designs_in_copied_and_moved_folders_do_not_need_reading_again() {
    let root = tempfile::tempdir().unwrap();
    // Put back together with the computer's own separators, like real paths.
    let place = |name: &str| -> PathBuf { root.path().join(name).components().collect() };
    for name in ["Designs/Animals/Cats", "Copies", "Moved"] {
        std::fs::create_dir_all(place(name)).unwrap();
    }
    write_designs(&place("Designs/Animals"), 2);
    write_designs(&place("Designs/Animals/Cats"), 1);
    let library = Library::new(Cache::in_memory());
    open(&library, &place("Designs/Animals"), 1);
    open(&library, &place("Designs/Animals/Cats"), 2);

    let animals = [place("Designs/Animals")];
    library.copy_files(plan_copy(&animals, &place("Copies")), OnClash::Refuse);
    library.move_files(plan(&animals, &place("Moved")), OnClash::Refuse);
    let mut visit = 2;
    for folder in ["Copies", "Moved"] {
        for (inside, count) in [("Animals", 2), ("Animals/Cats", 1)] {
            visit += 1;
            let folder = place(&format!("{folder}/{inside}"));
            assert_eq!(
                open(&library, &folder, visit),
                (count, vec![]),
                "{folder:?}"
            );
        }
    }
}

#[test]
fn clears_up_unfinished_copies_when_a_folder_is_opened() {
    let folder = tempfile::tempdir().unwrap();
    write_designs(folder.path(), 1);
    let part = folder.path().join(".Rose.pes.shewme-part");
    std::fs::write(&part, "half").unwrap();
    let library = Library::new(Cache::in_memory());
    open(&library, folder.path(), 1);
    for _ in 0..500 {
        if !part.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!part.exists());
    assert!(folder.path().join("0.pes").exists());
    assert!(!library.is_busy());
}

/// Names of everything found, from the folder being searched.
fn find(library: &Library, root: &Path, visit: u64, query: &Query) -> Vec<String> {
    let mut names = Vec::new();
    let is_complete = library
        .scan(
            root,
            visit,
            |path| query.matches_name(path),
            |found, _| {
                for found in found {
                    if query.matches_design(&found.outcome) {
                        let path = found.file.path.strip_prefix(root).unwrap();
                        names.push(path.to_string_lossy().replace('\\', "/"));
                    }
                }
                true
            },
        )
        .unwrap();
    assert!(is_complete);
    names
}

#[test]
fn searches_every_folder_inside() {
    let root = tempfile::tempdir().unwrap();
    for folder in ["Roses/Small", "Tulips"] {
        let folder = root.path().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        write_designs(&folder, 3);
    }
    write_designs(root.path(), 1);
    std::fs::write(root.path().join("Tulips/bad.pes"), "nonsense").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.path(), root.path().join("Roses/round")).unwrap();

    let library = Library::new(Cache::in_memory());
    // The second time, everything is already known.
    for visit in [1_u64, 5] {
        let find = |step, query: Query| find(&library, root.path(), visit + step, &query);
        let words = |words: &str| Query {
            words: words.into(),
            ..Query::default()
        };
        assert_eq!(find(0, words("rose 2")), ["Roses/Small/2.pes"]);
        assert_eq!(find(1, words("tulip")).len(), 4);
        let hoop = |side| Query {
            hoop: Some((side, side)),
            ..Query::default()
        };
        assert_eq!(find(2, hoop(100)).len(), 7);
        assert!(find(3, hoop(1)).is_empty());
    }
    // Pictures are drawn when they are needed.
    let path = root.path().join("Tulips/1.pes");
    assert!(library.thumbnail(&path).unwrap().is_some());
}

#[test]
fn searching_stops_when_something_else_is_opened() {
    let root = tempfile::tempdir().unwrap();
    for number in 0..20 {
        let folder = root.path().join(number.to_string());
        std::fs::create_dir(&folder).unwrap();
        write_designs(&folder, 100);
    }
    let library = Library::new(Cache::in_memory());
    let mut most = 0;
    let is_complete = library.scan(
        root.path(),
        1,
        |_| true,
        |_, progress| {
            most = progress.designs;
            library.open(root.path(), 2, |_, _| {}).unwrap();
            true
        },
    );
    // It can finish before there is anything to report.
    assert!(!is_complete.unwrap() || most == 2000);
    // An old request that arrives late does nothing.
    assert!(!library.scan(root.path(), 1, |_| true, |_, _| true).unwrap());
    assert!(
        library
            .scan(&root.path().join("no"), 3, |_| true, |_, _| true)
            .is_err()
    );
}

#[test]
fn finds_designs_that_are_the_same() {
    let root = tempfile::tempdir().unwrap();
    let write = |name: &str, colour: u8, stitches: i32| {
        let path = root.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut design = PesBuilder::new("0020").colours(&[colour]);
        for i in 0..stitches.abs() {
            design = design.stitch(if i % 2 == 0 { 60 } else { -55 }, 3);
        }
        if stitches < 0 {
            design = design.stitch(0, 0);
        }
        std::fs::write(path, design.build()).unwrap();
    };
    write("a.pes", 5, 2000);
    // The last stitch is repeated.
    write("b.pes", 5, -2000);
    write("Copies/a.pes", 5, 2000);
    write("Copies/blue.pes", 1, 2000);
    write("Copies/other.pes", 5, 900);
    std::fs::write(root.path().join("bad 1.pes"), "nonsense").unwrap();
    std::fs::write(root.path().join("bad 2.pes"), "nonsense").unwrap();

    let library = Library::new(Cache::in_memory());
    let find = |visit, sameness, limit| {
        let found = library
            .find_duplicates(root.path(), visit, sameness, limit, |_| true)
            .unwrap()
            .unwrap();
        let sets: Vec<Vec<String>> = found
            .sets
            .iter()
            .map(|set| {
                set.iter()
                    .map(|(file, _)| {
                        let path = file.path.strip_prefix(root.path()).unwrap();
                        path.to_string_lossy().replace('\\', "/")
                    })
                    .collect()
            })
            .collect();
        (sets, found.totals)
    };
    let (sets, totals) = find(1, Sameness::Colours, 10);
    assert_eq!(sets, [["a.pes", "Copies/a.pes"]]);
    let size = std::fs::metadata(root.path().join("a.pes")).unwrap().len();
    assert_eq!(
        (totals.sets, totals.extra, totals.extra_bytes),
        (1, 1, size)
    );

    let (sets, _) = find(2, Sameness::Stitching, 10);
    assert_eq!(sets, [["a.pes", "Copies/a.pes", "Copies/blue.pes"]]);

    // One more stitch in a different type of file still looks the same.
    let near = Sameness::Looks { stitches_apart: 1 };
    std::fs::rename(root.path().join("b.pes"), root.path().join("b.pec")).unwrap();
    let (sets, _) = find(3, near, 10);
    let same = ["a.pes", "b.pec", "Copies/a.pes", "Copies/blue.pes"];
    assert_eq!(sets, [same]);

    // Too many to show, but they are still counted.
    let (sets, totals) = find(4, near, 3);
    assert!(sets.is_empty());
    assert_eq!(totals.extra, 3);

    let exact = Sameness::Looks { stitches_apart: 0 };
    let (sets, _) = find(5, exact, 10);
    assert_eq!(sets, [["a.pes", "Copies/a.pes", "Copies/blue.pes"]]);

    let stopped = library.find_duplicates(root.path(), 5, Sameness::Colours, 10, |_| true);
    assert!(stopped.unwrap().is_none());
}

#[test]
fn every_design_in_a_set_is_near_the_first() {
    let root = tempfile::tempdir().unwrap();
    // Each looks like the one before, but the third is too far from the first.
    for (name, extra) in [("a.pes", 0), ("b.pes", 1), ("c.pes", 2)] {
        let mut design = PesBuilder::new("0020").colours(&[5]);
        for i in 0..2000 {
            design = design.stitch(if i % 2 == 0 { 60 } else { -55 }, 3);
        }
        for _ in 0..extra {
            design = design.stitch(0, 0);
        }
        std::fs::write(root.path().join(name), design.build()).unwrap();
    }
    let library = Library::new(Cache::in_memory());
    let sizes = |visit, stitches_apart| {
        let looks = Sameness::Looks { stitches_apart };
        let found = library.find_duplicates(root.path(), visit, looks, 10, |_| true);
        let sets = found.unwrap().unwrap().sets;
        sets.iter().map(Vec::len).collect::<Vec<_>>()
    };
    assert_eq!(sizes(1, 1), [2]);
    assert_eq!(sizes(2, 2), [3]);
}
