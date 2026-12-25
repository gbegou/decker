//! The files of a LaTeX source: `main.tex`, and one for each chapter the document keeps in a file.
//!
//! The source is written as one text, which is what is looked through for the packages and the letters it
//! needs. It is cut here, at the very end.

use decker_doc::{same_file_key, Document};

use super::{Written, MAIN_FILE};

/// The rank, among the chapters an export has in files, of the one the document keeps in `file`.
pub(super) fn rank_of(document: &Document, file: &str) -> Option<usize> {
    let files = document.chapter_files();
    let mut read = files.iter().filter(|chapter| !chapter.unread);
    read.position(|chapter| same_file_key(chapter.file) == same_file_key(file))
}

impl Written {
    /// The files of the source, the main one first. `only` is the rank of the chapter to print alone,
    /// among those that have a file.
    pub(super) fn in_files(&self, only: Option<usize>) -> Vec<(String, String)> {
        let command = if self.has_chapters { "include" } else { "input" };
        let mut main = String::new();
        let mut files = Vec::new();
        let mut copied = 0;
        for (name, text) in &self.chapters {
            main.push_str(&self.tex[copied..text.start]);
            main.push_str(&format!("\\{command}{{{name}}}\n\n"));
            copied = text.end;
            // The editors of LaTeX read this line, and make the PDF of the whole from the chapter.
            let up = "../".repeat(name.matches('/').count());
            let written = self.tex[text.clone()].trim_end();
            files.push((format!("{name}.tex"), format!("% !TeX root = {up}{MAIN_FILE}\n\n{written}\n")));
        }
        main.push_str(&self.tex[copied..]);
        if let Some((name, _)) = only.and_then(|rank| self.chapters.get(rank)).filter(|_| self.has_chapters) {
            let start = "\n\\begin{document}\n";
            let line = format!(
                "\n% Prints this chapter only. Remove the next line to print them all.\n\\includeonly{{{name}}}\n"
            );
            // The preamble may hold these words in what the person wrote: the last ones start the document.
            if let Some(place) = main.rfind(start) {
                main.insert_str(place, &line);
            }
        }
        files.insert(0, (MAIN_FILE.to_string(), main));
        files
    }
}
