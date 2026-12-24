//! What the tests of PDF files share.

use hayro_syntax::object::{Object, ObjectIdentifier};
use hayro_syntax::Pdf;

/// All a PDF contains, its compressed parts opened, as one text. Letters outside ASCII are looked
/// for in both ways a PDF may write them, so those of UTF-16 are put as plain ones too.
pub fn everything(pdf: &[u8]) -> String {
    let mut all = String::from_utf8_lossy(pdf).into_owned();
    let read = Pdf::new(std::sync::Arc::new(pdf.to_vec())).expect("a sound PDF");
    let mut add = |bytes: &[u8]| {
        all.push_str(&String::from_utf8_lossy(bytes));
        for from in 0..2 {
            let units = bytes.get(from..).unwrap_or(&[]).as_chunks::<2>().0.iter().map(|two| u16::from_be_bytes(*two));
            all.push_str(&String::from_utf16_lossy(&units.collect::<Vec<u16>>()));
        }
    };
    add(pdf);
    // By their numbers: `Pdf::objects` of hayro 0.4 gives the first one for ever.
    for number in 1..=i32::try_from(read.len()).expect("a small file") {
        if let Some(Object::Stream(stream)) = read.xref().get(ObjectIdentifier::new(number, 0)) {
            add(&stream.raw_data());
            add(&stream.decoded().unwrap_or_default());
        }
    }
    all
}
