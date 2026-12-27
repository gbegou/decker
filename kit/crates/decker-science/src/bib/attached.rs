//! The files attached to an entry: its field `file`.
//!
//! The field is not of BibTeX. It has the form JabRef and Zotero write and read: `name:path:type`,
//! several separated by semicolons. The name is a short description and may be empty; the type is the
//! word of JabRef for the kind of the file (`PDF`, `Word`), or a media type from Zotero. A `:`, a `;`
//! or a `\` inside a part has a backslash before it. Zotero, when it writes for BibLaTeX, gives the
//! paths alone, with the same backslashes; a path written by hand may have none.
//!
//! What is not changed stays as it was written: only the file added, removed or changed is written
//! anew.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::BibEntry;

/// The words of JabRef for the kinds of files, by their ending.
const KINDS: [(&str, &[&str]); 16] = [
    ("PDF", &["pdf"]),
    ("PostScript", &["ps", "eps"]),
    ("Djvu", &["djvu"]),
    ("ePUB", &["epub"]),
    ("Word", &["doc"]),
    ("Word 2007+", &["docx"]),
    ("OpenDocument text", &["odt"]),
    ("Rich Text Format", &["rtf"]),
    ("Excel", &["xls"]),
    ("Excel 2007+", &["xlsx"]),
    ("PowerPoint", &["ppt"]),
    ("PowerPoint 2007+", &["pptx"]),
    ("Text", &["txt"]),
    ("Markdown", &["md"]),
    ("PNG image", &["png"]),
    ("JPG image", &["jpg", "jpeg"]),
];

/// A file attached to an entry.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct AttachedFile {
    /// A short description, often empty.
    pub name: String,
    /// Its path, as the library has it: from the folder of the library, or whole.
    pub path: String,
    /// What kind of file it is, as JabRef or Zotero says; empty when the field does not say.
    pub kind: String,
}

impl AttachedFile {
    /// A file with this path. The kind is that of its ending.
    #[must_use]
    pub fn at(path: &str) -> AttachedFile {
        let ending = path.rsplit(['/', '\\']).next().unwrap_or("").rsplit_once('.').map(|(_, end)| end.to_lowercase());
        let known = |end: &String| KINDS.iter().find(|(_, ends)| ends.contains(&end.as_str())).map(|(kind, _)| *kind);
        // JabRef looks at the ending itself when it does not know the word.
        let kind =
            ending.map_or_else(String::new, |end| known(&end).map_or_else(|| end.to_uppercase(), str::to_string));
        AttachedFile { name: String::new(), path: path.to_string(), kind }
    }

    /// Reads one file of the field; `None` for one without a path.
    fn read(one: &str) -> Option<AttachedFile> {
        let mut parts = split(one, ':');
        // The drive of a path without its backslash is not a part: `:C:\papers\tide.pdf:PDF`, `C:/tide.pdf`.
        if let Some(at) = (0..parts.len().saturating_sub(1)).find(|at| {
            let drive = parts[*at].trim();
            drive.len() == 1 && drive.as_bytes()[0].is_ascii_alphabetic() && parts[at + 1].starts_with(['\\', '/'])
        }) {
            // The path is as it is on the disk: its backslashes are its own.
            let path = format!("{}:{}", parts[at].trim(), parts[at + 1].trim_end()).replace("\\\\", "\\");
            let kind = parts.get(at + 2).map(|kind| plain(kind)).unwrap_or_default();
            let name = if at == 0 { String::new() } else { plain(&parts[at - 1]) };
            return Some(AttachedFile { name, path, kind });
        }
        let file = if parts.len() == 1 {
            AttachedFile { path: bare(&parts.remove(0)), ..AttachedFile::default() }
        } else {
            let kind = parts.get(2).map(|kind| plain(kind)).unwrap_or_default();
            AttachedFile { name: plain(&parts[0]), path: plain(&parts[1]), kind }
        };
        (!file.path.is_empty()).then_some(file)
    }

    /// The file as the field has it.
    fn written(&self) -> String {
        let safe = |text: &str| text.trim().replace('\\', "\\\\").replace(':', "\\:").replace(';', "\\;");
        format!("{}:{}:{}", safe(&self.name), safe(&self.path), safe(&self.kind))
    }
}

/// Cuts a text at a sign, not where the sign has a backslash before it.
fn split(text: &str, sign: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut escaped = false;
    for c in text.chars() {
        if c == sign && !escaped {
            parts.push(String::new());
            continue;
        }
        escaped = c == '\\' && !escaped;
        if let Some(last) = parts.last_mut() {
            last.push(c);
        }
    }
    parts
}

/// A part of the field without the backslashes that are only there for the field.
fn plain(part: &str) -> String {
    let mut plain = String::new();
    let mut chars = part.trim().chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(next) if c == '\\' && ":;\\".contains(*next) => {
                plain.push(*next);
                chars.next();
            }
            _ => plain.push(c),
        }
    }
    plain
}

/// A path that stands alone: from Zotero its signs have their backslash, by hand they have none.
fn bare(path: &str) -> String {
    let path = path.trim();
    // Two backslashes at the start may be those of a shared folder, `\\server\papers`.
    let escaped =
        path.contains("\\:") || path.contains("\\;") || path.get(1..).is_some_and(|rest| rest.contains("\\\\"));
    if escaped {
        plain(path)
    } else {
        path.to_string()
    }
}

impl BibEntry {
    /// The files as they are written in the field, each with what it says.
    fn written_files(&self) -> Vec<(String, Option<AttachedFile>)> {
        let value = self.get("file").unwrap_or("").trim();
        let parts = if value.is_empty() { Vec::new() } else { split(value, ';') };
        parts.into_iter().map(|one| (one.clone(), AttachedFile::read(&one))).collect()
    }

    /// Writes the files of the field; none removes it.
    fn write_files(&mut self, files: impl Iterator<Item = String>) {
        let value = files.collect::<Vec<_>>().join(";");
        if value.trim().is_empty() {
            self.fields.retain(|field| field.name != "file");
        } else {
            self.set("file", &value);
        }
    }

    /// The files attached to the entry, in the order of the field.
    ///
    /// ```
    /// use decker_science::bib::BibEntry;
    ///
    /// let mut entry = BibEntry::default();
    /// entry.set("file", ":papers/tide.pdf:PDF;Notes:C\\:\\\\me\\\\tide.txt:Text");
    /// let paths = |entry: &BibEntry| entry.files().into_iter().map(|file| file.path).collect::<Vec<_>>();
    /// assert_eq!(paths(&entry), ["papers/tide.pdf", "C:\\me\\tide.txt"]);
    /// assert_eq!(entry.files()[1].name, "Notes");
    /// entry.set("file", "/home/me/tide.pdf");
    /// assert_eq!(paths(&entry), ["/home/me/tide.pdf"]);
    /// ```
    #[must_use]
    pub fn files(&self) -> Vec<AttachedFile> {
        self.written_files().into_iter().filter_map(|(_, file)| file).collect()
    }

    /// Whether a file with this path is attached.
    #[must_use]
    pub fn has_file(&self, path: &str) -> bool {
        self.files().iter().any(|file| file.path == path)
    }

    /// Attaches a file, after those there are. One with the same path is there already.
    pub fn attach(&mut self, file: &AttachedFile) {
        if !self.has_file(&file.path) {
            let there: Vec<String> = self.written_files().into_iter().map(|(text, _)| text).collect();
            self.write_files(there.into_iter().filter(|text| !text.trim().is_empty()).chain([file.written()]));
        }
    }

    /// Takes a file off the entry; the file itself stays where it is. Says whether it was there.
    pub fn detach(&mut self, path: &str) -> bool {
        let files = self.written_files();
        let is_it = |file: &Option<AttachedFile>| file.as_ref().is_some_and(|file| file.path == path);
        let there = files.iter().any(|(_, file)| is_it(file));
        if there {
            self.write_files(files.into_iter().filter(|(_, file)| !is_it(file)).map(|(text, _)| text));
        }
        there
    }

    /// Writes a file in the place of the one with this path. Says whether it was there.
    pub fn change_file(&mut self, path: &str, new: &AttachedFile) -> bool {
        let files = self.written_files();
        let is_it = |file: &Option<AttachedFile>| file.as_ref().is_some_and(|file| file.path == path);
        let there = files.iter().any(|(_, file)| is_it(file));
        if there {
            self.write_files(files.into_iter().map(|(text, file)| if is_it(&file) { new.written() } else { text }));
        }
        there
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bib::BibSource;

    /// An entry with this in its field `file`.
    fn with(value: &str) -> BibEntry {
        let mut entry = BibEntry::default();
        entry.set("file", value);
        entry
    }

    /// The name, the path and the kind of each file.
    fn read(value: &str) -> Vec<(String, String, String)> {
        with(value).files().into_iter().map(|file| (file.name, file.path, file.kind)).collect()
    }

    /// A file as `read` gives it.
    fn file(name: &str, path: &str, kind: &str) -> (String, String, String) {
        (name.into(), path.into(), kind.into())
    }

    #[test]
    fn what_other_programs_write_is_read() {
        // Zotero, for BibLaTeX: paths alone, on Windows.
        let zotero = "C\\:\\\\Users\\\\ana\\\\Zotero\\\\storage\\\\23FR\\\\Roe - 2019 - Tides.pdf;C\\:\\\\Users\\\\ana\\\\S03.html";
        assert_eq!(
            read(zotero),
            [
                file("", "C:\\Users\\ana\\Zotero\\storage\\23FR\\Roe - 2019 - Tides.pdf", ""),
                file("", "C:\\Users\\ana\\S03.html", ""),
            ]
        );
        // Zotero, for BibTeX.
        assert_eq!(
            read("Roe \\: Tides.pdf:/home/ana/23FR/a;b.pdf:application/pdf")[0].0,
            "Roe : Tides.pdf",
            "a semicolon without its backslash ends the file"
        );
        assert_eq!(
            read("Full Text:files/12/roe.pdf:application/pdf;Snapshot:files/13/s.html:text/html"),
            [
                file("Full Text", "files/12/roe.pdf", "application/pdf"),
                file("Snapshot", "files/13/s.html", "text/html")
            ]
        );
        // JabRef, today and with the drive as it wrote it once.
        assert_eq!(read(":roe2019 - Tides.pdf:PDF"), [file("", "roe2019 - Tides.pdf", "PDF")]);
        assert_eq!(read(":C\\:/papers/a.pdf:PDF"), [file("", "C:/papers/a.pdf", "PDF")]);
        assert_eq!(read("Notes:C:\\papers\\a.pdf:PDF"), [file("Notes", "C:\\papers\\a.pdf", "PDF")]);
        assert_eq!(read(":https\\://a.org/b:URL"), [file("", "https://a.org/b", "URL")]);
        // By hand.
        assert_eq!(read("C:\\papers\\a.pdf"), [file("", "C:\\papers\\a.pdf", "")]);
        assert_eq!(read("\\\\server\\papers\\a.pdf"), [file("", "\\\\server\\papers\\a.pdf", "")]);
        assert_eq!(read(" ; ::PDF"), []);
    }

    #[test]
    fn a_library_written_as_jabref_documents_it_on_windows_is_read_and_kept() {
        let text = r"% Encoding: UTF-8

@Article{Roe2019,
  author = {Roe, Anna},
  title  = {Tides over a ridge},
  year   = {2019},
  file   = {:C\:\\Users\\Ana Roe\\papers\\Roe2019 - Tides.pdf:PDF;Supplement\: runs:data/runs.xlsx:Excel 2007+},
}

@Comment{jabref-meta: databaseType:bibtex;}
";
        let mut source = BibSource::parse(text);
        let mut entry = source.entry("Roe2019").expect("an entry").clone();
        let paper = "C:\\Users\\Ana Roe\\papers\\Roe2019 - Tides.pdf";
        assert_eq!(
            entry.files(),
            [
                AttachedFile { name: String::new(), path: paper.into(), kind: "PDF".into() },
                AttachedFile {
                    name: "Supplement: runs".into(),
                    path: "data/runs.xlsx".into(),
                    kind: "Excel 2007+".into()
                },
            ]
        );
        // One more: the first two, and the rest of the file, stay as JabRef wrote them.
        entry.attach(&AttachedFile::at("D:\\notes.txt"));
        source.put(Some("Roe2019"), entry).expect("written");
        let more = text.replace("Excel 2007+}", r"Excel 2007+;:D\:\\notes.txt:Text}");
        assert_eq!(source.text(), more);
    }

    #[test]
    fn a_file_comes_back_as_it_was_attached() {
        let files = [
            AttachedFile::at("papers/a.pdf"),
            AttachedFile { name: "Figures; and: data".into(), ..AttachedFile::at("C:\\papers; old\\a.xlsx") },
            AttachedFile::at("\\\\server\\papers\\a.docx"),
            AttachedFile::at("no ending"),
        ];
        let mut entry = BibEntry::default();
        files.iter().for_each(|file| entry.attach(file));
        assert_eq!(entry.files(), files);
        assert_eq!(
            entry.files().iter().map(|file| file.kind.as_str()).collect::<Vec<_>>(),
            ["PDF", "Excel 2007+", "Word 2007+", ""]
        );
        entry.attach(&files[0]);
        assert_eq!(entry.files().len(), 4, "it is there already");
    }

    #[test]
    fn what_is_not_changed_stays_as_it_was_written() {
        let mut entry = with("/odd/way.pdf;Notes:a.txt:Text:more; :b.pdf:PDF");
        assert!(entry.change_file("a.txt", &AttachedFile::at("c.txt")));
        assert_eq!(entry.get("file"), Some("/odd/way.pdf;:c.txt:Text; :b.pdf:PDF"));
        assert!(entry.detach("c.txt") && !entry.detach("c.txt"));
        assert_eq!(entry.get("file"), Some("/odd/way.pdf; :b.pdf:PDF"));
        assert!(entry.detach("b.pdf") && entry.detach("/odd/way.pdf"));
        assert_eq!(entry.get("file"), None, "an empty field is not left behind");
    }
}
