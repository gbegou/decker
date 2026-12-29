//! What a Word file cannot say, kept in the file for the way back.
//!
//! A Word file names no bibliography file, and its bookmarks cannot be named as
//! decker's labels and keys are (`fig:tank-a` becomes `_Ref3_fig_tank_a`). So that a
//! document sent to a co-author who works in Word comes back whole, the export adds a
//! small part of its own to the package, `customXml/item1.xml`:
//!
//! ```xml
//! <kept xmlns="urn:decker:word">
//!   <file name="references.bib">@book{doe, …}</file>
//!   <file name="other.bib" missing="true"/>            (it could not be read)
//!   <picture crc32="cbf43926">figures/tank.png</picture>
//!   <name bookmark="_Ref3_fig_tank_a">fig:tank-a</name>
//!   <name bookmark="_Cite1_doe_2020">doe-2020</name>
//!   <document>+++ … the document in its file format … </document>
//! </kept>
//! ```
//!
//! Word keeps the "custom XML" parts of a file it does not understand when it saves,
//! which is why this one is such a part. LibreOffice keeps those with a part of properties beside
//! them (`itemProps1.xml`), as Word always writes one. The importer reads it
//! (`from_docx/kept.rs`); a Word file without it is read all the same, with labels
//! made from the names of the bookmarks.

use super::markup::HEAD;
use super::package::{KINDS, RELATIONSHIPS};
use super::Writer;
use crate::math::omml::xml;

/// The name of the part in the package.
pub(super) const PART: &str = "customXml/item1.xml";

/// The name of the part of its properties.
pub(super) const PROPERTIES: &str = "customXml/itemProps1.xml";

/// The namespace of the part's elements: what tells it from the custom parts of others.
pub(crate) const NAMESPACE: &str = "urn:decker:word";

/// The parts that go with it: its properties, and the relationship that leads to them.
pub(super) fn beside() -> [(String, Vec<u8>); 2] {
    // The number only has to be the same as that of no other part of the file.
    let properties = format!(
        "{HEAD}<ds:datastoreItem ds:itemID=\"{{6B6B6572-0001-4D5A-8C0B-6465636B6572}}\" \
         xmlns:ds=\"http://schemas.openxmlformats.org/officeDocument/2006/customXml\">\
         <ds:schemaRefs><ds:schemaRef ds:uri=\"{NAMESPACE}\"/></ds:schemaRefs></ds:datastoreItem>"
    );
    let leads = format!(
        "{HEAD}<Relationships xmlns=\"{RELATIONSHIPS}\"><Relationship Id=\"rId1\" \
         Type=\"{KINDS}/customXmlProps\" Target=\"itemProps1.xml\"/></Relationships>"
    );
    [
        (PROPERTIES.to_string(), properties.into_bytes()),
        (String::from("customXml/_rels/item1.xml.rels"), leads.into_bytes()),
    ]
}

impl Writer<'_> {
    /// The part: the bibliography files of the document that can be read, the label or
    /// key each bookmark stands for, and the document itself.
    pub(super) fn kept(&self) -> String {
        let mut out = format!("{HEAD}<kept xmlns=\"{NAMESPACE}\">");
        for name in &self.document.meta.bibliography {
            // A file that cannot be read was reported when the entries were read: its
            // name is kept all the same, so that the document names it when it is back.
            let text = crate::files::own_text(self.folder, name);
            let public = |text: String| self.cleaner.bibliography(name, text);
            match text.map(public) {
                Ok(text) => out.push_str(&format!("<file name=\"{}\">{}</file>", xml(name), xml(&text))),
                Err(_) => out.push_str(&format!("<file name=\"{}\" missing=\"true\"/>", xml(name))),
            }
        }
        // The names a citation style writes in a sentence, where they are not those of the entry.
        for (key, names) in self.bibliography.named(&decker_doc::citations_of(self.document)) {
            out.push_str(&format!("<authors key=\"{}\">{}</authors>", xml(&key), xml(&names)));
        }
        // LibreOffice gives the pictures names of its own: they are known by what is in them.
        for media in &self.media {
            out.push_str(&format!(
                "<picture crc32=\"{:08x}\">{}</picture>",
                crc32fast::hash(&media.bytes),
                xml(&media.source)
            ));
        }
        // In the order of the names, so that a document gives the same file every time.
        let mut names: Vec<(&String, &String)> = self.bookmarks.iter().chain(&self.cite_bookmarks).collect();
        names.sort();
        for (name, bookmark) in names {
            out.push_str(&format!("<name bookmark=\"{}\">{}</name>", xml(bookmark), xml(name)));
        }
        // The document as it is (without what an anonymous file must not say), for the merge when the file comes back
        // (`from_docx/back.rs`). One that cannot be written is left out: the merge
        // then compares the file with the open document.
        if let Ok(text) = decker_doc::format::write(self.document) {
            out.push_str(&format!("<document>{}</document>", xml(&text)));
        }
        out.push_str("</kept>");
        out
    }
}
