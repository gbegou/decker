//! `decker notations`: the notations of a library or of a document, in a window, written for
//! another program, or read from a LaTeX preamble.
//!
//! ```text
//! $ decker notations                                   opens the notation library
//! $ decker notations paper.dkw --to latex              writes paper-notations.tex
//! $ decker notations paper.dkw --import macros.tex     adds the \newcommand of the preamble
//! ```
//!
//! What decker Library does with **Export…** and **Import from LaTeX…**, by the same code.

use std::path::{Path, PathBuf};

use decker_host::{completed_notations, notations_to_import};
use decker_science::notations::NOTATIONS_FILE;
use decker_science::NotationSet;
use decker_session::{ExportForm, LibraryKind, NotationChange, OpenLibrary, Settings};
use decker_words::told;

use crate::place::{self, Named};
use crate::report::counted;

/// The arguments of `decker notations`.
#[derive(clap::Args)]
pub struct Arguments {
    /// Notation file (`.toml`). To export or import, you can also give a document or presentation
    /// [default: your library]
    file: Option<PathBuf>,
    /// Export the notations in this format, without opening a window
    #[arg(long, value_enum, conflicts_with = "import")]
    to: Option<Form>,
    /// Output file for `--to` [default: next to the file]
    #[arg(short, long, requires = "to")]
    output: Option<PathBuf>,
    /// Group to export, with its subgroups. Repeat it for several [default: all]
    #[arg(long, requires = "to")]
    group: Vec<String>,
    /// Add the `\newcommand` and `\newacronym` lines from this LaTeX file to the notations
    #[arg(long)]
    import: Option<PathBuf>,
    /// With `--import`, replace notations that have the same names
    #[arg(long, requires = "import")]
    replace: bool,
}

/// What `decker notations --to` writes.
// `clap::ValueEnum` makes the names of the variants the words typed after `--to`.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum Form {
    /// LaTeX preamble: a command for each notation, and the lists for nomencl and acro
    Latex,
    /// Typst module: a definition for each notation
    Typst,
    /// Symbol table in LaTeX
    LatexTable,
    /// Symbol table in Typst
    TypstTable,
    /// decker notation file
    Decker,
}

impl Form {
    /// What decker Library calls it, and the ending of its file.
    fn of(self) -> (ExportForm, &'static str) {
        match self {
            Form::Latex => (ExportForm::LatexPreamble, "tex"),
            Form::Typst => (ExportForm::TypstModule, "typ"),
            Form::LatexTable => (ExportForm::LatexTable, "tex"),
            Form::TypstTable => (ExportForm::TypstTable, "typ"),
            Form::Decker => (ExportForm::Notations, "toml"),
        }
    }
}

/// Runs the command.
pub fn run(arguments: &Arguments, has_apps: bool) -> Result<(), String> {
    match (arguments.to, &arguments.import) {
        (Some(form), _) => export(arguments, form),
        (None, Some(preamble)) => import(&chosen(arguments)?, preamble, arguments.replace),
        (None, None) => crate::library::run(LibraryKind::Notations, arguments.file.as_deref(), has_apps),
    }
}

/// The file named, or else the person's library.
fn chosen(arguments: &Arguments) -> Result<PathBuf, String> {
    let library = || Settings::standard().library(LibraryKind::Notations);
    arguments.file.clone().or_else(library).ok_or_else(|| {
        "You have no notation library yet. Name a file, or run `decker notations` to choose a library.".to_string()
    })
}

/// Whether a path is a file of notations itself, not a document that has one.
fn is_notations(path: &Path) -> bool {
    path.extension().is_some_and(|end| end.eq_ignore_ascii_case("toml")) && !decker_session::is_presentation(path)
}

/// Writes the notations in another form.
fn export(arguments: &Arguments, form: Form) -> Result<(), String> {
    let path = chosen(arguments)?;
    let (form, ending) = form.of();
    let named = if is_notations(&path) { None } else { Some(Named::of(&path)?) };
    let (file, beside) = match &named {
        Some(named) => (named_folder(named).join(NOTATIONS_FILE), named.beside(&format!("-notations.{ending}"))?),
        None if form == ExportForm::Notations => (path.clone(), path.with_extension("copy.toml")),
        None => (path.clone(), path.with_extension(ending)),
    };
    if named.is_some() && !file.is_file() {
        return Err(format!("{} has no notations.", path.display()));
    }
    let library = OpenLibrary::open(&file, LibraryKind::Notations)?;
    let set = library.notation_source().and_then(|source| source.set().ok()).unwrap_or_default();
    let names = names_in(&set, &arguments.group)?;
    if arguments.output.is_none() && beside.exists() {
        // The name was not chosen by the person: what is there may be a preamble they wrote.
        return Err(format!("{} already exists. Choose another name with `-o`.", beside.display()));
    }
    let output = arguments.output.clone().unwrap_or(beside);
    library.export(&names, form, &output)?;
    println!("{} ({})", output.display(), counted(names.len(), "{count} notation", "{count} notations"));
    Ok(())
}

/// The folder of a document: `paper/document.md` names it as `paper` does.
fn named_folder(named: &Named) -> &Path {
    folder_of(named.folder())
}

/// The folder a path is, or is in.
fn folder_of(path: &Path) -> &Path {
    if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    }
}

/// The names of the notations and acronyms of some groups and their subgroups; of all of them when
/// no group is given.
fn names_in(set: &NotationSet, groups: &[String]) -> Result<Vec<String>, String> {
    if let Some(absent) = groups.iter().find(|key| !set.groups.iter().any(|group| group.key == **key)) {
        let known: Vec<&str> = set.groups.iter().map(|group| group.key.as_str()).collect();
        return Err(if known.is_empty() {
            format!("There is no group {absent}: the file has no groups.")
        } else {
            format!("There is no group {absent}. The groups are: {}.", known.join(", "))
        });
    }
    let within = |key: &str, group: &String| {
        key.strip_prefix(group.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    let wanted = |key: &str| groups.is_empty() || groups.iter().any(|group| within(key, group));
    let notations = set.notations.iter().map(|one| (&one.name, &one.group));
    let acronyms = set.acronyms.iter().map(|one| (&one.name, &one.group));
    Ok(notations.chain(acronyms).filter(|(_, group)| wanted(group)).map(|(name, _)| name.clone()).collect())
}

/// Adds the definitions of a LaTeX file to a file of notations, or to those of a document.
fn import(to: &Path, preamble: &Path, replace: bool) -> Result<(), String> {
    let (text, _) = decker_session::read_text(preamble)?;
    let added = if is_notations(to) {
        add(to, &text, replace)?
    } else {
        place::change(to, |path| {
            let folder = folder_of(path);
            if !decker_session::is_presentation(folder) && !folder.join(decker_session::DOCUMENT_FILE).is_file() {
                return Err(format!("There is no document or presentation in {}.", to.display()));
            }
            add(&folder.join(NOTATIONS_FILE), &text, replace)
        })?
    };
    println!("{} ({})", to.display(), counted(added, "{count} notation added", "{count} notations added"));
    Ok(())
}

/// Does the work of [`import`] on a file of notations, which is made when there is none; prints what is
/// left out and why. Gives how many were added or replaced.
fn add(file: &Path, text: &str, replace: bool) -> Result<usize, String> {
    let there = file.is_file().then(|| OpenLibrary::open(file, LibraryKind::Notations)).transpose()?;
    let set = there.as_ref().and_then(OpenLibrary::notation_source).and_then(|source| source.set().ok());
    let (items, left) = notations_to_import(text, set.as_ref(), replace);
    left.iter().for_each(|line| eprintln!("{}", told(&format!("warning: {line}"))));
    if items.is_empty() {
        return Ok(0);
    }
    let mut library = match there {
        Some(library) => library,
        None => {
            OpenLibrary::create(file, LibraryKind::Notations)?;
            OpenLibrary::open(file, LibraryKind::Notations)?
        }
    };
    let done = library.change_notations(completed_notations(NotationChange::Import { items })?)?;
    Ok(done.imported.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use decker_container::Kind;

    /// A preamble with a notation, an acronym and a macro that cannot be a notation.
    const PREAMBLE: &str = "\\newcommand{\\speed}{\\mathbf{u}}\n\\newacronym{dns}{DNS}{direct numerical simulation}\n\
         \\newcommand{\\pick}[2][x]{#1_#2}\n";

    /// The arguments about a file.
    fn about(file: &Path) -> Arguments {
        let file = Some(file.to_path_buf());
        Arguments { file, to: None, output: None, group: vec![], import: None, replace: false }
    }

    #[test]
    fn a_preamble_goes_into_a_document_and_comes_out_again() {
        let place = tempfile::tempdir().unwrap();
        let folder = place.path().join("paper");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("document.md"), "Words.\n").unwrap();
        let file = place.path().join("paper.dkw");
        decker_container::pack(&folder, &file, Kind::Document).unwrap();
        let preamble = place.path().join("macros.tex");
        std::fs::write(&preamble, PREAMBLE).unwrap();
        for to in [&file, &folder] {
            let without = run(&Arguments { to: Some(Form::Latex), ..about(to) }, false).unwrap_err();
            assert!(without.ends_with("has no notations."), "{without}");
            run(&Arguments { import: Some(preamble.clone()), ..about(to) }, false).unwrap();
            let output = place.path().join("paper-notations.tex");
            run(&Arguments { to: Some(Form::Latex), ..about(to) }, false).unwrap();
            let written = std::fs::read_to_string(&output).unwrap();
            assert!(written.contains(r"\newcommand{\speed}{\ensuremath{\mathbf{u}}}"), "{written}");
            assert!(written.contains("dns") && !written.contains("pick"), "{written}");
            let again = run(&Arguments { to: Some(Form::Latex), ..about(to) }, false).unwrap_err();
            assert!(again.contains("already exists"), "a name nobody chose replaces nothing");
            std::fs::remove_file(&output).unwrap();
        }
    }

    #[test]
    fn a_name_that_is_taken_is_replaced_only_when_asked() {
        let place = tempfile::tempdir().unwrap();
        let file = place.path().join("notations.toml");
        std::fs::write(&file, "[notations.speed]\nsymbol = 'c'\n").unwrap();
        assert_eq!(add(&file, PREAMBLE, false).unwrap(), 1);
        assert!(std::fs::read_to_string(&file).unwrap().contains("'c'"));
        assert_eq!(add(&file, PREAMBLE, true).unwrap(), 1);
        assert!(!std::fs::read_to_string(&file).unwrap().contains("'c'"));
        assert_eq!(add(&file, PREAMBLE, true).unwrap(), 0, "it has them all");
    }

    #[test]
    fn a_group_comes_with_its_subgroups() {
        let text = "[groups.waves]\ntitle = 'Waves'\n[groups.waves.linear]\ntitle = 'Linear'\n[groups.wavy]\n\
             title = 'Other'\n[notations.speed]\nsymbol = 'c'\ngroup = 'waves'\n[notations.depth]\nsymbol = 'h'\n\
             group = 'waves.linear'\n[notations.mass]\nsymbol = 'm'\ngroup = 'wavy'\n";
        let set = NotationSet::from_toml(text).unwrap();
        assert_eq!(names_in(&set, &["waves".to_string()]).unwrap(), ["speed", "depth"]);
        assert_eq!(names_in(&set, &[]).unwrap().len(), 3);
        let absent = names_in(&set, &["tank".to_string()]).unwrap_err();
        assert!(absent.contains("waves, waves.linear, wavy"), "{absent}");
    }
}
