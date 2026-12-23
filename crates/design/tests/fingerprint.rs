mod support;

use shew_design::{Fingerprint, read};
use support::PesBuilder;

fn zigzag(colour: u8, stitches: i32) -> PesBuilder {
    (0..stitches).fold(PesBuilder::new("0020").colours(&[colour]), |design, i| {
        design.stitch(if i % 2 == 0 { 60 } else { -55 }, 3)
    })
}

fn fingerprint(builder: PesBuilder) -> Fingerprint {
    Fingerprint::of(&read(&builder.build()).unwrap()).unwrap()
}

#[test]
fn ignores_colours() {
    assert_eq!(fingerprint(zigzag(5, 200)), fingerprint(zigzag(20, 200)));
}

#[test]
fn one_extra_stitch_makes_little_difference() {
    let difference = fingerprint(zigzag(5, 400)).difference(&fingerprint(zigzag(5, 401)));
    assert!(difference < 0.15, "{difference}");
}

#[test]
fn different_designs_are_far_apart() {
    let outline = PesBuilder::new("0020")
        .colours(&[5])
        .stitch(500, 0)
        .stitch(0, 500)
        .stitch(-500, 0)
        .stitch(0, -500);
    let difference = fingerprint(zigzag(5, 400)).difference(&fingerprint(outline));
    assert!(difference > 0.6, "{difference}");
}

#[test]
fn a_design_without_stitches_has_no_fingerprint() {
    let design = read(&PesBuilder::new("0020").colours(&[5]).build()).unwrap();
    assert_eq!(Fingerprint::of(&design), None);
}
