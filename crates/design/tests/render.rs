mod support;

use shew_design::{Design, Image, read, render};
use support::PesBuilder;

fn design(builder: PesBuilder) -> Design {
    read(&builder.build()).unwrap()
}

fn is_drawn(image: &Image, x: u32, y: u32) -> bool {
    image.pixel(x, y).unwrap().1 > 200
}

#[test]
fn keeps_the_proportions_of_the_design() {
    let design = design(
        PesBuilder::new("0020")
            .colours(&[5])
            .stitch(996, 0)
            .stitch(0, 496),
    );
    let image = render(&design, 200).unwrap();
    assert_eq!((image.width(), image.height()), (200, 100));
}

#[test]
fn draws_the_right_way_up_on_a_transparent_background() {
    // Along the top, then down the right-hand side.
    let design = design(
        PesBuilder::new("0020")
            .colours(&[5])
            .stitch(1000, 0)
            .stitch(0, 1000),
    );
    let image = render(&design, 100).unwrap();
    assert!(is_drawn(&image, 50, 0));
    assert!(is_drawn(&image, 99, 50));
    assert_eq!(image.pixel(50, 99).unwrap().1, 0);
    assert_eq!(image.pixel(0, 50).unwrap().1, 0);
}

#[test]
fn uses_the_thread_colour() {
    let design = design(PesBuilder::new("0020").colours(&[5]).stitch(100, 0));
    let image = render(&design, 100).unwrap();
    let (colour, _) = image.pixel(50, 2).unwrap();
    assert!(
        colour.r > 170 && colour.g < 40 && colour.b < 50,
        "{colour:?}"
    );
}

#[test]
fn does_not_draw_jumps_or_trims() {
    let design = design(
        PesBuilder::new("0020")
            .colours(&[5])
            .stitch(100, 0)
            .jump(300, 0)
            .stitch(100, 0)
            .trim(300, 0)
            .stitch(100, 0),
    );
    let image = render(&design, 900).unwrap();
    let middle = image.height() / 2;
    assert!(is_drawn(&image, 50, middle));
    assert!(!is_drawn(&image, 250, middle));
    assert!(is_drawn(&image, 450, middle));
    assert!(!is_drawn(&image, 650, middle));
    assert!(is_drawn(&image, 850, middle));
}

#[test]
fn later_colours_cover_earlier_ones() {
    let design = design(
        PesBuilder::new("0020")
            .colours(&[5, 1])
            .stitch(100, 0)
            .colour_change()
            .stitch(-100, 0),
    );
    let (colour, _) = render(&design, 100).unwrap().pixel(50, 2).unwrap();
    assert!(colour.b > colour.r);
}

#[test]
fn a_design_without_stitches_has_no_picture() {
    let design = design(PesBuilder::new("0020").colours(&[5]));
    assert!(render(&design, 100).is_none());
}

#[test]
fn extreme_sizes_are_safe() {
    let mut builder = PesBuilder::new("0020").colours(&[5]);
    for _ in 0..500 {
        builder = builder.stitch(2047, 0);
    }
    let long = design(builder);
    let image = render(&long, 64).unwrap();
    assert_eq!((image.width(), image.height()), (64, 1));

    let dot = design(PesBuilder::new("0020").colours(&[5]).stitch(0, 0));
    assert!(render(&dot, 0).is_some());
    assert!(render(&dot, u32::MAX).unwrap().width() <= 4096);
}

#[test]
fn draws_lines_in_every_direction_without_gaps() {
    for (dx, dy) in [
        (900, 0),
        (0, 900),
        (900, 900),
        (900, -900),
        (900, 40),
        (-40, 900),
    ] {
        let design = design(PesBuilder::new("0020").colours(&[5]).stitch(dx, dy));
        let image = render(&design, 300).unwrap();
        // Every column of a wide picture has part of the line, or every row of
        // a tall one.
        let (width, height) = (image.width(), image.height());
        for along in 0..width.max(height) {
            let across = 0..width.min(height);
            let opacity = across.map(|across| {
                let (x, y) = if width >= height {
                    (along, across)
                } else {
                    (across, along)
                };
                image.pixel(x, y).unwrap().1
            });
            assert!(opacity.max().unwrap() > 100, "({dx}, {dy}) at {along}");
        }
        // Nothing is drawn away from the line.
        if dx.abs() == dy.abs() {
            let (x, y) = (image.width() / 4, image.height() / 2);
            assert_eq!(image.pixel(x, y).unwrap().1, 0);
        }
    }
}

#[test]
fn makes_a_png() {
    let design = design(PesBuilder::new("0020").colours(&[5]).stitch(100, 50));
    let png = render(&design, 64).unwrap().to_png().unwrap();
    assert!(png.starts_with(b"\x89PNG"));
}
