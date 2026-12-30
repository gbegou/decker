//! The citations of a whole text and the list of the works it cites, as pieces of text: for the exports to programs
//! that have no citation styles. The library is the one Typst uses (hayagriva), so that they print what the pages
//! have.
//!
//! What a citation has besides what its style prints, the words before an entry and the place in the work, is put
//! where `write/citations.rs` puts it on the pages: the two are to change together.

use decker_text::{CharStyle, Citation, CitationForm, CitationItem, Script};
use hayagriva::archive::ArchivedStyle;
use hayagriva::citationberg::taxonomy::Locator;
use hayagriva::citationberg::{
    Display, FontStyle, FontVariant, FontWeight, IndependentStyle, LocaleCode, Style, StyleClass, TextDecoration,
    VerticalAlign,
};
use hayagriva::{
    BibliographyDriver, BibliographyRequest, CitationItem as Asked, CitationRequest, CitePurpose, ElemChild,
    ElemChildren, ElemMeta, Entry, Formatting, Library, LocatorPayload, SpecificLocator, TransparentLocator,
};

use crate::formatted::{ways_of, Ways};
use crate::mend::readable_bib;

/// The style of the citations of a text.
#[derive(Debug, Clone, Copy)]
pub enum WorksStyle<'a> {
    /// A bundled style, by its name: `apa`.
    Named(&'a str),
    /// The text of a CSL file.
    Csl(&'a str),
}

/// What some words of a citation are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintedAs {
    /// What names an entry: its number, or its authors and year.
    Label,
    /// The place in the work: ", p. 3".
    Place,
    /// Brackets, what is between two entries, words before one.
    Around,
}

/// Words printed for a citation or a work, all in one look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    /// The words.
    pub text: String,
    /// Their look, and the address they lead to.
    pub style: CharStyle,
    /// What they are.
    pub role: PrintedAs,
    /// The entry a label names; the entry that words before it belong to. `None` for what belongs to none.
    pub key: Option<String>,
}

/// A work in the list of those cited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintedWork {
    /// Its key.
    pub key: String,
    /// What stands in the margin before it, `[1]`; empty in a style without numbers.
    pub mark: Vec<Printed>,
    /// The work.
    pub pieces: Vec<Printed>,
}

/// What a style prints of the works that a text cites.
#[derive(Debug, Clone, Default)]
pub struct Works {
    /// The works cited, in the order of the list.
    pub list: Vec<PrintedWork>,
    /// Whether the style prints its citations as notes: [`Works::citation`] then gives nothing.
    pub in_notes: bool,
    /// What each citation prints.
    citations: Vec<(Citation, Vec<Printed>)>,
}

impl Works {
    /// What a citation prints, in the order it is read. `None` for one that names an entry the bibliography does
    /// not have, and for a style that prints notes.
    pub fn citation(&self, citation: &Citation) -> Option<&[Printed]> {
        self.citations.iter().find(|(known, _)| known == citation).map(|(_, printed)| printed.as_slice())
    }
}

/// A text whose citations are printed.
pub struct Citing<'a> {
    /// Its bibliography in BibTeX, as Typst is given it.
    pub bib: &'a str,
    /// The style.
    pub style: WorksStyle<'a>,
    /// Its language, as a tag.
    pub language: &'a str,
    /// Its citations, in the order they are read.
    pub citations: &'a [&'a Citation],
    /// The authors of an entry as a sentence names them, for the styles that do not: `Smith et al.`.
    pub authors: &'a dyn Fn(&str) -> String,
}

/// Prints the citations of a text and the works they cite. `None` when the style is not known or the bibliography
/// cannot be read.
///
/// ```
/// use decker_text::{Citation, CitationForm, CitationItem};
/// use decker_typeset::{works, Citing, WorksStyle};
///
/// let bib = "@book{a, title = {Tides}, author = {Roe, Anna}, publisher = {Made Up}, year = 2001}";
/// let item = CitationItem { key: "a".into(), prefix: String::new(), locator: String::new() };
/// let citation = Citation { items: vec![item], form: CitationForm::Parenthetical };
/// let (citations, authors) = ([&citation], |_: &str| String::from("Roe"));
/// let asked = Citing { bib, style: WorksStyle::Named("ieee"), language: "en", citations: &citations, authors: &authors };
/// let printed = works(&asked).expect("printed");
/// let said: String = printed.citation(&citation).expect("known").iter().map(|one| one.text.as_str()).collect();
/// assert_eq!((said.as_str(), printed.list.len()), ("[1]", 1));
/// ```
#[must_use]
pub fn works(citing: &Citing<'_>) -> Option<Works> {
    let (style, ways) = known(citing.style)?;
    let entries = hayagriva::io::from_biblatex_str(&readable_bib(citing.bib).text).ok()?;
    let locales = hayagriva::archive::locales();
    let language = if citing.language.is_empty() { "en-US" } else { citing.language };
    let locale = || Some(LocaleCode(language.to_string()));
    let mut driver = BibliographyDriver::new();
    // Every citation in its place: a style numbers the works by it, and tells apart two of one year.
    let mut plans = Vec::new();
    for citation in citing.citations {
        let steps = Planner { ways, entries: &entries, authors: citing.authors }.steps(citation);
        for step in &steps {
            if let Step::Cited(group) = step {
                driver.citation(CitationRequest::new(asked(group, &entries), &style, locale(), &locales, None));
            }
        }
        plans.push((*citation, steps));
    }
    let done = driver.finish(BibliographyRequest { style: &style, locale: locale(), locale_files: &locales });
    let mut printed = done.citations.iter();
    let mut works = Works { in_notes: style.settings.class == StyleClass::Note, ..Works::default() };
    for (citation, steps) in plans {
        let mut pieces: Vec<Printed> = Vec::new();
        for step in steps {
            match step {
                Step::Said(piece) => pieces.push(*piece),
                Step::Cited(group) => {
                    let mut made =
                        printed.next().map(|one| group.printed(&one.citation, citing.authors)).unwrap_or_default();
                    // The American Physical Society has a space before its bracket; what is before has one already.
                    let is_spaced = pieces.last().is_none_or(|last| last.text.ends_with([' ', '\u{a0}']));
                    if let Some(first) = made.first_mut().filter(|_| is_spaced) {
                        first.text = first.text.trim_start().to_string();
                    }
                    pieces.extend(made);
                }
            }
        }
        let known = citation.items.iter().all(|item| entries.get(&item.key).is_some());
        if known && !works.in_notes && works.citation(citation).is_none() {
            works.citations.push((citation.clone(), joined(pieces)));
        }
    }
    works.list = done.bibliography.map(|list| list.items).unwrap_or_default().into_iter().map(listed).collect();
    Some(works)
}

/// A style, and what its citations can say.
fn known(style: WorksStyle<'_>) -> Option<(IndependentStyle, Ways)> {
    match style {
        WorksStyle::Named(name) => match ArchivedStyle::by_name(name)?.get() {
            Style::Independent(style) => Some((style, ways_of(name))),
            Style::Dependent(_) => None,
        },
        // As the pages take a style of the person's own (`ways_of`).
        WorksStyle::Csl(text) => Some((IndependentStyle::from_xml(text).ok()?, ways_of(""))),
    }
}

/// A work of the list, as pieces.
fn listed(item: hayagriva::BibliographyItem) -> PrintedWork {
    let (mut mark, mut work) = (Vec::new(), Vec::new());
    if let Some(first) = &item.first_field {
        walk(first, None, None, &mut mark, &mut Vec::new());
    }
    item.content.0.iter().for_each(|child| walk(child, None, None, &mut work, &mut mark));
    let none = |mut pieces: Vec<Printed>| {
        pieces.iter_mut().for_each(|piece| piece.role = PrintedAs::Around);
        joined(pieces)
    };
    PrintedWork { key: item.key, mark: none(mark), pieces: none(work) }
}

/// A part of what a citation prints.
enum Step {
    /// Words decker writes.
    Said(Box<Printed>),
    /// Entries the style prints together.
    Cited(Group),
}

/// Entries the style prints together, as Typst does with those that follow each other.
#[derive(Default)]
struct Group {
    /// The entries, with the places the style prints.
    items: Vec<CitationItem>,
    /// What is asked of them.
    purpose: Option<CitePurpose>,
    /// The brackets of the style are taken away.
    bare: bool,
}

/// Cuts a citation into what the style prints and what decker writes, as `write/citations.rs` does.
struct Planner<'a> {
    /// What the style can say.
    ways: Ways,
    /// The bibliography.
    entries: &'a Library,
    /// See [`Citing::authors`].
    authors: &'a dyn Fn(&str) -> String,
}

impl Planner<'_> {
    /// The parts of a citation. An entry that is not in the bibliography is left out.
    fn steps(&self, citation: &Citation) -> Vec<Step> {
        let has_words = citation.items.iter().any(|item| !item.prefix.is_empty());
        let brackets = self.ways.brackets.filter(|_| has_words && citation.form != CitationForm::Narrative);
        let mut out = Vec::new();
        let mut group = Group { bare: brackets.is_some(), ..Group::default() };
        if let Some((open, _)) = brackets {
            out.push(said(&open.to_string(), None));
        }
        let mut apart = false;
        let items = citation.items.iter().filter(|item| self.entries.get(&item.key).is_some());
        for (rank, item) in items.enumerate() {
            let alone = !self.is_plain(citation.form, item) || (brackets.is_none() && !item.prefix.is_empty());
            if alone || apart || !item.prefix.is_empty() {
                flush(&mut group, &mut out);
                let by_names = self.ways.by_author || citation.form == CitationForm::Narrative;
                if rank > 0 {
                    out.push(said(if by_names { "; " } else { ", " }, Some(&item.key)));
                }
            }
            if !item.prefix.is_empty() {
                out.push(said(&format!("{} ", item.prefix), Some(&item.key)));
            }
            self.entry(citation.form, item, brackets.is_some(), &mut group, &mut out);
            if alone {
                flush(&mut group, &mut out);
                self.place_after(citation.form, item, brackets.is_some(), &mut out);
            }
            apart = alone;
        }
        flush(&mut group, &mut out);
        if let Some((_, close)) = brackets {
            out.push(said(&close.to_string(), None));
        }
        out
    }

    /// Whether the style prints the year alone.
    fn is_year_alone(&self, form: CitationForm) -> bool {
        form == CitationForm::YearOnly && self.ways.by_author
    }

    /// Whether the style prints all there is to say of an entry.
    fn is_plain(&self, form: CitationForm, item: &CitationItem) -> bool {
        let by_the_style = match form {
            CitationForm::Parenthetical => true,
            CitationForm::Narrative => self.ways.by_author,
            CitationForm::YearOnly => !self.ways.by_author,
        };
        by_the_style && (item.locator.is_empty() || self.ways.has_locators)
    }

    /// One entry: in the group being made, after what decker writes before it.
    fn entry(&self, form: CitationForm, item: &CitationItem, inside: bool, group: &mut Group, out: &mut Vec<Step>) {
        let year_alone = self.is_year_alone(form);
        if year_alone && !inside {
            out.push(said("(", None));
        }
        if form == CitationForm::Narrative && !self.ways.by_author {
            // Before a raised number, a space no line ends at; a bracket has the usual one, by which the import of
            // the Word file knows the authors.
            let space = if self.ways.raised { '\u{a0}' } else { ' ' };
            out.push(said(&format!("{}{space}", (self.authors)(&item.key)), Some(&item.key)));
        }
        group.purpose = match form {
            _ if year_alone => Some(CitePurpose::Year),
            CitationForm::Narrative if self.ways.by_author => Some(CitePurpose::Prose),
            _ => None,
        };
        let locator = if self.ways.has_locators && !year_alone { item.locator.clone() } else { String::new() };
        group.items.push(CitationItem { key: item.key.clone(), prefix: String::new(), locator });
    }

    /// The place in the work, when the style does not print it.
    fn place_after(&self, form: CitationForm, item: &CitationItem, inside: bool, out: &mut Vec<Step>) {
        let year_alone = self.is_year_alone(form);
        if !item.locator.is_empty() && (year_alone || !self.ways.has_locators) {
            let after = inside || year_alone;
            let words = if after { format!(", {}", item.locator) } else { format!(" ({})", item.locator) };
            let place = Printed { role: PrintedAs::Place, ..printed(&words, Some(&item.key)) };
            out.push(Step::Said(Box::new(place)));
        }
        if year_alone && !inside {
            out.push(said(")", None));
        }
    }
}

/// Ends the group being made.
fn flush(group: &mut Group, out: &mut Vec<Step>) {
    if !group.items.is_empty() {
        let next = Group { bare: group.bare, ..Group::default() };
        out.push(Step::Cited(std::mem::replace(group, next)));
    }
}

/// Words around, in the look of the text.
fn printed(text: &str, key: Option<&str>) -> Printed {
    let key = key.map(str::to_string);
    Printed { text: text.to_string(), style: CharStyle::default(), role: PrintedAs::Around, key }
}

/// Words decker writes.
fn said(text: &str, key: Option<&str>) -> Step {
    Step::Said(Box::new(printed(text, key)))
}

/// The entries of a group, as the library takes them.
fn asked<'a>(group: &Group, entries: &'a Library) -> Vec<Asked<'a, Entry>> {
    let one = |item: &CitationItem| {
        // The words of the place are put in after: the style only says where, as with Typst.
        let place = SpecificLocator(Locator::Custom, LocatorPayload::Transparent(TransparentLocator::new(())));
        let place = (!item.locator.is_empty()).then_some(place);
        Some(Asked::new(entries.get(&item.key)?, place, None, false, group.purpose))
    };
    group.items.iter().filter_map(one).collect()
}

impl Group {
    /// What the library printed of the group, as pieces. `authors` is [`Citing::authors`].
    fn printed(&self, children: &ElemChildren, authors: &dyn Fn(&str) -> String) -> Vec<Printed> {
        let mut out = Vec::new();
        children.0.iter().for_each(|child| walk(child, Some(&self.items), None, &mut out, &mut Vec::new()));
        // Around the year alone, `write/citations.rs` puts its own brackets.
        let is_bare = self.bare || self.purpose == Some(CitePurpose::Year);
        let mut whole = joined(out);
        if self.purpose == Some(CitePurpose::Prose) {
            whole.iter_mut().for_each(|piece| join_by_a_word(piece, authors));
        }
        let pieces = whole.into_iter().flat_map(|piece| self.cut(piece)).collect();
        let mut pieces = place_with_its_comma(pieces);
        if is_bare {
            let is_bracket = |piece: &Printed| ["(", ")", "[", "]"].contains(&piece.text.trim());
            if pieces.first().is_some_and(is_bracket) {
                pieces.remove(0);
            }
            if pieces.last().is_some_and(is_bracket) {
                pieces.pop();
            }
        }
        pieces
    }

    /// Sets the brackets a style prints with an entry, `[1]`, apart from what names it, and the authors in a sentence
    /// from their year.
    fn cut(&self, piece: Printed) -> Vec<Printed> {
        if piece.role != PrintedAs::Label {
            return vec![piece];
        }
        let around = |text: &str| Printed { text: text.to_string(), role: PrintedAs::Around, ..piece.clone() };
        let text = piece.text.as_str();
        let opens = if self.purpose == Some(CitePurpose::Prose) {
            text.rfind(['[', '(']).map_or(0, |at| at + 1)
        } else {
            text.len() - text.trim_start_matches(['[', '(', ' ', '\u{a0}']).len()
        };
        let (before, inside) = text.split_at(opens);
        let named = inside.trim_end_matches([']', ')']);
        // `f(x)` keeps its own.
        let named = if named.contains(['(', '[']) { inside } else { named };
        let after = &inside[named.len()..];
        let all = [around(before), Printed { text: named.to_string(), ..piece.clone() }, around(after)];
        all.into_iter().filter(|one| !one.text.is_empty()).collect()
    }
}

/// Writes "Roe and Doe (2001)" for the "Roe & Doe (2001)" of APA, which wants that sign between brackets only: see
/// `decker.joined-by` in the template. The words are those of `authors`, when it names the same two.
fn join_by_a_word(piece: &mut Printed, authors: &dyn Fn(&str) -> String) {
    let Some(said) = piece.key.as_deref().map(authors) else { return };
    let end = piece.text.find(" (").unwrap_or(piece.text.len());
    let Some((first, second)) = piece.text[..end].split_once(" & ") else { return };
    if said.starts_with(first) && said.ends_with(second) {
        piece.text.replace_range(..end, &said);
    }
}

/// Moves the comma before a place in a work from the label to it: `Roe, 2001` and `, p. 3`.
fn place_with_its_comma(mut pieces: Vec<Printed>) -> Vec<Printed> {
    for at in 1..pieces.len() {
        let (before, rest) = pieces.split_at_mut(at);
        if let (Some(label), [place, ..]) = (before.last_mut(), rest) {
            if place.role == PrintedAs::Place && label.role == PrintedAs::Label {
                let kept = label.text.trim_end_matches([',', ' ', '\u{a0}', ':']).len();
                place.text.insert_str(0, &label.text.split_off(kept));
            }
        }
    }
    pieces.retain(|piece| !piece.text.is_empty());
    pieces
}

/// Adds the pieces of something the library made; `items` are the entries of a citation. What goes in the margin goes
/// to `margin`.
fn walk(
    child: &ElemChild,
    items: Option<&[CitationItem]>,
    key: Option<&str>,
    out: &mut Vec<Printed>,
    margin: &mut Vec<Printed>,
) {
    let mut add = |text: &str, style: CharStyle, role: PrintedAs| {
        if !text.is_empty() {
            out.push(Printed { text: text.to_string(), style, role, key: key.map(str::to_string) });
        }
    };
    let role = if key.is_some() { PrintedAs::Label } else { PrintedAs::Around };
    match child {
        ElemChild::Text(text) => add(&text.text, look(&text.formatting), role),
        ElemChild::Link { text, url } => {
            add(&text.text, CharStyle { link: Some(url.clone()), ..look(&text.formatting) }, role);
        }
        // A formula in a title: its source, without its dollars.
        ElemChild::Markup(source) => add(source.trim_matches('$'), CharStyle::default(), role),
        ElemChild::Transparent { format, .. } => {
            let place = items.and_then(|items| items.iter().find(|item| Some(item.key.as_str()) == key));
            add(place.map_or("", |item| item.locator.as_str()), look(format), PrintedAs::Place);
        }
        ElemChild::Elem(elem) => {
            let key = match (elem.meta, items) {
                (Some(ElemMeta::Entry(rank)), Some(items)) => items.get(rank).map(|item| item.key.as_str()),
                _ => key,
            };
            if elem.display == Some(Display::LeftMargin) {
                let mut beside = Vec::new();
                elem.children.0.iter().for_each(|child| walk(child, items, key, margin, &mut beside));
            } else {
                elem.children.0.iter().for_each(|child| walk(child, items, key, out, margin));
            }
        }
    }
}

/// The look the library gives words.
fn look(format: &Formatting) -> CharStyle {
    CharStyle {
        italic: format.font_style == FontStyle::Italic,
        bold: format.font_weight == FontWeight::Bold,
        small_caps: format.font_variant == FontVariant::SmallCaps,
        underline: format.text_decoration == TextDecoration::Underline,
        script: match format.vertical_align {
            VerticalAlign::Sup => Script::Superscript,
            VerticalAlign::Sub => Script::Subscript,
            _ => Script::Normal,
        },
        ..CharStyle::default()
    }
}

/// Pieces that follow each other in one look, for one entry, made one.
fn joined(pieces: Vec<Printed>) -> Vec<Printed> {
    let mut out: Vec<Printed> = Vec::new();
    for piece in pieces {
        match out.last_mut() {
            Some(last) if (last.role, &last.key, &last.style) == (piece.role, &piece.key, &piece.style) => {
                last.text.push_str(&piece.text);
            }
            _ => out.push(piece),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIB: &str = "@article{a, author={Stokes, G. G.}, title={Waves}, journal={Phil}, volume={1}, year={1847}}\n\
                       @book{b, author={Airy, G. and Lamb, H.}, title={Tides}, publisher={Press}, year={1845}}\n\
                       @book{c, author={Stokes, G. G.}, title={Drift}, publisher={Press}, year={1847}}\n\
                       @book{d, author={Roe, A.}, title={Beds}, publisher={Press}, year={2001}}";

    /// What citations print, each written as the document has it (`see a p. 3; b`), and the list.
    fn print(style: &str, form: CitationForm, texts: &[&str]) -> (Vec<String>, Vec<String>) {
        let one = |text: &str| {
            let (before, locator) =
                text.split_once(" p. ").map_or((text, String::new()), |(a, b)| (a, format!("p. {b}")));
            let (prefix, key) = before.rsplit_once(' ').unwrap_or(("", before));
            CitationItem { key: key.into(), prefix: prefix.into(), locator }
        };
        let citations: Vec<Citation> =
            texts.iter().map(|text| Citation { items: text.split("; ").map(one).collect(), form }).collect();
        let asked: Vec<&Citation> = citations.iter().collect();
        let authors = |key: &str| format!("<{key}>");
        let citing =
            Citing { bib: BIB, style: WorksStyle::Named(style), language: "en", citations: &asked, authors: &authors };
        let works = works(&citing).expect("printed");
        let text = |pieces: &[Printed]| pieces.iter().map(|piece| piece.text.as_str()).collect::<String>();
        let said = asked.iter().map(|citation| text(works.citation(citation).unwrap_or_default())).collect();
        let list = works.list.iter().map(|work| format!("{}|{}", text(&work.mark), text(&work.pieces))).collect();
        (said, list)
    }

    #[test]
    fn citations_are_grouped_and_sorted_as_the_style_says() {
        let aside = CitationForm::Parenthetical;
        let (said, list) = print("ieee", aside, &["b", "a; b", "d", "a; c; b; d", "a p. 3", "see a; also b"]);
        assert_eq!(said, ["[1]", "[1], [2]", "[3]", "[1], [2], [3], [4]", "[2, p. 3]", "see [2], also [1]"]);
        assert!(list[0].starts_with("[1]|G. Airy and H. Lamb, "), "{list:?}");
        let (said, _) = print("apa", aside, &["a", "b", "a p. 3; c", "see d; also a"]);
        let whole = [
            "(Stokes, 1847a)",
            "(Airy & Lamb, 1845)",
            "(Stokes, 1847a, p. 3; 1847b)",
            "(see Roe, 2001; also Stokes, 1847a)",
        ];
        assert_eq!(said, whole);
        let (said, _) = print("nature", aside, &["a; b; d", "c p. 3", "see a"]);
        assert_eq!(said, ["1–3", "4 (p. 3)", "see 1"]);
    }
}
