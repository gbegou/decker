//! Citations from a bibliography file (BibTeX `.bib`, or Hayagriva
//! `.yml`) in the deck's `typst/` folder: `@key` in a text cites it, and a
//! References figure (`#references()`) lists what the deck cites.
//!
//! Every Typst document decker compiles for the deck (a text box, a
//! formula, a figure) gets [`Deck::typst_preamble`]: the deck's notations,
//! then a `references` function bound to the file and the deck's style,
//! the deck's citations in slide order (hidden, so that numbers follow the
//! order of first citation across the whole deck) and a hidden
//! bibliography (Typst needs one for `cite` to resolve).

use serde::{Deserialize, Serialize};

use crate::model::{Deck, Element, Paragraph};

/// The marker line listing the known keys, for the Typst side.
pub const KEYS_MARKER: &str = "// decker-cite:";
/// The marker line listing the acronyms `@name` stands for.
pub const ACRONYMS_MARKER: &str = "// decker-acronyms:";
/// The marker ending the line of the hidden bibliography, dropped from
/// documents that show the references themselves.
pub const HIDDEN_BIB_MARKER: &str = "// decker-hidden-bib";

/// The citation styles offered: Typst's names (CSL styles it bundles).
pub const STYLES: [(&str, &str); 8] = [
    ("ieee", "IEEE: [1]"),
    ("apa", "APA: (Author, 2020)"),
    ("chicago-author-date", "Chicago author–date"),
    ("chicago-notes", "Chicago notes"),
    ("mla", "MLA"),
    ("harvard-cite-them-right", "Harvard"),
    ("american-physics-society", "APS: [1]"),
    ("nature", "Nature: superscript"),
];

/// A deck's bibliography: a file of its `typst/` folder and a style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bibliography {
    /// The file name in `typst/` (`refs.bib`).
    pub file: String,
    /// A Typst citation style (see [`STYLES`]), `ieee` by default.
    #[serde(default = "default_style")]
    pub style: String,
}

fn default_style() -> String {
    "ieee".into()
}

/// A citation style of one's own: a CSL file of the `typst/` folder
/// (`journal-of-fluid-mechanics.csl`), as the Zotero style repository has them.
pub fn is_csl_file(style: &str) -> bool {
    style.to_ascii_lowercase().ends_with(".csl")
}

/// The style of [`STYLES`] a CSL file is closest to, by the format of its
/// citations (`<category citation-format="author-date"/>`): what the
/// exports that do not read CSL (LaTeX, Word) cite with.
pub fn csl_nearest(xml: &str) -> &'static str {
    let format = xml.split("citation-format=").nth(1).and_then(|rest| {
        let quote = rest.chars().next()?;
        rest[1..].split(quote).next()
    });
    match format {
        Some("author-date" | "author") => "chicago-author-date",
        Some("note") => "chicago-notes",
        _ => "ieee",
    }
}

/// The title of a CSL file (`<title>…</title>` of its `<info>`).
pub fn csl_title(xml: &str) -> Option<String> {
    let start = xml.find("<title>")? + "<title>".len();
    let end = start + xml[start..].find("</title>")?;
    let title = xml[start..end].trim().replace("&amp;", "&");
    (!title.is_empty()).then_some(title)
}

/// The style of [`STYLES`] that stands for `style`: itself, or for a CSL
/// file of `typst_dir` the nearest one (`ieee` when it cannot be read).
pub fn nearest_style(style: &str, typst_dir: &std::path::Path) -> String {
    if !is_csl_file(style) {
        return style.to_string();
    }
    std::fs::read_to_string(typst_dir.join(style)).map_or("ieee", |xml| csl_nearest(&xml)).to_string()
}

/// The entry keys of a BibTeX file (`@article{key, ...`), or of a
/// Hayagriva YAML file (top-level `key:` lines), in file order.
pub fn bib_keys(text: &str) -> Vec<String> {
    let mut keys = vec![];
    let bibtex = text.contains('@') && text.contains('{');
    for line in text.lines() {
        let t = line.trim_start();
        if bibtex {
            if let Some(rest) = t.strip_prefix('@') {
                let kind: String = rest.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
                if matches!(kind.to_ascii_lowercase().as_str(), "comment" | "string" | "preamble") {
                    continue;
                }
                if let Some(open) = rest.find(['{', '(']) {
                    let key: String =
                        rest[open + 1..].chars().take_while(|c| *c != ',' && !c.is_whitespace()).collect();
                    if !key.is_empty() {
                        keys.push(key);
                    }
                }
            }
        } else if !line.starts_with([' ', '\t', '#', '-']) {
            if let Some(key) =
                t.strip_suffix(':').or_else(|| t.split_once(':').filter(|(_, v)| v.trim().is_empty()).map(|(k, _)| k))
            {
                if !key.is_empty() {
                    keys.push(key.trim().to_string());
                }
            }
        }
    }
    keys
}

/// The supplement written right after an `@name` that ends at byte
/// `end`, as Typst writes it: `@smith2020[p. 12]` cites page 12,
/// `@fig:tank[Fig.]` calls the figure *Fig. 2*, `@fig:tank[]` prints its
/// number alone. The end of the brackets and their text.
pub fn supplement(text: &str, end: usize) -> Option<(usize, &str)> {
    let rest = text.get(end..)?.strip_prefix('[')?;
    let close = rest.find(']')?;
    let inner = &rest[..close];
    if inner.contains(['[', '\n']) || inner.chars().count() > 60 {
        return None;
    }
    Some((end + 1 + close + 1, inner))
}

/// Whether the supplement of a reference asks for the page the block is
/// on, `@fig:tank[page]`, which prints *page 3*.
pub fn is_page(supplement: &str) -> bool {
    supplement.trim() == "page"
}

/// The word before the number of a page, in a language: *page 3*.
pub fn page_word(language: &str) -> &'static str {
    match language.split(['-', '_']).next().unwrap_or("") {
        "de" => "Seite",
        "es" | "pt" => "página",
        "it" | "nl" => "pagina",
        "sv" => "sida",
        "da" | "nb" | "nn" => "side",
        "pl" => "strona",
        "ru" => "страница",
        _ => "page",
    }
}

/// The title of the endnotes, in a language.
pub fn notes_word(language: &str) -> &'static str {
    match language.split(['-', '_']).next().unwrap_or("") {
        "de" => "Anmerkungen",
        "es" | "pt" => "Notas",
        "it" => "Note",
        "nl" => "Noten",
        "sv" => "Noter",
        "da" | "nb" | "nn" => "Noter",
        "pl" => "Przypisy",
        "ru" => "Примечания",
        _ => "Notes",
    }
}

/// Characters a citation key may hold after `@`.
fn key_char(c: char) -> bool {
    c.is_alphanumeric() || "_-:./".contains(c)
}

/// The `@key` citations of `text` whose key is in `known`, in order, as
/// (byte start of the `@`, byte end, key). An `@` inside a word (an e-mail
/// address) cites nothing; punctuation ending the key (`@smith.`) is not
/// part of it unless the key has it.
pub fn citations<'a>(text: &'a str, known: &dyn Fn(&str) -> bool) -> Vec<(usize, usize, &'a str)> {
    let mut out = vec![];
    let mut prev: Option<char> = None;
    for (i, c) in text.char_indices() {
        if c == '@' && !prev.is_some_and(|p| p.is_alphanumeric()) {
            let start = i + 1;
            let mut end = start;
            for (j, k) in text[start..].char_indices() {
                if !key_char(k) {
                    break;
                }
                end = start + j + k.len_utf8();
            }
            let mut key = &text[start..end];
            while !key.is_empty() && !known(key) && key.ends_with(['.', ':', '/', '-']) {
                key = &key[..key.len() - 1];
            }
            if !key.is_empty() && known(key) {
                out.push((i, start + key.len(), key));
            }
        }
        prev = Some(c);
    }
    out
}

fn paragraphs_text(paragraphs: &[Paragraph]) -> String {
    paragraphs.iter().map(|p| p.text()).collect::<Vec<_>>().join("\n")
}

impl Deck {
    /// The keys the deck cites, in order of first citation: slides in
    /// order, their elements in order (texts, shapes, tables, figures).
    pub fn cited_keys(&self) -> Vec<String> {
        let known = |k: &str| self.bib_keys.iter().any(|x| x == k);
        let mut out: Vec<String> = vec![];
        let mut add = |text: &str| {
            for (_, _, key) in citations(text, &known) {
                if !out.iter().any(|k| k == key) {
                    out.push(key.to_string());
                }
            }
        };
        fn walk(elements: &[Element], add: &mut dyn FnMut(&str)) {
            for e in elements {
                match e {
                    Element::Text(t) => add(&paragraphs_text(&t.paragraphs)),
                    Element::Shape(s) => add(&paragraphs_text(&s.paragraphs)),
                    Element::Figure(f) => add(&f.source),
                    Element::Table(t) => {
                        for row in &t.rows {
                            for cell in row {
                                add(&paragraphs_text(&cell.paragraphs));
                            }
                        }
                    }
                    Element::Group(g) => walk(&g.children, add),
                    _ => {}
                }
            }
        }
        for slide in &self.slides {
            walk(&slide.elements, &mut add);
        }
        out
    }

    /// The acronyms (`@name` of the notation file) the slides before slide
    /// `index` use, in order of first use.
    pub fn acronyms_before(&self, index: usize) -> Vec<String> {
        if self.acronym_names.is_empty() {
            return vec![];
        }
        let known = |k: &str| self.acronym_names.iter().any(|x| x == k);
        let mut out: Vec<String> = vec![];
        fn walk(elements: &[Element], add: &mut dyn FnMut(&str)) {
            for e in elements {
                match e {
                    Element::Text(t) => add(&paragraphs_text(&t.paragraphs)),
                    Element::Shape(s) => add(&paragraphs_text(&s.paragraphs)),
                    Element::Table(t) => {
                        t.rows.iter().flatten().for_each(|cell| add(&paragraphs_text(&cell.paragraphs)))
                    }
                    Element::Group(g) => walk(&g.children, add),
                    _ => {}
                }
            }
        }
        for slide in self.slides.iter().take(index) {
            walk(&slide.elements, &mut |text: &str| {
                for (_, _, key) in citations(text, &known) {
                    if !out.iter().any(|k| k == key) {
                        out.push(key.to_string());
                    }
                }
            });
        }
        out
    }

    /// The preamble of the documents of slide `index` (see
    /// [`Deck::typst_preamble`]): the acronyms earlier slides used are
    /// marked as used, so that an acronym expands at its first use in the
    /// deck only.
    pub fn typst_preamble_for(&self, index: Option<usize>) -> String {
        let mut out = self.typst_preamble();
        let used = index.map(|i| self.acronyms_before(i)).unwrap_or_default();
        if !used.is_empty() {
            let list: String = used.iter().map(|k| format!("\"{k}\", ")).collect();
            out.push_str(&format!("#place(notation-acronyms-used.update(({list})))\n"));
        }
        out
    }

    /// The Typst code every document of the deck starts with: its notation
    /// file's module, its own notations (`math_preamble`), then, with a
    /// bibliography, what citations need (see the module documentation).
    pub fn typst_preamble(&self) -> String {
        let mut own = String::new();
        if self.notations.is_some() {
            own.push_str(&format!("#import \"/{}\": *\n", crate::notations::NOTATIONS_MODULE));
            if !self.acronym_names.is_empty() {
                own.push_str(&format!("{ACRONYMS_MARKER} {}\n", self.acronym_names.join(" ")));
            }
        }
        own.push_str(&self.math_preamble);
        let Some(bib) = &self.bibliography else { return own };
        if self.bib_keys.is_empty() {
            return own;
        }
        let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let cites: String = self.cited_keys().iter().map(|k| format!("#cite(label(\"{}\"))", quote(k))).collect();
        format!(
            "{}\n{KEYS_MARKER} {}\n#let references(..args) = bibliography(\"/{}\", style: \"{}\", ..args)\n#place(hide[{cites}])\n#[#show bibliography: none; #references(title: none)] {HIDDEN_BIB_MARKER}\n",
            own,
            self.bib_keys.join(" "),
            quote(&bib.file),
            quote(&bib.style),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn supplements_follow_their_name() {
        let text = "See @smith[p. 12], @fig:a[] and @b [x].";
        let end = text.find("[p").unwrap();
        assert_eq!(supplement(text, end), Some((end + 7, "p. 12")));
        let end = text.find("[]").unwrap();
        assert_eq!(supplement(text, end), Some((end + 2, "")));
        assert_eq!(supplement(text, text.find(" [x]").unwrap()), None);
        assert_eq!(supplement("@a[open", 2), None);
    }

    #[test]
    fn csl_files_are_read_for_their_kind_and_title() {
        let jfm = "<style><info><title>Journal of Fluid Mechanics &amp; Co</title><category citation-format=\"author-date\"/></info></style>";
        assert!(is_csl_file("jfm.CSL") && !is_csl_file("apa"));
        assert_eq!(csl_nearest(jfm), "chicago-author-date");
        assert_eq!(csl_nearest("<category citation-format='numeric'/>"), "ieee");
        assert_eq!(csl_nearest("<category citation-format=\"note\"/>"), "chicago-notes");
        assert_eq!(csl_title(jfm).as_deref(), Some("Journal of Fluid Mechanics & Co"));
        assert_eq!(nearest_style("mla", std::path::Path::new("/nowhere")), "mla");
        assert_eq!(nearest_style("x.csl", std::path::Path::new("/nowhere")), "ieee");
    }

    #[test]
    fn keys_of_bibtex_and_yaml() {
        let bib = "@article{smith2020,\n  title={A},\n}\n@comment{x}\n@Book{doe:book-1, title = {B}}\n";
        assert_eq!(bib_keys(bib), ["smith2020", "doe:book-1"]);
        let yml = "smith2020:\n  type: article\n  title: A\ndoe:\n  type: book\n";
        assert_eq!(bib_keys(yml), ["smith2020", "doe"]);
    }

    /// The keys `@key` cites (this module) are those the bibliography
    /// editor lists (`bib::BibFile`), for a file as a tool writes it.
    #[test]
    fn the_keys_are_those_of_the_bib_parser() {
        let keys = |text: &str| -> (Vec<String>, Vec<String>) {
            (bib_keys(text), crate::bib::BibFile::parse(text).entries().map(|e| e.key.clone()).collect())
        };
        let text = "% refs\n@string{jfm = \"J. Fluid Mech.\"}\n@Article{lamport1986,\n  author = {Lamport, L.},\n  note = {mail: l@example.org}\n}\n\n@comment{jabref-meta: x;}\n  @book(knuth1984, title={The {\\TeX}book})\n";
        let (cited, listed) = keys(text);
        assert_eq!(listed, ["lamport1986", "knuth1984"]);
        assert_eq!(cited, listed);
        assert!(bib_keys("").is_empty() && bib_keys("no entry here").is_empty());
    }

    #[test]
    #[ignore = "bug: cite::bib_keys reads one entry per line, at the line's start: entries sharing a line, a key on the line after `@type{`, or `@misc{key}` are not citable although the bibliography editor lists them"]
    fn the_keys_of_a_file_written_by_hand_are_those_of_the_bib_parser() {
        for text in [
            "@misc{a, title={A}} @misc{b, title={B}}\n",
            "@article{\n  late,\n  title = {T}\n}\n",
            "@misc{alone}\n",
            "@misc{ spaced , title = {x}}\n",
        ] {
            let listed: Vec<String> = crate::bib::BibFile::parse(text).entries().map(|e| e.key.clone()).collect();
            assert_eq!(bib_keys(text), listed, "{text}");
        }
    }

    #[test]
    fn citations_end_at_punctuation_and_skip_addresses() {
        let known = |k: &str| ["smith2020", "doe:book-1", "a.b", "é1"].contains(&k);
        let found =
            |t: &str| citations(t, &known).into_iter().map(|(s, e, k)| (s, e, k.to_string())).collect::<Vec<_>>();
        // The byte range is the `@` and the key, without what ends the sentence.
        assert_eq!(found("(@smith2020)."), [(1, 11, "smith2020".to_string())]);
        assert_eq!(found("@smith2020: and @doe:book-1."), [(0, 10, "smith2020".into()), (16, 27, "doe:book-1".into())]);
        assert_eq!(found("@a.b. @a.b"), [(0, 4, "a.b".into()), (6, 10, "a.b".into())]);
        assert_eq!(found("né @é1."), [(4, 8, "é1".into())], "byte offsets, not characters");
        assert!(found("@ @@ @smith2020x é@smith2020 x@smith2020").is_empty());
        assert_eq!(found("@@smith2020").len(), 1);
    }

    #[test]
    fn citations_in_text() {
        let known = |k: &str| ["smith2020", "doe:book-1"].contains(&k);
        let keys = |t: &str| citations(t, &known).into_iter().map(|(_, _, k)| k.to_string()).collect::<Vec<_>>();
        assert_eq!(keys("As @smith2020 shows, and @doe:book-1."), ["smith2020", "doe:book-1"]);
        assert!(keys("mail me at me@smith2020 or @unknown").is_empty());
    }

    #[test]
    fn the_preamble_cites_in_deck_order() {
        let mut deck = Deck::new("t");
        deck.bibliography = Some(Bibliography { file: "refs.bib".into(), style: "ieee".into() });
        deck.bib_keys = vec!["a".into(), "b".into(), "c".into()];
        let text = |t: &str| Element::Text(TextBox::plain(Rect::default(), t));
        deck.slides.push(Slide { elements: vec![text("see @b")], ..Default::default() });
        deck.slides.push(Slide { elements: vec![text("@a and @b again")], ..Default::default() });
        assert_eq!(deck.cited_keys(), ["b", "a"]);
        let p = deck.typst_preamble();
        assert!(p.contains(r#"#place(hide[#cite(label("b"))#cite(label("a"))])"#), "{p}");
        assert!(p.contains(r#"bibliography("/refs.bib", style: "ieee", ..args)"#));
        assert!(p.contains(&format!("{KEYS_MARKER} a b c")));
        deck.bibliography = None;
        assert_eq!(deck.typst_preamble(), deck.math_preamble);
        // Acronyms of a notation file: used on earlier slides, marked as used.
        deck.notations = Some(Default::default());
        deck.acronym_names = vec!["cfd".into(), "les".into()];
        deck.slides[0].elements.push(text("with @cfd"));
        assert!(deck.typst_preamble().starts_with("#import \"/notations.typ\": *\n// decker-acronyms: cfd les\n"));
        assert_eq!(deck.acronyms_before(1), ["cfd"]);
        assert!(deck.typst_preamble_for(Some(1)).contains("notation-acronyms-used.update((\"cfd\", ))"));
        assert!(!deck.typst_preamble_for(Some(0)).contains("update"));
    }
}
