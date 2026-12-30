#[path = "support/dst.rs"]
mod dst;

use dst::DstBuilder;
use shew_design::{Look, read_as};

/// Fills a box with stitches across it, then sews a small patch on top, this far
/// across.
fn badge(across: i32) -> DstBuilder {
    let mut design = DstBuilder::new("");
    for row in 0..100 {
        let side = if row % 2 == 0 { 100 } else { -100 };
        for _ in 0..6 {
            design = design.stitch(side, 0);
        }
        design = design.stitch(0, 6);
    }
    design = (0..across / 100).fold(design, |design, _| design.jump(100, -30));
    for _ in 0..12 {
        design = design.stitch(4, -100).stitch(4, 100);
    }
    design
}

fn look(design: DstBuilder) -> Look {
    Look::of(&read_as("dst", &design.build()).unwrap()).unwrap()
}

#[test]
fn a_few_more_stitches_look_the_same() {
    let more = badge(200).stitch(3, 0).stitch(-3, 0).colour_change();
    let difference = look(badge(200)).difference(&look(more.stitch(2, 2)));
    assert!(difference < 0.05, "{difference}");
}

#[test]
fn one_part_of_a_filled_design_can_tell_them_apart() {
    let difference = look(badge(200)).difference(&look(badge(300)));
    assert!(difference > 0.3, "{difference}");
}

#[test]
fn long_jumps_are_not_part_of_the_picture() {
    let lines = |length| {
        (0..50).fold(DstBuilder::new(""), |design, i| {
            design.stitch(if i % 2 == 0 { length } else { -length }, 4)
        })
    };
    assert!(Look::of(&read_as("dst", &lines(100).build()).unwrap()).is_some());
    assert_eq!(
        Look::of(&read_as("dst", &lines(121).build()).unwrap()),
        None
    );
}

#[test]
fn a_design_without_stitches_has_no_look() {
    let nothing = read_as("dst", &DstBuilder::new("").build());
    assert!(nothing.is_ok_and(|design| Look::of(&design).is_none()));
}
