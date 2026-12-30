//! The title block of two copies made one, field by field.

use decker_layout::unread::Unread;
use decker_text::Text;

use super::fields::one;
use super::{words, By, Tally};
use crate::difference::{Difference, DifferenceOf};
use crate::editions::Edition;
use crate::format::field;
use crate::meta::Metadata;
use crate::picture_info::PictureInfo;

/// What both changed differently in the title block: the kind of thing, and its name.
type Clashes = Vec<(DifferenceOf, String)>;

/// The title block. A co-author who works in Word sees neither the choices of the document nor, when they are
/// hidden, its authors: a title they correct must not take those away. A field both changed stays as ours, and theirs
/// is given as a difference to choose.
pub(super) fn merged(
    by: &By,
    (base, ours, theirs): (&Metadata, &Metadata, &Metadata),
    tally: &mut Tally,
) -> (Metadata, Vec<Difference>) {
    let mut clashes = Clashes::new();
    /// Fields that are one thing each: theirs when only they changed it. The name is that of the line of the header.
    macro_rules! whole {
        ($($field:ident $name:literal),*) => {
            Metadata {
                $($field: {
                    let mut clash = false;
                    let value = one(&base.$field, &ours.$field, &theirs.$field, &mut clash);
                    note(&mut clashes, clash, $name);
                    value
                },)*
                title: text(by, "title", (&base.title, &ours.title, &theirs.title), tally, &mut clashes),
                summary: text(by, "abstract", (&base.summary, &ours.summary, &theirs.summary), tally, &mut clashes),
                keywords: list(&base.keywords, &ours.keywords, &theirs.keywords),
                bibliography: list(&base.bibliography, &ours.bibliography, &theirs.bibliography),
                // To track or not is the choice of each person: it stays with them.
                track_changes: ours.track_changes,
                pictures: pictures((&base.pictures, &ours.pictures, &theirs.pictures), &mut clashes),
                ..ours.clone()
            }
        };
    }
    let mut meta = whole!(
        date "date", language "language", numbers_on_demand "numbers_on_demand", hide_authors "hide_authors",
        tags "tags", file "file"
    );
    // Authors point at their institutions by rank: the two lists go together.
    let people = |meta: &Metadata| (meta.authors.clone(), meta.affiliations.clone());
    let mut clash = false;
    (meta.authors, meta.affiliations) = one(&people(base), &people(ours), &people(theirs), &mut clash);
    note(&mut clashes, clash, "authors");
    meta.editions = editions((&base.editions, &ours.editions, &theirs.editions), &mut clashes);
    meta.unread = unread((&base.unread, &ours.unread, &theirs.unread), &mut clashes);
    let differences = clashes.into_iter().map(|(of, name)| Difference {
        author: by.inserted.author.clone(),
        date: by.inserted.date.clone(),
        theirs: field::text(theirs, of, &name),
        of,
        name,
        ..Difference::default()
    });
    (meta, differences.collect())
}

/// Notes a line of the title block that both changed.
fn note(clashes: &mut Clashes, clash: bool, name: &str) {
    if clash {
        clashes.push((DifferenceOf::Title, name.to_string()));
    }
}

/// The lines decker does not know, one by one.
fn unread((base, ours, theirs): (&Unread, &Unread, &Unread), clashes: &mut Clashes) -> Unread {
    let names: std::collections::BTreeSet<&String> = base.keys().chain(ours.keys()).chain(theirs.keys()).collect();
    let mut both = Unread::new();
    for name in names {
        let mut clash = false;
        let value = one(&base.get(name), &ours.get(name), &theirs.get(name), &mut clash);
        note(clashes, clash, name);
        both.extend(value.map(|value| (name.clone(), value.clone())));
    }
    both
}

/// The title or the abstract: the words of both. Nothing shows a tracked change there, so where they cannot be
/// joined ours stays.
fn text(
    by: &By,
    name: &str,
    (base, ours, theirs): (&Text, &Text, &Text),
    tally: &mut Tally,
    clashes: &mut Clashes,
) -> Text {
    let mut inside = Tally::default();
    let both = words::merged(by, base, ours, theirs, &mut inside);
    tally.close += inside.close;
    if inside.choices > 0 {
        note(clashes, true, name);
        return ours.clone();
    }
    words::taken(by, both)
}

/// A list where each thing stands for itself, such as the keywords: what one of us added is in it, and what one of
/// us took out is not.
fn list(base: &[String], ours: &[String], theirs: &[String]) -> Vec<String> {
    let stays = |one: &&String| !base.contains(one) || theirs.contains(one);
    let is_new = |one: &&String| !base.contains(one) && !ours.contains(one);
    ours.iter().filter(stays).chain(theirs.iter().filter(is_new)).cloned().collect()
}

/// The editions, one by one: an edition both changed stays as ours, and theirs is given to choose.
fn editions((base, ours, theirs): (&[Edition], &[Edition], &[Edition]), clashes: &mut Clashes) -> Vec<Edition> {
    let of = |all: &[Edition], id: &str| all.iter().find(|edition| edition.id == id).cloned();
    let mut ids: Vec<&String> = ours.iter().chain(theirs).map(|edition| &edition.id).collect();
    let mut seen = std::collections::BTreeSet::new();
    ids.retain(|id| seen.insert(*id));
    // Which one comes first is what people get when they do not choose.
    let first = |all: &[Edition]| all.first().map(|edition| edition.id.clone());
    let mut clash = false;
    let leads = one(&first(base), &first(ours), &first(theirs), &mut false);
    let one_by_one = ids.into_iter().filter_map(|id| one(&of(base, id), &of(ours, id), &of(theirs, id), &mut clash));
    let mut merged: Vec<Edition> = one_by_one.collect();
    merged.sort_by_key(|edition| Some(&edition.id) != leads.as_ref());
    note(clashes, clash, "editions");
    merged
}

/// What is known of the pictures, picture by picture: the caption and the credit each theirs where only they changed
/// it, else ours.
fn pictures(
    (base, ours, theirs): (&[PictureInfo], &[PictureInfo], &[PictureInfo]),
    clashes: &mut Clashes,
) -> Vec<PictureInfo> {
    let of = |infos: &[PictureInfo], file: &str| {
        let known = infos.iter().find(|info| info.file == file).cloned();
        known.unwrap_or_else(|| PictureInfo { file: file.to_string(), ..PictureInfo::default() })
    };
    let mut merged = Metadata { pictures: ours.to_vec(), ..Metadata::default() };
    let mut files: Vec<&String> = theirs.iter().chain(base).map(|info| &info.file).collect();
    let mut seen = std::collections::BTreeSet::new();
    files.retain(|file| seen.insert(*file));
    for file in files {
        let (old, own, their) = (of(base, file), of(ours, file), of(theirs, file));
        let mut clash = false;
        let caption = one(&old.caption, &own.caption, &their.caption, &mut clash);
        let credit = one(&old.credit, &own.credit, &their.credit, &mut clash);
        if clash {
            clashes.push((DifferenceOf::Picture, file.clone()));
        }
        let unread = one(&old.unread, &own.unread, &their.unread, &mut false);
        merged.set_picture(PictureInfo { file: file.clone(), caption, credit, unread });
    }
    merged.pictures
}
