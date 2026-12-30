//! The package: every part of the Word file, and the zip they go in.
//!
//! Besides the text and its styles (written elsewhere), a Word file needs:
//!
//! - `[Content_Types].xml`, the type of each part, by its name or its extension;
//! - `_rels/.rels`, which says where the main document is;
//! - `word/_rels/document.xml.rels`, which ties the ids the text uses (`rIdStyles`,
//!   `rIdImage1`) to the parts they name;
//! - `word/settings.xml`, options of the whole document: tracked changes on, notes'
//!   numerals, fields to update when the file is opened;
//! - `word/footnotes.xml` and `word/endnotes.xml`, which start with the two notes Word
//!   draws its separator lines with (ids -1 and 0); decker's notes count from 1.

use std::io::Write as _;

use decker_doc::{FileDate, Metadata};

use super::markup::{xml, HEAD, NAMESPACES};
use super::sections::note_format;
use super::Writer;
use crate::ConvertError;

/// Where the types of the parts are said.
pub(crate) const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";

/// The namespace of relationships.
pub(crate) const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// The start of the type of a relationship of the document.
pub(crate) const KINDS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The start of the name of the type of a part, in `[Content_Types].xml`.
pub(crate) const OFFICE_TYPE: &str = "application/vnd.openxmlformats-officedocument";

/// `_rels/.rels`: the main document and its properties.
fn root_relationships() -> String {
    format!(
        "{HEAD}<Relationships xmlns=\"{RELATIONSHIPS}\">\
         <Relationship Id=\"rId1\" Type=\"{KINDS}/officeDocument\" Target=\"word/document.xml\"/>\
         <Relationship Id=\"rId2\" Type=\"{RELATIONSHIPS}/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
         </Relationships>"
    )
}

/// The parts of a package, by their names, with their content.
pub(crate) type Parts = Vec<(String, Vec<u8>)>;

impl Writer<'_> {
    /// Every part of the package, the body given.
    pub(super) fn parts(&mut self, body: String) -> Parts {
        let header = self.has_header();
        let footer = !self.layout.footer.is_empty();
        let comments = self.marks.any();
        let document = format!("{HEAD}<w:document {NAMESPACES}><w:body>{body}</w:body></w:document>");
        let mut parts: Parts = vec![
            (String::from("[Content_Types].xml"), self.content_types(header, footer, comments).into_bytes()),
            (String::from("_rels/.rels"), root_relationships().into_bytes()),
            (String::from("docProps/core.xml"), core(&self.document.meta).into_bytes()),
            (String::from("word/document.xml"), document.into_bytes()),
            (String::from("word/styles.xml"), self.styles_part().into_bytes()),
            (String::from("word/numbering.xml"), self.numbering_part().into_bytes()),
            (String::from("word/settings.xml"), self.settings().into_bytes()),
            (String::from("word/footnotes.xml"), self.notes_part(false).into_bytes()),
            (String::from("word/endnotes.xml"), self.notes_part(true).into_bytes()),
            (String::from("word/_rels/document.xml.rels"), self.relationships(header, footer, comments).into_bytes()),
        ];
        if header {
            let heads = self.layout.header.clone();
            parts.push((String::from("word/header1.xml"), self.running("hdr", &heads).into_bytes()));
            if self.layout.page.two_sided {
                let heads = self.layout.left_header.clone();
                parts.push((String::from("word/header2.xml"), self.running("hdr", &heads).into_bytes()));
            }
        }
        if footer {
            let feet = self.layout.footer.clone();
            parts.push((String::from("word/footer1.xml"), self.running("ftr", &feet).into_bytes()));
            if self.layout.page.two_sided {
                let even = self.running("ftr", &feet.mirrored());
                parts.push((String::from("word/footer2.xml"), even.into_bytes()));
            }
        }
        if comments {
            parts.push((String::from("word/comments.xml"), self.marks.part(self.document).into_bytes()));
            parts.push((String::from("word/commentsExtended.xml"), self.marks.extended(self.document).into_bytes()));
        }
        parts.push((String::from(super::kept::PART), self.kept().into_bytes()));
        parts.extend(super::kept::beside());
        self.paint();
        for media in std::mem::take(&mut self.media) {
            parts.extend(media.files().into_iter().map(|(name, bytes)| (format!("word/media/{name}"), bytes)));
        }
        parts
    }

    /// `[Content_Types].xml`.
    fn content_types(&self, header: bool, footer: bool, comments: bool) -> String {
        let mut out = format!(
            "{HEAD}<Types xmlns=\"{TYPES}\">\
             <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/>"
        );
        for extension in super::pictures::extensions(&self.media) {
            let kind = crate::painted::mime(&extension);
            out.push_str(&format!("<Default Extension=\"{extension}\" ContentType=\"{kind}\"/>"));
        }
        let mut overrides = vec![
            ("word/document.xml", "wordprocessingml.document.main"),
            ("word/styles.xml", "wordprocessingml.styles"),
            ("word/numbering.xml", "wordprocessingml.numbering"),
            ("word/settings.xml", "wordprocessingml.settings"),
            ("word/footnotes.xml", "wordprocessingml.footnotes"),
            ("word/endnotes.xml", "wordprocessingml.endnotes"),
        ];
        if header {
            overrides.push(("word/header1.xml", "wordprocessingml.header"));
            if self.layout.page.two_sided {
                overrides.push(("word/header2.xml", "wordprocessingml.header"));
            }
        }
        if footer {
            overrides.push(("word/footer1.xml", "wordprocessingml.footer"));
            if self.layout.page.two_sided {
                overrides.push(("word/footer2.xml", "wordprocessingml.footer"));
            }
        }
        if comments {
            overrides.push(("word/comments.xml", "wordprocessingml.comments"));
            overrides.push(("word/commentsExtended.xml", "wordprocessingml.commentsExtended"));
        }
        for (part, kind) in overrides {
            out.push_str(&format!("<Override PartName=\"/{part}\" ContentType=\"{OFFICE_TYPE}.{kind}+xml\"/>"));
        }
        out.push_str(&format!(
            "<Override PartName=\"/{}\" ContentType=\"{OFFICE_TYPE}.customXmlProperties+xml\"/>",
            super::kept::PROPERTIES
        ));
        out.push_str(
            "<Override PartName=\"/docProps/core.xml\" \
             ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>",
        );
        out
    }

    /// `word/_rels/document.xml.rels`.
    fn relationships(&self, header: bool, footer: bool, comments: bool) -> String {
        let mut out = format!("{HEAD}<Relationships xmlns=\"{RELATIONSHIPS}\">");
        let mut related = vec![
            ("rIdStyles", "styles", String::from("styles.xml")),
            ("rIdNumbering", "numbering", String::from("numbering.xml")),
            ("rIdSettings", "settings", String::from("settings.xml")),
            ("rIdFootnotes", "footnotes", String::from("footnotes.xml")),
            ("rIdEndnotes", "endnotes", String::from("endnotes.xml")),
        ];
        if header {
            related.push(("rIdHeader", "header", String::from("header1.xml")));
            if self.layout.page.two_sided {
                related.push(("rIdHeaderEven", "header", String::from("header2.xml")));
            }
        }
        if footer {
            related.push(("rIdFooter", "footer", String::from("footer1.xml")));
            if self.layout.page.two_sided {
                related.push(("rIdFooterEven", "footer", String::from("footer2.xml")));
            }
        }
        if comments {
            related.push(("rIdComments", "comments", String::from("comments.xml")));
        }
        for (id, kind, target) in related {
            out.push_str(&format!("<Relationship Id=\"{id}\" Type=\"{KINDS}/{kind}\" Target=\"{target}\"/>"));
        }
        if comments {
            out.push_str(
                "<Relationship Id=\"rIdCommentsExtended\" \
                 Type=\"http://schemas.microsoft.com/office/2011/relationships/commentsExtended\" \
                 Target=\"commentsExtended.xml\"/>",
            );
        }
        // The part is beside `word/`, not in it: hence the `../`.
        let kept = super::kept::PART;
        out.push_str(&format!("<Relationship Id=\"rIdKept\" Type=\"{KINDS}/customXml\" Target=\"../{kept}\"/>"));
        for (rank, media) in self.media.iter().enumerate() {
            let files = [("rIdImage", Some(media.name.clone())), ("rIdSvg", media.svg_name())];
            for (id, name) in files.into_iter().filter_map(|(id, name)| Some((id, name?))) {
                out.push_str(&format!(
                    "<Relationship Id=\"{id}{}\" Type=\"{KINDS}/image\" Target=\"media/{name}\"/>",
                    rank + 1
                ));
            }
        }
        out.push_str("</Relationships>");
        out
    }

    /// `word/settings.xml`, its elements in the order of Word's schema.
    fn settings(&self) -> String {
        let mut options = String::new();
        if self.layout.page.two_sided {
            options.push_str("<w:mirrorMargins/>");
        }
        if self.document.meta.track_changes {
            // Edits made in Word go on being tracked.
            options.push_str("<w:trackRevisions/>");
        }
        if self.layout.text.hyphenate && self.layout.text.justify {
            options.push_str("<w:autoHyphenation/>");
        }
        if self.layout.page.two_sided {
            options.push_str("<w:evenAndOddHeaders/>");
        }
        if self.update_fields {
            // Word asks, when it opens the file, to fill the tables of contents and pages.
            options.push_str("<w:updateFields w:val=\"true\"/>");
        }
        let format = note_format(self.layout.notes.numeral)
            .map(|format| format!("<w:numFmt w:val=\"{format}\"/>"))
            .unwrap_or_default();
        // The notes of the end are printed at the end of a section, the one before the list of
        // entries (`blocks.rs`), not after everything.
        let at = format!("<w:pos w:val=\"sectEnd\"/>{format}");
        let (foot, end) = if self.layout.notes.endnotes { ("", at.as_str()) } else { (format.as_str(), "") };
        format!(
            "{HEAD}<w:settings {NAMESPACES}>{options}\
             <w:footnotePr>{foot}<w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr>\
             <w:endnotePr>{end}<w:endnote w:id=\"-1\"/><w:endnote w:id=\"0\"/></w:endnotePr>\
             <w:compat><w:doNotExpandShiftReturn/><w:compatSetting w:name=\"compatibilityMode\" \
             w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat>\
             <m:mathPr><m:mathFont m:val=\"Cambria Math\"/><m:dispDef/></m:mathPr></w:settings>"
        )
    }

    /// The part of the footnotes or (`end`) of the endnotes: the two separators, then the
    /// notes when they are of that kind.
    fn notes_part(&self, end: bool) -> String {
        let (kind, style) = if end { ("endnote", "Endnote") } else { ("footnote", "Footnote") };
        let plain =
            "<w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/></w:pPr>";
        let mut out = format!(
            "{HEAD}<w:{kind}s {NAMESPACES}>\
             <w:{kind} w:type=\"separator\" w:id=\"-1\"><w:p>{plain}<w:r><w:separator/></w:r></w:p></w:{kind}>\
             <w:{kind} w:type=\"continuationSeparator\" w:id=\"0\">\
             <w:p>{plain}<w:r><w:continuationSeparator/></w:r></w:p></w:{kind}>"
        );
        if end == self.layout.notes.endnotes {
            for (rank, (mark, note)) in self.notes.iter().enumerate() {
                let mark = mark.as_ref().map_or(format!("<w:{kind}Ref/>"), |mark| format!("<w:t>{mark}</w:t>"));
                out.push_str(&format!(
                    "<w:{kind} w:id=\"{}\"><w:p><w:pPr><w:pStyle w:val=\"{style}Text\"/></w:pPr>\
                     <w:r><w:rPr><w:rStyle w:val=\"{style}Reference\"/></w:rPr>{mark}</w:r>\
                     <w:r><w:t xml:space=\"preserve\"> </w:t></w:r>{note}</w:p></w:{kind}>",
                    rank + 1
                ));
            }
        }
        out.push_str(&format!("</w:{kind}s>"));
        out
    }
}

/// `docProps/core.xml`: the metadata of a Word or PowerPoint file, which the file manager and
/// "Properties" show. The authors and the keywords are separated by `;`, as Office does.
///
/// The only date written is one the document gives: the time of the export would make two exports
/// of the same document two different files. An anonymous file has its language alone.
pub(crate) fn core(meta: &Metadata) -> String {
    let written = meta.written();
    let date = match written.date {
        FileDate::On { year, month, day } => format!("{year:04}-{month:02}-{day:02}T00:00:00Z"),
        FileDate::Automatic | FileDate::None => String::new(),
    };
    let fields = [
        ("dc:title", "", written.title),
        ("dc:subject", "", written.subject),
        ("dc:creator", "", written.authors.join("; ")),
        ("cp:keywords", "", written.keywords.join("; ")),
        ("dc:language", "", meta.language.clone()),
        ("dcterms:created", " xsi:type=\"dcterms:W3CDTF\"", date),
    ];
    let mut out = format!(
        "{HEAD}<cp:coreProperties \
         xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">"
    );
    for (name, kind, value) in fields.into_iter().filter(|(_, _, value)| !value.is_empty()) {
        out.push_str(&format!("<{name}{kind}>{}</{name}>", xml(&value)));
    }
    out.push_str("</cp:coreProperties>");
    out
}

/// The parts in a zip archive, `[Content_Types].xml` first as Word expects.
///
/// # Errors
///
/// [`ConvertError::Zip`] when the archive cannot be written.
pub(crate) fn zip(parts: &Parts) -> Result<Vec<u8>, ConvertError> {
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in parts {
        archive.start_file(name.as_str(), options)?;
        // `write_all` comes from the `std::io::Write` trait imported above: a zip entry is
        // written to like a file.
        archive.write_all(bytes).map_err(|error| ConvertError::Zip(zip::result::ZipError::Io(error)))?;
    }
    Ok(archive.finish()?.into_inner())
}
