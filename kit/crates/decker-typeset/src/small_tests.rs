//! Tests of the small pictures: thin lines that stay, and what is left alone.

use image::{Rgb, RgbImage, Rgba};

use super::*;

/// An address that holds a picture.
fn held(picture: &DynamicImage) -> String {
    let mut png = Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png.into_inner()))
}

/// A white plot of 1800 by 1100 pixels, with an axis two pixels wide at each `x` of `axes`.
fn plot(axes: &[u32]) -> String {
    let on_axis = |x: u32| axes.iter().any(|axis| (*axis..axis + 2).contains(&x));
    held(&DynamicImage::ImageRgb8(RgbImage::from_fn(1800, 1100, |x, _| {
        Rgb(if on_axis(x) { [0, 0, 0] } else { [255, 255, 255] })
    })))
}

/// A page of 960 by 540 points around some SVG.
fn page(inside: &str) -> String {
    format!(r#"<svg xmlns="{SVG}" xmlns:xlink="{XLINK}" viewBox="0 0 960 540">{inside}</svg>"#)
}

/// The pictures of an SVG, read: that it can be is tested too.
fn pictures(svg: &str) -> Vec<DynamicImage> {
    let document = Document::parse(svg).unwrap();
    let images = document.descendants().filter(|node| node.has_tag_name((SVG, "image")));
    let data = images.map(|image| address_of(image).unwrap().value().split_once(',').unwrap().1.to_string());
    data.map(|data| image::load_from_memory(&BASE64_STANDARD.decode(data).unwrap()).unwrap()).collect()
}

#[test]
fn the_axes_of_a_plot_stay_in_a_small_view() {
    let axes: Vec<u32> = (1..18).map(|rank| rank * 97).collect();
    let plot = plot(&axes);
    // As Typst writes a picture (in points), and as the pages of a PDF do (in pixels).
    let typst = page(&format!(
        r#"<g transform="translate(57 110)"><image transform="matrix(1 0 0 1 0 0)" xlink:href="{plot}" width="640" height="390" preserveAspectRatio="none"/></g>"#
    ));
    let pdf = page(&format!(
        r#"<g><image transform="matrix(0.3555556 0 0 0.3545455 57 110)" xlink:href="{plot}" width="1800" height="1100" style="image-rendering: auto"/></g>"#
    ));
    let small = SmallPictures::default();
    for svg in [typst, pdf] {
        let shown = small.shrunk(svg, 200.0 / 960.0);
        let picture = pictures(&shown).remove(0).to_luma8();
        assert_eq!(picture.dimensions(), (134, 82), "two thirds of a view of 200 pixels");
        for axis in &axes {
            let at = axis * 134 / 1800;
            let darkest = (at.saturating_sub(1)..=at + 1).map(|x| picture.get_pixel(x, 40).0[0]).min().unwrap();
            assert!(darkest < 235, "the axis at {axis} is {darkest}");
        }
    }
}

#[test]
fn a_picture_turned_is_measured_along_its_sides() {
    let svg =
        page(&format!(r#"<g transform="rotate(90)"><image xlink:href="{}" width="360" height="220"/></g>"#, plot(&[])));
    let shown = SmallPictures::default().shrunk(svg, 1.0);
    assert_eq!((pictures(&shown)[0].width(), pictures(&shown)[0].height()), (360, 220));
}

#[test]
fn what_is_not_too_large_is_left_as_it_is() {
    let plot = plot(&[]);
    let code = held(&DynamicImage::ImageRgb8(RgbImage::new(21, 21)));
    let svg = page(&format!(
        r#"<path d="M0 0"/><image href="{plot}" width="1800" height="1100"/><image href="{code}" width="10" height="10"/><image href="{plot}" width="90" height="55" style="image-rendering: pixelated"/><image href="data:image/svg+xml;base64,PHN2Zy8+" width="9" height="9"/>"#
    ));
    assert_eq!(SmallPictures::default().shrunk(svg.clone(), 1.0), svg);
}

#[test]
fn what_is_cut_out_gets_no_dark_border() {
    // Red beside clear pixels whose color, unseen, is black.
    let cut = RgbaImage::from_fn(300, 300, |x, _| Rgba(if x < 151 { [255, 0, 0, 255] } else { [0, 0, 0, 0] }));
    let svg = page(&format!(r#"<image href="{}" width="30" height="30"/>"#, held(&DynamicImage::ImageRgba8(cut))));
    let shown = SmallPictures::default().shrunk(svg, 1.0);
    let picture = pictures(&shown).remove(0).to_rgba8();
    assert!(picture.pixels().all(|pixel| pixel.0[3] < 16 || pixel.0[0] > 235), "the red stays red to its edge");
}

#[test]
fn a_picture_is_made_once_and_the_room_is_bounded() {
    let small = SmallPictures::default();
    let svg = page(&format!(r#"<image href="{}" width="90" height="55"/>"#, plot(&[])));
    assert_eq!(small.shrunk(svg.clone(), 1.0), small.shrunk(svg, 1.0));
    assert_eq!(small.kept().pictures.len(), 1);
    small.kept().keep(1, Some(Arc::from("x".repeat(ROOM - 10))));
    assert_eq!(small.kept().pictures.len(), 1, "the others were forgotten to make room");
}

#[test]
fn a_photo_stays_a_photo_and_keeps_what_its_colors_mean() {
    let photo = RgbImage::from_fn(900, 600, |x, y| Rgb([(x % 251) as u8, (y % 241) as u8, 128]));
    let mut file = Vec::new();
    let profile = vec![7; 300];
    written(JpegEncoder::new_with_quality(&mut file, 90), &DynamicImage::ImageRgb8(photo), Some(profile.clone()))
        .unwrap();
    let address = format!("data:image/jpeg;base64,{}", BASE64_STANDARD.encode(file));
    let svg = page(&format!(r#"<image href="{address}" width="300" height="200"/>"#));
    let shown = SmallPictures::default().shrunk(svg, 1.0);
    let (_, data) = shown.split_once("data:image/jpeg;base64,").expect("a photo");
    let file = BASE64_STANDARD.decode(data.split('"').next().unwrap()).unwrap();
    let mut reader = ImageReader::new(Cursor::new(file)).with_guessed_format().unwrap().into_decoder().unwrap();
    assert_eq!((reader.dimensions(), reader.icc_profile().unwrap()), ((300, 200), Some(profile)));
}
