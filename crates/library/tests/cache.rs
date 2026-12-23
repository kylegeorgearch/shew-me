#[path = "../../design/tests/support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};

use shew_library::{Cache, FileStamp, Outcome, Summary, examine, picture};
use support::PesBuilder;

fn write_design(folder: &Path, name: &str, stitches: usize) -> PathBuf {
    let design = (0..stitches).fold(PesBuilder::new("0020").colours(&[5, 20]), |d, _| {
        d.stitch(30, 10)
    });
    let path = folder.join(name);
    std::fs::write(&path, design.colour_change().stitch(-30, 0).build()).unwrap();
    path
}

fn summary(outcome: Outcome) -> Summary {
    match outcome {
        Outcome::Ready { summary } => summary,
        Outcome::Failed { message } => panic!("{message}"),
    }
}

#[test]
fn examines_a_design() {
    let folder = tempfile::tempdir().unwrap();
    let path = write_design(folder.path(), "a.pes", 4);
    let examined = examine(&path).unwrap();
    assert!(examined.thumbnail.unwrap().starts_with(b"\x89PNG"));
    assert!(examined.fingerprint.is_some());

    let summary = summary(examined.outcome);
    assert_eq!((summary.width, summary.height), (120, 40));
    assert_eq!(summary.stitches, 5);
    assert_eq!(summary.colours[0].hex, "#ed171f");
    assert!(picture(&path, 500).unwrap().is_some());
}

#[test]
fn files_that_are_not_designs_fail_politely() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("fake.pes");
    std::fs::write(&path, "hello").unwrap();
    let examined = examine(&path).unwrap();
    assert!(matches!(examined.outcome, Outcome::Failed { .. }));
    assert_eq!(picture(&path, 500).unwrap(), None);

    assert!(examine(&folder.path().join("missing.pes")).is_err());
}

#[test]
fn remembers_designs_after_closing() {
    let folder = tempfile::tempdir().unwrap();
    let database = folder.path().join("cache.db");
    let stamp = FileStamp::of(write_design(folder.path(), "a.pes", 4)).unwrap();
    let examined = examine(&stamp.path).unwrap();
    Cache::open(&database).remember(&stamp, &examined);

    let cache = Cache::open(&database);
    let outcomes = cache.outcomes(folder.path(), std::slice::from_ref(&stamp));
    assert_eq!(outcomes, [Some(examined.outcome)]);
    assert_eq!(cache.thumbnail(&stamp), examined.thumbnail);
}

#[test]
fn forgets_designs_that_change() {
    let folder = tempfile::tempdir().unwrap();
    let cache = Cache::in_memory();
    let before = FileStamp::of(write_design(folder.path(), "a.pes", 4)).unwrap();
    cache.remember(&before, &examine(&before.path).unwrap());

    let after = FileStamp::of(write_design(folder.path(), "a.pes", 9)).unwrap();
    assert_eq!(
        cache.outcomes(folder.path(), std::slice::from_ref(&after)),
        [None]
    );
    assert_eq!(cache.thumbnail(&after), None);

    cache.remember(&after, &examine(&after.path).unwrap());
    let outcome = cache.outcomes(folder.path(), &[after]).remove(0).unwrap();
    assert_eq!(summary(outcome).stitches, 10);
}

#[test]
fn a_damaged_or_missing_cache_starts_again() {
    let folder = tempfile::tempdir().unwrap();
    let database = folder.path().join("cache.db");
    std::fs::write(&database, "this is not a database".repeat(500)).unwrap();
    let stamp = FileStamp::of(write_design(folder.path(), "a.pes", 4)).unwrap();
    let cache = Cache::open(&database);
    cache.remember(&stamp, &examine(&stamp.path).unwrap());
    drop(cache);
    assert!(Cache::open(&database).thumbnail(&stamp).is_some());

    std::fs::remove_file(&database).unwrap();
    assert!(Cache::open(&database).thumbnail(&stamp).is_none());

    // A folder that doesn't exist can't hold a database, but nothing breaks.
    Cache::open(&folder.path().join("missing/cache.db"))
        .remember(&stamp, &examine(&stamp.path).unwrap());
}
