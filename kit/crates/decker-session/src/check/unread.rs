//! What a document says that decker does not know: fields of its header, options of its layout, attributes in braces.
//!
//! None of it is lost: it is written again as it was read. But it does nothing, and most of the time it is a slip, so
//! each name is said once, where it is first used.

use std::collections::BTreeSet;

use decker_doc::{BlockKind, Diagnostic, Metadata, Part, Place};
use decker_text::markdown::Attrs;
use decker_text::{InlineKind, Text};

use super::Checked;
use crate::companions::UNREAD_HINT;

/// The fields of the header, and those of the running heads.
pub(super) fn fields(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let document = checked.document;
    let mut say = |what: &str, name: &str, hint: String| {
        let message = format!("decker doesn't know the {what} `{name}`.");
        found.push(Diagnostic::warning("field.unknown", Place::Document, message).with_hint(hint));
    };
    let Metadata { unread, authors, file, pictures, .. } = &document.meta;
    let of_authors = authors.iter().flat_map(|one| &one.unread).map(|(name, _)| format!("authors.{name}"));
    let of_pictures = pictures.iter().flat_map(|one| &one.unread).map(|(name, _)| format!("pictures.{name}"));
    let of_file = file.unread.keys().map(|name| format!("file.{name}"));
    let notes = document.comments.iter().flat_map(|one| one.replies.iter().chain([&one.note]));
    let of_comments = notes.flat_map(|one| &one.unread).map(|(name, _)| format!("comments.{name}"));
    let of_proposals = document.proposals.iter().flat_map(|one| {
        let of_changes = one.changes.iter().flat_map(|change| change.unread.keys());
        one.unread
            .keys()
            .map(|name| format!("proposals.{name}"))
            .chain(of_changes.map(|name| format!("proposals.changes.{name}")))
    });
    let of_differences =
        document.differences.iter().flat_map(|one| one.unread.keys()).map(|name| format!("differences.{name}"));
    let of_people = of_authors.chain(of_pictures).chain(of_file).chain(of_comments);
    let names: BTreeSet<String> = of_people.chain(of_proposals).chain(of_differences).collect();
    for name in unread.keys().chain(&names) {
        say("field", name, UNREAD_HINT.to_string());
    }
    for name in document.layout.unread.keys() {
        say("option", &format!("layout.{name}"), UNREAD_HINT.to_string());
    }
    for name in decker_layout::unknown_head_fields(&document.layout) {
        let known: Vec<String> = decker_layout::head_fields().iter().map(|field| format!("`{{{field}}}`")).collect();
        let known = known.join(", ");
        say(
            "field",
            &format!("{{{name}}}"),
            format!("It's printed as it is written in the header or the footer. The fields are {known}."),
        );
    }
}

/// The attributes of words, of blocks and of pictures.
pub(super) fn attributes(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    // Each name with the place it is first used at, and how many there are.
    let mut names: Vec<(String, Place, usize)> = Vec::new();
    let mut note = |unread: &Option<String>, place: Place| {
        let Some(unread) = unread else { return };
        let attrs = Attrs::parse(unread);
        let ids = attrs.id.iter().map(|id| format!("#{id}"));
        let classes = attrs.classes.iter().map(|class| format!(".{class}"));
        let pairs = attrs.pairs.iter().map(|(name, value)| format!("{name}=\"{value}\""));
        for name in ids.chain(classes).chain(pairs) {
            match names.iter_mut().find(|(own, ..)| *own == name) {
                Some((_, _, count)) => *count += 1,
                None => names.push((name, place.clone(), 1)),
            }
        }
    };
    for block in checked.document.blocks() {
        note(&block.attrs.unread, Place::Block(block.id));
        if let BlockKind::Figure(figure) = &block.kind {
            figure.pictures.iter().for_each(|picture| note(&picture.unread, Place::Block(block.id)));
        }
        for part in block.kind.parts() {
            if let Some(text) = block.kind.text(&part) {
                of_text(text, &part, &mut |unread, part, start, end| {
                    note(unread, Place::Text { block: block.id, part: part.clone(), start, end });
                });
            }
        }
    }
    found.extend(names.into_iter().map(|(name, place, count)| {
        let times = if count > 1 { format!(", used {count} times") } else { String::new() };
        let message = format!("decker doesn't know the attribute `{name}`{times}.");
        Diagnostic::warning("attribute.unknown", place, message).with_hint(UNREAD_HINT)
    }));
}

/// Takes unknown attributes, with the text they are in and where they start and end there.
type Note<'a> = dyn FnMut(&Option<String>, &Part, usize, usize) + 'a;

/// Gives the unknown attributes of a text to `note`; those of its notes included.
fn of_text(text: &Text, part: &Part, note: &mut Note<'_>) {
    let mut offset = 0;
    for inline in text.inlines() {
        let unread = match &inline.kind {
            InlineKind::Run(run) => &run.style.unread,
            _ => &inline.unread,
        };
        note(unread, part, offset, offset + inline.len());
        if let InlineKind::Note(inner) = &inline.kind {
            of_text(&inner.content, &Part::Note { of: Box::new(part.clone()), at: offset }, note);
        }
        offset += inline.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companions::Companions;
    use crate::others::Others;

    #[test]
    fn each_name_decker_does_not_know_is_said_once_and_kept() {
        let text = "+++\nroom = 12\n\n[[authors]]\nname = \"Ana\"\nphone = \"12\"\n\n[layout]\nbase = \"A4 article\"\n\
                    base_version = 1\n\n[layout.page]\nbleed = \"1cm\"\n\n[layout.running.header]\n\
                    left = \"{dat} {title}\"\n\n\
                    [[proposals]]\nid = 1\nseen = 2026-12-01\n\n[[proposals.changes]]\npath = [\"text\"]\nwhy = \"B5\"\n\n\
                    [[differences]]\nid = 1\nrank = 2\n+++\n\n# One {.boxed}\n\n[2 points]{.pts} and [3]{.pts}, [$x$]{.pts}.\n\n\
                    ![A tank.](tank.png){width=\"8cm\"}\n";
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let companions = Companions::default();
        let checked = Checked { document: &document, others: Others::default(), companions: &companions, folder: None };
        let mut found = Vec::new();
        fields(&checked, &mut found);
        attributes(&checked, &mut found);
        let said: Vec<String> = found.iter().map(|one| one.message.replace("decker doesn't know the ", "")).collect();
        assert_eq!(
            said,
            [
                "field `room`.",
                "field `authors.phone`.",
                "field `differences.rank`.",
                "field `proposals.changes.why`.",
                "field `proposals.seen`.",
                "option `layout.page.bleed`.",
                "field `{dat}`.",
                "attribute `.boxed`.",
                "attribute `.pts`, used 3 times.",
                "attribute `width=\"8cm\"`."
            ]
        );
        let written = decker_doc::format::write(&document).expect("written");
        for kept in [
            "room = 12",
            "seen = 2026-12-01",
            "why = \"B5\"",
            "rank = 2",
            "phone = \"12\"",
            "bleed = \"1cm\"",
            "{.boxed}",
            "[2 points]{.pts}",
            "[$x$]{.pts}",
        ] {
            assert!(written.contains(kept), "{kept} in {written}");
        }
        assert!(written.contains("{width=\"8cm\"}"), "{written}");
        let again = decker_doc::format::read(&written, &BTreeSet::new()).expect("a document");
        assert_eq!(decker_doc::format::write(&again).expect("written"), written);
    }
}
