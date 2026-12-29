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

/// How many parts a file may have.
const MOST_PARTS: usize = 65_536;

/// How deep the elements of a part may be in one another. Files of Word and PowerPoint stay under a hundred; each level
/// takes room on the stack of what reads them, and a stack that is full ends the program.
const DEEPEST: usize = 1_000;

/// How many elements a part may have. The largest books have a million; each takes about a hundred bytes of memory.
const MOST_ELEMENTS: usize = 10_000_000;

/// How many attributes an element may have: they are compared with one another.
const MOST_ATTRIBUTES: usize = 1_000;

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

    /// Whether LibreOffice saved the file, not Word.
    pub(super) fn is_from_libreoffice(&self) -> bool {
        self.text("docProps/app.xml").is_some_and(|program| program.contains("<Application>LibreOffice"))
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
        if archive.len() > MOST_PARTS {
            return Err(ConvertError::TooLarge);
        }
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
            if !is_sound(&content) {
                return Err(ConvertError::TooDeep(file.name().to_string()));
            }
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

/// Whether a part, if it is XML, stays under the limits of this file. It is gone through once, without a tree of it.
/// What is not well formed is left to the reader of XML, which refuses it.
fn is_sound(part: &[u8]) -> bool {
    // A picture, or anything else that starts with no element.
    let start = part.iter().take(64).find(|byte| !byte.is_ascii_whitespace() && !matches!(byte, 0xef | 0xbb | 0xbf));
    if start != Some(&b'<') {
        return true;
    }
    let after = |rest: &'_ [u8], end: &[u8]| {
        rest.windows(end.len()).position(|piece| piece == end).map_or(rest.len(), |at| at + end.len())
    };
    let (mut depth, mut elements) = (0_usize, 0_usize);
    let mut rest = part;
    while let Some(at) = rest.iter().position(|byte| *byte == b'<') {
        rest = &rest[at..];
        if rest.starts_with(b"<!--") {
            rest = &rest[after(rest, b"-->")..];
        } else if rest.starts_with(b"<![CDATA[") {
            rest = &rest[after(rest, b"]]>")..];
        } else if rest.starts_with(b"<?") {
            rest = &rest[after(rest, b"?>")..];
        } else if rest.starts_with(b"</") {
            depth = depth.saturating_sub(1);
            rest = &rest[after(rest, b">")..];
        } else {
            // The end of an element is not in the value of one of its attributes.
            let (mut inside, mut attributes) = (None, 0);
            let end = rest.iter().position(|byte| match (inside, *byte) {
                (None, b'>') => true,
                (None, quote @ (b'"' | b'\'')) => {
                    inside = Some(quote);
                    attributes += 1;
                    false
                }
                (Some(quote), byte) if byte == quote => {
                    inside = None;
                    false
                }
                _ => false,
            });
            let Some(end) = end else { return attributes <= MOST_ATTRIBUTES };
            elements += 1;
            depth += usize::from(rest[end - 1] != b'/');
            if depth > DEEPEST || elements > MOST_ELEMENTS || attributes > MOST_ATTRIBUTES {
                return false;
            }
            rest = &rest[end + 1..];
        }
    }
    true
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
    fn a_part_is_measured_without_its_words_and_values_misleading() {
        let deep = |levels: usize| format!("<?xml?>{}{}", "<a b='>'>".repeat(levels), "</a>".repeat(levels));
        assert!(is_sound(deep(DEEPEST).as_bytes()) && !is_sound(deep(DEEPEST + 1).as_bytes()));
        let empty = format!("\u{feff}<a>{}</a>", "<b c=\"/>\"/><!-- <a><a> --><![CDATA[<a>]]>".repeat(DEEPEST * 2));
        assert!(is_sound(empty.as_bytes()));
        let wide = format!("<a {}/>", "b='' ".repeat(MOST_ATTRIBUTES + 1));
        assert!(!is_sound(wide.as_bytes()));
        for cut in ["<", "<a", "<!--", "<a b='", "</", "", "\u{89}PNG<a>"] {
            assert!(is_sound(cut.as_bytes()), "{cut}");
        }
    }

    #[test]
    fn targets_are_names_of_parts() {
        assert_eq!(resolved("word", "media/image1.png"), "word/media/image1.png");
        assert_eq!(resolved("word", "../customXml/item1.xml"), "customXml/item1.xml");
        assert_eq!(resolved("word", "/word/media/a.png"), "word/media/a.png");
    }
}
