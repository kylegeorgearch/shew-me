#[path = "support/hus.rs"]
mod support;

use shew_design::{Error, Point, Rgb, read};
use support::HusBuilder;

fn point(x: i32, y: i32) -> Point {
    Point { x, y }
}

/// Enough steps for several blocks, with both repeated and unusual distances.
fn long_design() -> HusBuilder {
    (0..3000_i32).fold(HusBuilder::hus(&[3, 1]), |design, step| {
        let distance = if step % 700 < 300 {
            12
        } else {
            step * step % 90
        };
        let distance = distance as i8 * if step % 2 == 0 { 1 } else { -1 };
        match step % 500 {
            0 => design.colour_change(),
            1 => design.jump(distance, 7),
            _ => design.stitch(distance, (step % 3) as i8),
        }
    })
}

#[test]
fn reads_hus_files() {
    let data = HusBuilder::hus(&[3, 1])
        .jump(100, 100)
        .stitch(10, 0)
        .stitch(0, -20)
        .trim()
        .stitch(5, 5)
        .colour_change()
        .stitch(-5, 0)
        .stitch(-128, 127)
        .build();
    let design = read(&data).unwrap();
    assert_eq!(design.format, "HUS");
    assert_eq!((design.jumps, design.trims), (1, 1));
    assert_eq!(design.blocks[0].runs.len(), 2);
    assert_eq!(
        design.blocks[0].runs[0],
        [point(110, 100), point(110, 100), point(110, 80)]
    );
    assert_eq!(*design.blocks[1].runs[0].last().unwrap(), point(-18, 212));
    let names: Vec<_> = design.colours().iter().map(|t| t.name.clone()).collect();
    assert_eq!(names, [Some("Red".to_owned()), Some("Blue".to_owned())]);
    assert!(design.has_colours);
    assert!(!design.truncated);
}

#[test]
fn reads_hus_files_with_other_starts() {
    let mut data = long_design().build();
    let expected = read(&data).unwrap();
    for start in [[0x5D, 0xFC, 0xC8, 0x00], [0x20, 0x4E, 0xC8, 0x00]] {
        data[..4].copy_from_slice(&start);
        assert_eq!(read(&data).unwrap(), expected);
    }
}

#[test]
fn carries_on_after_unknown_steps_that_go_nowhere() {
    let design = |odd: &[u8]| {
        let start = HusBuilder::hus(&[3, 1]).stitch(10, 0);
        odd.iter()
            .fold(start, |design, &kind| design.step(kind, 0, 0))
            .stitch(0, -20)
            .colour_change()
            .stitch(5, 5)
            .build()
    };
    let expected = read(&design(&[])).unwrap();
    assert_eq!(read(&design(&[0x82, 0x00, 0xFF])).unwrap(), expected);
}

#[test]
fn stops_at_unknown_steps_that_go_somewhere() {
    let builder = HusBuilder::hus(&[3]).stitch(10, 0).step(0x82, 5, 5);
    for data in [
        builder.clone().stitch(1, 1).build(),
        builder.stitch(1, 1).without_end(),
    ] {
        let design = read(&data).unwrap();
        assert_eq!(design.stitch_count(), 1);
        assert!(design.truncated);
    }
}

#[test]
fn reads_vip_files() {
    let colours = [[255, 0, 0], [1, 2, 3], [200, 100, 50]];
    let mut builder = HusBuilder::vip(&colours);
    for _ in colours {
        builder = builder.stitch(5, 5).colour_change();
    }
    let design = read(&builder.build()).unwrap();
    assert_eq!(design.format, "VIP");
    let read: Vec<_> = design.colours().iter().map(|t| t.colour).collect();
    assert_eq!(read, colours.map(|[r, g, b]| Rgb { r, g, b }));
}

#[test]
fn unpacks_long_designs() {
    let design = read(&long_design().build()).unwrap();
    assert_eq!(design.stitch_count(), 3000 - 12);
    assert_eq!(design.blocks.len(), 6);
    let expected = (0..3000).filter(|step| step % 500 > 1);
    let down: i32 = expected.map(|step| step % 3).sum();
    let last = *design.blocks[5].runs[0].last().unwrap();
    assert_eq!(last.y, down + 6 * 7);
    assert!(!design.truncated);
}

#[test]
fn notices_missing_stitches() {
    assert!(!read(&long_design().without_end()).unwrap().truncated);
    let data = long_design().build();
    let cut = read(&data[..data.len() - 10]).unwrap();
    assert!(cut.truncated);
    assert!((1..2988).contains(&cut.stitch_count()));
}

#[test]
fn damaged_files_never_panic() {
    let mut huge = HusBuilder::hus(&[3]).stitch(5, 5).build();
    huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(read(&huge), Err(Error::Damaged(_))));

    let good = (0..60)
        .fold(HusBuilder::vip(&[[1, 2, 3]]), |design, step| {
            design.stitch(step, 4)
        })
        .build();
    for length in 0..good.len() {
        let _ = read(&good[..length]);
    }
    for index in 0..good.len() {
        for value in [0, 0x01, 0x7F, 0x80, 0xFF, good[index] ^ 0x10] {
            let mut bad = good.clone();
            bad[index] = value;
            let _ = read(&bad);
        }
    }
}
