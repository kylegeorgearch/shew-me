#[path = "../../design/tests/support/dst.rs"]
mod dst;

use std::fs;
use std::path::{Path, PathBuf};

use dst::DstBuilder;
use shew_library::{Cache, FileStamp, Library, Outcome, Summary, examine, list, picture};

const RED: [u8; 8] = [255, 0, 0, 0, 255, 0, 0, 0];
const BLUE: [u8; 8] = [0, 0, 255, 0, 0, 0, 255, 0];

fn write_design(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    let design = DstBuilder::new("").stitch(0, 0).stitch(50, 20);
    let design = design.colour_change().stitch(-30, 40).stitch(10, 10);
    fs::write(&path, design.build()).unwrap();
    path
}

fn summary(design: &Path) -> Summary {
    match examine(design).unwrap().outcome {
        Outcome::Ready { summary } => summary,
        Outcome::Failed { message } => panic!("{message}"),
    }
}

fn colours(summary: &Summary) -> Vec<&str> {
    summary.colours.iter().map(|c| c.hex.as_str()).collect()
}

#[test]
fn uses_the_list_beside_a_design() {
    let folder = tempfile::tempdir().unwrap();
    let design = write_design(folder.path(), "Rose.dst");
    let before = summary(&design);
    assert_eq!((before.has_colours, before.colours_from), (false, None));
    let old_picture = picture(&design, 100).unwrap();

    fs::write(folder.path().join("Tulip.rgb"), BLUE).unwrap();
    fs::write(folder.path().join("Rose.rgb"), RED).unwrap();
    let after = summary(&design);
    assert!(after.has_colours);
    assert_eq!(after.colours_from.as_deref(), Some("Rose.rgb"));
    assert_eq!(colours(&after), ["#ff0000"]);
    assert_ne!(picture(&design, 100).unwrap(), old_picture);
}

#[test]
fn skips_files_that_are_not_really_colour_lists() {
    let folder = tempfile::tempdir().unwrap();
    let design = write_design(folder.path(), "Rose.dst");
    fs::write(folder.path().join("Rose.rgb"), "a picture").unwrap();
    fs::create_dir(folder.path().join("Rose.edr")).unwrap();
    assert_eq!(summary(&design).colours_from, None);

    fs::write(folder.path().join("Rose.col"), "2\n0,0,0,255\n1,0,0,255\n").unwrap();
    let summary = summary(&design);
    assert_eq!(summary.colours_from.as_deref(), Some("Rose.col"));
    assert_eq!(colours(&summary), ["#0000ff"]);
}

#[test]
fn reads_a_design_again_when_its_list_changes() {
    let folder = tempfile::tempdir().unwrap();
    let path = write_design(folder.path(), "Rose.dst");
    let colour_list = folder.path().join("Rose.rgb");
    let cache = Cache::in_memory();
    let is_known = |cache: &Cache| {
        let designs = list(folder.path()).unwrap().designs;
        // Both ways of looking at a file must agree.
        assert_eq!(designs, [FileStamp::of(&path).unwrap()]);
        let is_known = cache.outcomes(folder.path(), &designs)[0].is_some();
        assert_eq!(cache.thumbnail(&designs[0]).is_some(), is_known);
        cache.remember(&designs[0], &examine(&path).unwrap());
        is_known
    };

    assert!(!is_known(&cache));
    assert!(is_known(&cache));
    fs::write(&colour_list, RED).unwrap();
    assert!(!is_known(&cache));
    assert!(is_known(&cache));
    fs::write(folder.path().join("Rose.edr"), BLUE).unwrap();
    assert!(!is_known(&cache));
    fs::write(&colour_list, [RED, BLUE].concat()).unwrap();
    assert!(!is_known(&cache));
    fs::remove_file(&colour_list).unwrap();
    assert!(!is_known(&cache));
    assert!(is_known(&cache));
}

#[test]
fn colour_lists_are_not_listed_as_designs() {
    let folder = tempfile::tempdir().unwrap();
    write_design(folder.path(), "Rose.dst");
    for name in ["Rose.rgb", "Rose.edr", "Other.col", "Rose.inf"] {
        fs::write(folder.path().join(name), RED).unwrap();
    }
    let contents = list(folder.path()).unwrap();
    assert_eq!(contents.designs.len(), 1);
    assert!(contents.folders.is_empty());
}

#[test]
fn colour_lists_are_renamed_with_their_design() {
    let folder = tempfile::tempdir().unwrap();
    let design = write_design(folder.path(), "Rose.dst");
    fs::write(folder.path().join("Rose.rgb"), RED).unwrap();
    let library = Library::new(Cache::in_memory());

    let renamed = library.rename(&design, "Mrs. Tulip").unwrap();
    assert_eq!(
        summary(&renamed.to).colours_from.as_deref(),
        Some("Mrs. Tulip.rgb")
    );
    // Only the capitals change, which finds the files themselves in the way.
    let renamed = library.rename(&renamed.to, "mrs. tulip").unwrap();
    assert_eq!(renamed.with.len(), 1);
    assert_eq!(
        summary(&renamed.to).colours_from.as_deref(),
        Some("mrs. tulip.rgb")
    );
}
