//! The parts of the Word package besides the text: the page, the styles,
//! the numbering, the relationships, and the zip.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use deck_core::paper::{Layout, Paper};

use super::{twips, Picture};
use crate::typst_omml::xml;

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";

pub const DOCUMENT_START: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>";

pub const RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>";

pub const SETTINGS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><w:updateFields w:val=\"false\"/><w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr><w:endnotePr><w:endnote w:id=\"-1\"/><w:endnote w:id=\"0\"/></w:endnotePr><m:mathPr><m:mathFont m:val=\"Cambria Math\"/><m:dispDef/><m:defJc m:val=\"centerGroup\"/></m:mathPr><w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>";

/// The font of the text: the layout's, else one every Word has.
fn font(layout: &Layout) -> String {
    layout.font.clone().filter(|f| !f.trim().is_empty()).unwrap_or_else(|| "Cambria".to_string())
}

/// The properties of a section: the page, its margins, its columns, its
/// running head and foot. `first`: the section the document starts with,
/// whose first page has no header.
pub fn section(layout: &Layout, columns: u8, first: bool, continuous: bool) -> String {
    let m = layout.margins;
    let mut out = String::from("<w:sectPr>");
    out += "<w:headerReference w:type=\"default\" r:id=\"rIdHeader\"/><w:footerReference w:type=\"default\" r:id=\"rIdFooter\"/>";
    if layout.two_sided {
        // The left-hand pages have the head and the foot mirrored.
        out += "<w:headerReference w:type=\"even\" r:id=\"rIdHeaderEven\"/><w:footerReference w:type=\"even\" r:id=\"rIdFooterEven\"/>";
    }
    let title_page = first && !layout.header.is_empty();
    if title_page {
        out += "<w:footerReference w:type=\"first\" r:id=\"rIdFooter\"/>";
        if !layout.watermark.trim().is_empty() {
            // The title page has no head, but has the watermark.
            out += "<w:headerReference w:type=\"first\" r:id=\"rIdHeaderFirst\"/>";
        }
    }
    if continuous {
        out += "<w:type w:val=\"continuous\"/>";
    }
    let _ = write!(out, "<w:pgSz w:w=\"{}\" w:h=\"{}\"", twips(layout.width), twips(layout.height));
    if layout.width > layout.height {
        out += " w:orient=\"landscape\"";
    }
    out += "/>";
    // Where Typst sets the head and the foot: at 30% of the margin from the text.
    let head = (0.7 * m.top - 1.2 * layout.size).max(10.0);
    let foot = (0.7 * m.bottom - 1.2 * layout.size).max(10.0);
    let _ = write!(
        out,
        "<w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"{}\" w:footer=\"{}\" w:gutter=\"0\"/>",
        twips(m.top),
        twips(m.right),
        twips(m.bottom),
        twips(m.left),
        twips(head),
        twips(foot)
    );
    if layout.line_numbers {
        // Numbered through the document, as Typst does.
        out += "<w:lnNumType w:countBy=\"1\" w:restart=\"continuous\"/>";
    }
    if columns >= 2 {
        let _ = write!(out, "<w:cols w:num=\"{columns}\" w:space=\"{}\"/>", twips(layout.gutter));
    } else {
        out += "<w:cols w:space=\"708\"/>";
    }
    if title_page {
        out += "<w:titlePg/>";
    }
    out += "</w:sectPr>";
    out
}

/// The properties of the title page's section: one column, the text
/// centred on the page, no head or foot but the watermark.
pub fn title_page(layout: &Layout) -> String {
    let mut out = section(layout, 1, false, false);
    for (kind, id) in [
        ("header", "default\" r:id=\"rIdHeader"),
        ("footer", "default\" r:id=\"rIdFooter"),
        ("header", "even\" r:id=\"rIdHeaderEven"),
        ("footer", "even\" r:id=\"rIdFooterEven"),
    ] {
        out = out.replace(&format!("<w:{kind}Reference w:type=\"{id}\"/>"), "");
    }
    if !layout.watermark.trim().is_empty() {
        out =
            out.replacen("<w:sectPr>", "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rIdHeaderFirst\"/>", 1);
    }
    out.replacen("</w:sectPr>", "<w:vAlign w:val=\"center\"/></w:sectPr>", 1)
}

/// A section's properties with how its pages are numbered (`<w:pgNumType…/>`).
pub fn page_numbers(section: &str, numbering: &str) -> String {
    match section.find("<w:cols") {
        Some(at) => format!("{}{numbering}{}", &section[..at], &section[at..]),
        None => section.to_string(),
    }
}

pub fn content_types(pictures: &[Picture], comments: bool) -> String {
    let mut out = format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>");
    let mut extensions: Vec<&str> = pictures.iter().filter_map(|p| p.name.rsplit_once('.').map(|(_, e)| e)).collect();
    extensions.sort_unstable();
    extensions.dedup();
    for extension in extensions {
        let _ = write!(out, "<Default Extension=\"{extension}\" ContentType=\"image/{extension}\"/>");
    }
    for (part, kind) in [
        ("word/document.xml", "wordprocessingml.document.main"),
        ("word/styles.xml", "wordprocessingml.styles"),
        ("word/numbering.xml", "wordprocessingml.numbering"),
        ("word/settings.xml", "wordprocessingml.settings"),
        ("word/footnotes.xml", "wordprocessingml.footnotes"),
        ("word/endnotes.xml", "wordprocessingml.endnotes"),
        ("word/header1.xml", "wordprocessingml.header"),
        ("word/footer1.xml", "wordprocessingml.footer"),
        ("word/header2.xml", "wordprocessingml.header"),
        ("word/footer2.xml", "wordprocessingml.footer"),
        ("word/header3.xml", "wordprocessingml.header"),
    ] {
        let _ = write!(
            out,
            "<Override PartName=\"/{part}\" ContentType=\"application/vnd.openxmlformats-officedocument.{kind}+xml\"/>"
        );
    }
    if comments {
        out += "<Override PartName=\"/word/comments.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml\"/><Override PartName=\"/word/commentsExtended.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml\"/>";
    }
    out += "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>";
    out
}

pub fn document_rels(pictures: &[Picture], comments: bool) -> String {
    let base = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let mut out =
        format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for (id, kind, target) in [
        ("rIdStyles", "styles", "styles.xml"),
        ("rIdNumbering", "numbering", "numbering.xml"),
        ("rIdSettings", "settings", "settings.xml"),
        ("rIdFootnotes", "footnotes", "footnotes.xml"),
        ("rIdEndnotes", "endnotes", "endnotes.xml"),
        ("rIdHeader", "header", "header1.xml"),
        ("rIdFooter", "footer", "footer1.xml"),
        ("rIdHeaderEven", "header", "header2.xml"),
        ("rIdFooterEven", "footer", "footer2.xml"),
        ("rIdHeaderFirst", "header", "header3.xml"),
    ] {
        let _ = write!(out, "<Relationship Id=\"{id}\" Type=\"{base}/{kind}\" Target=\"{target}\"/>");
    }
    for (i, picture) in pictures.iter().enumerate() {
        let _ = write!(
            out,
            "<Relationship Id=\"rIdImage{}\" Type=\"{base}/image\" Target=\"media/{}\"/>",
            i + 1,
            picture.name
        );
    }
    if comments {
        let _ = write!(
            out,
            "<Relationship Id=\"rIdComments\" Type=\"{base}/comments\" Target=\"comments.xml\"/><Relationship Id=\"rIdCommentsExtended\" Type=\"http://schemas.microsoft.com/office/2011/relationships/commentsExtended\" Target=\"commentsExtended.xml\"/>"
        );
    }
    out += "</Relationships>";
    out
}

pub fn core(paper: &Paper) -> String {
    let authors = paper.meta.authors.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
    format!(
        "{HEAD}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator></cp:coreProperties>",
        xml(&paper.meta.title),
        xml(&authors)
    )
}

/// The header or the footer part (`hdr` or `ftr`), a header with the
/// watermark, if any, in its first paragraph (where Word puts it).
pub fn running_part(tag: &str, content: &str, watermark: &str) -> String {
    let mut content = if content.is_empty() { "<w:p></w:p>".to_string() } else { content.to_string() };
    let watermark = watermark.trim();
    if tag == "hdr" && !watermark.is_empty() {
        let at = content.find("</w:pPr>").map(|i| i + "</w:pPr>".len()).or_else(|| content.find('>').map(|i| i + 1));
        if let Some(at) = at {
            content.insert_str(at, &watermark_run(watermark));
        }
    }
    let vml = "xmlns:v=\"urn:schemas-microsoft-com:vml\" xmlns:o=\"urn:schemas-microsoft-com:office:office\"";
    format!("{HEAD}<w:{tag} {W} {vml}>{content}</w:{tag}>")
}

/// Word's watermark: a word of WordArt behind the text, faint, at 45
/// degrees, in the middle of the page.
fn watermark_run(text: &str) -> String {
    format!(
        "<w:r><w:pict><v:shapetype id=\"_x0000_t136\" coordsize=\"21600,21600\" o:spt=\"136\" adj=\"10800\" path=\"m@7,l@8,m@5,21600l@6,21600e\"><v:formulas><v:f eqn=\"sum #0 0 10800\"/><v:f eqn=\"prod #0 2 1\"/><v:f eqn=\"sum 21600 0 @1\"/><v:f eqn=\"sum 0 0 @2\"/><v:f eqn=\"sum 21600 0 @3\"/><v:f eqn=\"if @0 @3 0\"/><v:f eqn=\"if @0 21600 @1\"/><v:f eqn=\"if @0 0 @2\"/><v:f eqn=\"if @0 @4 21600\"/><v:f eqn=\"mid @5 @6\"/><v:f eqn=\"mid @8 @5\"/><v:f eqn=\"mid @7 @8\"/><v:f eqn=\"mid @6 @7\"/><v:f eqn=\"sum @6 0 @5\"/></v:formulas><v:path textpathok=\"t\" o:connecttype=\"custom\" o:connectlocs=\"@9,0;@10,10800;@11,21600;@12,10800\" o:connectangles=\"270,180,90,0\"/><v:textpath on=\"t\" fitshape=\"t\"/><o:lock v:ext=\"edit\" text=\"t\" shapetype=\"t\"/></v:shapetype><v:shape id=\"PowerPlusWaterMarkObject\" o:spid=\"_x0000_s2049\" type=\"#_x0000_t136\" style=\"position:absolute;margin-left:0;margin-top:0;width:{}pt;height:96pt;rotation:315;z-index:-251655168;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin\" o:allowincell=\"f\" fillcolor=\"#e0e0e0\" stroked=\"f\"><v:textpath style=\"font-family:&quot;Calibri&quot;;font-size:1pt\" string=\"{}\"/></v:shape></w:pict></w:r>",
        // Wide enough for its letters, as Word sizes it.
        (60 * text.chars().count()).clamp(120, 480),
        xml(text)
    )
}

pub fn footnotes(notes: &[String]) -> String {
    notes_part(notes, "footnote", "Footnote")
}

/// The endnotes (Word prints them at the end of the document).
pub fn endnotes(notes: &[String]) -> String {
    notes_part(notes, "endnote", "Endnote")
}

/// The part of the footnotes or the endnotes: `kind` is `footnote` or
/// `endnote`, `style` the start of their styles' names.
fn notes_part(notes: &[String], kind: &str, style: &str) -> String {
    let rule = "<w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/></w:pPr>";
    let mut out = format!(
        "{HEAD}<w:{kind}s {W} xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><w:{kind} w:type=\"separator\" w:id=\"-1\"><w:p>{rule}<w:r><w:separator/></w:r></w:p></w:{kind}><w:{kind} w:type=\"continuationSeparator\" w:id=\"0\"><w:p>{rule}<w:r><w:continuationSeparator/></w:r></w:p></w:{kind}>"
    );
    for (i, note) in notes.iter().enumerate() {
        let _ = write!(
            out,
            "<w:{kind} w:id=\"{}\"><w:p><w:pPr><w:pStyle w:val=\"{style}Text\"/></w:pPr><w:r><w:rPr><w:rStyle w:val=\"{style}Reference\"/></w:rPr><w:{kind}Ref/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>{note}</w:p></w:{kind}>",
            i + 1
        );
    }
    let _ = write!(out, "</w:{kind}s>");
    out
}

/// The styles: the text of the layout, the title block, the headings,
/// the captions, the lists, the notes.
/// The styles, in the document's font and `language` (a tag such as
/// `fr` or `en-GB`, for Word's spelling and hyphenation).
pub fn styles(layout: &Layout, language: &str, own: &[&str], chars: &[(String, String)]) -> String {
    let font = xml(&font(layout));
    let size = layout.size;
    let half = |points: f64| (points * 2.0).round() as i64;
    // The distance between two lines of text.
    let pitch = (0.67 + layout.leading) * size;
    let after = layout.paragraph_spacing() * size;
    let fonts =
        |name: &str| format!("<w:rFonts w:ascii=\"{name}\" w:hAnsi=\"{name}\" w:cs=\"{name}\" w:eastAsia=\"{name}\"/>");
    let mut out = format!(
        "{HEAD}<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr>{}<w:sz w:val=\"{}\"/><w:szCs w:val=\"{}\"/>{}</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"0\" w:line=\"{}\" w:lineRule=\"atLeast\"/></w:pPr></w:pPrDefault></w:docDefaults>",
        fonts(&font),
        half(size),
        half(size),
        word_language(language).map(|l| format!("<w:lang w:val=\"{l}\"/>")).unwrap_or_default(),
        twips(pitch),
    );
    let mut style = |id: &str, name: &str, based: &str, next: &str, paragraph: &str, run: &str| {
        let based = if based.is_empty() { String::new() } else { format!("<w:basedOn w:val=\"{based}\"/>") };
        let next = if next.is_empty() { String::new() } else { format!("<w:next w:val=\"{next}\"/>") };
        let default = if id == "Normal" { " w:default=\"1\"" } else { "" };
        let paragraph = if paragraph.is_empty() { String::new() } else { format!("<w:pPr>{paragraph}</w:pPr>") };
        let run = if run.is_empty() { String::new() } else { format!("<w:rPr>{run}</w:rPr>") };
        let _ = write!(
            out,
            "<w:style w:type=\"paragraph\"{default} w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{based}{next}<w:qFormat/>{paragraph}{run}</w:style>"
        );
    };
    let justify = if layout.justify { "<w:jc w:val=\"both\"/>" } else { "" };
    let indent =
        if layout.indent > 0.0 { format!("<w:ind w:firstLine=\"{}\"/>", twips(layout.indent)) } else { String::new() };
    style("Normal", "Normal", "", "", &format!("<w:spacing w:after=\"{}\"/>{indent}{justify}", twips(after)), "");
    let plain = "<w:ind w:firstLine=\"0\"/><w:jc w:val=\"center\"/>";
    style(
        "Title",
        "Title",
        "Normal",
        "Normal",
        &format!("<w:spacing w:before=\"0\" w:after=\"{}\"/>{plain}", twips(size)),
        &format!("<w:b/><w:sz w:val=\"{}\"/>", half(1.6 * size)),
    );
    style(
        "Author",
        "Author",
        "Normal",
        "Normal",
        &format!("<w:spacing w:after=\"{}\"/>{plain}", twips(0.6 * size)),
        "",
    );
    style(
        "Affiliation",
        "Affiliation",
        "Normal",
        "Normal",
        &format!("<w:spacing w:after=\"0\"/>{plain}"),
        &format!("<w:sz w:val=\"{}\"/>", half(0.9 * size)),
    );
    style(
        "Date",
        "Date",
        "Normal",
        "Normal",
        &format!("<w:spacing w:before=\"{}\" w:after=\"{}\"/>{plain}", twips(0.8 * size), twips(0.8 * size)),
        "",
    );
    style(
        "Abstract",
        "Abstract",
        "Normal",
        "Normal",
        &format!(
            "<w:spacing w:after=\"{}\"/><w:ind w:left=\"{}\" w:right=\"{}\" w:firstLine=\"0\"/>",
            twips(0.6 * size),
            twips(2.0 * size),
            twips(2.0 * size)
        ),
        &format!("<w:sz w:val=\"{}\"/>", half(0.95 * size)),
    );
    let heading_font =
        layout.heading_font.clone().filter(|f| !f.trim().is_empty()).map(|f| fonts(&xml(&f))).unwrap_or_default();
    let bold = if layout.heading_bold { "<w:b/>" } else { "" };
    for level in 1..=3usize {
        let mut numbering = if layout.heading_numbers {
            format!("<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"1\"/></w:numPr>", level - 1)
        } else {
            String::new()
        };
        // Chapters start a page.
        if level == 1 && layout.chapters {
            numbering = format!("<w:pageBreakBefore/>{numbering}");
        }
        style(
            &format!("Heading{level}"),
            &format!("heading {level}"),
            "Normal",
            "Normal",
            &format!(
                "<w:keepNext/><w:keepLines/>{numbering}<w:spacing w:before=\"{}\" w:after=\"{}\"/><w:ind w:left=\"0\" w:firstLine=\"0\"/><w:jc w:val=\"left\"/><w:outlineLvl w:val=\"{}\"/>",
                twips(layout.heading_above),
                twips(layout.heading_below),
                level - 1
            ),
            &format!("{heading_font}{bold}<w:sz w:val=\"{}\"/>", half(layout.heading_sizes[level - 1])),
        );
    }
    let centred = format!("<w:spacing w:before=\"{}\" w:after=\"{}\"/>{plain}", twips(0.5 * size), twips(0.5 * size));
    style("Equation", "Equation", "Normal", "Normal", &centred, "");
    style(
        "Figure",
        "Figure",
        "Normal",
        "Caption",
        &format!("<w:keepNext/><w:spacing w:before=\"{}\" w:after=\"{}\"/>{plain}", twips(size), twips(0.4 * size)),
        "",
    );
    style(
        "Caption",
        "caption",
        "Normal",
        "Normal",
        &format!("<w:spacing w:before=\"{}\" w:after=\"{}\"/>{plain}", twips(0.4 * size), twips(size)),
        "",
    );
    style(
        "SourceCode",
        "Source Code",
        "Normal",
        "",
        "<w:keepNext/><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F6F6F6\"/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"left\"/>",
        &format!(
            "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Courier New\"/><w:noProof/><w:sz w:val=\"{}\"/>",
            half(0.85 * size)
        ),
    );
    // Word's own name for a quotation: indented on both sides.
    style("Quote", "Quote", "Normal", "Normal", "<w:ind w:left=\"720\" w:right=\"720\" w:firstLine=\"0\"/>", "");
    style(
        "TableText",
        "Table Text",
        "Normal",
        "",
        "<w:spacing w:before=\"40\" w:after=\"40\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"left\"/>",
        "",
    );
    style(
        "ListParagraph",
        "List Paragraph",
        "Normal",
        "",
        &format!(
            "<w:spacing w:after=\"{}\"/><w:ind w:firstLine=\"0\"/><w:contextualSpacing/>",
            twips(0.5 * after.max(0.3 * size))
        ),
        "",
    );
    style(
        "FootnoteText",
        "footnote text",
        "Normal",
        "",
        "<w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/>",
        &format!("<w:sz w:val=\"{}\"/>", half(0.85 * size)),
    );
    style(
        "EndnoteText",
        "endnote text",
        "Normal",
        "",
        "<w:spacing w:after=\"60\" w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/>",
        &format!("<w:sz w:val=\"{}\"/>", half(0.85 * size)),
    );
    style(
        "Bibliography",
        "Bibliography",
        "Normal",
        "",
        &format!(
            "<w:tabs><w:tab w:val=\"left\" w:pos=\"{0}\"/></w:tabs><w:spacing w:after=\"{1}\"/><w:ind w:left=\"{0}\" w:hanging=\"{0}\"/><w:jc w:val=\"left\"/>",
            twips(2.4 * size),
            twips(0.4 * size)
        ),
        "",
    );
    let width = layout.text_width();
    let tabs = format!(
        "<w:tabs><w:tab w:val=\"center\" w:pos=\"{}\"/><w:tab w:val=\"right\" w:pos=\"{}\"/></w:tabs><w:spacing w:after=\"0\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"left\"/>",
        twips(width / 2.0),
        twips(width)
    );
    // Tables of contents: the title, not in the contents itself, and the
    // entries by level, with a dotted leader to the page.
    style(
        "TOCHeading",
        "TOC Heading",
        "Normal",
        "Normal",
        &format!(
            "<w:keepNext/><w:spacing w:before=\"{}\" w:after=\"{}\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"left\"/>",
            twips(layout.heading_above),
            twips(layout.heading_below)
        ),
        &format!("{heading_font}{bold}<w:sz w:val=\"{}\"/>", half(layout.heading_sizes[0])),
    );
    let leader =
        format!("<w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"{}\"/></w:tabs>", twips(layout.text_width()));
    for level in 1..=3usize {
        style(
            &format!("TOC{level}"),
            &format!("toc {level}"),
            "Normal",
            "Normal",
            &format!(
                "{leader}<w:spacing w:after=\"{}\"/><w:ind w:left=\"{}\" w:firstLine=\"0\"/><w:jc w:val=\"left\"/>",
                twips(0.3 * size),
                twips(1.5 * size * (level - 1) as f64)
            ),
            "",
        );
    }
    style(
        "TableofFigures",
        "table of figures",
        "Normal",
        "Normal",
        &format!(
            "{leader}<w:spacing w:after=\"{}\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"left\"/>",
            twips(0.3 * size)
        ),
        "",
    );
    style("Header", "header", "Normal", "", &tabs, "");
    style("Footer", "footer", "Normal", "", &tabs, "");
    style(
        "CommentText",
        "annotation text",
        "Normal",
        "",
        "<w:spacing w:after=\"0\"/><w:ind w:firstLine=\"0\"/>",
        "<w:sz w:val=\"20\"/>",
    );
    out += "<w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:uiPriority w:val=\"99\"/><w:unhideWhenUsed/><w:rPr><w:color w:val=\"1F4E9A\"/><w:u w:val=\"single\"/></w:rPr></w:style>";
    out += "<w:style w:type=\"character\" w:styleId=\"CommentReference\"><w:name w:val=\"annotation reference\"/><w:rPr><w:sz w:val=\"16\"/></w:rPr></w:style>";
    out += "<w:style w:type=\"character\" w:styleId=\"FootnoteReference\"><w:name w:val=\"footnote reference\"/><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr></w:style>";
    out += "<w:style w:type=\"character\" w:styleId=\"EndnoteReference\"><w:name w:val=\"endnote reference\"/><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr></w:style>";
    // The paragraph styles of the document's own, as they are in Normal:
    // the look is the document's (its Typst), Word's is set in Word.
    for id in own {
        if !out.contains(&format!("w:styleId=\"{id}\"")) {
            let _ = write!(
                out,
                "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{id}\"><w:name w:val=\"{id}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"{id}\"/><w:qFormat/></w:style>"
            );
        }
    }
    // Its character styles, plain likewise.
    for (name, id) in chars {
        if !out.contains(&format!("w:styleId=\"{id}\"")) {
            let _ = write!(
                out,
                "<w:style w:type=\"character\" w:customStyle=\"1\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:qFormat/></w:style>"
            );
        }
    }
    out += "</w:styles>";
    out
}

/// A language tag as Word writes it, with its region: `fr` is `fr-FR`.
fn word_language(language: &str) -> Option<String> {
    let mut parts = language.trim().split(['-', '_']);
    let main = parts.next().filter(|p| (2..=3).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphabetic()))?;
    let main = main.to_lowercase();
    let region = match parts.next() {
        Some(region) if region.len() == 2 && region.chars().all(|c| c.is_ascii_alphabetic()) => region.to_uppercase(),
        _ => match main.as_str() {
            "en" => "US".into(),
            "pt" => "BR".into(),
            "sv" => "SE".into(),
            "da" => "DK".into(),
            "ja" => "JP".into(),
            "zh" => "CN".into(),
            "ko" => "KR".into(),
            "el" => "GR".into(),
            "cs" => "CZ".into(),
            "uk" => "UA".into(),
            other => other.to_uppercase(),
        },
    };
    Some(format!("{main}-{region}"))
}

/// The numbering: the headings (1), the bullets (2), and one instance
/// for each ordered list, which starts at 1.
pub fn numbering(layout: &Layout, language: &str, ordered_lists: &[[u32; 6]]) -> String {
    let mut out = format!("{HEAD}<w:numbering {W}>");
    // The headings: 1, 1.1, 1.1.1, with the full stop of the layout.
    let stop = if layout.heading_numbering.trim().ends_with('.') { "." } else { "" };
    // Each level's numerals, as the pattern has them (`I.A.1`).
    let symbols: Vec<char> =
        layout.heading_numbering.chars().filter(|c| matches!(c, '1' | 'a' | 'A' | 'i' | 'I')).collect();
    let format = |level: usize| match symbols.get(level).or(symbols.last()) {
        Some('a') => "lowerLetter",
        Some('A') => "upperLetter",
        Some('i') => "lowerRoman",
        Some('I') => "upperRoman",
        _ => "decimal",
    };
    out += "<w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"multilevel\"/>";
    for level in 0..3 {
        let mut text: String = (1..=level + 1).map(|i| format!("%{i}")).collect::<Vec<_>>().join(".");
        // Chapters: "Chapter 1" before their titles.
        if level == 0 && layout.chapters {
            text = format!("{} %1", deck_core::paper::chapter_word(language));
        }
        let _ = write!(
            out,
            "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{}\"/><w:pStyle w:val=\"Heading{}\"/><w:suff w:val=\"space\"/><w:lvlText w:val=\"{text}{stop}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"0\" w:firstLine=\"0\"/></w:pPr></w:lvl>",
            format(level),
            level + 1
        );
    }
    out += "</w:abstractNum>";
    let step = 1.6 * layout.size;
    let indent = |level: usize| {
        format!(
            "<w:pPr><w:ind w:left=\"{}\" w:hanging=\"{}\"/></w:pPr>",
            twips(step * (level as f64 + 1.0)),
            twips(step)
        )
    };
    out += "<w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"hybridMultilevel\"/>";
    for level in 0..6usize {
        let mark = ["•", "‣", "–"][level % 3];
        let _ = write!(
            out,
            "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"{mark}\"/><w:lvlJc w:val=\"left\"/>{}</w:lvl>",
            indent(level)
        );
    }
    out += "</w:abstractNum><w:abstractNum w:abstractNumId=\"2\"><w:multiLevelType w:val=\"hybridMultilevel\"/>";
    // Numbered lists: each level's numeral and what is around it.
    let (prefix, symbols, suffix) = layout.list_label_parts();
    for level in 0..6usize {
        let format = match symbols.get(level).or(symbols.last()) {
            Some('a') => "lowerLetter",
            Some('A') => "upperLetter",
            Some('i') => "lowerRoman",
            Some('I') => "upperRoman",
            _ => "decimal",
        };
        let _ = write!(
            out,
            "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/><w:lvlText w:val=\"{}%{}{}\"/><w:lvlJc w:val=\"left\"/>{}</w:lvl>",
            xml(&prefix),
            level + 1,
            xml(&suffix),
            indent(level)
        );
    }
    out += "</w:abstractNum>";
    // The sections of the appendices: A, A.1, A.1.1.
    out += "<w:abstractNum w:abstractNumId=\"3\"><w:multiLevelType w:val=\"multilevel\"/>";
    for level in 0..3 {
        let text: String = (1..=level + 1).map(|i| format!("%{i}")).collect::<Vec<_>>().join(".");
        let format = if level == 0 { "upperLetter" } else { "decimal" };
        let _ = write!(
            out,
            "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/><w:suff w:val=\"space\"/><w:lvlText w:val=\"{text}{stop}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"0\" w:firstLine=\"0\"/></w:pPr></w:lvl>"
        );
    }
    out += "</w:abstractNum>";
    out += "<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num><w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num>";
    for (i, starts) in ordered_lists.iter().enumerate() {
        let _ = write!(out, "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"2\"/>", super::FIRST_ORDERED + i);
        for (level, start) in starts.iter().enumerate() {
            let _ =
                write!(out, "<w:lvlOverride w:ilvl=\"{level}\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride>");
        }
        out += "</w:num>";
    }
    let _ = write!(out, "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"3\"/></w:num>", super::APPENDICES);
    out += "</w:numbering>";
    out
}

/// Writes the parts as a zip, the content types first.
pub fn write_package(out: &Path, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in files {
        zip.start_file(name.as_str(), options).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// The document with each section numbering its footnotes so
/// (`<w:footnotePr>` after its heads and feet, where Word's schema has it;
/// LibreOffice reads it there only).
pub fn footnote_format(document: &str, format: &str) -> String {
    let mut out = String::with_capacity(document.len() + 64);
    let mut rest = document;
    while let Some(at) = rest.find("<w:sectPr") {
        let after = &rest[at + "<w:sectPr".len()..];
        let Some(end) = after.find('>') else { break };
        let is_section = after.starts_with([' ', '>']);
        let mut cut = at + "<w:sectPr".len() + end + 1;
        if !is_section || after[..end].ends_with('/') {
            out.push_str(&rest[..cut]);
            rest = &rest[cut..];
            continue;
        }
        // Past the heads and feet.
        while ["<w:headerReference", "<w:footerReference"].iter().any(|t| rest[cut..].starts_with(t)) {
            match rest[cut..].find("/>") {
                Some(close) => cut += close + 2,
                None => break,
            }
        }
        out.push_str(&rest[..cut]);
        let _ = write!(out, "<w:footnotePr><w:numFmt w:val=\"{format}\"/></w:footnotePr>");
        rest = &rest[cut..];
    }
    out.push_str(rest);
    out
}
