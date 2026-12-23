mod support;

use shew_design::{Error, Point, Rgb, read};
use support::{ListedThread, PesBuilder, Turned};

#[test]
fn reads_stitches_size_and_colours() {
    let data = PesBuilder::new("0020")
        .label("Square")
        .colours(&[5, 20])
        .jump(100, 50)
        .stitch(30, 0)
        .stitch(0, 40)
        .colour_change()
        .trim(-10, 0)
        .stitch(-20, -40)
        .build();
    let design = read(&data).unwrap();

    assert_eq!(design.format, "PES 2");
    assert_eq!(design.name.as_deref(), Some("Square"));
    assert_eq!(design.stitch_count(), 3);
    assert_eq!((design.jumps, design.trims), (1, 1));
    assert!(!design.truncated);

    let bounds = design.bounds().unwrap();
    assert_eq!((bounds.width(), bounds.height()), (30, 40));
    assert_eq!(bounds.min, Point { x: 100, y: 50 });

    let colours = design.colours();
    assert_eq!(colours[0].name.as_deref(), Some("Red"));
    assert_eq!(colours[1].name.as_deref(), Some("Black"));
    assert_eq!(colours[1].code.as_deref(), Some("20"));
}

#[test]
fn jumps_split_runs_without_counting_as_stitches() {
    let data = PesBuilder::new("0001")
        .colours(&[1])
        .stitch(10, 0)
        .jump(500, 0)
        .stitch(10, 0)
        .build();
    let design = read(&data).unwrap();

    let runs = &design.blocks[0].runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[1], [Point { x: 510, y: 0 }, Point { x: 520, y: 0 }]);
    assert_eq!(design.stitch_count(), 2);
}

#[test]
fn reads_short_and_long_distances_in_both_directions() {
    for distance in [1, -1, 63, -64, 64, -65, 2047, -2048] {
        let data = PesBuilder::new("0020")
            .colours(&[1])
            .stitch(distance, -distance / 2)
            .build();
        let design = read(&data).unwrap();
        let end = design.blocks[0].runs[0][1];
        assert_eq!((end.x, end.y), (distance, -distance / 2));
    }
}

#[test]
fn a_repeated_colour_counts_once_but_still_needs_a_thread_change() {
    let data = PesBuilder::new("0020")
        .colours(&[20, 5, 20])
        .stitch(1, 1)
        .colour_change()
        .stitch(1, 1)
        .colour_change()
        .stitch(1, 1)
        .build();
    let design = read(&data).unwrap();
    assert_eq!(design.colours().len(), 2);
    assert_eq!(design.thread_changes(), 2);
}

#[test]
fn a_stop_in_the_same_colour_is_not_a_thread_change() {
    let data = PesBuilder::new("0020")
        .colours(&[5, 5])
        .stitch(1, 1)
        .colour_change()
        .stitch(1, 1)
        .build();
    assert_eq!(read(&data).unwrap().thread_changes(), 0);
}

fn listed(code: &str, rgb: (u8, u8, u8), name: &str) -> ListedThread {
    ListedThread {
        code: code.into(),
        rgb,
        name: name.into(),
        brand: "Example".into(),
    }
}

#[test]
fn prefers_the_threads_listed_by_newer_versions() {
    for (version, format) in [
        ("0050", "PES 5"),
        ("0055", "PES 5.5"),
        ("0056", "PES 5.6"),
        ("0060", "PES 6"),
        ("0070", "PES 7"),
        ("0080", "PES 8"),
        ("0090", "PES 9"),
        ("0100", "PES 10"),
    ] {
        let data = PesBuilder::new(version)
            .header_name("Long design name")
            .threads(vec![
                listed("123", (1, 2, 3), "Sea"),
                listed("456", (4, 5, 6), "Sky"),
            ])
            .colours(&[5, 20])
            .stitch(1, 1)
            .colour_change()
            .stitch(1, 1)
            .build();
        let design = read(&data).unwrap();
        assert_eq!(design.format, format);
        assert_eq!(design.name.as_deref(), Some("Long design name"));
        let colours = design.colours();
        assert_eq!(colours.len(), 2, "{format}");
        assert_eq!(colours[1].colour, Rgb { r: 4, g: 5, b: 6 });
        assert_eq!(colours[1].name.as_deref(), Some("Sky"));
        assert_eq!(colours[1].brand.as_deref(), Some("Example"));
        assert_eq!(colours[1].code.as_deref(), Some("456"));
    }
}

#[test]
fn shares_listed_threads_between_blocks_of_the_same_colour() {
    let data = PesBuilder::new("0060")
        .threads(vec![
            listed("1", (1, 1, 1), "One"),
            listed("2", (2, 2, 2), "Two"),
        ])
        .colours(&[5, 20, 5])
        .stitch(1, 1)
        .colour_change()
        .stitch(1, 1)
        .colour_change()
        .stitch(1, 1)
        .build();
    let design = read(&data).unwrap();
    let names: Vec<_> = design
        .blocks
        .iter()
        .map(|b| b.thread.name.as_deref().unwrap())
        .collect();
    assert_eq!(names, ["One", "Two", "One"]);
}

#[test]
fn unknown_colours_do_not_stop_a_design_opening() {
    let data = PesBuilder::new("0020").colours(&[200]).stitch(1, 1).build();
    let design = read(&data).unwrap();
    assert_eq!(design.colours()[0].name.as_deref(), Some("Unknown"));
}

#[test]
fn a_design_without_stitches_has_no_size() {
    let design = read(&PesBuilder::new("0020").colours(&[1]).build()).unwrap();
    assert_eq!(design.stitch_count(), 0);
    assert_eq!(design.bounds(), None);
}

#[test]
fn rejects_other_files() {
    for data in [&b""[..], b"#PE", b"PK\x03\x04", b"hello world"] {
        assert_eq!(read(data), Err(Error::UnknownFormat));
    }
}

/// An "L": down the left side, then along the
/// bottom.
fn l_shape(across: i32, down: i32) -> PesBuilder {
    PesBuilder::new("0020")
        .colours(&[5])
        .stitch(0, down)
        .stitch(across, 0)
}

fn corners(builder: PesBuilder) -> Vec<(i32, i32)> {
    let design = read(&builder.build()).unwrap();
    design.blocks[0].runs[0]
        .iter()
        .map(|p| (p.x, p.y))
        .collect()
}

#[test]
fn turns_sideways_designs_upright() {
    let turned = l_shape(300, 100).editable(Turned::Clockwise);
    assert_eq!(corners(turned), [(0, 300), (100, 300), (100, 0)]);
}

#[test]
fn turns_square_designs_by_comparing_stitches() {
    let turned = l_shape(200, 200).editable(Turned::Clockwise);
    assert_eq!(corners(turned), [(0, 200), (200, 200), (200, 0)]);
}

#[test]
fn turns_designs_by_shape_when_stitches_cannot_be_compared() {
    let turned = l_shape(300, 100).editable_size(Turned::Clockwise);
    assert_eq!(corners(turned), [(0, 300), (100, 300), (100, 0)]);
}

#[test]
fn leaves_upright_designs_alone() {
    let upright = [(0, 0), (0, 100), (300, 100)];
    assert_eq!(corners(l_shape(300, 100)), upright);
    assert_eq!(corners(l_shape(300, 100).editable(Turned::No)), upright);
    assert_eq!(
        corners(l_shape(300, 100).editable_size(Turned::No)),
        upright
    );
}

fn busy_design() -> Vec<u8> {
    let mut builder = PesBuilder::new("0060")
        .header_name("Busy")
        .threads(vec![listed("1", (9, 9, 9), "One")])
        .colours(&[5, 20, 7])
        .editable(Turned::Clockwise);
    for i in 0..60 {
        builder = builder.stitch(i * 7 - 200, 90 - i * 3);
        if i % 20 == 19 {
            builder = builder.colour_change().jump(300, -300).trim(5, 5);
        }
    }
    builder.build()
}

#[test]
fn files_cut_short_never_panic_and_are_marked() {
    let data = busy_design();
    let whole = read(&data).unwrap();
    for length in 0..data.len() {
        if let Ok(design) = read(&data[..length]) {
            assert!(design.truncated, "cut to {length}");
            assert!(design.stitch_count() <= whole.stitch_count());
        }
    }
}

#[test]
fn damaged_bytes_never_panic() {
    let data = busy_design();
    for position in 0..data.len() {
        for value in [0x00, 0x01, 0x7F, 0x80, 0xFE, 0xFF] {
            let mut damaged = data.clone();
            damaged[position] = value;
            if let Ok(design) = read(&damaged) {
                design.bounds();
                design.colours();
                design.stitch_count();
            }
        }
    }
}
