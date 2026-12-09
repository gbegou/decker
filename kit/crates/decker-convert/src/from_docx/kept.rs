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
use crate::docx::kept::{NAMESPACE, PART};

/// What the export kept.
#[derive(Debug, Default)]
pub(super) struct Kept {
    /// The names of the bibliography files of the document, in its order.
    pub bibliography: Vec<String>,
    /// Those of them whose content was kept, to write in the document's folder.
    pub files: Vec<File>,
    /// The label or the citation key each bookmark stands for, by the bookmark's name.
    pub names: HashMap<String, String>,
    /// The document as it was exported, in the file format.
    pub original: Option<String>,
}

impl Kept {
    /// Reads the part from a package. Empty when it is not there or is not decker's.
    pub(super) fn read(package: &Package) -> Kept {
        let mut kept = Kept::default();
        let Some(text) = package.text(PART) else { return kept };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return kept };
        let root = tree.root_element();
        // Word's own sources live in a part of the same name in files it made itself.
        if root.tag_name().namespace() != Some(NAMESPACE) {
            return kept;
        }
        for node in root.children().filter(roxmltree::Node::is_element) {
            let content = node.text().unwrap_or_default();
            match node.tag_name().name() {
                "file" => {
                    let Some(name) = node.attribute("name").filter(|name| safe(name)) else { continue };
                    kept.bibliography.push(name.to_string());
                    if node.attribute("missing").is_none() {
                        kept.files.push(File { name: name.to_string(), content: content.as_bytes().to_vec() });
                    }
                }
                "document" => kept.original = Some(content.to_string()),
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
