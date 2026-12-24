#[path = "../../design/tests/support/dst.rs"]
mod dst;
#[path = "../../design/tests/support/mod.rs"]
mod support;

use std::io::Write;
use std::path::{Path, PathBuf};

use dst::DstBuilder;
use shew_library::{
    Cache, Extraction, FileStamp, Library, OnClash, Outcome, examine, extraction_clashes,
    is_in_archive, list, picture,
};
use support::PesBuilder;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

fn pes() -> Vec<u8> {
    PesBuilder::new("0020").colours(&[5]).stitch(50, 20).build()
}

/// Not compressed, so that tests can find and change what's inside.
fn write_zip(path: &Path, files: &[(&str, &[u8])]) {
    let mut zip = ZipWriter::new(std::fs::File::create(path).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, data) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
}

struct Example {
    root: tempfile::TempDir,
    zip: PathBuf,
}

fn example(files: &[(&str, &[u8])]) -> Example {
    let root = tempfile::tempdir().unwrap();
    let zip = root.path().join("Roses.zip");
    write_zip(&zip, files);
    Example { root, zip }
}

impl Example {
    fn everything(&self) -> Extraction {
        Extraction {
            zip: self.zip.clone(),
            chosen: Vec::new(),
            to: self.root.path().to_owned(),
            new_folder: None,
            delete_zip: false,
        }
    }

    /// Every file under the folder the zip file is in, apart from itself.
    fn files(&self) -> Vec<String> {
        fn walk(folder: &Path, root: &Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, root, found);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_string_lossy();
                    found.push(name.replace('\\', "/"));
                }
            }
        }
        let mut found = Vec::new();
        walk(self.root.path(), self.root.path(), &mut found);
        found.retain(|name| name != "Roses.zip");
        found.sort();
        found
    }
}

fn library() -> Library {
    Library::new(Cache::in_memory())
}

fn names(folders: &[shew_library::Folder]) -> Vec<&str> {
    folders.iter().map(|folder| folder.name.as_str()).collect()
}

#[test]
fn opens_like_a_folder() {
    let pes = pes();
    let example = example(&[
        ("1.pes", &pes),
        ("Red/10.pes", &pes),
        ("Red/2.pes", &pes),
        ("Red/notes.txt", b"hello"),
        ("Blue\\3.pes", &pes),
        ("__MACOSX/1.pes", b"junk"),
    ]);
    let outside = list(example.root.path()).unwrap();
    assert_eq!(names(&outside.archives), ["Roses.zip"]);
    assert!(outside.folders.is_empty());

    let top = list(&example.zip).unwrap();
    assert_eq!(names(&top.folders), ["Blue", "Red"]);
    assert_eq!(top.designs[0].path, example.zip.join("1.pes"));
    let red = list(&top.folders[1].path).unwrap();
    let designs: Vec<_> = red
        .designs
        .iter()
        .map(|file| file.path.file_name().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(designs, ["2.pes", "10.pes"]);
    assert_eq!(red.designs[0].size, pes.len() as u64);

    let design = &red.designs[0];
    assert_eq!(FileStamp::of(&design.path).unwrap(), *design);
    let examined = examine(&design.path).unwrap();
    assert!(matches!(examined.outcome, Outcome::Ready { .. }));
    assert!(picture(&design.path, 300).unwrap().is_some());
    assert!(library().thumbnail(&design.path).unwrap().is_some());

    assert!(list(&example.zip.join("Green")).is_err());
    assert!(examine(&example.zip.join("no.pes")).is_err());
    assert!(is_in_archive(&example.zip) && !is_in_archive(example.root.path()));
}

#[test]
fn uses_colour_lists_inside() {
    let dst = DstBuilder::new("").stitch(0, 0).stitch(50, 20).build();
    let example = example(&[
        ("a/Rose.dst", &dst),
        ("a/ROSE.RGB", &[0, 0, 255, 0]),
        ("Rose.rgb", &[255, 0, 0, 0]),
    ]);
    let file = &list(&example.zip.join("a")).unwrap().designs[0];
    assert!(!file.colours.is_empty());
    assert_eq!(FileStamp::of(&file.path).unwrap(), *file);
    let Outcome::Ready { summary } = examine(&file.path).unwrap().outcome else {
        panic!("it should be readable");
    };
    assert_eq!(summary.colours_from.as_deref(), Some("ROSE.RGB"));
}

#[test]
fn unpacks_into_a_new_folder() {
    let example = example(&[("1.pes", b"one"), ("Red/2.pes", b"two"), ("a.txt", b"")]);
    let request = Extraction {
        new_folder: Some("Roses".into()),
        ..example.everything()
    };
    for (count, folder) in [(3, "Roses"), (6, "Roses (2)")] {
        assert!(extraction_clashes(&request).unwrap().is_empty());
        let report = library().extract(&request, OnClash::Refuse).unwrap();
        assert_eq!(report.moved[0].to, example.root.path().join(folder));
        assert_eq!(example.files().len(), count);
    }
    let files = example.files();
    assert_eq!(
        files[3..],
        ["Roses/1.pes", "Roses/Red/2.pes", "Roses/a.txt"]
    );
}

#[test]
fn does_not_make_a_folder_inside_one_with_the_same_name() {
    let example = example(&[("roses/1.pes", b"one"), ("roses/Red/2.pes", b"two")]);
    let request = Extraction {
        new_folder: Some("Roses".into()),
        ..example.everything()
    };
    library().extract(&request, OnClash::Refuse).unwrap();
    assert_eq!(example.files(), ["Roses/1.pes", "Roses/Red/2.pes"]);
}

#[test]
fn never_replaces_anything() {
    let example = example(&[
        ("Rose.dst", b"new"),
        ("Rose.rgb", b"new colours"),
        ("Tulip.pes", b"tulip"),
    ]);
    let old = example.root.path().join("Rose.dst");
    std::fs::write(&old, "old").unwrap();
    let request = example.everything();
    assert_eq!(extraction_clashes(&request).unwrap(), ["Rose.dst"]);

    let report = library().extract(&request, OnClash::Refuse).unwrap();
    assert_eq!((report.moved.len(), report.failed.len()), (1, 1));
    let report = library().extract(&request, OnClash::KeepBoth).unwrap();
    assert_eq!(report.moved.len(), 2);
    assert_eq!(
        example.files(),
        // The colour list still matches its design.
        [
            "Rose (2).dst",
            "Rose (2).rgb",
            "Rose.dst",
            "Tulip (2).pes",
            "Tulip.pes"
        ]
    );
    assert_eq!(std::fs::read(old).unwrap(), b"old");
}

#[test]
fn does_not_claim_a_colour_list_that_was_already_there() {
    let example = example(&[
        ("Rose.dst", b"rose"),
        ("Rose.rgb", b"same"),
        ("Fern.dst", b"fern"),
        ("Fern.rgb", b"new"),
    ]);
    std::fs::write(example.root.path().join("Rose.rgb"), "same").unwrap();
    let report = library()
        .extract(&example.everything(), OnClash::Refuse)
        .unwrap();
    let lists: Vec<_> = report.moved.iter().flat_map(|item| &item.with).collect();
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0].to, example.root.path().join("Fern.rgb"));
}

#[test]
fn unpacks_only_what_was_chosen() {
    let example = example(&[
        ("Red/1.pes", b"one"),
        ("Red/2.pes", b"two"),
        ("Red/Dark/3.pes", b"three"),
        ("Red/Darker/4.pes", b"four"),
    ]);
    let request = Extraction {
        chosen: vec![example.zip.join("Red/2.pes"), example.zip.join("Red/Dark")],
        ..example.everything()
    };
    library().extract(&request, OnClash::Refuse).unwrap();
    assert_eq!(example.files(), ["2.pes", "Dark/3.pes"]);
}

#[test]
fn names_can_not_lead_anywhere_else() {
    let example = example(&[
        ("../../up.pes", b"x"),
        ("/tmp/top.pes", b"x"),
        ("C:\\Windows\\drive.pes", b"x"),
        ("a/./b.pes", b"x"),
        ("NUL.pes", b"x"),
        ("what?.pes", b"x"),
        ("what*.pes", b"x"),
        ("end./x.pes", b"x"),
    ]);
    let request = Extraction {
        new_folder: Some("Out".into()),
        ..example.everything()
    };
    library().extract(&request, OnClash::Refuse).unwrap();
    assert_eq!(
        example.files(),
        [
            "Out/C_/Windows/drive.pes",
            "Out/_NUL.pes",
            "Out/a/b.pes",
            "Out/end_/x.pes",
            "Out/tmp/top.pes",
            "Out/what_ (2).pes",
            "Out/what_.pes",
        ]
    );
}

/// Changes a two-byte value at an offset in every header of one kind.
fn patch(zip: &Path, signature: &[u8], offset: usize, value: &[u8]) {
    let mut data = std::fs::read(zip).unwrap();
    let headers: Vec<_> = (0..data.len() - signature.len())
        .filter(|&at| data[at..].starts_with(signature))
        .collect();
    assert!(!headers.is_empty());
    for at in headers {
        data[at + offset..at + offset + value.len()].copy_from_slice(value);
    }
    std::fs::write(zip, data).unwrap();
}

const FILE_HEADER: &[u8] = b"PK\x03\x04";
const LIST_HEADER: &[u8] = b"PK\x01\x02";

fn extract_error(example: &Example) -> String {
    let error = library()
        .extract(&example.everything(), OnClash::Refuse)
        .unwrap_err();
    // Nothing is left behind.
    assert!(example.files().is_empty(), "{:?}", example.files());
    error.to_string()
}

#[test]
fn explains_zip_files_with_a_password() {
    let example = example(&[("1.pes", &pes())]);
    patch(&example.zip, FILE_HEADER, 6, &[1, 0]);
    patch(&example.zip, LIST_HEADER, 8, &[1, 0]);
    assert!(extract_error(&example).contains("password"));
    // What's in it can still be seen.
    let design = &list(&example.zip).unwrap().designs[0];
    let Outcome::Failed { message } = examine(&design.path).unwrap().outcome else {
        panic!("it should be locked");
    };
    assert!(message.contains("password"));
}

#[test]
fn notices_damage() {
    let example = example(&[("ok.pes", b"fine"), ("1.pes", b"some stitches")]);
    let data = std::fs::read(&example.zip).unwrap();
    let mut damaged = data.clone();
    let at = data
        .windows(13)
        .position(|part| part == b"some stitches")
        .unwrap();
    damaged[at] = b'S';
    std::fs::write(&example.zip, &damaged).unwrap();
    let message = extract_error(&example);
    assert!(
        message.contains("1.pes") && message.contains("damaged"),
        "{message}"
    );

    std::fs::write(&example.zip, &data[..data.len() / 2]).unwrap();
    assert!(extract_error(&example).contains("damaged"));
    std::fs::write(&example.zip, "not a zip file").unwrap();
    assert!(list(&example.zip).is_err());
}

#[test]
fn does_not_trust_sizes() {
    // Claims to be nearly 4 GB, which adds up to more than is allowed.
    let files: Vec<(String, &[u8])> = (0..6).map(|i| (format!("{i}.pes"), &b"x"[..])).collect();
    let files: Vec<(&str, &[u8])> = files.iter().map(|(name, data)| (&**name, *data)).collect();
    let big = example(&files);
    patch(&big.zip, LIST_HEADER, 24, &[0xfe, 0xff, 0xff, 0xff]);
    let message = extract_error(&big);
    assert!(
        message.contains("too big") || message.contains("damaged"),
        "{message}"
    );

    // Unpacks to far more than it claims.
    let root = tempfile::tempdir().unwrap();
    let zip = root.path().join("Roses.zip");
    let mut writer = ZipWriter::new(std::fs::File::create(&zip).unwrap());
    writer
        .start_file("1.pes", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(&vec![0; 5_000_000]).unwrap();
    writer.finish().unwrap();
    patch(&zip, LIST_HEADER, 24, &[100, 0, 0, 0]);
    let small = Example { root, zip };
    extract_error(&small);
}

#[test]
fn damaged_zip_files_never_crash() {
    // Most of the time goes on waiting for the drive, so overlap the waits.
    std::thread::scope(|scope| {
        for seed in 1..=4 {
            scope.spawn(move || open_damaged(seed, 125));
        }
    });
}

fn open_damaged(seed: u64, count: usize) {
    let pes = pes();
    let example = example(&[("1.pes", &pes), ("a/2.pes", &pes), ("b.txt", b"hello")]);
    let good = std::fs::read(&example.zip).unwrap();
    let mut random = seed;
    let mut next = |limit: usize| {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (random >> 33) as usize % limit
    };
    let library = library();
    for round in 0..count {
        let mut bad = good.clone();
        for _ in 0..=next(4) {
            let at = next(bad.len());
            bad[at] = next(256) as u8;
        }
        std::fs::write(&example.zip, bad).unwrap();
        if let Ok(contents) = list(&example.zip) {
            for design in contents.designs {
                let _ = examine(&design.path);
            }
        }
        // Unpacking waits for the drive, so it's too slow to do every time.
        if round % 25 != 0 {
            continue;
        }
        let request = Extraction {
            new_folder: Some("Out".into()),
            ..example.everything()
        };
        let _ = library.extract(&request, OnClash::Refuse);
        let _ = std::fs::remove_dir_all(example.root.path().join("Out"));
        assert!(example.files().is_empty());
    }
}
