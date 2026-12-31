//! The tools for what the text refers to: entries, labels, notations, layouts, pictures,
//! macros.
//!
//! `list_references` says by which names a text may refer to these things, so that an assistant
//! does not guess a label. `edit_references` changes the document's bibliography and notations, each
//! call as one step of undo with the assistant's name; entries of a presentation are only added,
//! the rest being done in the app. `add_picture` puts a picture in the folder of the document, which
//! an edit then names.
//!
//! These are the files of an open document. The person's own libraries are in `library/`, where
//! an assistant only proposes.

use std::path::Path;

use decker_doc::BlockKind;
use decker_host::{Call, OpenedKind, OpenedPlace, Reply};
use decker_science::bib::{BibEntry, BibSource, ImportReport, KeyRule};
use decker_session::{
    describe_block, BibChange, EntryEdit, EntryKind, NotationChange, Notations, OpenDocument, OpenPresentation,
    Spelled, Words,
};
use decker_slides::format;
use decker_text::markdown::surely_cited;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::edited::step_name;
use super::look::LINES;
use super::{Effect, Tool};
use crate::access;
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{refuse, Answer, Outcome, Stop};

/// The file the entries of a presentation without a bibliography go to.
const NEW_BIBLIOGRAPHY: &str = "references.bib";

/// The largest picture taken as text: far more than a drawing by hand needs.
const LONGEST_SVG: usize = 500_000;

/// What can be listed.
#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum What {
    /// The entries of the bibliography, with the key to cite each: `[@key]`.
    Entries,
    /// The labels a cross-reference can point to: `@label`.
    Labels,
    /// The notations and acronyms, with how each is written.
    Notations,
    /// The options of the layout of a document, with their values.
    Layout,
    /// The layouts a document can start from; the layouts and themes of a presentation, with
    /// their fields.
    Layouts,
    /// The pictures of the document's folder.
    Pictures,
    /// The macros `run_macro` can run.
    Macros,
}

/// The arguments of `list_references`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Listing {
    /// The path of the document or presentation.
    document: String,
    /// What to list.
    what: What,
    /// Only what has these words.
    #[serde(default)]
    containing: String,
}

/// The arguments of `edit_references`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Editing {
    /// The path of the document or presentation.
    document: String,
    /// The change.
    change: Change,
}

/// A change of the entries or the notations.
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    /// Adds entries to the bibliography. Those that are there already are skipped. Never invent
    /// an entry: use what the person gave or what you looked up.
    AddEntries {
        /// The entries, as BibTeX.
        bibtex: String,
    },
    /// Removes an entry from the bibliography. Documents only.
    RemoveEntry {
        /// The key of the entry, without `@`.
        key: String,
    },
    /// Adds a notation or an acronym, or changes the one of that name.
    SetNotation(Box<Notation>),
    /// Removes a notation or an acronym.
    RemoveNotation {
        /// The name formulas use, or the key of the acronym.
        name: String,
    },
}

/// A notation (a symbol with one name everywhere) or an acronym.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Notation {
    /// Its name: letters and digits. A formula uses the notation `Re` as `#Re`; a text uses
    /// the acronym `dns` as `@dns`.
    name: String,
    /// Notation: the symbol in Typst math, `bold(u)`.
    #[serde(default)]
    symbol: String,
    /// Notation: the same in LaTeX, for exports.
    #[serde(default)]
    latex: String,
    /// Notation: what it means, in the document's language.
    #[serde(default)]
    description: String,
    /// Notation: its units, as they are typed: `kg m^-3`.
    #[serde(default)]
    units: String,
    /// Acronym: the short form, `DNS`. An entry with a short form is an acronym.
    #[serde(default)]
    short: String,
    /// Acronym: the long form, `direct numerical simulation`.
    #[serde(default)]
    long: String,
}

/// The arguments of `add_picture`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Adding {
    /// The path of the document or presentation.
    document: String,
    /// The path of a picture on this computer (PNG, JPEG, GIF, WebP, SVG, PDF), copied into
    /// the document.
    #[serde(default)]
    path: Option<String>,
    /// Instead of a path: a drawing, as the text of an SVG file.
    #[serde(default)]
    svg: Option<String>,
    /// For `svg`: the name of the file, `cell.svg`.
    #[serde(default)]
    name: Option<String>,
}

/// The tools of this file.
pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "list_references",
            "List entries, labels, notations, layouts",
            Effect::Reads,
            "Lists what the text can use: bibliography entries to cite, labels for cross-references, notations, \
             layouts and their options, \
             pictures of the folder, macros.",
            list,
        ),
        Tool::new(
            "edit_references",
            "Edit bibliography or notations",
            Effect::Changes,
            "Adds entries to the bibliography from BibTeX, removes an entry, or sets a notation or an acronym. \
             Citing is done \
             with `edit_document`: `[@key]`.",
            edit,
        ),
        Tool::new(
            "add_picture",
            "Add picture",
            Effect::Changes,
            "Copies a picture into the document, or makes one from SVG text, and answers with the path to use: \
             `![Caption](figures/a.png)` in a document, `\"path\": \"figures/a.png\"` in a picture element of a slide.",
            add_picture,
        ),
    ]
}

/// Lists what was asked, cut to a length.
fn list(desk: &Desk, caller: &Caller, asked: Listing) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    let session = opened.session;
    let slides = opened.kind == OpenedKind::Presentation;
    let what = asked.what;
    let mut lines = match what {
        What::Macros => macros(desk, &opened)?,
        What::Pictures => pictures(desk, &opened)?,
        _ if slides => desk.read_presentation(session, move |open| of_presentation(open, what))??,
        _ => desk.read_document(session, move |open| of_document(open, what))??,
    };
    let wanted = asked.containing.to_lowercase();
    lines.retain(|line| line.to_lowercase().contains(&wanted));
    if lines.is_empty() {
        return Ok(Outcome::text("There is none."));
    }
    let all = lines.len();
    if all > LINES {
        lines.truncate(LINES);
        lines.push(format!("… {all} in all: say what they contain to see fewer."));
    }
    Ok(Outcome::text(lines.join("\n")))
}

/// The entries of the bibliography files, a line each.
fn entries(companions: &decker_session::Companions) -> Vec<String> {
    let entries = companions.bibliography.iter().flat_map(|one| one.file.entries());
    let line = |entry: &BibEntry| {
        let field = |name: &str| {
            let field = entry.fields.iter().find(|field| field.name == name);
            field.map(|field| super::words::start_of(&field.value)).unwrap_or_default()
        };
        format!("@{} — {}, {} {}", entry.key, field("author"), field("title"), field("year"))
    };
    entries.map(line).collect()
}

/// What a document has of a kind.
fn of_document(open: &OpenDocument, what: What) -> Result<Vec<String>, String> {
    let document = open.document();
    Ok(match what {
        What::Entries => entries(open.companions()),
        What::Labels => {
            let mut lines = Vec::new();
            for block in document.blocks() {
                if let Some(label) = &block.attrs.label {
                    lines.push(format!("@{label} — [{}] {}", block.id.0, describe_block(block)));
                }
                if let BlockKind::Figure(figure) = &block.kind {
                    let panels = figure.pictures.iter().filter_map(|picture| picture.label.as_ref());
                    lines.extend(panels.map(|label| format!("@{label} — a panel of [{}]", block.id.0)));
                }
            }
            lines
        }
        What::Notations => {
            let found = decker_session::notations(document, open.companions().notations.as_ref(), None);
            found.rows.iter().map(|row| notation_line(&row.entry)).collect()
        }
        What::Layout => {
            let layout = serde_json::to_value(&document.layout).map_err(|error| error.to_string())?;
            let fields = layout.as_object().cloned().unwrap_or_default();
            fields.into_iter().map(|(name, value)| format!("{name}: {value}")).collect()
        }
        What::Layouts => decker_layout::offered().map(|base| format!("\"{}\"", base.base)).collect(),
        What::Pictures | What::Macros => Vec::new(),
    })
}

/// A notation or an acronym in a line.
pub(super) fn notation_line(entry: &EntryEdit) -> String {
    let first = |words: &[Words]| words.first().map(|one| one.text.clone()).unwrap_or_default();
    match entry.kind {
        EntryKind::Notation => {
            let symbol = entry.symbol.first().map(|one| one.typst.clone()).unwrap_or_default();
            format!("#{} — {symbol} — {} {}", entry.name, first(&entry.description), first(&entry.units))
        }
        _ => format!("@{} — {} — {}", entry.name, first(&entry.short), first(&entry.long)),
    }
}

/// What a presentation has of a kind.
fn of_presentation(open: &OpenPresentation, what: What) -> Result<Vec<String>, String> {
    let presentation = open.presentation();
    match what {
        What::Entries => Ok(entries(open.companions())),
        What::Notations => {
            let found = decker_session::notations_of_slides(presentation, open.companions().notations.as_ref(), None);
            Ok(found.rows.iter().map(|row| notation_line(&row.entry)).collect())
        }
        What::Layouts | What::Layout => {
            let layouts = presentation.layouts().iter().map(|layout| layout.name.as_str());
            let names = layouts.chain(presentation.themes().iter().map(|theme| theme.name.as_str()));
            Ok(names
                .filter_map(|name| Some(format!("\"{name}\": {}", format::design_fields(presentation, name)?)))
                .collect())
        }
        What::Labels => Err("The slides of a presentation have no labels.".to_string()),
        What::Pictures | What::Macros => Ok(Vec::new()),
    }
}

/// The folder of an open document or presentation.
pub(super) fn folder_of(desk: &Desk, opened: &OpenedPlace) -> Result<std::path::PathBuf, Stop> {
    if opened.kind == OpenedKind::Presentation {
        desk.read_presentation(opened.session, |open| open.folder().path().to_path_buf())
    } else {
        desk.read_document(opened.session, |open| open.folder().path().to_path_buf())
    }
}

/// The pictures in the folder of a document, by the paths the document writes.
fn pictures(desk: &Desk, opened: &OpenedPlace) -> Result<Vec<String>, Stop> {
    let folder = folder_of(desk, opened)?;
    let mut lines = Vec::new();
    pictures_in(&folder, "", 3, &mut lines);
    lines.sort();
    Ok(lines)
}

/// Adds the pictures of a folder and of those in it.
fn pictures_in(folder: &Path, inside: &str, depth: usize, lines: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else { continue };
        if name.starts_with('.') {
            continue;
        }
        if kind.is_dir() && depth > 0 {
            pictures_in(&entry.path(), &format!("{inside}{name}/"), depth - 1, lines);
        } else if kind.is_file() && is_picture(&name) {
            lines.push(format!("{inside}{name}"));
        }
    }
}

/// Whether a file is a picture, by its name.
fn is_picture(name: &str) -> bool {
    let end = Path::new(name).extension().map(|end| end.to_string_lossy().to_lowercase()).unwrap_or_default();
    ["png", "jpg", "jpeg", "gif", "webp", "svg", "pdf"].contains(&end.as_str())
}

/// The macros of the person and of the document.
fn macros(desk: &Desk, opened: &OpenedPlace) -> Result<Vec<String>, Stop> {
    let Reply::MacroList(list) = desk.call(Call::MacroList { session: opened.session })? else { return Ok(Vec::new()) };
    let line = |entry: &decker_host::MacroEntry| {
        format!("{} — {}. {}", entry.file, entry.name, super::words::start_of(&entry.description))
    };
    Ok(list.macros.iter().map(line).collect())
}

/// Changes the entries or the notations.
fn edit(desk: &Desk, caller: &Caller, asked: Editing) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    if caller.propose {
        return Err(refuse(
            "This server only proposes changes (`--propose`), and bibliography entries and notations cannot be \
             proposed: tell the \
             person what to add.",
        ));
    }
    let step = |what: &str| step_name(caller, what);
    match asked.change {
        Change::AddEntries { bibtex } => {
            let step = step("add entries");
            let report = if opened.kind == OpenedKind::Presentation {
                let author = caller.name.clone();
                let rule = desk.host().library_settings().key_rule();
                desk.change_presentation(opened.session, move |open| {
                    import_for_slides(open, &bibtex, &rule, (&step, &author))
                })?
            } else {
                let change = BibChange::Import { text: bibtex };
                desk.change_document(opened.session, move |open| {
                    let done = open.change_bibliography(None, change).map_err(|error| error.to_string())?;
                    open.name_last_step(&step);
                    Ok((done.import, Some(done.done)))
                })?
            };
            Ok(Outcome::text(imported(report.as_ref())?))
        }
        Change::RemoveEntry { .. } if opened.kind == OpenedKind::Presentation => {
            Err(refuse("Entries of a presentation are removed in the app, not here."))
        }
        Change::RemoveEntry { key } => {
            let step = step("remove an entry");
            desk.change_document(opened.session, move |open| {
                let change = BibChange::Remove { key };
                let done = open.change_bibliography(None, change).map_err(|error| error.to_string())?;
                open.name_last_step(&step);
                Ok(((), Some(done.done)))
            })?;
            Ok(Outcome::text("Removed. `check` says whether it is still cited."))
        }
        Change::SetNotation(notation) => {
            let name = notation.name.clone();
            change_notations(desk, &opened, step("change a notation"), move |known, language| {
                put(known, language, *notation)
            })?;
            Ok(Outcome::text(format!("The entry `{name}` is set.")))
        }
        Change::RemoveNotation { name } => {
            change_notations(desk, &opened, step("remove a notation"), move |_, _| NotationChange::Remove { name })?;
            Ok(Outcome::text("Removed. `check` says whether it is still used."))
        }
    }
}

/// Makes a change of the notations of a document or a presentation, as one step. The change is made from
/// the notations it has and its language.
fn change_notations(
    desk: &Desk,
    opened: &OpenedPlace,
    step: String,
    change: impl FnOnce(Notations, &str) -> NotationChange + Send + 'static,
) -> Result<(), Stop> {
    if opened.kind == OpenedKind::Presentation {
        return desk.change_presentation(opened.session, move |open| {
            let presentation = open.presentation();
            let set = open.companions().notations.as_ref();
            let known = decker_session::notations_of_slides(presentation, set, None);
            let change = decker_host::completed_notations(change(known, &presentation.meta.language))?;
            open.change_notations(change).map_err(|error| error.to_string())?;
            open.name_last_step(&step);
            Ok(((), true))
        });
    }
    desk.change_document(opened.session, move |open| {
        let known = decker_session::notations(open.document(), open.companions().notations.as_ref(), None);
        let change = decker_host::completed_notations(change(known, &open.document().meta.language))?;
        let done = open.change_notations(change).map_err(|error| error.to_string())?;
        open.name_last_step(&step);
        Ok(((), Some(done.done)))
    })
}

/// The change that sets a notation, over the entry of that name if there is one: what is
/// not given stays.
fn put(known: Notations, language: &str, given: Notation) -> NotationChange {
    let old = known.rows.into_iter().map(|row| row.entry).find(|entry| entry.name == given.name);
    let language = known.languages.first().cloned().unwrap_or_else(|| language.to_string());
    // What is written in the other languages stays.
    let words = |new: &str, mut old: Vec<Words>| {
        match old.iter_mut().find(|one| one.language == language) {
            _ if new.is_empty() => {}
            Some(one) => one.text = new.to_string(),
            None => old.push(Words::new(&language, new)),
        }
        old
    };
    let kind = if given.short.is_empty() { EntryKind::Notation } else { EntryKind::Acronym };
    let base = old.clone().unwrap_or_else(|| EntryEdit {
        kind,
        name: given.name.clone(),
        group: String::new(),
        style: String::new(),
        sort: String::new(),
        keywords: Vec::new(),
        arguments: 0,
        symbol: Vec::new(),
        description: Vec::new(),
        units: Vec::new(),
        short: Vec::new(),
        long: Vec::new(),
    });
    let (mut symbol, mut arguments) = (base.symbol, base.arguments);
    if !given.symbol.is_empty() {
        // As many arguments as the symbol names: `lr(|| #1 ||)` takes one.
        arguments = (1..=9).rev().find(|rank| given.symbol.contains(&format!("#{rank}"))).unwrap_or(0);
        symbol.retain(|one| one.language != language);
        // First, as the one the other languages fall back on.
        symbol.insert(0, Spelled { language: language.clone(), latex: given.latex, typst: given.symbol });
    }
    let entry = EntryEdit {
        symbol,
        arguments,
        description: words(&given.description, base.description),
        units: words(&given.units, base.units),
        short: words(&given.short, base.short),
        long: words(&given.long, base.long),
        ..base
    };
    NotationChange::Put { old: old.map(|old| old.name), entry: Box::new(entry), was: None }
}

/// Adds entries to the bibliography of a presentation: the file beside it, then its name in the
/// title block when it is new there.
fn import_for_slides(
    open: &mut OpenPresentation,
    bibtex: &str,
    rule: &KeyRule,
    (step, author): (&str, &str),
) -> Result<(Option<ImportReport>, bool), String> {
    let mut meta = open.presentation().meta.clone();
    let named = meta.bibliography.iter().find(|name| name.ends_with(".bib")).cloned();
    let name = named.clone().unwrap_or_else(|| NEW_BIBLIOGRAPHY.to_string());
    let before = open.folder().read_beside(&name).map_err(|error| error.to_string())?;
    let mut file = BibSource::parse(before.as_deref().unwrap_or_default());
    let report = file.import(bibtex, rule).map_err(|error| error.to_string())?;
    if !report.added.is_empty() {
        open.folder().write_beside(&name, Some(&file.text())).map_err(|error| error.to_string())?;
    }
    if named.is_none() {
        meta.bibliography.push(name);
        let mut draft = decker_slides::edit::Draft::of(open.presentation());
        let operation = decker_slides::Operation::SetMetadata { meta: Box::new(meta) };
        draft.apply(operation).map_err(|error| error.to_string())?;
        open.take_draft(step, draft, author, false).map_err(|error| error.to_string())?;
    }
    open.look_outside();
    Ok((Some(report), true))
}

/// What an import did, in words.
fn imported(report: Option<&ImportReport>) -> Result<String, Stop> {
    let Some(report) = report else { return Ok("Added.".to_string()) };
    let mut lines = Vec::new();
    if !report.added.is_empty() {
        let keys: Vec<String> = report.added.iter().map(|key| surely_cited(format!("[@{key}]"), key)).collect();
        lines.push(format!("Added: cite with {}.", keys.join(", ")));
    }
    for (had, has) in &report.renamed {
        lines.push(format!("The key {had} was taken: the entry has the key {has}."));
    }
    if !report.duplicates.is_empty() {
        lines.push(format!("{} of the entries were there already and are left as they were.", report.duplicates.len()));
    }
    if lines.is_empty() {
        return Err(refuse("There is no entry in this text: it must be BibTeX, `@article{key, title = {…}, …}`."));
    }
    Ok(lines.join("\n"))
}

/// Copies a picture into a document, or writes one from its text.
fn add_picture(desk: &Desk, caller: &Caller, asked: Adding) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    let session = opened.session;
    let call = match (asked.path, asked.svg) {
        (Some(path), None) => {
            if !is_picture(&path) {
                return Err(refuse("This is not a picture: PNG, JPEG, GIF, WebP, SVG and PDF files are."));
            }
            let path = access::resolve(caller, &path)?;
            access::permit(caller, &path, "read the picture")?;
            Call::AddPicture { session, path: path.display().to_string() }
        }
        (None, Some(svg)) => {
            if svg.len() > LONGEST_SVG || !svg.contains("<svg") {
                return Err(refuse("`svg` must be the text of an SVG file, half a megabyte at most."));
            }
            use base64::Engine as _;
            let data = base64::engine::general_purpose::STANDARD.encode(svg);
            let name = asked.name.unwrap_or_else(|| "drawing.svg".to_string());
            let name = if name.to_lowercase().ends_with(".svg") { name } else { format!("{name}.svg") };
            Call::AddPictureData { session, name, data }
        }
        _ => return Err(refuse("Give a `path` or an `svg`, one of the two.")),
    };
    match desk.call(call)? {
        Reply::Path(path) => Ok(Outcome::data(&json!({ "path": path }))),
        _ => Err(refuse("The picture could not be added.")),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_notation_of_a_presentation_is_set_listed_and_removed() {
        let place = tempfile::tempdir().expect("a folder");
        let talk = "format = 1\ntitle = \"Tides\"\n\n[[slides]]\n\n[[slides.elements]]\ntype = \"formula\"\n\
                    rect = [60.0, 60.0, 300.0, 60.0]\nsource = \"celerity = 3\"\n";
        std::fs::write(place.path().join("presentation.toml"), talk).expect("written");
        let host = decker_host::Host::new(|_| {});
        host.set_macro_settings(decker_session::Settings::at(Some(place.path().join("settings"))));
        let desk = Desk::alone(host.with_area(decker_host::Area::at(&place.path().join("open"))));
        let root = decker_session::existing_path(place.path()).expect("a folder");
        let caller = Caller { name: "Helper".into(), roots: vec![root], ..Caller::default() };
        let run = |name: &str, more: serde_json::Value| {
            let mut asked = json!({ "document": "presentation.toml" });
            asked.as_object_mut().expect("fields").extend(more.as_object().expect("fields").clone());
            let tool = super::super::all().into_iter().find(|tool| tool.name == name).expect("a tool");
            tool.run(&desk, &caller, asked).map(|outcome| format!("{outcome:?}"))
        };
        let set = json!({ "op": "set_notation", "name": "celerity", "symbol": "c", "description": "Wave speed" });
        run("edit_references", json!({ "change": set })).expect("set");
        let listed = run("list_references", json!({ "what": "notations" })).expect("listed");
        assert!(listed.contains("celerity") && listed.contains("Wave speed"), "{listed}");
        run("undo", json!({})).expect("undone");
        assert!(!run("list_references", json!({ "what": "notations" })).expect("listed").contains("celerity"));
    }
}
