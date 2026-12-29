//! What decker's export kept in a Word file for the way back.
//!
//! The export adds a part of its own to the package (see `docx/kept.rs`): the
//! bibliography files of the document, the label or key each bookmark stands for, and
//! the document itself as it was.
//! With it, a document that went to a co-author as a Word file comes back with its
//! bibliography and its exact labels. A Word file from elsewhere has no such part, and
//! [`Kept`] is then empty.

use std::collections::HashMap;

use super::package::Package;
use super::File;
use crate::docx::kept::NAMESPACE;

/// The folder of the package these parts are in.
const FOLDER: &str = "customXml/";

/// What the export kept.
#[derive(Debug, Default)]
pub(super) struct Kept {
    /// The names of the bibliography files of the document, in its order.
    pub bibliography: Vec<String>,
    /// Those of them whose content was kept, to write in the document's folder.
    pub files: Vec<File>,
    /// The label or the citation key each bookmark stands for, by the bookmark's name.
    pub names: HashMap<String, String>,
    /// The name of the file of each picture, by the checksum of what is in it.
    pub pictures: HashMap<u32, String>,
    /// The authors of each entry as a sentence names them, by key: "Knuth and Lamport".
    pub authors: HashMap<String, String>,
    /// The document as it was exported, in the file format.
    pub original: Option<String>,
}

impl Kept {
    /// The keys of the entries of the list of references, in its order: the numbers of their bookmarks.
    pub(super) fn in_order(&self) -> Vec<&str> {
        let rank = |bookmark: &str| {
            let (rank, _) = bookmark.strip_prefix(super::fields::CITED)?.split_once('_')?;
            rank.parse::<usize>().ok()
        };
        let mut keys: Vec<(usize, &str)> =
            self.names.iter().filter_map(|(bookmark, key)| Some((rank(bookmark)?, key.as_str()))).collect();
        keys.sort_unstable();
        keys.into_iter().map(|(_, key)| key).collect()
    }

    /// Reads the part from a package. Empty when it is not there. `and` is the word between two authors.
    pub(super) fn read(package: &Package, and: &str) -> Kept {
        let mut kept = Kept::default();
        // Another program may give the part another number, or have parts of its own: the first
        // that says it is decker's is it.
        let names = package.names().into_iter().filter(|name| name.starts_with(FOLDER) && name.ends_with(".xml"));
        let Some(text) =
            names.filter_map(|name| package.text(name)).find(|text| text.contains(NAMESPACE) && is_ours(text))
        else {
            return kept;
        };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return kept };
        let root = tree.root_element();
        for node in root.children().filter(roxmltree::Node::is_element) {
            let content = node.text().unwrap_or_default();
            match node.tag_name().name() {
                "file" => {
                    let Some(name) = node.attribute("name").filter(|name| safe(name)) else { continue };
                    kept.bibliography.push(name.to_string());
                    if node.attribute("missing").is_none() {
                        let read = decker_science::bib::BibSource::parse(content);
                        let named = read.entries().map(|entry| (entry.key.clone(), entry.named(and)));
                        kept.authors.extend(named);
                        kept.files.push(File { name: name.to_string(), content: content.as_bytes().to_vec() });
                    }
                }
                "document" => kept.original = Some(content.to_string()),
                "picture" => {
                    let checksum = node.attribute("crc32").and_then(|sum| u32::from_str_radix(sum, 16).ok());
                    if let Some(checksum) = checksum {
                        kept.pictures.insert(checksum, content.to_string());
                    }
                }
                "authors" => {
                    if let Some(key) = node.attribute("key") {
                        kept.authors.insert(key.to_string(), content.to_string());
                    }
                }
                "name" => {
                    if let Some(bookmark) = node.attribute("bookmark") {
                        kept.names.insert(bookmark.to_string(), content.to_string());
                    }
                }
                _ => {}
            }
        }
        kept
    }
}

/// Whether the text of a part is what the export kept: its first element says so, where the
/// properties of the part only name it.
fn is_ours(text: &str) -> bool {
    roxmltree::Document::parse(text).is_ok_and(|tree| tree.root_element().tag_name().namespace() == Some(NAMESPACE))
}

/// Whether a file name stays inside the document's folder: a Word file from someone
/// else must not write anywhere else.
fn safe(name: &str) -> bool {
    let path = std::path::Path::new(name);
    !name.is_empty() && path.components().all(|part| matches!(part, std::path::Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_inside_the_folder_are_safe() {
        assert!(safe("references.bib"));
        assert!(safe("works/main.bib"));
        assert!(!safe("../references.bib"));
        assert!(!safe("/etc/references.bib"));
        assert!(!safe(""));
    }
}
