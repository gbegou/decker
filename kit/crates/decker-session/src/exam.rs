//! What a new exam starts with: one question with its values, its space and its solution, and the four copies a teacher
//! prints of it (the questions, the answer booklet, the paper with its answer spaces, the answer key).

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::Metadata;
use decker_layout::{Layout, Starting};
use decker_science::values::VALUES_FILE;
use decker_text::Text;

use crate::folder::{Folder, FolderError};

/// The exam in American English, and in any language that has none of its own.
const ENGLISH: &str = include_str!("../exam/en.md");
/// The exam in French.
const FRENCH: &str = include_str!("../exam/fr.md");
/// Its values.
const VALUES: &str = include_str!("../exam/values.toml");

/// Makes a new document that is an exam, in a folder, as [`Folder::create_with`] makes one.
///
/// # Errors
///
/// The same as [`Folder::create`].
pub fn create_exam(path: &Path, title: &str, starting: &Starting) -> Result<Folder, FolderError> {
    // It says when there is a document already, and gives the layout for the paper of the country.
    let folder = Folder::create_with(path, title, starting)?;
    let plain = folder.read(&BTreeSet::new())?;
    let text = if starting.language.starts_with("fr") { FRENCH } else { ENGLISH };
    let mut exam = folder.parse(text, &BTreeSet::new())?;
    let words = [plain.meta.title, exam.meta.title].map(Text::into_inlines).concat();
    exam.meta = Metadata { title: Text::from_inlines(words), editions: exam.meta.editions, ..plain.meta };
    exam.layout = Layout { running: exam.layout.running, ..plain.layout };
    folder.write_beside(VALUES_FILE, Some(VALUES))?;
    folder.save(&exam)?;
    Ok(folder)
}
