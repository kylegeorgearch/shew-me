#[path = "support/formats.rs"]
mod support;
#[path = "support/dst.rs"]
mod support_dst;

use shew_design::{Design, EXTENSIONS, Error, Point, Rgb, WITHOUT_COLOURS, read_as};
use support::Step::{self, Change, Jump, Stitch, Trim};
use support::*;
use support_dst::DstBuilder;

const STEPS: [Step; 11] = [
    Jump(50, 60),
    Stitch(10, 0),
    Stitch(0, -20),
    Trim,
    Stitch(-30, 5),
    Stitch(1, 1),
    Change,
    Jump(20, 20),
    Stitch(100, 3),
    Stitch(-100, 120),
    Stitch(4, 4),
];

/// The same design in each format, with its extension.
fn every_format() -> Vec<(&'static str, Vec<u8>)> {
    let colours = [[255, 0, 0], [255, 255, 23]];
    vec![
        ("jef", jef(&[10, 3], &STEPS)),
        ("jef+", jef(&[10, 3], &STEPS)),
        ("jpx", jpx(&STEPS)),
        ("sew", sew(&[10, 3], &STEPS)),
        ("exp", exp(&STEPS)),
        ("xxx", xxx(&colours, &STEPS)),
        ("vp3", vp3(&colours, &STEPS)),
        ("emd", emd(&STEPS)),
        ("10o", toyota(&STEPS)),
        ("fxy", fxy(&STEPS)),
        ("tap", tajima(&STEPS)),
        ("t01", tajima(&STEPS)),
    ]
}

/// DST without its header.
fn tajima(steps: &[Step]) -> Vec<u8> {
    let design = DstBuilder::new("");
    let design = steps.iter().fold(design, |design, step| match *step {
        Stitch(dx, dy) => design.stitch(dx.into(), dy.into()),
        Jump(dx, dy) => design.jump(dx.into(), dy.into()),
        Trim => design.jump(9, 0).jump(-9, 0).jump(0, 0),
        Change => design.colour_change(),
    });
    design.build().split_off(512)
}

/// These can't store the usual steps, or draw them differently.
fn special_formats() -> Vec<(&'static str, Vec<u8>)> {
    let steps = [
        Jump(50, 60),
        Stitch(10, 0),
        Stitch(-20, 5),
        Change,
        Jump(5, 5),
        Stitch(5, -10),
    ];
    let colours = [[255, 0, 0], [255, 255, 0]];
    vec![
        ("pcs", pcs(&colours, &steps)),
        ("shv", shv("Rose", &[3, 5], &steps)),
        ("phc", phc(&[5, 13], &steps)),
    ]
}

fn run(places: &[(i32, i32)]) -> Vec<Point> {
    // The first stitch is also where the thread starts.
    let first = places.first();
    let places = first.into_iter().chain(places);
    places.map(|&(x, y)| Point { x, y }).collect()
}

#[test]
fn every_format_gives_the_same_design() {
    for (extension, data) in every_format() {
        let design = read_as(&extension.to_uppercase(), &data).expect(extension);
        let runs: Vec<_> = design.blocks.iter().map(|b| b.runs.clone()).collect();
        assert_eq!(
            runs,
            [
                vec![run(&[(60, 60), (60, 40)]), run(&[(30, 45), (31, 46)])],
                vec![run(&[(151, 69), (51, 189), (55, 193)])],
            ],
            "{extension}"
        );
        assert_eq!((design.jumps, design.trims), (2, 1), "{extension}");
        assert!(!design.truncated, "{extension}");

        let has_colours = !WITHOUT_COLOURS.contains(&extension);
        assert_eq!(design.has_colours, has_colours, "{extension}");
        if has_colours {
            let colours: Vec<_> = design.colours().iter().map(|t| t.colour).collect();
            let red = Rgb { r: 255, g: 0, b: 0 };
            let yellow = Rgb {
                r: 255,
                g: 255,
                b: 23,
            };
            assert_eq!(colours, [red, yellow], "{extension}");
        }
    }
}

#[test]
fn special_formats_give_the_same_design() {
    for (extension, data) in special_formats() {
        let design = read_as(extension, &data).expect(extension);
        let ends = [(60, 60), (40, 65), (50, 60)].map(|(x, y)| Point { x, y });
        let runs = design.blocks.iter().flat_map(|block| &block.runs);
        let places: Vec<_> = runs.flat_map(|run| &run[1..]).copied().collect();
        assert_eq!(places, ends, "{extension}");
        assert_eq!(design.blocks.len(), 2, "{extension}");
        assert_eq!((design.jumps, design.trims), (2, 0), "{extension}");
        assert!(design.has_colours && !design.truncated, "{extension}");
        let colours: Vec<_> = design.colours().iter().map(|t| t.colour).collect();
        assert!(colours[0].r > 200 && colours[0].g < 50, "{extension}");
        assert!(colours[1].r > 200 && colours[1].g > 200, "{extension}");
    }
    let design = read_as("shv", &shv("Rose", &[3], &[Stitch(1, 1)])).unwrap();
    assert_eq!(design.name.as_deref(), Some("Rose"));
}

#[test]
fn reads_every_kind_of_shv_file() {
    let steps = [Jump(50, 60), Stitch(10, 0), Change, Stitch(5, -10)];
    let expected = read_as("shv", &shv("Rose", &[3, 5], &steps)).unwrap();
    let words =
        b"This is an SHV format embroidery file: please view the thumbnail image for more detail";
    for start in [SHV_START, words, &[0; 0x56]] {
        for size in [(4, 5), (255, 255), (159, 259), (300, 7)] {
            let data = shv_with(start, size, "Rose", &[3, 5], &steps);
            assert_eq!(read_as("shv", &data).unwrap(), expected, "{size:?}");
        }
    }
}

#[test]
fn reads_t01_files_that_start_with_their_size() {
    let steps = tajima(&STEPS.repeat(3));
    let expected = read_as("t01", &steps).unwrap();
    let size = (steps.len() as u32 + 12).div_ceil(12);
    let header = [&size.to_le_bytes()[..], &[0; 8]].concat();
    let data = [&header[..], &steps].concat();
    assert_eq!(read_as("t01", &data).unwrap(), expected);

    let cut = read_as("t01", &data[..data.len() - 6]).unwrap();
    assert!(cut.truncated);
    // Without steps, it could be anything.
    for rest in [vec![], vec![0; 300], steps[1..].to_vec()] {
        let data = [&header[..], &rest].concat();
        assert_eq!(read_as("t01", &data).unwrap_err(), Error::UnknownFormat);
    }
}

#[test]
fn pictures_after_a_sew_design_are_not_sewn() {
    let mut data = sew(&[10, 3], &STEPS);
    let expected = read_as("sew", &data).unwrap();
    data.extend([0, 0, 0x7F, 0x7F, 0x80, 0x01, 0xFF, 0x3F].repeat(20));
    assert_eq!(read_as("sew", &data).unwrap(), expected);
}

#[test]
fn reads_every_kind_of_pcs_step() {
    let steps = [Jump(50, 60), Stitch(10, 0), Change, Stitch(5, -10)];
    let mut data = pcs(&[[1, 2, 3], [4, 5, 6]], &steps);
    let expected = read_as("pcs", &data).unwrap();
    // The steps start after two colours and the number of steps.
    for step in data[14..].as_chunks_mut::<9>().0.iter_mut().take(5) {
        step[8] = match step[8] {
            0 => 2,
            4 => 5,
            other => other,
        };
    }
    assert_eq!(read_as("pcs", &data).unwrap(), expected);
}

#[test]
fn notices_missing_pcs_stitches() {
    let data = pcs(&[[1, 2, 3]], &[Stitch(10, 0), Stitch(5, -10)]);
    assert!(!read_as("pcs", &data).unwrap().truncated);
    let cut = read_as("pcs", &data[..data.len() - 14 - 1]).unwrap();
    assert!(cut.truncated);
    assert_eq!(cut.stitch_count(), 1);
}

#[test]
fn says_when_a_file_is_blank() {
    for extension in EXTENSIONS {
        for length in [0, 1, 0x56, 0x60, 5000] {
            let blank = read_as(extension, &vec![0; length]);
            assert_eq!(blank.unwrap_err(), Error::Blank, "{extension} {length}");
        }
    }
}

#[test]
fn every_extension_is_tested_and_can_be_read() {
    let tested: Vec<_> = every_format()
        .into_iter()
        .chain(special_formats())
        .collect();
    for extension in EXTENSIONS {
        // These have tests of their own.
        let has_own = ["pes", "pec", "dst", "hus", "vip"].contains(&extension);
        assert!(has_own || tested.iter().any(|(name, _)| *name == extension));
    }
}

#[test]
fn reads_thread_names() {
    let design = read_as("", &vp3(&[[1, 2, 3]], &[Stitch(1, 1)])).unwrap();
    let thread = &design.blocks[0].thread;
    assert_eq!(thread.name.as_deref(), Some("Red"));
    assert_eq!(thread.brand.as_deref(), Some("Isacord"));
    assert_eq!(thread.code.as_deref(), Some("1234"));

    let design = read_as("jef", &jef(&[-10], &[Stitch(1, 1)])).unwrap();
    assert_eq!(design.blocks[0].thread.name.as_deref(), Some("Red"));
    assert_eq!(design.blocks[0].thread.code.as_deref(), Some("225"));
}

#[test]
fn a_jef_stop_is_not_a_thread_change() {
    let steps = [Stitch(1, 1), Change, Stitch(1, 1), Change, Stitch(1, 1)];
    let design = read_as("jef", &jef(&[10, 0, 3], &steps)).unwrap();
    assert_eq!(design.stitch_count(), 3);
    let names: Vec<_> = design
        .blocks
        .iter()
        .map(|b| b.thread.name.clone())
        .collect();
    assert_eq!(names, [Some("Red".to_owned()), Some("Yellow".to_owned())]);
}

#[test]
fn other_files_are_not_mistaken_for_designs() {
    let text = "This is a letter about sewing. ".repeat(500).into_bytes();
    let mut seed = 1_u32;
    let noise: Vec<u8> = (0..20_000)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        })
        .collect();
    let picture = [b"\0\0\0\x0CjP  \r\n\x87\n".as_slice(), &noise[..]].concat();
    for data in [text, picture, noise, vec![], vec![0]] {
        for (extension, _) in every_format() {
            if !["xxx", "sew", "emd", "fxy"].contains(&extension) {
                assert!(read_as(extension, &data).is_err(), "{extension}");
            }
        }
    }
    let design = exp(&STEPS);
    assert_eq!(read_as("txt", &design).unwrap_err(), Error::UnknownFormat);
}

#[test]
fn a_phc_file_can_stop_halfway_through_its_end_marker() {
    let data = phc(&[5], &[Stitch(10, 0), Stitch(-100, 5)]);
    let expected = read_as("phc", &data).unwrap();
    assert!(!expected.truncated);
    let whole = &data[..data.len() - 1];
    assert_eq!(read_as("phc", whole).unwrap(), expected);
    for missing in 2..10 {
        let cut = read_as("phc", &data[..data.len() - missing]).unwrap();
        assert!(cut.truncated, "{missing}");
    }
}

#[test]
fn notices_missing_stitches() {
    for (extension, data) in every_format() {
        // Nothing marks the end of these.
        if ["exp", "fxy"].contains(&extension) {
            continue;
        }
        let end = data.len() - if extension == "xxx" { 20 } else { 6 };
        let design: Design = read_as(extension, &data[..end]).unwrap();
        assert!(design.truncated, "{extension}");
    }
}

#[test]
fn damaged_files_never_panic() {
    for (extension, good) in every_format().into_iter().chain(special_formats()) {
        for length in 0..good.len() {
            let _ = read_as(extension, &good[..length]);
        }
        for index in 0..good.len() {
            for value in [0, 0x01, 0x7F, 0x80, 0xFF] {
                let mut bad = good.clone();
                bad[index] = value;
                let _ = read_as(extension, &bad);
            }
        }
    }
}
