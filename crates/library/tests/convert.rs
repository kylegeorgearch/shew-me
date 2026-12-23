#[path = "../../design/tests/support/dst.rs"]
mod dst;

use std::path::{Path, PathBuf};

use dst::DstBuilder;
use shew_library::{Cache, Library, OnClash, Outcome, Summary, conversion_clashes, examine};

fn dst(length: i32) -> Vec<u8> {
    DstBuilder::new("")
        .stitch(0, 0)
        .stitch(length, 20)
        .colour_change()
        .stitch(3, 3)
        .build()
}

struct Example(tempfile::TempDir);

impl Example {
    fn new(files: &[(&str, &[u8])]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        for (name, data) in files {
            std::fs::write(folder.path().join(name), data).unwrap();
        }
        Self(folder)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn names(&self) -> Vec<String> {
        let entries = std::fs::read_dir(self.0.path()).unwrap();
        let mut names: Vec<_> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn convert(&self, names: &[&str], on_clash: OnClash) -> shew_library::MoveReport {
        let designs: Vec<_> = names.iter().map(|name| self.path(name)).collect();
        Library::new(Cache::in_memory()).convert(&designs, self.0.path(), on_clash)
    }
}

fn summary(path: &Path) -> Summary {
    match examine(path).unwrap().outcome {
        Outcome::Ready { summary } => summary,
        Outcome::Failed { message } => panic!("{message}"),
    }
}

#[test]
fn uses_the_colour_list_and_leaves_the_original_alone() {
    let data = dst(50);
    let example = Example::new(&[
        ("Rose.dst", &data),
        // Red, then black.
        ("Rose.rgb", &[237, 23, 31, 0, 0, 0, 0, 0]),
    ]);
    let report = example.convert(&["Rose.dst"], OnClash::Refuse);
    assert_eq!(report.moved[0].to, example.path("Rose.pes"));
    assert_eq!(example.names(), ["Rose.dst", "Rose.pes", "Rose.rgb"]);
    assert_eq!(std::fs::read(example.path("Rose.dst")).unwrap(), data);

    let (old, new) = (
        summary(&example.path("Rose.dst")),
        summary(&example.path("Rose.pes")),
    );
    assert_eq!(
        (new.stitches, new.width, new.height),
        (old.stitches, old.width, old.height)
    );
    let names: Vec<_> = new.colours.iter().filter_map(|c| c.name.clone()).collect();
    assert_eq!(names, ["Red", "Black"]);
}

#[test]
fn never_replaces_anything() {
    let example = Example::new(&[
        ("Rose.dst", &dst(50)),
        ("ROSE.tap", &dst(60)[512..]),
        ("Rose.pes", b"already here"),
    ]);
    let both = ["Rose.dst", "ROSE.tap"];
    let designs = both.map(|name| example.path(name));
    let clashes = conversion_clashes(&designs, example.0.path());
    assert!(clashes.contains(&"Rose.pes".to_owned()));

    let report = example.convert(&["Rose.dst"], OnClash::Refuse);
    assert_eq!((report.moved.len(), report.failed.len()), (0, 1));
    let report = example.convert(&both, OnClash::Skip);
    assert_eq!((report.moved.len(), report.failed.len()), (0, 0));
    assert_eq!(example.names().len(), 3);

    let report = example.convert(&both, OnClash::KeepBoth);
    assert_eq!(report.moved.len(), 2);
    assert_eq!(example.names().len(), 5);
    let old = std::fs::read(example.path("Rose.pes")).unwrap();
    assert_eq!(old, b"already here");
}

#[test]
fn numbers_designs_that_would_have_the_same_name() {
    let example = Example::new(&[("Rose.dst", &dst(50)), ("Rose.tap", &dst(60)[512..])]);
    let report = example.convert(&["Rose.dst", "Rose.tap"], OnClash::Refuse);
    assert!(report.failed.is_empty());
    assert_eq!(summary(&example.path("Rose.pes")).width, 53);
    assert_eq!(summary(&example.path("Rose (2).pes")).width, 63);
}

#[test]
fn explains_what_can_not_be_converted() {
    let mut cut_short = dst(50);
    cut_short.truncate(516);
    let example = Example::new(&[
        ("bad.dst", b"not a design"),
        ("short.dst", &cut_short),
        ("good.dst", &dst(50)),
    ]);
    let report = example.convert(
        &["bad.dst", "short.dst", "good.dst", "no.dst"],
        OnClash::Refuse,
    );
    assert_eq!(report.moved.len(), 1);
    assert_eq!(report.failed.len(), 3);
    assert!(report.failed[1].message.contains("missing"));
    assert_eq!(example.names().len(), 4);
}
