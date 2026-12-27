#[path = "../../design/tests/support/dst.rs"]
mod dst;

use std::path::{Path, PathBuf};

use dst::DstBuilder;
use shew_library::{
    Cache, Conversion, Library, OnClash, Outcome, Summary, conversion_clashes, examine,
};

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

fn convert_and_move(example: &Example, designs: &[&str], on_clash: OnClash) -> Conversion {
    let designs: Vec<_> = designs.iter().map(|name| example.path(name)).collect();
    Library::new(Cache::in_memory())
        .convert_and_move(&designs, example.0.path(), on_clash, " originals ")
        .unwrap()
}

#[test]
fn moves_originals_and_their_colours_beside_where_they_were() {
    let example = Example::new(&[
        ("Rose.dst", &dst(50)),
        ("Rose.rgb", &[237, 23, 31, 0, 0, 0, 0, 0]),
        ("bad.dst", b"not a design"),
    ]);
    std::fs::create_dir(example.path("More")).unwrap();
    std::fs::write(example.path("More/Daisy.dst"), dst(60)).unwrap();

    let designs = ["Rose.dst", "bad.dst", "More/Daisy.dst"];
    let report = convert_and_move(&example, &designs, OnClash::Refuse);
    assert_eq!((report.made.moved.len(), report.made.failed.len()), (2, 1));
    assert_eq!(report.originals.moved.len(), 2);
    assert!(report.originals.failed.is_empty());
    assert_eq!(report.new_folders.len(), 2);
    // One that couldn't be converted stays put.
    let names = ["Daisy.pes", "More", "Rose.pes", "bad.dst", "originals"];
    assert_eq!(example.names(), names);
    for name in [
        "originals/Rose.dst",
        "originals/Rose.rgb",
        "More/originals/Daisy.dst",
    ] {
        assert!(example.path(name).is_file(), "{name}");
    }
}

#[test]
fn never_replaces_an_older_original() {
    let example = Example::new(&[("Rose.dst", &dst(50))]);
    std::fs::create_dir(example.path("originals")).unwrap();
    std::fs::write(example.path("originals/Rose.dst"), "older").unwrap();
    let report = convert_and_move(&example, &["Rose.dst"], OnClash::Refuse);
    assert_eq!(
        report.originals.moved[0].to,
        example.path("originals").join("Rose (2).dst")
    );
    assert!(report.new_folders.is_empty());
    let older = std::fs::read(example.path("originals/Rose.dst")).unwrap();
    assert_eq!(older, b"older");
}

#[test]
fn originals_stay_when_there_is_nowhere_for_them_to_go() {
    let example = Example::new(&[
        ("Rose.dst", &dst(50)),
        ("Lily.dst", &dst(50)),
        ("Lily.pes", b"already here"),
        ("originals", b"a file, not a folder"),
    ]);
    let report = convert_and_move(&example, &["Rose.dst", "Lily.dst"], OnClash::Skip);
    // Lily was skipped, so nothing was going to happen to its original.
    assert_eq!(report.originals.failed.len(), 1);
    assert_eq!(report.originals.failed[0].path, example.path("Rose.dst"));
    let names = ["Lily.dst", "Lily.pes", "Rose.dst", "Rose.pes", "originals"];
    assert_eq!(example.names(), names);
}

#[test]
fn refuses_a_bad_folder_name_before_converting() {
    let example = Example::new(&[("Rose.dst", &dst(50))]);
    let designs = [example.path("Rose.dst")];
    let library = Library::new(Cache::in_memory());
    for name in ["", "a/b", "..", "con"] {
        let result = library.convert_and_move(&designs, example.0.path(), OnClash::Refuse, name);
        assert!(result.is_err(), "{name}");
    }
    assert_eq!(example.names(), ["Rose.dst"]);
}
