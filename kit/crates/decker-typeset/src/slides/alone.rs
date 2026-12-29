//! Whether a slide typeset alone ([`Options::only`]) has the page it has among the others.
//!
//! It has, for most slides: the numbers of the slides, the sections and the numbers of the
//! notes are worked out here and written as they are, not counted by Typst. What Typst itself
//! counts from slide to slide is left: the entries cited (the first is \[1\]), the acronyms
//! (written in full the first time), and what a person's own markup may count.

use decker_slides::{Element, ElementKind, Presentation, SlideId};
use decker_text::{InlineKind, Text};

use super::Options;

/// Words of Typst that ask for something outside the place they are written at.
const LOOKS_AROUND: [&str; 7] = ["counter", "state", "query", "locate", "here(", "cite", "outline"];

/// Whether the page of a slide typeset alone is the one it has in the whole presentation.
///
/// It may say no for a slide that would do; never yes for one that would not.
///
/// ```
/// use decker_slides::{Presentation, SlideAttrs};
/// use decker_typeset::slides::{stands_alone, Options};
///
/// let mut presentation = Presentation::new();
/// let slide = presentation.push_slide(SlideAttrs::default());
/// assert!(stands_alone(&presentation, slide, &Options::default()));
/// presentation.settings.preamble = "#let n = counter(\"runs\")".into();
/// assert!(!stands_alone(&presentation, slide, &Options::default()));
/// ```
pub fn stands_alone(presentation: &Presentation, slide: SlideId, options: &Options) -> bool {
    let Some(slide) = presentation.slide(slide) else { return false };
    let definitions = options.texts.definitions.as_deref().unwrap_or_default();
    if looks_around(&presentation.settings.preamble) || looks_around(definitions) {
        return false;
    }
    let layout = presentation.layout_of(slide).unwrap_or_default();
    layout.elements.iter().chain(&slide.elements).all(element_stands_alone)
}

/// Whether markup may depend on what is written elsewhere.
fn looks_around(markup: &str) -> bool {
    LOOKS_AROUND.iter().any(|word| markup.contains(word))
}

/// The same question for an element and those inside it.
fn element_stands_alone(element: &Element) -> bool {
    let own = match &element.kind {
        // The list of symbols has those that the other slides use.
        ElementKind::References(_) | ElementKind::Symbols(_) => false,
        // An `@` cites an entry or names something that has a label.
        ElementKind::Typst(typst) => !looks_around(&typst.source) && !typst.source.contains('@'),
        kind => kind.parts().iter().filter_map(|part| kind.text(part)).all(text_stands_alone),
    };
    own && element.kind.children().iter().all(element_stands_alone)
}

/// The same question for a text and those of its notes.
fn text_stands_alone(text: &Text) -> bool {
    text.inlines().iter().all(|inline| match &inline.kind {
        InlineKind::Citation(_) | InlineKind::Reference(_) | InlineKind::Acronym(_) => false,
        InlineKind::Note(note) => text_stands_alone(&note.content),
        InlineKind::Run(_) | InlineKind::Math(_) | InlineKind::IndexMark(_) | InlineKind::LineBreak => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slides::{typeset, Pages};
    use crate::{Engine, Files};
    use decker_slides::Output;

    #[test]
    fn a_slide_typeset_alone_has_the_pages_it_has_among_the_others() {
        let folder = tempfile::tempdir().unwrap();
        decker_corpus::talk::write_to(12, folder.path()).unwrap();
        let text = std::fs::read_to_string(folder.path().join("presentation.toml")).unwrap();
        // A note on each slide: its number counts those of the slides before.
        let text = text.replace("$c = sqrt(g h)$", "$c = sqrt(g h)$^[A note.]");
        let mut presentation = decker_slides::format::read(&text, &std::collections::BTreeSet::new()).unwrap();
        presentation.meta.title = Text::plain("Waves");
        let files = Files::folder(folder.path());
        let engine = Engine::new();
        for (pages, output) in [(Pages::Slides, None), (Pages::Clicks, Some(Output::Talk)), (Pages::Layers, None)] {
            let options = Options { pages, output, ..Options::default() };
            let all = typeset(&engine, &presentation, &files, &options).unwrap();
            assert!(all.written.texts.iter().filter(|text| text.part.is_none()).count() >= 12, "the notes");
            for slide in presentation.slides() {
                assert!(stands_alone(&presentation, slide.id, &options));
                let options = Options { only: Some(slide.id), ..options.clone() };
                let alone = typeset(&engine, &presentation, &files, &options).unwrap();
                let among = all.written.pages.iter().enumerate().filter(|(_, of)| of.slide == slide.id);
                let among: Vec<usize> = among.map(|(index, _)| index).collect();
                assert_eq!(alone.compiled.page_count(), among.len());
                for (own, index) in among.into_iter().enumerate() {
                    let of = &alone.written.pages[own];
                    assert_eq!(*of, all.written.pages[index]);
                    let (own, there) = (alone.compiled.png(own, 1.0), all.compiled.png(index, 1.0));
                    assert_eq!(own, there, "{pages:?}, {of:?}");
                }
            }
        }
    }
}
