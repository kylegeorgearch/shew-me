#[path = "support/dst.rs"]
mod dst;
mod support;

use dst::DstBuilder;
use shew_design::{CannotConvert, Design, Rgb, read, write_pes};
use support::{ListedThread, PesBuilder};

/// Every stitch, measured from the top left.
fn places(design: &Design) -> Vec<Vec<Vec<(i32, i32)>>> {
    let min = design.bounds().unwrap().min;
    let run =
        |run: &Vec<shew_design::Point>| run.iter().map(|p| (p.x - min.x, p.y - min.y)).collect();
    let blocks = design.blocks.iter();
    blocks
        .map(|block| block.runs.iter().map(run).collect())
        .collect()
}

fn convert(design: &Design) -> Design {
    read(&write_pes(design, "Rose").unwrap()).unwrap()
}

fn cuts(design: &Design) -> Vec<Vec<usize>> {
    design.blocks.iter().map(|b| b.cuts.clone()).collect()
}

#[test]
fn keeps_every_stitch_jump_and_cut() {
    let original = PesBuilder::new("0020")
        .colours(&[5, 20, 5])
        .jump(-300, 40)
        .stitch(0, 0)
        .stitch(62, -63)
        .stitch(63, 64)
        .stitch(-64, -65)
        .stitch(2047, -2047)
        .trim(10, 10)
        .stitch(5, 5)
        .jump(0, 0)
        .stitch(1, 0)
        .colour_change()
        .stitch(0, 70)
        .colour_change()
        .jump(-2000, 0)
        .jump(-2000, 900)
        .stitch(1, 1)
        .build();
    let original = read(&original).unwrap();
    let copy = convert(&original);
    assert_eq!(places(&copy), places(&original));
    assert_eq!(cuts(&copy), [vec![1], vec![], vec![]]);
    assert_eq!(copy.format, "PES 1");
    assert_eq!(copy.name.as_deref(), Some("Rose"));
    assert_eq!((copy.colours(), copy.trims), (original.colours(), 1));
    assert!(!copy.truncated);
}

#[test]
fn converts_other_formats() {
    let original = DstBuilder::new("")
        .stitch(10, 0)
        .stitch(100, -20)
        .jump(50, 0)
        .stitch(1, 1)
        .jump(100, 0)
        .jump(100, 0)
        .jump(100, 0)
        .stitch(5, 5)
        .colour_change()
        .stitch(9, 9)
        .build();
    let original = read(&original).unwrap();
    let copy = convert(&original);
    assert_eq!(places(&copy), places(&original));
    assert_eq!(copy.stitch_count(), original.stitch_count());
    // Several jumps in a row mean the thread is cut. One doesn't.
    assert_eq!(cuts(&copy), [vec![2], vec![]]);
    assert_eq!(copy.colours().len(), 2);
}

#[test]
fn uses_the_closest_colours_without_merging_any() {
    let thread = |rgb, name: &str| ListedThread {
        code: String::new(),
        rgb,
        name: name.into(),
        brand: "Other".into(),
    };
    let original = PesBuilder::new("0060")
        .colours(&[1, 2, 3])
        // Two nearly the same, before the one that matches exactly.
        .threads(vec![
            thread((236, 23, 31), "Cherry"),
            thread((237, 23, 31), "Red"),
            thread((1, 1, 1), "Night"),
        ])
        .stitch(10, 0)
        .colour_change()
        .stitch(10, 0)
        .colour_change()
        .stitch(10, 0)
        .build();
    let copy = convert(&read(&original).unwrap());
    let colours = copy.colours();
    assert_eq!(colours.len(), 3);
    assert_eq!(colours[1].name.as_deref(), Some("Red"));
    assert_eq!(colours[2].name.as_deref(), Some("Black"));
    let Rgb { r, g, b } = colours[0].colour;
    assert!(r > 200 && g < 100 && b < 120, "{r} {g} {b}");
}

#[test]
fn lays_the_file_out_like_real_ones() {
    let original = PesBuilder::new("0020")
        .colours(&[5, 20])
        .stitch(640, 0)
        .stitch(0, 1200)
        .colour_change()
        .stitch(-640, 0)
        .build();
    let file = write_pes(&read(&original).unwrap(), "Été 1").unwrap();
    assert_eq!(&file[..8], b"#PES0001");
    let word = |at: usize| usize::from(u16::from_le_bytes([file[at], file[at + 1]]));
    // Where a real design of nearly the same size is placed.
    assert_eq!(&file[24..31], b"CEmbOne");
    assert_eq!([31, 33, 35, 37].map(word), [680, 400, 1320, 1600]);

    let machine = &file[word(8)..];
    assert!(machine.starts_with(b"LA:_t_ 1           \r            \xFF\x00\x06\x26"));
    assert_eq!(machine[48..52], [1, 5, 20, b' ']);
    let length = usize::from(u16::from_le_bytes([machine[514], machine[515]]));
    assert_eq!(
        machine[517..524],
        [0x31, 0xFF, 0xF0, 0x80, 0x02, 0xB0, 0x04]
    );
    // The stitches start in the middle.
    assert_eq!(machine[528..532], [0x91, 0x40, 0x92, 0x58]);
    let (stitches, icons) = machine.split_at(512 + length);
    assert_eq!(stitches.last(), Some(&0xFF));
    // One picture of everything, and one for each colour.
    assert_eq!(icons.len(), 3 * 228);
    assert_eq!(icons[..6], [0; 6]);
    assert_eq!(icons[6..12], [0xF0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
    assert_eq!(icons[12..18], [0x08, 0, 0, 0, 0, 0x10]);
    assert_eq!(icons[18..24], [0x04, 0, 0, 0, 0, 0x20]);
    assert_eq!((icons[24], icons[29]), (0x02, 0x40));
}

#[test]
fn refuses_what_a_pes_file_can_not_hold() {
    let simple = |builder: PesBuilder| read(&builder.build()).unwrap();
    let mut design = simple(PesBuilder::new("0020").colours(&[5]).stitch(10, 10));
    design.truncated = true;
    assert_eq!(write_pes(&design, ""), Err(CannotConvert::Incomplete));

    design.truncated = false;
    design.blocks[0].runs[0][1].x = 2048;
    assert_eq!(write_pes(&design, ""), Err(CannotConvert::StitchTooLong));
    design.blocks[0].runs[0][0].x = i32::MIN;
    design.blocks[0].runs[0][1].x = i32::MAX;
    assert_eq!(write_pes(&design, ""), Err(CannotConvert::TooLarge));
    let block = simple(PesBuilder::new("0020").colours(&[5]).stitch(1, 1)).blocks;
    design.blocks = vec![block[0].clone(); 255];
    assert_eq!(write_pes(&design, ""), Err(CannotConvert::TooManyChanges));
    design.blocks.pop();
    assert!(write_pes(&design, "").is_ok());
    design.blocks.clear();
    assert_eq!(write_pes(&design, ""), Err(CannotConvert::Empty));
}

#[test]
fn keeps_as_many_colours_as_the_palette_has() {
    let mut design = read(&PesBuilder::new("0020").colours(&[5]).stitch(1, 1).build()).unwrap();
    let block = design.blocks[0].clone();
    for count in [63, 70] {
        design.blocks = (0..count)
            .map(|index| {
                let mut block = block.clone();
                block.thread.name = Some(format!("Thread {index}"));
                block
            })
            .collect();
        assert_eq!(convert(&design).colours().len(), 63);
    }
}
