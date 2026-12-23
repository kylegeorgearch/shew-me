#[path = "support/dst.rs"]
mod support;

use shew_design::{Error, Point, Rgb, read};
use support::DstBuilder;

fn point(x: i32, y: i32) -> Point {
    Point { x, y }
}

#[test]
fn reads_stitches_and_thread_changes() {
    let data = DstBuilder::new("Rose")
        .stitch(10, 0)
        .stitch(0, 20)
        .colour_change()
        .stitch(-5, -5)
        .stitch(1, 1)
        .build();
    let design = read(&data).unwrap();
    assert_eq!(design.format, "DST");
    assert_eq!(design.name.as_deref(), Some("Rose"));
    assert_eq!(design.stitch_count(), 4);
    assert_eq!(design.blocks.len(), 2);
    assert_eq!(
        design.blocks[0].runs,
        [vec![point(10, 0), point(10, 0), point(10, 20)]]
    );
    assert_eq!(
        design.blocks[1].runs,
        [vec![point(5, 15), point(5, 15), point(6, 16)]]
    );
    assert!(!design.truncated);
}

#[test]
fn reads_every_distance() {
    for distance in -121..=121 {
        let data = DstBuilder::new("")
            .stitch(0, 0)
            .stitch(distance, -distance)
            .build();
        let design = read(&data).unwrap();
        let end = *design.blocks[0].runs[0].last().unwrap();
        assert_eq!(end, point(distance, -distance));
    }
}

#[test]
fn uses_different_stand_in_colours() {
    let mut builder = DstBuilder::new("");
    for _ in 0..30 {
        builder = builder.stitch(5, 0).stitch(5, 0).colour_change();
    }
    let design = read(&builder.build()).unwrap();
    assert!(!design.has_colours);
    assert_eq!(design.colours().len(), 30);
    assert_eq!(design.thread_changes(), 29);
}

#[test]
fn uses_colours_from_the_header() {
    let data = DstBuilder::new("")
        .header("TC:#FF0000,Red,1234")
        .header("TC:#nothex,Bad,1")
        .header("TC:#0000ff,,")
        .stitch(5, 0)
        .colour_change()
        .stitch(5, 0)
        .build();
    let design = read(&data).unwrap();
    assert!(design.has_colours);
    let [red, blue] = design.colours()[..] else {
        panic!("expected two colours");
    };
    assert_eq!(red.colour, Rgb { r: 255, g: 0, b: 0 });
    assert_eq!(red.name.as_deref(), Some("Red"));
    assert_eq!(red.code.as_deref(), Some("1234"));
    assert_eq!(blue.colour, Rgb { r: 0, g: 0, b: 255 });
    assert_eq!(blue.name, None);
}

#[test]
fn several_jumps_are_a_trim() {
    let data = DstBuilder::new("")
        .stitch(5, 0)
        .stitch(5, 0)
        .jump(50, 0)
        .stitch(5, 0)
        .jump(100, 0)
        .jump(100, 0)
        .jump(100, 0)
        .jump(100, 0)
        .stitch(5, 0)
        .build();
    let design = read(&data).unwrap();
    assert_eq!((design.jumps, design.trims), (1, 1));
    assert_eq!(design.blocks[0].runs.len(), 3);
    // No thread is drawn on the way there.
    assert_eq!(design.blocks[0].runs[2], [point(470, 0), point(470, 0)]);
}

#[test]
fn sequins_are_not_jumps() {
    let data = DstBuilder::new("")
        .stitch(5, 0)
        .sequins()
        .jump(5, 0)
        .stitch(1, 0)
        .jump(5, 0)
        .stitch(1, 0)
        .sequins()
        .build();
    let design = read(&data).unwrap();
    assert_eq!((design.jumps, design.trims), (0, 0));
    assert_eq!(design.stitch_count(), 3);
}

#[test]
fn a_missing_end_only_matters_if_stitches_are_missing_too() {
    let builder = |steps: &str| {
        DstBuilder::new("")
            .header(steps)
            .stitch(5, 0)
            .stitch(5, 0)
            .without_end()
    };
    assert!(!read(&builder("ST:      2")).unwrap().truncated);
    assert!(read(&builder("ST:      3")).unwrap().truncated);
    assert!(read(&builder("")).unwrap().truncated);
}

#[test]
fn recognises_files_without_a_header() {
    let mut builder = DstBuilder::new("").without_header();
    for _ in 0..20 {
        builder = builder.stitch(5, 0);
    }
    assert_eq!(read(&builder.build()).unwrap().stitch_count(), 20);
}

#[test]
fn other_files_are_not_mistaken_for_designs() {
    let text = "This is a letter about sewing. ".repeat(100);
    for data in [
        text.as_bytes(),
        &[0; 5000],
        b"LA:",
        &b"LA: short header\r".repeat(40),
        &[],
    ] {
        assert_eq!(read(data).unwrap_err(), Error::UnknownFormat);
    }
}

#[test]
fn damaged_files_never_panic() {
    let good = DstBuilder::new("Rose")
        .header("TC:#FF0000,Red,1")
        .stitch(100, -100)
        .jump(5, 5)
        .colour_change()
        .stitch(-100, 100)
        .build();
    for length in 0..good.len() {
        let _ = read(&good[..length]);
    }
    for index in 0..good.len() {
        for value in [0, 0x7F, 0x80, 0xC3, 0xFF] {
            let mut bad = good.clone();
            bad[index] = value;
            let _ = read(&bad);
        }
    }
    let mut changes = DstBuilder::new("");
    for _ in 0..10_001 {
        changes = changes.stitch(1, 0).colour_change();
    }
    assert!(matches!(read(&changes.build()), Err(Error::Damaged(_))));
}
