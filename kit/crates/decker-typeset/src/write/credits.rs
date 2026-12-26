//! The credit of a picture, as it is printed: one line, that leads to the address of the
//! picture when it has one.

use decker_doc::Credit;

use crate::source::{Call, Value};

/// The credit as the template prints it, in a document as on a slide.
pub(crate) fn credit_line(credit: &Credit) -> Value {
    let call = Call::new("decker.credit-line").arg(Value::string(&credit.line()));
    Value::Call(match credit.address() {
        Some(address) => call.named("address", address),
        None => call,
    })
}

#[cfg(test)]
mod tests {
    use decker_doc::{BlockKind, CreditPlace, Document, Figure, Picture, PictureInfo};

    use super::*;
    use crate::write::{write, Options};
    use crate::{Engine, Files};

    /// A drawing Typst can read.
    const SQUARE: &str =
        "<svg xmlns='http://www.w3.org/2000/svg' width='90' height='60'><rect width='90' height='60'/></svg>";

    #[test]
    fn a_figure_prints_the_credit_of_its_picture_when_asked() {
        let mut document = Document::new();
        let credit = Credit { author: "Ana".into(), license: "CC BY 4.0".into(), link: "https://example.org".into() };
        document.meta.set_picture(PictureInfo { file: "a.svg".into(), credit, ..PictureInfo::default() });
        let figure = |credit| {
            let picture = Picture { source: "a.svg".into(), credit, ..Picture::default() };
            BlockKind::Figure(Figure { pictures: vec![picture], ..Figure::default() })
        };
        document.push(figure(CreditPlace::Hidden));
        assert!(!write(&document, &Options::default()).source.contains("Ana"));
        document.push(figure(CreditPlace::Under));
        let source = write(&document, &Options::default()).source;
        let line = "decker.credit-line(\"Ana, CC BY 4.0\", address: \"https://example.org\")";
        assert_eq!(source.matches(line).count(), 1, "{source}");
        let files = Files::none().with("a.svg", SQUARE.as_bytes().to_vec());
        Engine::new().compile(&source, &files).expect("typeset");
    }
}
