//! Finding the macros of a person and of a document, reading their names from the scripts,
//! and writing a new one.
//!
//! A macro is a Python file in one of two folders (`docs/dev/python.md`, section 7): the
//! person's own `macros/` folder in decker's settings folder, and the `macros/` folder of the
//! document. Its name and its description are written in the script itself, so that the file
//! is all there is to share: the first line of its docstring (or, with no docstring, of the
//! comment that heads the file) is the name, the rest is the description. Nothing is run to
//! find them: the list is made without Python.

use std::path::{Path, PathBuf};

use super::types::{MacroEntry, MacroExample, MacroScope};
use crate::extensions::{is_outdated, Extension};

/// The name of the folder of macros, in a document and in the settings folder.
pub(crate) const FOLDER: &str = "macros";

/// What an example is made of: its id, its text. They are the files of
/// `kit/python/examples/macros`, built into the program so that nothing is installed.
const EXAMPLES: &[(&str, &str)] = &[
    ("regenerate-figures", include_str!("../../../../python/examples/macros/regenerate_figures.py")),
    ("check-numbers", include_str!("../../../../python/examples/macros/check_numbers.py")),
    ("slide-per-picture", include_str!("../../../../python/examples/macros/slide_per_picture.py")),
];

/// What a macro says about itself at the top of its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heading {
    /// The first line: what a menu shows.
    pub name: String,
    /// The rest, as the person wrote it.
    pub description: String,
}

/// Reads the name and the description from the head of a script: its docstring, or else the
/// comment lines it starts with (after a `#!` line). A script with neither is named after
/// its file.
pub(crate) fn heading_of(source: &str, file: &str) -> Heading {
    let head = docstring(source).or_else(|| comment_head(source)).unwrap_or_default();
    let mut lines = head.trim().lines();
    let first = lines.next().unwrap_or("").trim().trim_end_matches('.').to_string();
    let rest: Vec<&str> = lines.collect();
    let description = rest.join("\n").trim().to_string();
    let name = if first.is_empty() { from_file_name(file) } else { first };
    Heading { name, description }
}

/// The name a file suggests: `check_numbers.py` is "Check numbers".
fn from_file_name(file: &str) -> String {
    let stem = file.strip_suffix(".py").unwrap_or(file).replace(['_', '-'], " ");
    let mut letters = stem.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or(stem)
}

/// The text of the docstring the script starts with, when it starts with one.
fn docstring(source: &str) -> Option<String> {
    let body = skip_preamble(source);
    // A prefix such as `r` is allowed before the quotes.
    let body = body.strip_prefix(['r', 'R', 'u', 'U']).unwrap_or(body);
    let quote = ["\"\"\"", "'''"].into_iter().find(|quote| body.starts_with(quote))?;
    let inside = &body[quote.len()..];
    let end = inside.find(quote)?;
    Some(inside[..end].lines().map(str::trim).collect::<Vec<_>>().join("\n"))
}

/// The source without its first lines that say nothing: blank lines, `#!` and encoding lines.
fn skip_preamble(source: &str) -> &str {
    let mut rest = source.trim_start_matches('\u{feff}');
    loop {
        let line_end = rest.find('\n').map_or(rest.len(), |end| end + 1);
        let line = rest[..line_end].trim();
        if line.is_empty() || line.starts_with("#!") || (line.starts_with('#') && line.contains("coding")) {
            if line_end == rest.len() {
                return "";
            }
            rest = &rest[line_end..];
        } else {
            return rest;
        }
    }
}

/// The comment lines a script starts with, without their `#`; `None` when it starts with code.
fn comment_head(source: &str) -> Option<String> {
    let lines: Vec<String> = skip_preamble(source)
        .lines()
        .take_while(|line| line.trim_start().starts_with('#'))
        .map(|line| line.trim_start().trim_start_matches('#').trim().to_string())
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The text of a file, when it can be read.
pub(crate) fn read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// A macro as the list has it, from its file.
pub(crate) fn entry_of(path: &Path, scope: MacroScope, trusted: bool) -> Option<MacroEntry> {
    let file = path.file_name()?.to_str()?.to_string();
    let Heading { name, description } = heading_of(&read_text(path).unwrap_or_default(), &file);
    let path = path.to_string_lossy().into_owned();
    Some(MacroEntry { path, file, name, description, scope, trusted, is_outdated: false, ..MacroEntry::default() })
}

/// The macros in a folder, by name: the `.py` files in it, but not those whose name starts
/// with `_` or `.` (helpers a macro imports). Those that are copies from one of the `extensions` are looked at for a
/// newer version.
fn in_folder(folder: &Path, scope: MacroScope, trusted: bool, extensions: &[Extension]) -> Vec<MacroEntry> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut found: Vec<MacroEntry> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let file = path.file_name()?.to_str()?.to_string();
            if !path.is_file() || !file.ends_with(".py") || file.starts_with(['_', '.']) {
                return None;
            }
            let entry = entry_of(&path, scope, trusted)?;
            let is_outdated = read_text(&path).is_some_and(|source| is_outdated(&source, extensions));
            Some(MacroEntry { is_outdated, ..entry })
        })
        .collect();
    found.sort_by_key(|entry| entry.name.to_lowercase());
    found
}

/// Every macro the person can run on a document: its own first, then theirs.
/// `agreed` says whether they agreed to run the macros that come with that document.
pub(crate) fn all(person: Option<&Path>, document: &Path, agreed: bool, extensions: &[Extension]) -> Vec<MacroEntry> {
    let mut found = in_folder(&document.join(FOLDER), MacroScope::Document, agreed, &[]);
    if let Some(person) = person {
        found.extend(in_folder(person, MacroScope::Person, true, extensions));
    }
    found
}

/// The macros the program can copy as a starting point.
pub(crate) fn examples() -> Vec<MacroExample> {
    EXAMPLES
        .iter()
        .map(|(id, source)| {
            let Heading { name, description } = heading_of(source, id);
            MacroExample { id: (*id).to_string(), name, description }
        })
        .collect()
}

/// The file name a title makes: lower case, words joined by `_`, `.py` at the end. A title
/// with no letter or digit is refused.
fn file_name_of(title: &str) -> Option<String> {
    let words: Vec<String> =
        title.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect();
    (!words.is_empty()).then(|| format!("{}.py", words.join("_")))
}

/// The text of a new macro: a commented starter for a document or for a presentation, or
/// an example, with the title put where the name is.
fn starter(title: &str, presentation: bool, from: Option<&str>) -> Result<String, String> {
    if let Some(id) = from {
        let (_, source) = EXAMPLES
            .iter()
            .find(|(known, _)| *known == id)
            .ok_or_else(|| format!("There is no example macro named {id}."))?;
        // It is the person's own now, under the name they gave it.
        return Ok(source.replacen(&heading_of(source, id).name, title, 1));
    }
    let (variable, body) = if presentation { ("pres", PRESENTATION_BODY) } else { ("doc", DOCUMENT_BODY) };
    Ok(format!(
        "\"\"\"{title}\n\n\
         One or two sentences about what this macro does: they are shown in the Macros panel.\n\
         The first line above is its name in the Macros menu.\n\"\"\"\n\n\
         import decker_kit as decker\n\n\
         # The {kind} that is open in the window, as it is now (what is selected is {variable}.selection).\n\
         {variable} = decker.current()\n\n\
         # Everything the macro does is one step of Undo. If it raises an error, or if you press\n\
         # Stop, the {kind} is put back as it was. To stop on purpose and say why:\n\
         #     raise decker.Abort(\"Select a table first.\")\n\
         {body}",
        kind = if presentation { "presentation" } else { "document" },
    ))
}

/// The lines of a new macro for a document, after the lines every macro has.
const DOCUMENT_BODY: &str = "\
for heading in doc.headings():
    print(heading.text)          # what print shows appears in the Macros panel

# Changing the document: each of these is a command like the ones you give with the keyboard.
# doc.append_markdown(\"## A new section\\n\\nSome words.\")
# doc.replace_all(\"data is\", \"data are\")
";

/// The lines of a new macro for a presentation, after the lines every macro has.
const PRESENTATION_BODY: &str = "\
for slide in pres.slides:
    print(slide.title)           # what print shows appears in the Macros panel

# Changing the presentation: each of these is a command like the ones you give with the mouse.
# slide = pres.add_slide(layout=\"Title and content\")
# slide.placeholder(\"title\").text = \"A new slide\"
";

/// Makes a new macro in the folder of a scope and gives the path of its file. `from` names
/// an example to start from; without it the macro is a short commented starter.
///
/// # Errors
///
/// A sentence for the person when the title has no letters, a macro of that name exists, the
/// example is not known or the file cannot be written.
pub(crate) fn make_new(folder: &Path, title: &str, presentation: bool, from: Option<&str>) -> Result<PathBuf, String> {
    let file = file_name_of(title).ok_or("Enter a name with at least one letter.")?;
    let path = folder.join(&file);
    if path.exists() {
        return Err(format!("{} already exists. Choose another name.", path.display()));
    }
    let text = starter(title.trim(), presentation, from)?;
    std::fs::create_dir_all(folder).map_err(|error| decker_disk::not_saved(folder, &error))?;
    std::fs::write(&path, text).map_err(|error| decker_disk::not_saved(&path, &error))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_and_the_description_come_from_the_docstring_or_the_head_comment() {
        let from_docstring = heading_of(
            "#!/usr/bin/env python\n\"\"\"Check the numbers.\n\n  Compares them.\n\"\"\"\nimport decker_kit as decker\n",
            "a.py",
        );
        assert_eq!(from_docstring, Heading { name: "Check the numbers".into(), description: "Compares them.".into() });
        let from_comment =
            heading_of("# Tidy the tables\n# Aligns every column.\nimport decker_kit as decker\n", "tidy.py");
        assert_eq!(
            from_comment,
            Heading { name: "Tidy the tables".into(), description: "Aligns every column.".into() }
        );
        let nothing = heading_of("import decker_kit as decker\n", "check_numbers.py");
        assert_eq!(nothing, Heading { name: "Check numbers".into(), description: String::new() });
    }

    #[test]
    fn an_example_copied_takes_the_name_given() {
        for (id, source) in EXAMPLES {
            let copy = starter("Word counts", false, Some(id)).expect("an example");
            assert_eq!(heading_of(&copy, "word_counts.py").name, "Word counts", "{id}");
            assert_eq!(heading_of(&copy, "").description, heading_of(source, "").description);
        }
    }

    #[test]
    fn macros_are_listed_by_name_with_the_documents_first_and_helpers_left_out() {
        let document = tempfile::tempdir().expect("a folder");
        let person = tempfile::tempdir().expect("a folder");
        let own = document.path().join(FOLDER);
        std::fs::create_dir(&own).expect("a folder");
        std::fs::write(own.join("b.py"), "\"\"\"Second\"\"\"\n").expect("a file");
        std::fs::write(own.join("a.py"), "\"\"\"First\"\"\"\n").expect("a file");
        std::fs::write(own.join("_helper.py"), "x = 1\n").expect("a file");
        std::fs::write(own.join("notes.txt"), "not a macro").expect("a file");
        std::fs::write(person.path().join("mine.py"), "# Mine\n").expect("a file");
        let found = all(Some(person.path()), document.path(), false, &[]);
        let names: Vec<(&str, MacroScope, bool)> =
            found.iter().map(|entry| (entry.name.as_str(), entry.scope, entry.trusted)).collect();
        assert_eq!(
            names,
            [
                ("First", MacroScope::Document, false),
                ("Second", MacroScope::Document, false),
                ("Mine", MacroScope::Person, true)
            ]
        );
    }

    #[test]
    fn a_new_macro_is_written_once_and_the_examples_all_have_names() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = make_new(folder.path(), "Tidy the tables!", false, None).expect("made");
        assert_eq!(path.file_name().and_then(|name| name.to_str()), Some("tidy_the_tables.py"));
        let text = std::fs::read_to_string(&path).expect("read");
        assert_eq!(heading_of(&text, "x.py").name, "Tidy the tables!");
        assert!(text.contains("decker.current()"));
        assert!(make_new(folder.path(), "tidy the tables", false, None).is_err());
        assert!(make_new(folder.path(), "!!!", false, None).is_err());
        assert!(make_new(folder.path(), "x", false, Some("no-such")).is_err());
        let list = examples();
        assert_eq!(list.len(), EXAMPLES.len());
        assert!(list.iter().all(|example| !example.name.is_empty() && !example.description.is_empty()), "{list:?}");
    }
}
