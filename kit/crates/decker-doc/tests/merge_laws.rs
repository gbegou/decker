//! What must hold whatever two people wrote from the same document: bringing their copies
//! together loses nothing either wrote, and changes nothing where one of them did nothing.

use decker_doc::{merge, BlockAttrs, BlockKind, Document, Paragraph};
use decker_text::Text;
use proptest::prelude::*;

/// A document of one paragraph for each text.
fn document(texts: &[String]) -> Document {
    let mut document = Document::new();
    for text in texts {
        document.push(BlockKind::Paragraph(Paragraph { text: Text::plain(text) }));
    }
    document
}

/// What a document holds, without the ids of its blocks.
fn content(document: &Document) -> Vec<(&BlockAttrs, &BlockKind)> {
    document.blocks().iter().map(|block| (&block.attrs, &block.kind)).collect()
}

/// The texts of the paragraphs.
fn texts(document: &Document) -> Vec<String> {
    let text = |kind: &BlockKind| match kind {
        BlockKind::Paragraph(paragraph) => paragraph.text.to_plain(),
        _ => String::new(),
    };
    document.blocks().iter().map(|block| text(&block.kind)).collect()
}

/// A paragraph of a few words, from a small set so that two paragraphs are often alike or
/// the same: that is where blocks are taken for one another.
fn words() -> impl Strategy<Value = String> {
    let word = proptest::sample::select(vec!["the", "deep", "cold", "water", "moon", "pulls", "slowly"]);
    proptest::collection::vec(word, 1..7).prop_map(|words| words.join(" "))
}

/// What one person does to a copy: at a rank, change, remove or add a paragraph.
#[derive(Debug, Clone)]
enum Deed {
    /// Writes the paragraph again.
    Change(usize, String),
    /// Takes the paragraph out.
    Remove(usize),
    /// Adds a paragraph before it.
    Add(usize, String),
}

/// A few deeds.
fn deeds() -> impl Strategy<Value = Vec<Deed>> {
    let deed = prop_oneof![
        (0..9_usize, words()).prop_map(|(at, text)| Deed::Change(at, text)),
        (0..9_usize).prop_map(Deed::Remove),
        (0..9_usize, words()).prop_map(|(at, text)| Deed::Add(at, text)),
    ];
    proptest::collection::vec(deed, 0..5)
}

/// The paragraphs once the deeds are done.
fn done(base: &[String], deeds: &[Deed]) -> Vec<String> {
    let mut texts = base.to_vec();
    for deed in deeds {
        match deed {
            Deed::Change(at, text) if *at < texts.len() => texts[*at].clone_from(text),
            Deed::Remove(at) if *at < texts.len() => drop(texts.remove(*at)),
            Deed::Add(at, text) => texts.insert((*at).min(texts.len()), text.clone()),
            _ => {}
        }
    }
    texts
}

/// The texts written since the base: those the base does not have as many times.
fn written(base: &[String], now: &[String]) -> Vec<String> {
    let mut left = base.to_vec();
    let mut new = Vec::new();
    for text in now {
        match left.iter().position(|one| one == text) {
            Some(at) => drop(left.remove(at)),
            None => new.push(text.clone()),
        }
    }
    new
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn where_only_one_side_wrote_its_copy_is_the_answer(
        base in proptest::collection::vec(words(), 0..8), deeds in deeds()
    ) {
        let (before, after) = (document(&base), document(&done(&base, &deeds)));
        for (ours, theirs) in [(&before, &after), (&after, &before), (&after, &after)] {
            let merged = merge(&before, ours, theirs);
            prop_assert_eq!(content(&merged.document), content(&after));
            prop_assert_eq!(merged.conflicts, 0);
        }
    }

    #[test]
    fn what_either_wrote_is_there_unless_a_conflict_is_said(
        base in proptest::collection::vec(words(), 0..8), ours in deeds(), theirs in deeds()
    ) {
        let (ours, theirs) = (done(&base, &ours), done(&base, &theirs));
        let merged = merge(&document(&base), &document(&ours), &document(&theirs));
        let kept = texts(&merged.document);
        // Theirs is taken in a conflict: nothing they wrote is ever missing.
        for text in written(&base, &theirs) {
            prop_assert!(kept.contains(&text), "theirs lost {:?}: {:?}", text, kept);
        }
        if merged.conflicts == 0 {
            for text in written(&base, &ours) {
                prop_assert!(kept.contains(&text), "ours lost {:?} and nothing is said: {:?}", text, kept);
            }
        }
        // And what neither took out is still there, as many times. (In a conflict, a paragraph one
        // of them moved may go; it is then shown as a change to accept or refuse.)
        let count = |texts: &[String], text: &String| texts.iter().filter(|one| *one == text).count();
        for text in base.iter().filter(|_| merged.conflicts == 0) {
            let times = count(&base, text);
            if count(&ours, text) == times && count(&theirs, text) == times {
                prop_assert!(kept.contains(text), "{:?} was in the three and is lost: {:?}", text, kept);
            }
        }
    }
}
