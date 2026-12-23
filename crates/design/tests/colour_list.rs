#[path = "support/dst.rs"]
mod support;

use shew_design::{Rgb, Thread, read, read_colour_list};
use support::DstBuilder;

fn colours(threads: &[Thread]) -> Vec<(u8, u8, u8)> {
    threads
        .iter()
        .map(|Thread { colour, .. }| (colour.r, colour.g, colour.b))
        .collect()
}

fn inf() -> Vec<u8> {
    let mut data = [1_u32, 8, 0, 2].map(u32::to_be_bytes).concat();
    for (index, rgb, name) in [(0_u16, [255, 0, 0], "Red"), (1, [0, 0, 255], "Blue")] {
        let text = [name.as_bytes(), b"\0", b"Isacord", b"\0"].concat();
        data.extend((text.len() as u16 + 9).to_be_bytes());
        data.extend(index.to_be_bytes());
        data.extend(rgb);
        data.extend((index + 1).to_be_bytes());
        data.extend(text);
    }
    data
}

#[test]
fn reads_every_kind() {
    let plain = [255, 0, 0, 0, 0, 0, 255, 0];
    for (extension, data) in [
        ("rgb", &plain[..]),
        ("RGB", &plain),
        ("edr", &plain),
        ("inf", &inf()),
        ("col", b"2\r\n0,255,0,0\r\n1,0,0,255\r\n"),
    ] {
        let threads = read_colour_list(extension, data).expect(extension);
        assert_eq!(colours(&threads), [(255, 0, 0), (0, 0, 255)], "{extension}");
    }
    let threads = read_colour_list("inf", &inf()).unwrap();
    assert_eq!(threads[1].name.as_deref(), Some("Blue"));
    assert_eq!(threads[1].brand.as_deref(), Some("Isacord"));
}

#[test]
fn rejects_other_files_with_the_same_extension() {
    for (extension, data) in [
        ("rgb", &b""[..]),
        ("rgb", &[1, 2, 3]),
        ("rgb", &[1, 2, 3, 4]),
        ("rgb", &[0; 4004]),
        ("inf", b"[Version]\r\nSignature=\"$Windows NT$\"\r\n"),
        ("inf", &[0xFF; 100]),
        ("inf", &[0; 100]),
        ("col", b"hello"),
        ("col", b"3\r\n0,255,0,0\r\n"),
        ("col", b"1\r\n0,256,0,0\r\n"),
        ("col", b"99999999999\r\n"),
        ("txt", &[1, 2, 3, 0]),
    ] {
        assert_eq!(
            read_colour_list(extension, data),
            None,
            "{extension} {data:?}"
        );
    }
    let good = inf();
    for length in 0..good.len() {
        assert_eq!(read_colour_list("inf", &good[..length]), None);
    }
}

#[test]
fn replaces_stand_in_colours() {
    let design = || {
        let builder = DstBuilder::new("");
        let data = builder.stitch(5, 0).colour_change().stitch(5, 0).build();
        read(&data).unwrap()
    };
    let red = [255, 0, 0, 0];
    let stand_in = design().blocks[1].thread.clone();

    // The same thread twice is one colour. Extra colours do no harm.
    let mut same = design();
    same.use_colours(&read_colour_list("rgb", &red.repeat(3)).unwrap());
    assert!(same.has_colours);
    assert_eq!(same.colours().len(), 1);
    assert_eq!(same.blocks[0].thread.colour, Rgb { r: 255, g: 0, b: 0 });

    let mut short = design();
    short.use_colours(&read_colour_list("rgb", &red).unwrap());
    assert!(!short.has_colours);
    assert_eq!(short.blocks[1].thread, stand_in);
}
