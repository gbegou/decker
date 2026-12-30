//! One line of the title block, or what is known of one picture, as the header of the file writes it.
//!
//! What a co-author changed otherwise than we did is kept as such a text (see [`crate::Difference`]): it is the
//! TOML a person finds in the file, and it is read back by the same code as the whole header.

use std::collections::BTreeSet;

use decker_text::markdown::Names;

use super::header::{self, Header};
use crate::difference::DifferenceOf;
use crate::meta::Metadata;
use crate::picture_info::PictureInfo;

/// The lines a name stands for. The authors point at their institutions by rank: the two go together.
fn lines_of(name: &str) -> Vec<String> {
    if name == "authors" {
        vec!["authors".to_string(), "affiliations".to_string()]
    } else {
        // One decker does not know may be written between quotes.
        vec![decker_layout::unread::name(name)]
    }
}

/// The text of a line of the title block, or of a picture; `None` when there is nothing to write.
pub(crate) fn text(meta: &Metadata, of: DifferenceOf, name: &str) -> Option<String> {
    let mut block = header::title_block(meta);
    let lines = if of == DifferenceOf::Picture {
        block.pictures.retain(|picture| picture.file == name);
        vec!["pictures".to_string()]
    } else {
        lines_of(name)
    };
    let mut table = toml::Table::try_from(block).ok()?;
    table.retain(|line, _| lines.iter().any(|own| own == line));
    let text = toml::to_string(&table).ok()?;
    (!text.is_empty()).then_some(text)
}

/// A title block with the line or the picture `name` as `text` says it; without it when `text` is `None`. The
/// answer is `None` when the text cannot be read, or decker knows no such line.
pub(crate) fn put(
    meta: &Metadata,
    of: DifferenceOf,
    name: &str,
    text: Option<&str>,
    (labels, acronyms): (BTreeSet<String>, BTreeSet<String>),
) -> Option<Metadata> {
    let names = Names { labels, acronyms };
    let given: Header = toml::from_str(text.unwrap_or_default()).ok()?;
    if of == DifferenceOf::Picture {
        let given = header::metadata(given, &names).ok()?.pictures.into_iter().find(|picture| picture.file == name);
        let mut meta = meta.clone();
        meta.set_picture(given.unwrap_or_else(|| PictureInfo { file: name.to_string(), ..PictureInfo::default() }));
        return Some(meta);
    }
    // The whole block is written with the lines given in the place of its own, and read again.
    let mut all = toml::Table::try_from(header::title_block(meta)).ok()?;
    let mut given = toml::Table::try_from(given).ok()?;
    for line in lines_of(name) {
        all.remove(&line);
        all.extend(given.remove(&line).map(|value| (line, value)));
    }
    header::metadata(all.try_into().ok()?, &names).ok()
}

#[cfg(test)]
mod tests {
    use decker_text::Text;

    use super::*;
    use crate::meta::Author;

    /// A title block with a title, an author and a picture.
    fn meta(title: &str, author: &str, credit: &str) -> Metadata {
        let mut meta = Metadata { title: Text::plain(title), date: "May".into(), ..Metadata::default() };
        meta.authors = vec![Author { name: author.into(), affiliations: vec![0], ..Author::default() }];
        meta.affiliations = vec![format!("Laboratory of {author}")];
        let mut info = PictureInfo { file: "a.png".into(), ..PictureInfo::default() };
        info.credit.author = credit.into();
        meta.set_picture(info);
        meta
    }

    #[test]
    fn a_line_goes_from_one_title_block_to_another_and_the_rest_stays() {
        let (ours, theirs) = (meta("Waves", "Ana", "Ifremer"), meta("Shocks", "Ben", "NASA"));
        let names = || (BTreeSet::new(), BTreeSet::new());
        let all = [(DifferenceOf::Title, "title"), (DifferenceOf::Title, "authors"), (DifferenceOf::Picture, "a.png")];
        let mut one = ours.clone();
        for (of, name) in all {
            let line = text(&theirs, of, name);
            one = put(&one, of, name, line.as_deref(), names()).expect("it is read");
            assert_eq!(text(&one, of, name), line);
        }
        assert_eq!(one, theirs);
        assert_eq!(text(&ours, DifferenceOf::Title, "title").as_deref(), Some("title = \"Waves\"\n"));
        // Deleted by them.
        let without = put(&ours, DifferenceOf::Title, "date", None, names()).expect("read");
        assert_eq!(without, Metadata { date: String::new(), ..ours.clone() });
        assert_eq!(put(&ours, DifferenceOf::Picture, "a.png", None, names()).expect("read").pictures, []);
        assert_eq!(put(&ours, DifferenceOf::Title, "title", Some("title = "), names()), None);
    }
}
