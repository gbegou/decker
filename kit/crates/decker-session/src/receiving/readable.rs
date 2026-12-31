//! An entry of the bibliography or a notation as a person reads it, for the choice between ours and theirs. The lines
//! of the title block are made readable by `decker_doc::readable`.

use decker_doc::readable::{of_text, without_shared};
use decker_doc::{Readable, ReadableLine, ReadableSymbol};
use decker_science::bib::{plain, BibSource};
use decker_science::notations::{Entry, NotationSource, Translated};

/// The style references are shown in: it prints the names, the year and the title in full.
const STYLE: &str = "apa";

/// Both sides, each read by `of`, without what they share.
pub(crate) fn both(
    ours: Option<&str>,
    theirs: Option<&str>,
    of: impl Fn(&str) -> Readable,
) -> (Option<Readable>, Option<Readable>) {
    let (mut ours, mut theirs) = (ours.map(&of), theirs.map(&of));
    if let (Some(ours), Some(theirs)) = (&mut ours, &mut theirs) {
        without_shared(ours, theirs);
    }
    (ours, theirs)
}

/// An entry, from its BibTeX: its reference, and its fields.
pub(crate) fn of_entry(text: &str) -> Readable {
    let reference = decker_typeset::formatted(text, STYLE).into_iter().next().map(|(_, html)| html).unwrap_or_default();
    let file = BibSource::parse(text);
    let fields = file.entries().next().map(|entry| entry.fields.clone()).unwrap_or_default();
    let lines = fields.iter().map(|field| ReadableLine::new(&field.name, &plain(&field.value))).collect();
    Readable { reference, symbol: None, lines }
}

/// A notation or an acronym, from its section: its symbol, and what it says. `source` has the languages.
pub(crate) fn of_notation(source: &NotationSource, name: &str, text: &str) -> Readable {
    match source.read_section(name, text) {
        Some(Entry::Notation(notation)) => {
            let symbol = notation.symbol.0.first().map(|(_, symbol)| ReadableSymbol {
                typst: symbol.typst.clone(),
                latex: symbol.latex.clone(),
                arguments: notation.arguments,
            });
            let mut lines = Vec::new();
            // The symbol of the first language is drawn; the others are told.
            say(&mut lines, "symbol", &Translated(notation.symbol.0.iter().skip(1).cloned().collect()));
            say(&mut lines, "description", &notation.description);
            say(&mut lines, "units", &notation.units);
            for (name, value) in [("style", &notation.style), ("group", &notation.group), ("sort", &notation.sort)] {
                put(&mut lines, name, value);
            }
            put(&mut lines, "keywords", &notation.keywords.join(", "));
            Readable { reference: String::new(), symbol, lines }
        }
        Some(Entry::Acronym(acronym)) => {
            let mut lines = Vec::new();
            say(&mut lines, "short", &acronym.short);
            say(&mut lines, "long", &acronym.long);
            say(&mut lines, "description", &acronym.description);
            put(&mut lines, "group", &acronym.group);
            put(&mut lines, "sort", &acronym.sort);
            put(&mut lines, "keywords", &acronym.keywords.join(", "));
            Readable { reference: String::new(), symbol: None, lines }
        }
        // A style, a section of the lists, or a field decker does not know.
        _ => of_text(text),
    }
}

/// Adds a line, unless there is nothing to say.
fn put(lines: &mut Vec<ReadableLine>, name: &str, value: &str) {
    if !value.is_empty() {
        lines.push(ReadableLine::new(name, value));
    }
}

/// Adds a text in each of its languages, with the language after it when there are several.
fn say(lines: &mut Vec<ReadableLine>, name: &str, text: &Translated) {
    let several = text.0.len() > 1;
    for (language, words) in &text.0 {
        let words = if words.typst.is_empty() { &words.latex } else { &words.typst };
        put(lines, name, &if several { format!("{words} ({language})") } else { words.clone() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_read_as_its_reference_and_the_fields_that_differ() {
        let of = |year: &str| format!("@book{{doe, title = {{Waves}}, author = {{Doe, Jane}}, year = {year}}}\n");
        let (ours, theirs) = both(Some(&of("2002")), Some(&of("2003")), of_entry);
        let (ours, theirs) = (ours.expect("ours"), theirs.expect("theirs"));
        assert!(ours.reference.contains("Doe") && ours.reference.contains("2002"), "{ours:?}");
        assert_eq!(theirs.lines, [ReadableLine::new("year", "2003")]);
        assert_eq!(both(None, Some("@book{doe, title = {A}}"), of_entry).0, None);
    }

    #[test]
    fn a_notation_is_read_as_its_symbol_and_its_meaning() {
        let source = NotationSource::parse("languages = ['en', 'fr']\n");
        let text = "[notations.depth]\nsymbol = 'h'\ndescription = { en = 'Depth', fr = 'Profondeur' }\nunits = 'm'\n";
        let read = of_notation(&source, "depth", text);
        assert_eq!(read.symbol.expect("a symbol").typst, "h");
        let lines: Vec<String> = read.lines.iter().map(|line| format!("{}: {}", line.name, line.value)).collect();
        assert_eq!(lines, ["description: Depth (en)", "description: Profondeur (fr)", "units: m"]);
        let group = of_notation(&source, "groups.waves", "[groups.waves]\ntitle = 'Waves'\n");
        assert_eq!(group.lines, [ReadableLine::new("title", "Waves")]);
    }
}
