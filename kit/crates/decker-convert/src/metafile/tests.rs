//! Tests of the pictures of Windows, on small files made here.

use super::{is_metafile, svg};

/// Numbers of 32 bits, as a file has them.
fn longs(numbers: &[i32]) -> Vec<u8> {
    numbers.iter().flat_map(|number| number.to_le_bytes()).collect()
}

/// A record of an EMF: its kind, its size, what it says.
fn long_record(kind: i32, said: &[i32]) -> Vec<u8> {
    let size = i32::try_from(8 + 4 * said.len()).expect("small");
    let mut out = longs(&[kind, size]);
    out.extend(longs(said));
    out
}

/// An EMF of 40 by 20 millimeters, on a screen of 10 pixels to a millimeter, with these records.
fn emf(records: &[Vec<u8>]) -> Vec<u8> {
    let bounds = [0, 0, 400, 200];
    let frame = [0, 0, 4_000, 2_000];
    let mark = i32::from_le_bytes(*b" EMF");
    let mut head = Vec::from(bounds);
    head.extend(frame);
    head.extend([mark, 0x1_0000, 0, 0, 2, 0, 0, 0, 1_000, 1_000, 100, 100]);
    let mut out = long_record(1, &head);
    out.extend(records.concat());
    out.extend(long_record(14, &[0, 0, 0]));
    out
}

/// A record of a WMF: its kind, and its arguments in the order of the file.
fn short_record(kind: u16, said: &[i16]) -> Vec<u8> {
    let mut out = u32::try_from(3 + said.len()).expect("small").to_le_bytes().to_vec();
    out.extend(kind.to_le_bytes());
    out.extend(said.iter().flat_map(|number| number.to_le_bytes()));
    out
}

/// A WMF of 200 by 100 units, 100 to an inch, with these records.
fn wmf(records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = 0x9AC6_CDD7_u32.to_le_bytes().to_vec();
    out.extend([0_i16, 0, 0, 200, 100, 100, 0, 0, 0].iter().flat_map(|number| number.to_le_bytes()));
    out.extend([1_i16, 9, 0x300, 0, 0, 1, 0, 0, 0].iter().flat_map(|number| number.to_le_bytes()));
    out.extend(records.concat());
    out.extend(short_record(0, &[]));
    out
}

/// Points of a size, to a tenth.
fn rounded(size: (f64, f64)) -> [f64; 2] {
    [(size.0 * 10.0).round() / 10.0, (size.1 * 10.0).round() / 10.0]
}

#[test]
fn an_emf_is_drawn_with_the_brush_it_takes() {
    let red = long_record(39, &[1, 0, 0x0000_00FF, 0]);
    let take = long_record(37, &[1]);
    let shape = long_record(43, &[10, 10, 100, 50]);
    let drawn = svg(&emf(&[red, take, shape])).expect("drawn");
    assert_eq!(rounded(drawn.size), [113.4, 56.7]);
    assert!(!drawn.incomplete && drawn.svg.to_lowercase().contains("#ff0000"), "{}", drawn.svg);
    let engine = decker_typeset::Engine::new();
    assert_eq!(decker_typeset::typeset_picture(&engine, "svg", drawn.svg.into_bytes()).map(|_| ()), Ok(()));
}

#[test]
fn a_wmf_is_drawn_at_the_size_it_says() {
    let blue = short_record(0x02FC, &[0, 0, 0xFF, 0]);
    let take = short_record(0x012D, &[0]);
    let shape = short_record(0x041B, &[50, 100, 10, 10]);
    let drawn = svg(&wmf(&[blue, take, shape])).expect("drawn");
    assert_eq!(rounded(drawn.size), [144.0, 72.0]);
    assert!(!drawn.incomplete && drawn.svg.to_lowercase().contains("#0000ff"), "{}", drawn.svg);
}

#[test]
fn what_is_not_drawn_is_told_and_what_is_damaged_is_no_picture() {
    let shape = long_record(43, &[10, 10, 100, 50]);
    let short = long_record(43, &[10]);
    assert!(svg(&emf(&[shape.clone(), short])).expect("drawn").incomplete);
    assert!(svg(&emf(&[])).is_err(), "nothing in it");
    assert!(svg(b"not a picture").is_err());
    // Cut anywhere, it gives a picture or none, and stops.
    let whole = emf(&[shape]);
    for end in 0..whole.len() {
        let _ = svg(&whole[..end]);
    }
    assert!(is_metafile("a.EMF") && is_metafile("b.wmf") && !is_metafile("emf.png"));
}
