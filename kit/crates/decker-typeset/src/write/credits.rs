//! The credit of a picture, as it is printed: one line, that leads to the address of the
//! picture when it has one; and the list of all of them.

use decker_doc::{picture_credits, Credit, Credited};
use decker_text::InlineKind;

use super::Writer;
use crate::source::{Call, Content, Value};

/// The credit as the template prints it, in a document as on a slide.
pub(crate) fn credit_line(credit: &Credit) -> Value {
    let call = Call::new("decker.credit-line").arg(Value::string(&credit.line()));
    Value::Call(match credit.address() {
        Some(address) => call.named("address", address),
        None => call,
    })
}

/// A line of the list of the credits, its address leading there. It is a text decker makes: nobody types
/// in it, so its letters are not followed as those of the document are.
pub(crate) fn listed(credited: &Credited) -> Value {
    let mut line = Content::new();
    for inline in credited.text().inlines() {
        let InlineKind::Run(run) = &inline.kind else { continue };
        match &run.style.link {
            Some(address) => {
                let mut shown = Content::new();
                shown.text(&run.text);
                line.value(Call::new("link").arg(address.as_str()).arg(shown));
            }
            None => line.text(&run.text),
        }
    }
    Value::Content(line)
}

impl Writer<'_> {
    /// The lines of the list of the credits of the document. The numbers of its figures are those that are
    /// printed: held back until they are updated, or those of the whole document for a chapter alone.
    pub(super) fn credits(&self) -> Vec<Value> {
        let own;
        let numbers = match (&self.options.held, &self.options.alone) {
            (Some(held), _) => held.printed(),
            (None, Some(alone)) => &alone.numbers,
            (None, None) => {
                own = decker_doc::numbers(self.document, &self.layout);
                &own
            }
        };
        picture_credits(self.document, numbers).iter().map(listed).collect()
    }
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
