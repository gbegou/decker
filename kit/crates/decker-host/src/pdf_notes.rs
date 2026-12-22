//! The speaker's notes of a PDF presented with decker Talk: a Markdown file beside it,
//! `talk.notes.md` for `talk.pdf`, one section a page, headed by the page's number.
//!
//! ```markdown
//! # 1
//! Welcome, say who we are.
//!
//! # 3
//! Skip the details of the proof if short on time.
//! ```
//!
//! A PDF carries no notes of its own; the old decker's viewer read and wrote this file, and so
//! does Talk: the person can write the notes of a Beamer or PowerPoint talk once and find them
//! at every rehearsal. A page with no section has no note.

use std::path::{Path, PathBuf};

/// The file of notes of a PDF: beside it, its name with `.notes.md` in place of `.pdf`.
pub(crate) fn file_of(pdf: &Path) -> PathBuf {
    let stem = pdf.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    pdf.with_file_name(format!("{stem}.notes.md"))
}

/// The number of a heading line (`# 12`), if the line is one.
fn heading(line: &str) -> Option<usize> {
    let rest = line.trim().strip_prefix('#')?;
    // `## 3` is a heading of a lower level inside a note, not a page.
    if rest.starts_with('#') {
        return None;
    }
    rest.trim().parse().ok()
}

/// Reads the notes of a PDF of `pages` pages from the text of its file: one for each page,
/// `None` where there is none. A section of a page the PDF does not have is left out, and
/// what comes before the first heading too.
pub(crate) fn read(text: &str, pages: usize) -> Vec<Option<String>> {
    let mut notes: Vec<Option<String>> = vec![None; pages];
    let mut page: Option<usize> = None;
    let mut lines: Vec<&str> = Vec::new();
    let mut keep = |page: Option<usize>, lines: &mut Vec<&str>| {
        let note = lines.join("\n").trim().to_string();
        lines.clear();
        if let Some(slot) = page.and_then(|page| page.checked_sub(1)).and_then(|index| notes.get_mut(index)) {
            if !note.is_empty() {
                *slot = Some(note);
            }
        }
    };
    for line in text.lines() {
        match heading(line) {
            Some(number) => {
                keep(page, &mut lines);
                page = Some(number);
            }
            None => lines.push(line),
        }
    }
    keep(page, &mut lines);
    notes
}

/// Writes the notes of a PDF as the text of its file: a section for each page that has one.
pub(crate) fn write(notes: &[Option<String>]) -> String {
    let sections: Vec<String> = notes
        .iter()
        .enumerate()
        .filter_map(|(index, note)| note.as_ref().map(|note| format!("# {}\n\n{}\n", index + 1, note.trim())))
        .collect();
    sections.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_read_by_page() {
        let text = "Before\n# 1\nWelcome.\n\n# 3\nSkip the proof.\n## Detail\nStill page 3.\n# 9\nNo such page.\n";
        let notes = read(text, 4);
        assert_eq!(notes[0].as_deref(), Some("Welcome."));
        assert_eq!(notes[1], None);
        assert_eq!(notes[2].as_deref(), Some("Skip the proof.\n## Detail\nStill page 3."));
        assert_eq!(notes[3], None);
    }

    #[test]
    fn notes_written_read_back_the_same() {
        let notes = vec![Some("One.".to_string()), None, Some("Three\nlines".to_string())];
        assert_eq!(read(&write(&notes), 3), notes);
    }

    #[test]
    fn the_file_is_beside_the_pdf() {
        assert_eq!(file_of(Path::new("/talks/tides.pdf")), PathBuf::from("/talks/tides.notes.md"));
    }
}
