//! Fields and links: what Word computes (references, numbers, tables of contents) and
//! what reference managers keep (citations).
//!
//! A field is an instruction (`REF _Ref3_fig_tank \h`) and the result Word shows until it
//! computes it again. In the runs it is `<w:fldChar w:fldCharType="begin"/>`, the
//! instruction in `<w:instrText>`, `separate`, the result's runs, then `end`; or, in
//! short, `<w:fldSimple w:instr="…">` around the result. Fields nest: the result of one
//! can hold another, and a table of contents runs over many paragraphs.
//!
//! What a field becomes depends on its first word: `REF` and `PAGEREF` a reference,
//! `HYPERLINK` a link, `SEQ` a number of a caption (kept as text, and noted so that the
//! caption knows what it is of), `XE` an index mark, `TOC` and `INDEX` a list of the
//! document, citations of reference managers a citation. Any other field is its result.
//!
//! A reference is first given a label that stands for its bookmark and the words it
//! showed ([`pending_label`]); `labels.rs` ties it to the block the bookmark is in once
//! all blocks are read.

use decker_doc::Listing;
use decker_text::{Citation, CitationForm, IndexMark, Inline, InlineKind, Reference, ReferenceForm, Run, Text};
use roxmltree::Node;

use super::inline::{link_target, Line};
use super::package::{attr, child};
use super::{bibliography, Importer};

/// What starts the label of a reference whose target is not known yet.
pub(super) const PENDING: char = '\u{1}';

/// What starts the key of a citation of decker's export before it is gathered with its
/// brackets ([`super::citations::gather`]).
pub(super) const CITED: &str = "_Cite";

/// A field being read.
#[derive(Debug, Clone, Default)]
pub(super) struct Field {
    /// Its instruction, so far.
    pub instruction: String,
    /// What it shows, so far.
    pub shown: Vec<Inline>,
    /// Its result is being read (after `separate`).
    pub showing: bool,
    /// The data stored with it (`w:fldData`, base64 decoded), where EndNote keeps its
    /// citations.
    pub data: String,
}

impl Field {
    /// The first word of the instruction, in capitals.
    fn word(&self) -> String {
        self.instruction.split_whitespace().next().unwrap_or_default().to_uppercase()
    }

    /// The characters it shows.
    fn shown_plain(&self) -> String {
        Text::from_inlines(self.shown.clone()).to_plain()
    }
}

/// The bookmark around a name and its number, from that around the number alone, which decker's export adds:
/// `_Ref3_fig_tank` for `_RefN3_fig_tank`. Any other is as it is.
fn whole_bookmark(bookmark: &str) -> std::borrow::Cow<'_, str> {
    match bookmark.strip_prefix("_RefN") {
        Some(rest) => format!("_Ref{rest}").into(),
        None => bookmark.into(),
    }
}

/// The label a reference has until the block it points at is known: the bookmark and
/// the words shown, set apart by [`PENDING`].
pub(super) fn pending_label(bookmark: &str, shown: &str) -> String {
    format!("{PENDING}{}{PENDING}{shown}", whole_bookmark(bookmark))
}

impl Importer<'_> {
    /// A `w:fldChar`: a field begins, shows its result, or ends.
    pub(super) fn field_character(&mut self, node: Node<'_, '_>, line: &mut Line) {
        match attr(node, "fldCharType") {
            Some("begin") => {
                let data = child(node, "fldData").and_then(|data| data.text()).and_then(bibliography::base64);
                let data = data.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
                self.fields.push(Field { data, ..Field::default() });
            }
            Some("separate") => {
                let Some(field) = self.fields.last_mut() else { return };
                field.showing = true;
                if field.word() == "TOC" {
                    line.listing = Some(contents_kind(&field.instruction));
                }
            }
            Some("end") => {
                if let Some(field) = self.fields.pop() {
                    self.end_field(field, line);
                }
            }
            _ => {}
        }
    }

    /// A field written in short: `<w:fldSimple w:instr="…">` around its result.
    pub(super) fn simple_field(&mut self, node: Node<'_, '_>, line: &mut Line) {
        let instruction = attr(node, "instr").unwrap_or_default().to_string();
        if instruction.trim().to_uppercase().starts_with("TOC") {
            line.listing = Some(contents_kind(&instruction));
        }
        self.fields.push(Field { instruction, showing: true, ..Field::default() });
        self.content(node, line);
        if let Some(field) = self.fields.pop() {
            self.end_field(field, line);
        }
    }

    /// A `w:hyperlink`: to an address (through a relationship), or to a bookmark of the
    /// document (`w:anchor`), which is how decker's export writes some references and
    /// its citations.
    pub(super) fn hyperlink(&mut self, node: Node<'_, '_>, line: &mut Line) {
        if let Some(anchor) = attr(node, "anchor") {
            let instruction = format!("HYPERLINK \\l \"{anchor}\"");
            self.fields.push(Field { instruction, showing: true, ..Field::default() });
            self.content(node, line);
            if let Some(field) = self.fields.pop() {
                self.end_field(field, line);
            }
            return;
        }
        let target = link_target(node, self);
        let target = target.or_else(|| self.link.clone());
        let outer = std::mem::replace(&mut self.link, target);
        self.content(node, line);
        self.link = outer;
    }

    /// Ends a field: what it shows goes in the text, as it is or as what its
    /// instruction stands for.
    fn end_field(&mut self, field: Field, line: &mut Line) {
        let instruction = field.instruction.trim().to_string();
        let target = argument(&instruction).unwrap_or_default();
        match field.word().as_str() {
            "REF" => {
                let shown = field.shown_plain();
                let form = shown_form(shown.trim());
                self.reference(line, &field, &pending_label(&target, shown.trim()), form);
            }
            "PAGEREF" => {
                let label = pending_label(&target, field.shown_plain().trim());
                self.reference(line, &field, &label, ReferenceForm::Page);
            }
            "NOTEREF" => self.show(line, field.shown),
            "HYPERLINK" => self.link_field(line, field, &instruction),
            "SEQ" => {
                line.sequence = Some(target);
                self.show(line, field.shown);
            }
            "XE" => {
                let entry = index_entry(&instruction);
                if !entry.is_empty() {
                    self.emit(line, InlineKind::IndexMark(IndexMark { entry }));
                }
            }
            "TOC" => line.listing = Some(contents_kind(&instruction)),
            "INDEX" => line.listing = Some(Listing::Index),
            "BIBLIOGRAPHY" => line.listing = Some(Listing::Bibliography),
            "CITATION" => {
                let items = self.bibliography.cite_tags(&instruction);
                self.citation(line, field, items, "Some Word citations have no source in the file");
            }
            "ADDIN" => self.add_in(line, field, &instruction),
            "PAGE" | "NUMPAGES" | "SECTIONPAGES" | "DATE" | "TIME" | "CREATEDATE" | "SAVEDATE" | "PRINTDATE"
            | "FILENAME" | "AUTHOR" | "TITLE" | "STYLEREF" | "" => self.show(line, field.shown),
            _ => {
                self.once("docx.field", "Some Word fields are not supported: their displayed text is kept.");
                self.show(line, field.shown);
            }
        }
    }

    /// The fields of add-ins: the citations and lists of entries of reference managers.
    fn add_in(&mut self, line: &mut Line, field: Field, instruction: &str) {
        if instruction.contains("CSL_CITATION") {
            let items = bibliography::csl_citation(instruction)
                .map(|entries| self.bibliography.cite(entries))
                .unwrap_or_default();
            self.citation(line, field, items, "Some citations of Zotero or Mendeley hold no entries");
        } else if instruction.contains("EN.CITE.DATA") {
            // EndNote's data of a citation, stored apart: it belongs to the citation
            // around.
            if let Some(citation) = self.fields.last_mut() {
                citation.instruction.push_str(&field.data);
            }
        } else if instruction.contains("EN.CITE") {
            let whole = format!("{instruction}{}", field.data);
            let items =
                bibliography::endnote(&whole).map(|entries| self.bibliography.cite(entries)).unwrap_or_default();
            self.citation(
                line,
                field,
                items,
                "Some citations of EndNote hold no entries (export the library as \
             BibTeX)",
            );
        } else if instruction.contains("BIBL") || instruction.contains("EN.REFLIST") {
            line.listing = Some(Listing::Bibliography);
        } else {
            self.once("docx.field", "Some Word fields are not supported: their displayed text is kept.");
            self.show(line, field.shown);
        }
    }

    /// A citation of the items read from a field; what the field showed when none could
    /// be read, said with `message`.
    fn citation(&mut self, line: &mut Line, field: Field, items: Vec<decker_text::CitationItem>, message: &str) {
        if items.is_empty() {
            self.warn("docx.citation", format!("{message}: their displayed text is kept."));
            self.show(line, field.shown);
            return;
        }
        let at = self.revision_of(&field);
        self.with_revision(at, |importer| {
            let citation = Citation { items, form: CitationForm::Parenthetical };
            importer.emit(line, InlineKind::Citation(citation));
        });
    }

    /// A `HYPERLINK` field: its result becomes a link to its address, or, to a bookmark
    /// (`\l`), a reference or one of decker's citations.
    fn link_field(&mut self, line: &mut Line, field: Field, instruction: &str) {
        let anchor = instruction.split_once("\\l").and_then(|(_, rest)| argument(&format!("X {rest}")));
        if let Some(anchor) = anchor {
            let shown = field.shown_plain();
            if let Some(key) = anchor.strip_prefix(CITED) {
                // `_Cite3_doe_book`: the key is after the rank.
                // The exact key when the export kept it: the name of a bookmark
                // cannot hold every character of a key.
                let key = match self.kept.names.get(&anchor) {
                    Some(key) => key.clone(),
                    None => key.split_once('_').map_or(key, |(_, key)| key).to_string(),
                };
                let at = self.revision_of(&field);
                // What is around an entry can be a link too (`citations.rs`).
                let (around, label) = super::citations::words_and_label(&shown);
                let words = Some(around).filter(|words| !words.is_empty()).map(super::citations::linked_words);
                let named = (words.is_none() || !label.is_empty()).then(String::new);
                let is_raised = field.shown.iter().all(|inline| {
                    matches!(&inline.kind, InlineKind::Run(run) if run.style.script == decker_text::Script::Superscript)
                });
                let locator = if is_raised { super::citations::RAISED } else { "" };
                self.with_revision(at, |importer| {
                    for prefix in words.into_iter().chain(named) {
                        let item = decker_text::CitationItem { key: key.clone(), prefix, locator: locator.to_string() };
                        let citation = Citation { items: vec![item], form: CitationForm::Parenthetical };
                        importer.emit(line, InlineKind::Citation(citation));
                    }
                });
            } else if anchor.starts_with("_Ref") {
                let first = shown.trim().chars().next().unwrap_or_default();
                let form = match shown_form(shown.trim()) {
                    // `2b`, a panel, is no number for a heading but is one here.
                    ReferenceForm::Auto if !first.is_alphabetic() => ReferenceForm::Number,
                    form => form,
                };
                self.reference(line, &field, &pending_label(&anchor, shown.trim()), form);
            } else {
                self.show(line, field.shown);
            }
            return;
        }
        let address = argument(instruction).unwrap_or_default();
        let mut shown = field.shown;
        if !address.is_empty() {
            for inline in &mut shown {
                if let InlineKind::Run(run) = &mut inline.kind {
                    run.style.link = Some(address.clone());
                }
            }
        }
        self.show(line, shown);
    }

    /// A reference to a bookmark, with the tracked change and comments of the result.
    fn reference(&mut self, line: &mut Line, field: &Field, label: &str, form: ReferenceForm) {
        let at = self.revision_of(field);
        let reference = Reference::to(label, form);
        self.with_revision(at, |importer| importer.emit(line, InlineKind::Reference(reference)));
    }

    /// Puts what a field showed where it goes, as it is.
    fn show(&mut self, line: &mut Line, shown: Vec<Inline>) {
        match self.fields.last_mut() {
            Some(outer) if outer.showing => outer.shown.extend(shown),
            Some(_) => {}
            None => line.inlines.extend(shown),
        }
    }

    /// The tracked change and comments of what a field showed: those of its first
    /// element, or those being read.
    fn revision_of(&self, field: &Field) -> (Option<decker_text::Revision>, Vec<u64>) {
        match field.shown.first() {
            Some(first) => (first.revision.clone(), first.comments.clone()),
            None => (self.revision.clone(), self.open_comments.clone()),
        }
    }

    /// Runs `work` as if the tracked change and comments given were being read.
    fn with_revision(&mut self, at: (Option<decker_text::Revision>, Vec<u64>), work: impl FnOnce(&mut Self)) {
        let revision = std::mem::replace(&mut self.revision, at.0);
        let comments = std::mem::replace(&mut self.open_comments, at.1);
        work(self);
        self.revision = revision;
        self.open_comments = comments;
    }
}

/// The first argument of an instruction: the word after the first, without its quotes.
fn argument(instruction: &str) -> Option<String> {
    let rest = instruction.trim_start();
    let rest = rest.split_once(char::is_whitespace)?.1.trim_start();
    if let Some(quoted) = rest.strip_prefix('"') {
        return quoted.split('"').next().map(str::to_string);
    }
    rest.split_whitespace().next().filter(|word| !word.starts_with('\\')).map(str::to_string)
}

/// The entry of an `XE` field: `XE "tide:spring"` is under "tide", sub-entry "spring".
fn index_entry(instruction: &str) -> Vec<String> {
    let Some(entry) = argument(instruction) else { return Vec::new() };
    let marked = entry.replace("\\:", "\u{2}");
    marked.split(':').map(|level| level.replace('\u{2}', ":").trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// What a `TOC` field lists: the headings, or the captions of one kind (`\c "Figure"`).
fn contents_kind(instruction: &str) -> Listing {
    let Some((_, captions)) = instruction.split_once("\\c") else { return Listing::Contents };
    let kind = argument(&format!("X {captions}")).unwrap_or_default().to_lowercase();
    match kind.as_str() {
        "table" | "tableau" | "tabelle" | "tabla" | "tabella" => Listing::Tables,
        "listing" | "code" => Listing::Codes,
        _ => Listing::Figures,
    }
}

/// How a reference that shows these words is printed: `3`, `(3)`, or with what it is.
fn shown_form(shown: &str) -> ReferenceForm {
    let inside = shown.strip_prefix('(').and_then(|rest| rest.strip_suffix(')'));
    let is_number = |shown: &str| is_number(shown) || letter(shown).is_some();
    match inside {
        Some(number) if is_number(number) => ReferenceForm::Parens,
        _ if is_number(shown) => ReferenceForm::Number,
        _ => form_of_word(shown),
    }
}

/// How a reference that starts with these words is printed: with a word cut short ("Fig. 3") when it has a period.
fn form_of_word(shown: &str) -> ReferenceForm {
    let word = shown.split(|c: char| c.is_whitespace()).next().unwrap_or_default();
    if word.ends_with('.') {
        ReferenceForm::Short
    } else {
        ReferenceForm::Auto
    }
}

/// The letter of a number that several things share: the `b` of `3b` or `2.3b`.
pub(super) fn letter(shown: &str) -> Option<char> {
    let letter = shown.chars().last().filter(char::is_ascii_lowercase)?;
    let number = &shown[..shown.len() - 1];
    (number.ends_with(|c: char| c.is_ascii_digit()) && is_number(number)).then_some(letter)
}

/// Whether the words a reference shows are a number alone: `3`, `2.1`, `A`, `A.2`, `iv`.
pub(super) fn is_number(shown: &str) -> bool {
    let shown = shown.trim_end_matches('.');
    if shown.is_empty() || shown.chars().count() > 12 {
        return false;
    }
    let roman = shown.chars().all(|c| "ivxlcdm".contains(c)) && shown.len() <= 5;
    let numbered = shown.split('.').all(|part| {
        !part.is_empty()
            && (part.chars().all(|c| c.is_ascii_digit())
                || (part.len() == 1 && part.chars().all(|c| c.is_ascii_uppercase())))
    });
    roman || numbered
}

/// The words that name what a reference points to, which decker prints itself
/// ("Figure 3"): taken off before a reference that shows its number alone.
const DESIGNATORS: &[&str] = &[
    "section",
    "sections",
    "sect.",
    "sec.",
    "§",
    "chapter",
    "chapters",
    "chap.",
    "ch.",
    "appendix",
    "appendices",
    "app.",
    "equation",
    "equations",
    "eq.",
    "eqs.",
    "eqn.",
    "figure",
    "figures",
    "fig.",
    "figs.",
    "table",
    "tables",
    "tab.",
    "listing",
    "listings",
    "theorem",
    "lemma",
    "proposition",
    "corollary",
    "definition",
];

/// Takes the word that names a reference's target off the text before it ("Figure"
/// before "3", "Equation (" before "2" and ")" after it), and makes the reference print
/// it: a reference that showed its number alone after such a word is a full one.
pub(super) fn designators(inlines: &mut [Inline], words: &decker_layout::Words) {
    let mut at = 1;
    while at < inlines.len() {
        let is_number = matches!(&inlines[at].kind, InlineKind::Reference(reference)
            if reference.form == ReferenceForm::Number && reference.label.starts_with(PENDING));
        if is_number {
            designate(inlines, at, words);
        }
        at += 1;
    }
}

/// Takes the designator off before the reference at `at`, if there is one.
fn designate(inlines: &mut [Inline], at: usize, words: &decker_layout::Words) {
    let Some(before) = run_text(&inlines[at - 1]) else { return };
    let after = inlines.get(at + 1).and_then(run_text).unwrap_or_default();
    let bracketed = before.trim_end().ends_with('(') && after.starts_with(')');
    let head = if bracketed { before.trim_end().strip_suffix('(').unwrap_or_default() } else { before.as_str() };
    let trimmed = head.trim_end_matches(|c: char| c.is_whitespace());
    let lower = trimmed.to_lowercase();
    let own = [&words.figure, &words.table, &words.equation, &words.section, &words.chapter, &words.appendix];
    let own: Vec<String> = own.iter().map(|word| word.to_lowercase()).collect();
    let found = DESIGNATORS.iter().map(|word| (*word).to_string()).chain(own).find(|word| {
        lower.ends_with(word.as_str()) && {
            let cut = lower.len() - word.len();
            cut == 0 || !lower[..cut].chars().last().is_some_and(char::is_alphanumeric)
        }
    });
    let Some(word) = found else {
        // "(3)": the brackets are of the reference.
        if let (true, InlineKind::Reference(reference)) = (bracketed, &mut inlines[at].kind) {
            reference.form = ReferenceForm::Parens;
            set_run_text(&mut inlines[at - 1], head.to_string());
            set_run_text(&mut inlines[at + 1], after.strip_prefix(')').unwrap_or_default().to_string());
        }
        return;
    };
    // `lower` and `trimmed` have the same length when lowering changes no length, which
    // is so for the words above; else the text is left as it is.
    if lower.len() != trimmed.len() {
        return;
    }
    let kept = trimmed[..trimmed.len() - word.len()].to_string();
    set_run_text(&mut inlines[at - 1], kept);
    if bracketed {
        let rest = after.strip_prefix(')').unwrap_or_default().to_string();
        set_run_text(&mut inlines[at + 1], rest);
    }
    if let InlineKind::Reference(reference) = &mut inlines[at].kind {
        reference.form = form_of_word(&word);
    }
}

/// The characters of a run; `None` for an atom.
fn run_text(inline: &Inline) -> Option<String> {
    match &inline.kind {
        InlineKind::Run(run) => Some(run.text.clone()),
        _ => None,
    }
}

/// Changes the characters of a run.
fn set_run_text(inline: &mut Inline, text: String) {
    if let InlineKind::Run(Run { text: characters, .. }) = &mut inline.kind {
        *characters = text;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instructions_are_read() {
        assert_eq!(argument(" REF _Ref3_fig_tank \\h ").as_deref(), Some("_Ref3_fig_tank"));
        assert_eq!(argument("HYPERLINK \"https://example.org/a b\"").as_deref(), Some("https://example.org/a b"));
        assert_eq!(index_entry("XE \"tide:spring\""), ["tide", "spring"]);
        assert_eq!(index_entry("XE \"a\\:b\""), ["a:b"]);
        assert_eq!(contents_kind("TOC \\h \\z \\c \"Table\""), Listing::Tables);
        assert_eq!(contents_kind("TOC \\o \"1-3\" \\h"), Listing::Contents);
        assert!(is_number("3") && is_number("2.1") && is_number("A") && is_number("A.2") && is_number("iv"));
        assert!(!is_number("Figure 3") && !is_number("Results"));
    }
}
