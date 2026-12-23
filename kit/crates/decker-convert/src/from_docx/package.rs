//! The package: the parts of a Word file, out of its zip archive, and small helpers to
//! read their XML.
//!
//! A part is read as a tree of nodes by `roxmltree`. Word's elements are in the
//! namespace [`W`]; a node is tested with [`is`] (`is(node, "p")` for `<w:p>`), its
//! children found with [`child`], its attributes read with [`attr`].

use std::collections::HashMap;
use std::io::Read as _;

use roxmltree::Node;

use crate::ConvertError;

/// Word's own namespace (`w:`).
pub(super) const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// The namespace of relationships (`r:`), whose ids name pictures and links.
pub(super) const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The namespace of DrawingML (`a:`), in which a picture names its file.
pub(super) const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// The namespace of the frames of drawings in the text (`wp:`).
pub(super) const WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";

/// The namespace of pictures (`pic:`).
pub(super) const PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";

/// The namespace of the older drawings (VML, `v:`).
pub(super) const V: &str = "urn:schemas-microsoft-com:vml";

/// How many bytes the parts of a file may unpack into, all together.
const LARGEST: u64 = 1024 * 1024 * 1024;

/// The parts of a Word file, by their names (`word/document.xml`).
pub(crate) struct Package {
    /// The content of each part.
    parts: HashMap<String, Vec<u8>>,
}

/// What a relationship of a part ties an id to.
#[derive(Debug, Clone)]
pub(crate) struct Relationship {
    /// The part it names (`word/media/image1.png`), or the address of a link.
    pub(crate) target: String,
    /// The target is outside the package: an address on the web.
    pub(crate) external: bool,
    /// What the target is to the part: the end of the relationship's type, after its
    /// last `/` (`image`, `slideLayout`, `hyperlink`).
    pub(crate) kind: String,
}

impl Package {
    /// The parts of a zip archive.
    ///
    /// # Errors
    ///
    /// [`ConvertError::Zip`] when the bytes are not a zip archive or a part cannot be
    /// read; [`ConvertError::NotWord`] when the archive has no `word/document.xml`.
    pub(super) fn open(bytes: &[u8]) -> Result<Package, ConvertError> {
        let package = Package::read(bytes)?;
        if !package.parts.contains_key("word/document.xml") {
            return Err(ConvertError::NotWord(String::from("it has no word/document.xml")));
        }
        Ok(package)
    }

    /// The parts of any zip archive of Office (a Word or a PowerPoint file), whatever
    /// they are.
    ///
    /// # Errors
    ///
    /// [`ConvertError::Zip`] when the bytes are not a zip archive or a part cannot be
    /// read.
    pub(crate) fn read(bytes: &[u8]) -> Result<Package, ConvertError> {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
        let mut parts = HashMap::new();
        let mut room = LARGEST;
        for rank in 0..archive.len() {
            let mut file = archive.by_index(rank)?;
            if file.is_dir() {
                continue;
            }
            let mut content = Vec::new();
            // `take` stops the reading after so many bytes: a small archive can unpack into more
            // than the computer's memory. What the archive says of its sizes is not believed.
            // `read_to_end` comes from the `std::io::Read` trait imported above.
            let unpacked = (&mut file).take(room + 1).read_to_end(&mut content);
            unpacked.map_err(|error| ConvertError::Zip(zip::result::ZipError::Io(error)))?;
            room = room.checked_sub(content.len() as u64).ok_or(ConvertError::TooLarge)?;
            parts.insert(file.name().trim_start_matches('/').to_string(), content);
        }
        Ok(Package { parts })
    }

    /// The bytes of a part, if the package has it.
    pub(crate) fn bytes(&self, name: &str) -> Option<&[u8]> {
        self.parts.get(name).map(Vec::as_slice)
    }

    /// The text of an XML part, if the package has it, without the mark some writers put
    /// at the start of a UTF-8 file.
    pub(crate) fn text(&self, name: &str) -> Option<String> {
        let bytes = self.parts.get(name)?;
        let text = String::from_utf8_lossy(bytes);
        Some(text.trim_start_matches('\u{feff}').to_string())
    }

    /// The names of the parts, in no particular order.
    pub(crate) fn names(&self) -> Vec<&String> {
        self.parts.keys().collect()
    }

    /// The relationships of a part, by their ids, their targets made names of parts.
    /// The relationships of `word/document.xml` are in `word/_rels/document.xml.rels`.
    pub(crate) fn relationships(&self, part: &str) -> HashMap<String, Relationship> {
        let (folder, file) = part.rsplit_once('/').unwrap_or(("", part));
        let Some(text) = self.text(&format!("{folder}/_rels/{file}.rels")) else { return HashMap::new() };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return HashMap::new() };
        let mut found = HashMap::new();
        for node in tree.root_element().children().filter(Node::is_element) {
            let (Some(id), Some(target)) = (node.attribute("Id"), node.attribute("Target")) else { continue };
            let external = node.attribute("TargetMode") == Some("External");
            let target = if external { target.to_string() } else { resolved(folder, target) };
            let kind = node.attribute("Type").and_then(|kind| kind.rsplit('/').next()).unwrap_or_default();
            found.insert(id.to_string(), Relationship { target, external, kind: kind.to_string() });
        }
        found
    }
}

/// The name of a part from a target written relative to the folder of the part that
/// names it: `media/image1.png` from `word` is `word/media/image1.png`.
fn resolved(folder: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.to_string();
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for piece in target.split('/') {
        match piece {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Whether a node is Word's element of this name (`is(node, "p")` for `<w:p>`).
pub(super) fn is(node: Node<'_, '_>, name: &str) -> bool {
    node.is_element() && node.tag_name().namespace() == Some(W) && node.tag_name().name() == name
}

/// The first child of a node that is Word's element of this name.
///
/// `'a` and `'input` are the lifetimes of the tree and of the text it was read from: the
/// child found lives as long as the node it was found in.
pub(super) fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|candidate| is(*candidate, name))
}

/// An attribute of Word's namespace (`w:val`), or one written without it.
pub(super) fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attribute((W, name)).or_else(|| node.attribute(name))
}

/// The value (`w:val`) of a child of a node: `<w:pStyle w:val="Heading1"/>` in a
/// paragraph's properties.
pub(super) fn value<'a>(node: Option<Node<'a, '_>>, name: &str) -> Option<&'a str> {
    attr(child(node?, name)?, "val")
}

/// Whether a switch among properties is on: `<w:b/>` is, `<w:b w:val="0"/>` is not.
pub(super) fn on(properties: Option<Node<'_, '_>>, name: &str) -> bool {
    properties
        .and_then(|properties| child(properties, name))
        .is_some_and(|node| !matches!(attr(node, "val"), Some("0" | "false" | "off" | "none")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_are_names_of_parts() {
        assert_eq!(resolved("word", "media/image1.png"), "word/media/image1.png");
        assert_eq!(resolved("word", "../customXml/item1.xml"), "customXml/item1.xml");
        assert_eq!(resolved("word", "/word/media/a.png"), "word/media/a.png");
    }
}
