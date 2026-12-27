//! The title block of two copies made one, field by field.

use decker_text::Text;

use super::{words, By, Tally};
use crate::meta::Metadata;
use crate::picture_info::PictureInfo;

/// The title block. A co-author who works in Word sees neither the choices of the document nor, when they are
/// hidden, its authors: a title they correct must not take those away. A field both changed is counted in `tally`,
/// and stays as ours.
pub(super) fn merged(by: &By, base: &Metadata, ours: &Metadata, theirs: &Metadata, tally: &mut Tally) -> Metadata {
    let mut clashes = 0;
    /// A field: theirs when only they changed it.
    macro_rules! of_both {
        ($($field:ident),*) => {
            Metadata {
                $($field: {
                    let mut clash = false;
                    let value = super::fields::one(&base.$field, &ours.$field, &theirs.$field, &mut clash);
                    clashes += usize::from(clash);
                    value
                },)*
                title: text(by, (&base.title, &ours.title, &theirs.title), tally),
                summary: text(by, (&base.summary, &ours.summary, &theirs.summary), tally),
                // To track or not is the choice of each person: it stays with them.
                track_changes: ours.track_changes,
                pictures: pictures(&base.pictures, &ours.pictures, &theirs.pictures),
            }
        };
    }
    let mut meta =
        of_both!(authors, affiliations, keywords, date, language, bibliography, numbers_on_demand, hide_authors, file);
    // Authors point at their institutions by rank: the two lists go together.
    let is_theirs = |ours: bool, theirs: bool| !ours && theirs;
    if is_theirs(
        ours.authors != base.authors || ours.affiliations != base.affiliations,
        theirs.authors != base.authors || theirs.affiliations != base.affiliations,
    ) {
        meta.authors.clone_from(&theirs.authors);
        meta.affiliations.clone_from(&theirs.affiliations);
    } else if meta.authors != ours.authors || meta.affiliations != ours.affiliations {
        meta.authors.clone_from(&ours.authors);
        meta.affiliations.clone_from(&ours.affiliations);
        clashes += 1;
    }
    tally.choices += clashes;
    meta
}

/// The title or the abstract: the words of both. Nothing shows a tracked change there, so where they cannot be
/// joined ours stays.
fn text(by: &By, (base, ours, theirs): (&Text, &Text, &Text), tally: &mut Tally) -> Text {
    let mut inside = Tally::default();
    let both = words::merged(by, base, ours, theirs, &mut inside);
    tally.close += inside.close;
    if inside.choices > 0 {
        tally.choices += 1;
        return ours.clone();
    }
    words::taken(by, both)
}

/// What is known of the pictures, picture by picture: theirs where they changed it, else ours.
fn pictures(base: &[PictureInfo], ours: &[PictureInfo], theirs: &[PictureInfo]) -> Vec<PictureInfo> {
    let of = |infos: &[PictureInfo], file: &str| infos.iter().find(|info| info.file == file).cloned();
    let mut merged = Metadata { pictures: ours.to_vec(), ..Metadata::default() };
    for file in base.iter().chain(theirs).map(|info| &info.file) {
        let new = of(theirs, file);
        if new != of(base, file) {
            merged.set_picture(new.unwrap_or_else(|| PictureInfo { file: file.clone(), ..PictureInfo::default() }));
        }
    }
    merged.pictures
}
