//! A part of a library as a file of its own: the entries a colleague or a journal needs, the
//! symbols of a LaTeX paper.

use std::path::Path;

use decker_science::notations::{Clash, LatexTarget, NotationSource, Translated};
use decker_science::NotationSet;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::OpenLibrary;
use crate::kept_text::{self, Encoding};

/// What an export writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum ExportForm {
    /// A `.bib` file, without summaries and attached files, abbreviations written out.
    Bibtex,
    /// A `.bib` file with everything the person wrote.
    BibtexWhole,
    /// A notation file for decker.
    Notations,
    /// The definitions of a LaTeX preamble.
    LatexPreamble,
    /// The definitions of a Typst module.
    TypstModule,
    /// A nomenclature table, as a LaTeX table.
    LatexTable,
    /// A nomenclature table, as a Typst table.
    TypstTable,
}

/// The files entries are imported from, by their ending.
const IMPORTED: [&str; 4] = ["bib", "ris", "json", "txt"];

/// The text of a file dropped on a library, whatever its encoding: a window only has its path.
///
/// # Errors
///
/// A sentence when it is not a file of entries, or cannot be read.
pub fn read_references(path: &Path) -> Result<String, String> {
    let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !IMPORTED.contains(&ending.as_str()) {
        return Err(format!("Could not export to {}. Use a name that ends in .bib, .ris or .json.", path.display()));
    }
    kept_text::read(path).map(|(text, _)| text)
}

impl OpenLibrary {
    /// The text of an export of some entries, in the order of the file.
    ///
    /// # Errors
    ///
    /// A sentence when the form does not suit the library, or an entry cannot be written.
    pub fn exported(&self, names: &[String], form: ExportForm) -> Result<String, String> {
        match form {
            ExportForm::Bibtex | ExportForm::BibtexWhole => self.exported_entries(names, form),
            _ => self.exported_notations(names, form),
        }
    }

    /// Writes an export as a file.
    ///
    /// # Errors
    ///
    /// As [`OpenLibrary::exported`], and when the file cannot be written.
    pub fn export(&self, names: &[String], form: ExportForm, path: &Path) -> Result<(), String> {
        let full = crate::full_path(path);
        if full == self.path {
            return Err("The library has this name. Choose another name for the export.".to_string());
        }
        kept_text::write(path, &self.exported(names, form)?, Encoding::Utf8)
    }

    /// Entries as BibTeX. An entry that another one refers to (`crossref`) comes with it, after
    /// it, as BibTeX wants.
    fn exported_entries(&self, keys: &[String], form: ExportForm) -> Result<String, String> {
        let source = self.bibliography().ok_or("This library holds notations, not entries.")?;
        let mut wanted: Vec<String> = Vec::new();
        let mut parents: Vec<String> = Vec::new();
        for entry in source.entries().filter(|entry| keys.contains(&entry.key)) {
            wanted.push(entry.key.clone());
            let parent = ["crossref", "xdata"].iter().find_map(|field| entry.get(field)).map(str::trim);
            if let Some(parent) = parent.filter(|key| !keys.iter().any(|one| one == key)) {
                parents.push(parent.to_string());
            }
        }
        parents.dedup();
        wanted.extend(parents);
        let text = |key: &String| match form {
            ExportForm::BibtexWhole => source.entry_text(key).map(str::to_string),
            _ => source.public_text(key),
        };
        let texts: Vec<String> = wanted.iter().filter_map(text).collect();
        Ok(texts.iter().map(|text| format!("{}\n\n", text.trim().replace("\r\n", "\n"))).collect())
    }

    /// Notations in one of their forms.
    fn exported_notations(&self, names: &[String], form: ExportForm) -> Result<String, String> {
        let source = self.notation_source().ok_or("This library holds entries, not notations.")?;
        let whole = source.set().map_err(|error| error.to_string())?;
        let languages = format!("languages = {:?}\n", whole.languages);
        let mut part = NotationSource::parse(&languages);
        part.adopt(source, names, Clash::Keep, Clash::Keep).map_err(|error| error.to_string())?;
        if form == ExportForm::Notations {
            return Ok(part.text().to_string());
        }
        let set = part.set().map_err(|error| error.to_string())?;
        let language = set.default_language().to_string();
        Ok(match form {
            ExportForm::LatexPreamble => {
                set.to_latex(&language, LatexTarget::NomenclAcro, "", &|_| None).map_err(|error| error.to_string())?
            }
            ExportForm::TypstModule => set.to_typst(&language),
            ExportForm::LatexTable => latex_table(&set, &language),
            _ => typst_table(&set, &language),
        })
    }
}

/// The rows of a nomenclature, group by group, symbols before acronyms: the symbol in a format,
/// what it is, its unit. A symbol made of other notations needs their definitions.
fn rows(set: &NotationSet, language: &str, latex: bool) -> Vec<[String; 3]> {
    let said = |text: &Translated| {
        let found = text.resolve(language, language);
        found.map(|one| if latex { one.latex.clone() } else { one.typst.clone() }).unwrap_or_default()
    };
    let sections = set.list(true).into_iter().chain(set.list(false));
    let mut rows = Vec::new();
    for section in sections {
        let symbol = |one: &decker_science::notations::Notation| {
            [format!("${}$", said(&one.symbol)), said(&one.description), said(&one.units)]
        };
        rows.extend(section.notations.iter().map(symbol));
        rows.extend(section.acronyms.iter().map(|one| [said(&one.short), said(&one.long), String::new()]));
    }
    rows
}

/// A nomenclature as a LaTeX table, without a package.
fn latex_table(set: &NotationSet, language: &str) -> String {
    let row = |row: &[String; 3]| format!("  {} & {} & {} \\\\\n", row[0], row[1], row[2]);
    let rows: String = rows(set, language, true).iter().map(row).collect();
    format!("\\begin{{tabular}}{{lll}}\n{rows}\\end{{tabular}}\n")
}

/// A nomenclature as a Typst table.
fn typst_table(set: &NotationSet, language: &str) -> String {
    let row = |row: &[String; 3]| format!("  [{}], [{}], [{}],\n", row[0], row[1], row[2]);
    let rows: String = rows(set, language, false).iter().map(row).collect();
    format!("#table(\n  columns: 3,\n  stroke: none,\n{rows})\n")
}
