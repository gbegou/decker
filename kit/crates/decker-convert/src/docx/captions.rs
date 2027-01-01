//! What a caption, a theorem and the margin of an equation print before their words, as the layout has it.

use decker_doc::{Block, BlockId};
use decker_layout::{CaptionAlign, CaptionLook, NameStyle, ResolvedLayout};

use super::markup::{half_points, number_bookmark, plain_run, style};
use super::Writer;

impl Writer<'_> {
    /// How the captions of a kind are printed in the language of a block, with the word as it is typed: capitals are a
    /// style in Word, so that a reference to the caption can do without them.
    pub(super) fn look_of(&self, block: BlockId, key: &str) -> (String, CaptionLook) {
        let language = self.document.block(block).and_then(|block| block.attrs.language.as_deref());
        let layout = self.layout.in_language(language.unwrap_or(&self.document.meta.language));
        let look = layout.caption(key);
        let words = [layout.name_of(key), layout.short_of(key)];
        let word = words.into_iter().find(|word| word.to_uppercase() == look.word);
        (word.unwrap_or_else(|| look.word.clone()), look)
    }

    /// The word and the number at the start of a caption, in the bookmarks of its label. `counted` is the number as
    /// runs; `None` for a thing without one.
    pub(super) fn name_of_caption(&mut self, block: &Block, key: &str, counted: Option<String>) -> String {
        let (word, look) = self.look_of(block.id, key);
        let properties = name_properties(look.style);
        let counted = counted.filter(|_| look.number).map(|number| self.in_number_bookmark(block, number));
        let word = match (word.as_str(), &counted) {
            ("", _) => String::new(),
            (word, None) => plain_run(properties, word),
            (word, Some(_)) => plain_run(properties, &format!("{word} ")),
        };
        let name = word + &counted.unwrap_or_default();
        self.labelled(block.attrs.label.as_ref(), name)
    }

    /// What is between the name of a caption and its words, which follow it.
    pub(super) fn after_name(look: &CaptionLook) -> String {
        if look.name("1").is_empty() {
            return String::new();
        }
        let properties = name_properties(look.style);
        match look.separator.trim_end_matches(' ') {
            _ if look.line_break => String::from("<w:r><w:br/></w:r>"),
            _ if properties.is_empty() => plain_run("", &look.separator),
            "" => plain_run("", " "),
            sign => plain_run(properties, sign) + &plain_run("", " "),
        }
    }

    /// The number of a caption in a bookmark of its own, for the references that say another word.
    fn in_number_bookmark(&mut self, block: &Block, number: String) -> String {
        let bookmark = block.attrs.label.as_ref().and_then(|label| self.bookmarks.get(label));
        match bookmark.map(|bookmark| number_bookmark(bookmark)) {
            Some(name) => self.bookmarked(&name, &number),
            None => number,
        }
    }

    /// The properties of the paragraph of a caption: the style of its kind, and the side its lines are on. `is_above`
    /// keeps it on the page of what comes after it.
    pub(super) fn caption_properties(&self, key: &str, look: &CaptionLook, is_above: bool) -> String {
        let id = caption_style(&self.layout, key).map_or("Caption", |(id, ..)| id);
        let keep = if is_above { "<w:keepNext/>" } else { "" };
        let all = self.layout.captions.align;
        let own = if justified(look.align) == justified(all) { "" } else { justified(look.align) };
        format!("{}{keep}{own}", style(id))
    }
}

/// The properties of the name and the number of a caption.
pub(super) fn name_properties(style: NameStyle) -> &'static str {
    match style {
        NameStyle::Auto | NameStyle::Plain => "",
        NameStyle::Bold => "<w:b/>",
        NameStyle::Italic => "<w:i/>",
        NameStyle::SmallCaps => "<w:smallCaps/>",
        NameStyle::Capitals => "<w:caps/>",
    }
}

/// Where the lines of a caption start, as Word says it. It cannot center a caption of one line only.
pub(super) fn justified(align: CaptionAlign) -> &'static str {
    match align {
        CaptionAlign::Auto | CaptionAlign::OneLine | CaptionAlign::Centered => "<w:jc w:val=\"center\"/>",
        CaptionAlign::Left => "<w:jc w:val=\"left\"/>",
        CaptionAlign::Justified => "<w:jc w:val=\"both\"/>",
    }
}

/// The style of the captions of a kind whose size is not that of the others: its id, its name and the size, as a share
/// of that of the text; `None` when `Caption` does for it.
pub(super) fn caption_style(layout: &ResolvedLayout, key: &str) -> Option<(&'static str, &'static str, f64)> {
    let size = layout.caption(key).size;
    let (id, name) = match key {
        "figure" => ("FigureCaption", "Figure Caption"),
        "table" => ("TableCaption", "Table Caption"),
        "listing" => ("ListingCaption", "Listing Caption"),
        _ => return None,
    };
    (half_points(size * layout.text.size) != half_points(layout.captions.size * layout.text.size))
        .then_some((id, name, size))
}
