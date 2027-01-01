//! Tests of reading a PDF made elsewhere: pages, sizes, halves and links, on a small PDF
//! written here by hand (its byte offsets counted), with a jump to a page, a jump to a
//! named place and a web address.

use super::*;

/// A PDF of two pages of 400 × 300 points. The first has three links: to page 2 by an
/// explicit destination, to page 2 by a name, and to a web address.
fn two_pages() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [(second) [4 0 R /Fit]] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 400 300] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 5 0 R /Annots [6 0 R 7 0 R 8 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>",
        "<< /Length 21 >>\nstream\n0 0 1 rg 10 10 50 50 re f\nendstream",
        "<< /Type /Annot /Subtype /Link /Rect [0 200 100 300] /Dest [4 0 R /XYZ 0 0 0] >>",
        "<< /Type /Annot /Subtype /Link /Rect [100 0 200 30] /A << /S /GoTo /D (second) >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [300 0 400 30] /A << /S /URI /URI (https://example.org/) >> >>",
    ];
    pdf_of(&objects.map(String::from))
}

/// A PDF of these objects, the first of which is the catalog, with the places of each counted.
fn pdf_of(objects: &[String]) -> Vec<u8> {
    let mut pdf = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (rank, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n{object}\nendobj\n", rank + 1).bytes());
    }
    let table = pdf.len();
    pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        pdf.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    pdf.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n", objects.len() + 1).bytes());
    pdf
}

#[test]
fn pages_and_their_sizes_are_read() {
    let pages = PdfPages::read(two_pages()).unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(pages.size(1), Some((400.0, 300.0)));
    assert_eq!(pages.size(2), None);
}

#[test]
fn a_page_is_drawn_whole_or_by_halves() {
    let pages = PdfPages::read(two_pages()).unwrap();
    let whole = pages.svg(0, PagePart::Whole).unwrap();
    assert!(whole.contains("<svg"));
    let left = pages.svg(0, PagePart::Left).unwrap();
    assert!(left.starts_with("<svg"), "{left}");
    assert!(left.contains(r#"viewBox="0 0 200 300""#));
    assert!(pages.svg(0, PagePart::Right).unwrap().contains(r#"viewBox="200 0 200 300""#));
    assert!(pages.svg(5, PagePart::Whole).is_none());
}

/// A page with one gray picture of `size` by `size` pixels, which the PDF does not ask to interpolate.
fn page_with_picture(size: usize) -> String {
    let pixels = "x".repeat(size * size);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 400 300] >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /XObject << /P 5 0 R >> >> >>".to_string(),
        "<< /Length 27 >>\nstream\nq 90 0 0 90 10 10 cm /P Do Q\nendstream".to_string(),
        format!(
            "<< /Type /XObject /Subtype /Image /Width {size} /Height {size} /ColorSpace /DeviceGray /BitsPerComponent 8 \
             /Length {} >>\nstream\n{pixels}\nendstream",
            pixels.len()
        ),
    ];
    PdfPages::read(pdf_of(&objects)).unwrap().svg(0, PagePart::Whole).unwrap()
}

#[test]
fn a_picture_is_smooth_at_any_size_and_a_very_small_one_keeps_its_squares() {
    let plot = page_with_picture(200);
    assert!(plot.contains(r#"style="image-rendering: auto"/>"#) && !plot.contains("pixelated"), "{plot}");
    assert!(page_with_picture(8).contains(r#"style="image-rendering: pixelated"/>"#));
}

#[test]
fn links_lead_to_pages_and_addresses() {
    let layout = PdfPages::read(two_pages()).unwrap().layout();
    let links = &layout.pages[0].links;
    assert_eq!(links.len(), 3);
    // The PDF counts from the bottom; the window from the top.
    assert_eq!(links[0].target, LinkTarget::Page(1));
    assert!((links[0].y - 0.0).abs() < 1e-9 && (links[0].height - 1.0 / 3.0).abs() < 1e-9);
    assert!((links[0].width - 0.25).abs() < 1e-9);
    assert_eq!(links[1].target, LinkTarget::Page(1));
    assert!((links[1].y - 0.9).abs() < 1e-9);
    assert_eq!(links[2].target, LinkTarget::Address("https://example.org/".to_string()));
    assert!(layout.pages[1].links.is_empty());
}

#[test]
fn what_is_not_a_pdf_is_refused() {
    assert!(PdfPages::read(b"not a pdf".to_vec()).is_err());
}
