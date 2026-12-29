//! The Typst module made from a set of notations.
//!
//! [`NotationSet::to_typst`] writes the definitions a document imports: each style a
//! function, each notation a variable (or a function of its arguments), each acronym a
//! content that expands at its first use, then the data of the lists and the functions
//! `notation-nomenclature()` and `notation-acronyms()` that print them.
//!
//! This file only writes text. Compiling it is the work of the typesetting crate.

use std::fmt::Write as _;

use super::lists::{Listed, Section};
use super::model::{Notation, NotationSet, Rendered, Translated};
use super::names::{flat_name, namespace_of};
use super::references::{next_reference, Item};
use super::texts::units_formula;
use super::{NOTATIONS_FILE, NOTATIONS_MODULE};

/// The Typst code every module starts with: how an acronym prints itself.
// `r#"…"#` is a raw string: backslashes and double quotes inside it are plain characters.
const HELPERS: &str = r#"/// A text that is not the same in every language: `choices` maps a language of the file
/// (`"fr"`, `"pt-br"`, in small letters) to its text, `default` is the text of the
/// document's language. The language is read where the text is printed (`text.lang` and
/// `text.region`), so a passage marked as French prints the French one.
#let notation-in-language(default, choices) = context {
  let language = lower(text.lang)
  let tag = if text.region == none { language } else { language + "-" + lower(text.region) }
  choices.at(tag, default: choices.at(language, default: default))
}

/// Acronyms: the long form with the short one at the first use (unless `expand` is false),
/// the short form afterwards.
#let notation-acronyms-used = state("notation-acronyms-used", ())
#let notation-acronym(key, short, long, expand: true) = context {
  let first = expand and key not in notation-acronyms-used.get()
  notation-acronyms-used.update(used => if key in used { used } else { used + (key,) })
  if first [#long (#short)] else [#short]
}
"#;

/// The Typst code every module ends with: the functions that print the lists.
const LISTS: &str = r#"/// A list of sections: a heading, then a grid with a row per entry and a row per group title.
#let notation-list(
  sections,
  row,
  title: none,
  columns: (auto, 1fr, auto),
  align: (left, left, right),
  column-gutter: 1em,
  row-gutter: 0.8em,
  section-title: title => std.text(size: 1.1em, std.strong(title)),
  subsection-title: title => std.strong(title),
) = {
  if title != none { std.heading(numbering: none, title) }
  let cells = ()
  let span(content) = std.grid.cell(colspan: columns.len(), content)
  for section in sections {
    if section.title != none { cells.push(span(section-title(section.title))) }
    for entry in section.entries { cells += row(entry) }
    for sub in section.subsections {
      cells.push(span(subsection-title(sub.title)))
      for entry in sub.entries { cells += row(entry) }
    }
  }
  std.grid(
    columns: columns,
    align: align,
    column-gutter: column-gutter,
    row-gutter: row-gutter,
    ..cells,
  )
}

/// The sections with the entries of these names alone, those left without any taken out.
#let notation-only(sections, names) = {
  let kept(section) = (..section, entries: section.entries.filter(entry => entry.name in names))
  sections.map(section => {
    let subsections = section.subsections.map(kept).filter(sub => sub.entries.len() > 0)
    (..kept(section), subsections: subsections)
  }).filter(section => section.entries.len() + section.subsections.len() > 0)
}

/// The nomenclature: symbol, description and units of each notation, by group. `only` gives the names of
/// those to list, when it is not all of them. With `marked`, each line has
/// the label that the symbols of the text lead to in a PDF. `page` gives the page where a
/// notation is first used, by its name: one more column.
#let notation-nomenclature(title: [Nomenclature], marked: false, page: none, only: none, ..options) = notation-list(
  if only == none { notation-groups } else { notation-only(notation-groups, only) },
  entry => {
    let mark = if marked [#std.metadata(entry.name)#std.label("decker-symbol-" + entry.name)]
    (mark + entry.symbol, entry.description, entry.units, ..if page == none { () } else { (page(entry.name),) })
  },
  title: title,
  ..if page == none { (:) } else { (columns: (auto, 1fr, auto, auto), align: (left, left, right, right)) },
  ..options,
)

/// The list of acronyms and abbreviations: short form, long form (and description), by group.
#let notation-acronyms(title: [Acronyms], ..options) = notation-list(
  acronym-groups,
  entry => (
    entry.short,
    if entry.description == none { entry.long } else [#entry.long: #entry.description],
    none,
  ),
  title: title,
  ..options,
)
"#;

/// A Typst string: the text between double quotes, with what a string cannot hold as it
/// is (a backslash, a double quote, a line break) written with a backslash.
fn string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// The definition of a function `name` of `arguments` parameters whose result is `body`,
/// a Typst expression (a formula `$…$`, or a choice among formulas): each `#1` of the
/// body becomes the parameter `arg1`.
fn function(name: &str, arguments: u8, body: &str) -> String {
    let parameters: Vec<String> = (1..=arguments).map(|i| format!("arg{i}")).collect();
    let mut text = String::new();
    // `peekable` lets the loop look at the next character without taking it.
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('#', Some(digit)) if digit.is_ascii_digit() => {
                let _ = write!(text, "#(arg{digit})");
                chars.next();
            }
            _ => text.push(c),
        }
    }
    // An anonymous function does not see its own name: an entry can use the builtin it
    // shadows without calling itself for ever.
    format!("#let {name} = ({}) => {text}", parameters.join(", "))
}

/// A set being written for a document in one language.
struct Writer<'a> {
    /// The notations and acronyms to write.
    set: &'a NotationSet,
    /// The language of the document (one of the set's): that of the descriptions and
    /// titles of the lists, and of the symbols and acronyms where the place of use has
    /// none of its own.
    language: &'a str,
}

impl Writer<'_> {
    /// The symbol of a notation as a Typst formula (`$u$`): that of the document's
    /// language, or, when another language of the set has another symbol, a choice made
    /// where it is printed (`notation-in-language`).
    fn symbol(&self, notation: &Notation) -> String {
        let formula = |found: Option<&Rendered>| {
            format!("${}$", self.set.styled_typst(notation, found.map_or("", |found| found.typst.as_str())))
        };
        let here = formula(self.set.text_in(&notation.symbol, self.language));
        self.in_language(here, &notation.symbol, &formula)
    }

    /// `here`, the text of the document's language, as it is when `text` reads the same
    /// in every language; else the call that chooses among the texts where it is
    /// printed, each written by `write`.
    fn in_language(&self, here: String, text: &Translated, write: &dyn Fn(Option<&Rendered>) -> String) -> String {
        let others = self.set.other_texts(text, self.language);
        if others.is_empty() {
            return here;
        }
        let choices: Vec<String> = others
            .into_iter()
            .map(|(language, found)| format!("{}: {}", string(&language.to_lowercase()), write(Some(found))))
            .collect();
        format!("notation-in-language({here}, ({},))", choices.join(", "))
    }

    /// A translated text as Typst content (`[…]`) in the document's language, or `none`
    /// without one: what the lists print.
    fn content(&self, text: &Translated) -> String {
        Self::content_of(self.set, self.set.text_in(text, self.language))
    }

    /// The units of a notation as Typst content, or `none`.
    fn units(&self, text: &Translated) -> String {
        let formula = self.set.text_in(text, self.language).and_then(|found| units_formula(&found.typst));
        formula.map_or_else(|| self.content(text), |formula| format!("${formula}$"))
    }

    /// One text as Typst content, or `none`.
    fn content_of(set: &NotationSet, found: Option<&Rendered>) -> String {
        match found {
            Some(found) => format!("[{}]", set.expand_typst(&found.typst, false)),
            None => "none".to_string(),
        }
    }

    /// A form of an acronym as content that follows the language where it is printed.
    fn used_content(&self, text: &Translated) -> String {
        let write = |found: Option<&Rendered>| Self::content_of(self.set, found);
        self.in_language(self.content(text), text, &write)
    }

    /// The definition of one style, notation or acronym: a line of Typst.
    fn definition(&self, item: Item<'_>) -> String {
        let set = self.set;
        match item {
            Item::Style(style) => {
                function(&flat_name(&style.name), 1, &format!("${}$", set.expand_typst(&style.template.typst, true)))
            }
            Item::Notation(n) if n.arguments > 0 => function(&flat_name(&n.name), n.arguments, &self.symbol(n)),
            Item::Notation(n) => format!("#let {} = {}", flat_name(&n.name), self.symbol(n)),
            Item::Acronym(acronym) => format!(
                "#let {} = notation-acronym({}, {}, {}, expand: {})",
                flat_name(&acronym.name),
                string(&acronym.name),
                self.used_content(&acronym.short),
                self.used_content(&acronym.long),
                !acronym.abbreviation
            ),
        }
    }

    /// One entry of a list, as a Typst dictionary.
    fn entry(&self, entry: Listed<'_>) -> String {
        match entry {
            Listed::Notation(notation) => {
                let mut call = flat_name(&notation.name);
                if notation.arguments > 0 {
                    // In the nomenclature a function is shown with a dot for each argument.
                    let dots = vec!["std.sym.dot.c"; usize::from(notation.arguments)].join(", ");
                    call = format!("{call}({dots})");
                }
                let units = self.units(&notation.units);
                format!(
                    "(name: {}, symbol: {call}, description: {}, units: {units})",
                    string(&notation.name),
                    self.content(&notation.description)
                )
            }
            Listed::Acronym(acronym) => format!(
                "(name: {}, short: {}, long: {}, description: {}, abbreviation: {})",
                string(&acronym.name),
                self.content(&acronym.short),
                self.content(&acronym.long),
                self.content(&acronym.description),
                acronym.abbreviation
            ),
        }
    }

    /// Writes one section of a list, and inside it its subsections, each level further
    /// to the right.
    fn section(&self, out: &mut String, section: &Section<'_>, indent: &str) {
        let (key, title) = match section.group {
            Some(group) => (string(&group.key), self.content(&group.title)),
            None => ("none".into(), "none".into()),
        };
        let _ = writeln!(out, "{indent}(\n{indent}  key: {key},\n{indent}  title: {title},\n{indent}  entries: (");
        for entry in &section.entries {
            let _ = writeln!(out, "{indent}    {},", self.entry(*entry));
        }
        let _ = writeln!(out, "{indent}  ),\n{indent}  subsections: (");
        for sub in &section.subsections {
            self.section(out, sub, &format!("{indent}    "));
        }
        let _ = writeln!(out, "{indent}  ),\n{indent}),");
    }
}

impl NotationSet {
    /// `text` (Typst) with its references `@{name}` written for Typst: the variable
    /// (`#delta`, ended by `;` when what follows would be read as part of it) or, in math,
    /// the function (`norm`).
    fn expand_typst(&self, text: &str, math: bool) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, name, after)) = next_reference(rest) {
            out.push_str(before);
            rest = after;
            let flat = flat_name(name);
            if math && self.item(name).is_some_and(|item| item.takes_arguments()) {
                out.push_str(&flat);
            } else {
                out.push('#');
                out.push_str(&flat);
                // What would continue the identifier or its expression.
                if rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || "_.([-".contains(c)) {
                    out.push(';');
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// `symbol` (Typst, one language's text of a notation) as a formula, inside the style of
    /// the notation when it has one.
    fn styled_typst(&self, notation: &Notation, symbol: &str) -> String {
        let text = self.expand_typst(symbol, true);
        if notation.style.is_empty() {
            text
        } else {
            format!("{}({text})", flat_name(&notation.style))
        }
    }

    /// The Typst definitions of the set, in `language` (the default one when empty or
    /// unknown; a missing translation falls back on the default).
    ///
    /// ```
    /// use decker_science::NotationSet;
    ///
    /// let set = NotationSet::from_toml(
    ///     "[styles.vect]\ntemplate = 'bold(#1)'\n[notations.velocity]\nstyle = 'vect'\nsymbol = 'u'\n",
    /// )?;
    /// let typst = set.to_typst("en");
    /// assert!(typst.contains("#let vect = (arg1) => $bold(#(arg1))$"));
    /// assert!(typst.contains("#let velocity = $vect(u)$"));
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    pub fn to_typst(&self, language: &str) -> String {
        let default = self.default_language();
        let language = self.language_of(language).unwrap_or(default);
        let writer = Writer { set: self, language };
        let mut out = format!(
            "// Notations in {language}, generated by decker from {NOTATIONS_FILE}: edit that file, not this one.\n// Use: #import \"{NOTATIONS_MODULE}\": *\n//   $velocity$ in math, #cfd for an acronym, and where the lists go:\n//   #notation-nomenclature() and #notation-acronyms().\n\n{HELPERS}\n// Styles, notations and acronyms\n"
        );
        for item in self.ordered() {
            out.push_str(&writer.definition(item));
            out.push('\n');
        }
        out.push_str("\n// Lists\n");
        for (name, notations) in [("notation-groups", true), ("acronym-groups", false)] {
            let _ = writeln!(out, "#let {name} = (");
            for section in self.sections(notations, !notations) {
                writer.section(&mut out, &section, "  ");
            }
            out.push_str(")\n");
        }
        out.push('\n');
        out.push_str(LISTS);
        out
    }

    /// The prefixes of the names (`blq` of `blq.thickness`), each once, in the order they
    /// first come.
    fn prefixes(&self) -> Vec<&str> {
        let mut prefixes: Vec<&str> = vec![];
        for item in self.items() {
            if let Some(prefix) = namespace_of(item.name()) {
                if !prefixes.contains(&prefix) {
                    prefixes.push(prefix);
                }
            }
        }
        prefixes
    }

    /// The Typst files of the set, as (file name, text), the module to import first
    /// ([`NOTATIONS_MODULE`]).
    ///
    /// Without prefixed names there is that one file. With some, the definitions go to
    /// `notations-one-word.typ` under their one-word names, each prefix gets a module
    /// (`notations-blq.typ`) giving them their short names, and the module to import
    /// brings both: `blq.thickness` in a formula is then the notation `blq.thickness`.
    pub fn to_typst_files(&self, language: &str) -> Vec<(String, String)> {
        let definitions = self.to_typst(language);
        let prefixes = self.prefixes();
        if prefixes.is_empty() {
            return vec![(NOTATIONS_MODULE.to_string(), definitions)];
        }
        let stem = NOTATIONS_MODULE.trim_end_matches(".typ");
        // No prefix has a hyphen: the file of one never has this name.
        let defs = format!("{stem}-one-word.typ");
        let mut main = format!(
            "// Notations, generated by decker from {NOTATIONS_FILE}. Use: #import \"{NOTATIONS_MODULE}\": *\n// then $velocity$, or $blq.thickness$ for a notation with a prefix.\n#import \"{defs}\": *\n"
        );
        let mut files = vec![];
        for (rank, prefix) in prefixes.iter().enumerate() {
            // `blqthickness as thickness`: the one-word name, under its name without prefix.
            let renamed = |name: &str| match name.split_once('.') {
                Some((of_name, short)) if of_name == *prefix => Some(format!("{} as {short}", flat_name(name))),
                _ => None,
            };
            let names: Vec<String> = self.items().iter().filter_map(|item| renamed(item.name())).collect();
            // `Re` and `re` would be one file on Windows and macOS: the second gets a number.
            let alike = prefixes[..rank].iter().filter(|one| one.eq_ignore_ascii_case(prefix)).count();
            let file =
                if alike == 0 { format!("{stem}-{prefix}.typ") } else { format!("{stem}-{prefix}-{}.typ", alike + 1) };
            let _ = writeln!(main, "#import \"{file}\" as {prefix}");
            files.push((
                file,
                format!("// The notations of prefix {prefix}.\n#import \"{defs}\": {}\n", names.join(", ")),
            ));
        }
        let mut out = vec![(NOTATIONS_MODULE.to_string(), main), (defs, definitions)];
        out.extend(files);
        out
    }
}
