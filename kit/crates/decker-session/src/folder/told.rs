//! What a picture says of itself: its author, its license, its description, as cameras, photo agencies and drawing
//! programs write them in the file.
//!
//! They are read to start the caption and the credit of a picture (`docs/dev/architecture/pictures.md`), only when the
//! person asks, and nothing is ever written in a picture. Three things hold them, one inside the other's
//! file as programs went along:
//!
//! - **XMP**, a small XML text, in JPEG, PNG and WebP pictures, and in the metadata of an SVG drawing: the most complete;
//! - **IPTC**, numbered fields of the press, in a JPEG picture that went through Photoshop;
//! - **EXIF**, numbered fields of the camera, and the named texts of a PNG.
//!
//! A field is taken from the first of the three that has it. A file that is cut or badly made gives what could be read:
//! every reading is within bounds, and a wrong length ends it.

use decker_doc::{Credit, PictureInfo};
use decker_text::Text;
use roxmltree::Document;

/// The names of XML the fields of XMP are in.
const DC: &str = "http://purl.org/dc/elements/1.1/";
/// The rights of a picture, in XMP.
const RIGHTS: &str = "http://ns.adobe.com/xap/1.0/rights/";
/// The fields of Creative Commons, in XMP; Inkscape writes the second in its drawings.
const COMMONS: [&str; 2] = ["http://creativecommons.org/ns#", "http://web.resource.org/cc/"];
/// The names of RDF, the frame of XMP.
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

/// What a file says, before it is put in the fields of a picture.
#[derive(Debug, Default, PartialEq)]
struct Told {
    /// Who made it.
    author: String,
    /// The conditions of its use.
    license: String,
    /// The line of its copyright, which may name the author or not.
    copyright: String,
    /// The page that describes it.
    link: String,
    /// What it shows.
    description: String,
}

impl Told {
    /// Takes from another what is not known yet.
    fn or(&mut self, other: Told) {
        for (mine, theirs) in [
            (&mut self.author, other.author),
            (&mut self.license, other.license),
            (&mut self.copyright, other.copyright),
            (&mut self.link, other.link),
            (&mut self.description, other.description),
        ] {
            if mine.is_empty() {
                *mine = theirs.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string();
            }
        }
    }
}

/// What a picture says of itself, as the start of what the document says of it; `None` when it says
/// nothing. `file` is its name in the document.
pub(super) fn picture_says(file: &str, bytes: &[u8]) -> Option<PictureInfo> {
    let mut told = Told::default();
    if bytes.starts_with(b"\xFF\xD8") {
        from_jpeg(bytes, &mut told);
    } else if bytes.starts_with(b"\x89PNG\r\n\x1A\n") {
        from_png(bytes, &mut told);
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        from_webp(bytes, &mut told);
    } else if file.to_lowercase().ends_with(".svg") {
        told.or(xmp(&String::from_utf8_lossy(bytes)));
    }
    let Told { mut author, mut license, copyright, link, description } = told;
    if author.is_empty() {
        author = copyright;
    } else if license.is_empty() && !copyright.contains(&author) {
        // "© Ifremer 2019" beside the name of the photographer.
        license = copyright;
    }
    // "OLYMPUS DIGITAL CAMERA": what some cameras write for a description.
    let camera = description.is_ascii() && !description.contains(|c: char| c.is_ascii_lowercase());
    let caption = if camera { Text::new() } else { Text::plain(&description) };
    let link = if link.starts_with("http") { link } else { String::new() };
    let info = PictureInfo {
        file: file.to_string(),
        caption,
        credit: Credit { author, license, link },
        ..PictureInfo::default()
    };
    (!info.caption.is_empty() || !info.credit.is_empty()).then_some(info)
}

/// The segments before the pixels of a JPEG picture: two bytes for the kind, two for the length.
fn from_jpeg(bytes: &[u8], told: &mut Told) {
    let (mut exif, mut iptc) = (Told::default(), Told::default());
    let mut at = 2;
    while let Some(&[0xFF, kind, high, low]) = bytes.get(at..at + 4) {
        let length = usize::from(u16::from_be_bytes([high, low]));
        let Some(content) = bytes.get(at + 4..at + 2 + length) else { break };
        if let Some(text) = content.strip_prefix(b"http://ns.adobe.com/xap/1.0/\0").filter(|_| kind == 0xE1) {
            told.or(xmp(&String::from_utf8_lossy(text)));
        } else if let Some(fields) = content.strip_prefix(b"Exif\0\0").filter(|_| kind == 0xE1) {
            exif = self::exif(fields);
        } else if let Some(blocks) = content.strip_prefix(b"Photoshop 3.0\0").filter(|_| kind == 0xED) {
            iptc = self::iptc(blocks);
        } else if kind == 0xDA {
            break; // The pixels.
        }
        at += 2 + length;
    }
    told.or(iptc);
    told.or(exif);
}

/// The chunks of a PNG picture: four bytes for the length, four for the kind, the content, four to check it.
fn from_png(bytes: &[u8], told: &mut Told) {
    let mut rest = Told::default();
    let mut at = 8;
    while let Some(length) = number(bytes, at, 4, true) {
        let (Some(kind), Some(content)) = (bytes.get(at + 4..at + 8), bytes.get(at + 8..at + 8 + length)) else {
            break;
        };
        match kind {
            b"eXIf" => rest.or(exif(content)),
            b"tEXt" | b"iTXt" => {
                let mut parts = content.splitn(2, |byte| *byte == 0);
                let (name, text) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
                let text = if kind == b"iTXt" { international(text) } else { latin(text) };
                match name {
                    b"XML:com.adobe.xmp" => told.or(xmp(&text)),
                    b"Author" => rest.or(Told { author: text, ..Told::default() }),
                    b"Copyright" => rest.or(Told { copyright: text, ..Told::default() }),
                    b"Description" => rest.or(Told { description: text, ..Told::default() }),
                    _ => {}
                }
            }
            _ => {}
        }
        at += 12 + length;
    }
    told.or(rest);
}

/// The text of an `iTXt` chunk, after its name: whether it is compressed (then it is left), how, the language, the
/// name in that language, the text.
fn international(content: &[u8]) -> String {
    match content {
        [0, _, rest @ ..] => {
            let text = rest.splitn(3, |byte| *byte == 0).nth(2).unwrap_or_default();
            String::from_utf8_lossy(text).into_owned()
        }
        _ => String::new(),
    }
}

/// The chunks of a WebP picture: four bytes for the kind, four for the length, the content, up to an even length.
fn from_webp(bytes: &[u8], told: &mut Told) {
    let mut rest = Told::default();
    let mut at = 12;
    while let Some(length) = number(bytes, at + 4, 4, false) {
        let Some(content) = bytes.get(at + 8..at + 8 + length) else { break };
        match &bytes[at..at + 4] {
            b"XMP " => told.or(xmp(&String::from_utf8_lossy(content))),
            b"EXIF" => rest.or(exif(content.strip_prefix(b"Exif\0\0").unwrap_or(content))),
            _ => {}
        }
        at += 8 + length + length % 2;
    }
    told.or(rest);
}

/// A number of some bytes at a place, the largest digits first or last; `None` past the end.
fn number(bytes: &[u8], at: usize, length: usize, largest_first: bool) -> Option<usize> {
    let digits = bytes.get(at..at.checked_add(length)?)?.iter().map(|byte| usize::from(*byte));
    let join = |all: usize, digit: usize| (all << 8) | digit;
    Some(if largest_first { digits.fold(0, join) } else { digits.rev().fold(0, join) })
}

/// The text of an old field, which says nothing of its letters: UTF-8 when it is that, else those of Western Europe.
fn latin(text: &[u8]) -> String {
    match std::str::from_utf8(text) {
        Ok(text) => text.to_string(),
        Err(_) => text.iter().map(|byte| char::from(*byte)).collect(),
    }
}

/// The first list of fields of EXIF data: the artist, the copyright, the description.
fn exif(bytes: &[u8]) -> Told {
    let largest_first = bytes.starts_with(b"MM");
    let read = |at: usize, length: usize| number(bytes, at, length, largest_first);
    let mut told = Told::default();
    let Some((list, count)) = read(4, 4).and_then(|list| Some((list, read(list, 2)?))) else { return told };
    for rank in 0..count {
        // Twelve bytes: which field, the kind of its content, how many, the content or where it is.
        let at = list + 2 + rank * 12;
        let (Some(field), Some(kind), Some(length)) = (read(at, 2), read(at + 2, 2), read(at + 4, 4)) else { break };
        let into = match field {
            0x010E => &mut told.description,
            0x013B => &mut told.author,
            0x8298 => &mut told.copyright,
            _ => continue,
        };
        let from = if length <= 4 { Some(at + 8) } else { read(at + 8, 4) };
        let text = from.and_then(|from| bytes.get(from..from.checked_add(length)?)).filter(|_| kind == 2);
        // The copyright may have two, of the photographer and of the editor, with a zero between them.
        let text = text.and_then(|text| text.split(|byte| *byte == 0).find(|part| !part.trim_ascii().is_empty()));
        *into = latin(text.unwrap_or_default()).trim().to_string();
    }
    told
}

/// The fields of the press, in the blocks Photoshop keeps in a JPEG picture.
fn iptc(blocks: &[u8]) -> Told {
    let mut told = Told::default();
    let mut at = 0;
    // `8BIM`, the number of the block, its name (its length first, even in all), its length, its content.
    while blocks.get(at..at + 4) == Some(b"8BIM") {
        let Some(name) = number(blocks, at + 6, 1, true) else { break };
        let start = at + 6 + (name + 2) / 2 * 2;
        let Some(length) = number(blocks, start, 4, true) else { break };
        let Some(content) = blocks.get(start + 4..start + 4 + length) else { break };
        if blocks.get(at + 4..at + 6) == Some(&[4, 4]) {
            press(content, &mut told);
        }
        at = start + 4 + length + length % 2;
    }
    told
}

/// The fields of one block of the press: `1C 02`, the number of the field, its length, its content.
fn press(content: &[u8], told: &mut Told) {
    let mut at = 0;
    while let (Some(&[0x1C, group, field]), Some(length)) = (content.get(at..at + 3), number(content, at + 3, 2, true))
    {
        let Some(text) = content.get(at + 5..at + 5 + length) else { break };
        let text = latin(text).trim().to_string();
        match (group, field) {
            // A picture of two photographers has the field twice.
            (2, 80) if !told.author.is_empty() => told.author.push_str(&format!(", {text}")),
            (2, 80) => told.author = text,
            (2, 116) => told.copyright = text,
            (2, 120) => told.description = text,
            _ => {}
        }
        at += 5 + length;
    }
}

/// The fields of XMP, or of the metadata of an SVG drawing, which is written in the same way.
fn xmp(text: &str) -> Told {
    // What is around the XML of XMP is not XML: a line that says where it starts, room to write more.
    let text = text.trim_matches(|c: char| c == '\0' || c == '\u{FEFF}' || c.is_whitespace());
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let Ok(tree) = Document::parse_with_options(text, options) else { return Told::default() };
    // A field is an element or an attribute; several values (authors, languages) are items of a list.
    let field = |space: &str, name: &str| -> Vec<String> {
        let nodes = tree.descendants().filter(|node| in_metadata(*node));
        for node in nodes {
            if node.has_tag_name((space, name)) {
                let items = node.descendants().filter(|item| item.has_tag_name((RDF, "li")));
                let mut values: Vec<String> = items.filter_map(|item| item.text()).map(tidy).collect();
                if values.is_empty() {
                    let inside = node.descendants().filter(roxmltree::Node::is_text).filter_map(|node| node.text());
                    values = vec![tidy(&inside.collect::<String>())];
                }
                if let Some(address) = node.attribute((RDF, "resource")) {
                    values.push(address.to_string());
                }
                values.retain(|value| !value.is_empty());
                if !values.is_empty() {
                    return values;
                }
            } else if let Some(value) = node.attribute((space, name)).filter(|value| !value.trim().is_empty()) {
                return vec![tidy(value)];
            }
        }
        Vec::new()
    };
    let first = |space: &str, name: &str| field(space, name).into_iter().next().unwrap_or_default();
    let commons = |name: &str| COMMONS.iter().map(|space| first(space, name)).find(|found| !found.is_empty());
    let deed = commons("license").unwrap_or_default();
    let mut license = commons_name(&deed).unwrap_or_default();
    if license.is_empty() {
        license = first(RIGHTS, "UsageTerms");
    }
    Told {
        author: field(DC, "creator").join(", "),
        license,
        copyright: first(DC, "rights"),
        link: commons("attributionURL").unwrap_or_else(|| first(RIGHTS, "WebStatement")),
        description: first(DC, "description"),
    }
}

/// Whether an element is in the frame of the metadata: an SVG drawing may hold the pages of anything.
fn in_metadata(node: roxmltree::Node<'_, '_>) -> bool {
    node.is_element() && node.ancestors().any(|above| above.has_tag_name((RDF, "RDF")))
}

/// Words on one line: a description may be cut in lines by the program that wrote it.
fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The short name of a Creative Commons license, from the address of its page: `CC BY-SA 4.0`.
fn commons_name(address: &str) -> Option<String> {
    let mut parts = address.split("creativecommons.org/").nth(1)?.split('/');
    let (family, kind) = (parts.next()?, parts.next()?);
    let version = parts.next().unwrap_or_default();
    match (family, kind) {
        ("licenses", _) => Some(format!("CC {} {version}", kind.to_uppercase()).trim().to_string()),
        ("publicdomain", "zero") => Some(format!("CC0 {version}").trim().to_string()),
        ("publicdomain", _) => Some(String::from("Public domain")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The XMP a photo agency writes.
    const XMP: &str = r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:cc="http://creativecommons.org/ns#"
  xmlns:xmpRights="http://ns.adobe.com/xap/1.0/rights/" xmpRights:WebStatement="https://example.org/tank">
<dc:creator><rdf:Seq><rdf:li>Ana Le Gall</rdf:li><rdf:li>Ben Ito</rdf:li></rdf:Seq></dc:creator>
<dc:description><rdf:Alt><rdf:li xml:lang="x-default">The wave
  tank.</rdf:li></rdf:Alt></dc:description>
<cc:license rdf:resource="https://creativecommons.org/licenses/by-sa/4.0/"/>
</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>"#;

    /// EXIF data with an artist, a copyright and what a camera writes for a description.
    fn exif_data() -> Vec<u8> {
        let texts = [(0x010E_u16, "OLYMPUS DIGITAL CAMERA\0"), (0x013B, "Zoé Marc\0"), (0x8298, "© Ifremer\0")];
        let mut data = b"MM\0*\0\0\0\x08\0\x03".to_vec();
        let mut at = u32::try_from(10 + texts.len() * 12 + 4).expect("short");
        for (field, text) in texts {
            let length = u32::try_from(text.len()).expect("short");
            data.extend(field.to_be_bytes());
            data.extend([0, 2]);
            data.extend(length.to_be_bytes());
            data.extend(at.to_be_bytes());
            at += length;
        }
        data.extend([0; 4]);
        texts.iter().for_each(|(_, text)| data.extend(text.as_bytes()));
        data
    }

    /// The fields of the press, as Photoshop keeps them, after another block.
    fn iptc_data() -> Vec<u8> {
        let mut fields = Vec::new();
        for (field, text) in [(80, "Ana"), (80, "Ben"), (120, "A tank.")] {
            fields.extend([0x1C, 2, field, 0, u8::try_from(text.len()).expect("short")]);
            fields.extend(text.as_bytes());
        }
        let mut data = b"8BIM\x04\x0C\0\0\0\0\0\x03abc\0".to_vec();
        data.extend(b"8BIM\x04\x04\0\0\0\0\0");
        data.push(u8::try_from(fields.len()).expect("short"));
        data.extend(fields);
        data
    }

    /// A JPEG picture with these segments.
    fn jpeg(segments: &[(u8, &[u8], &[u8])]) -> Vec<u8> {
        let mut picture = b"\xFF\xD8".to_vec();
        for (kind, name, content) in segments {
            picture.extend([0xFF, *kind]);
            picture.extend(u16::try_from(name.len() + content.len() + 2).expect("short").to_be_bytes());
            picture.extend(*name);
            picture.extend(*content);
        }
        picture.extend(b"\xFF\xDA\0\x02pixels");
        picture
    }

    /// The author, license, link and caption a picture gives.
    fn said(file: &str, bytes: &[u8]) -> [String; 4] {
        let info = picture_says(file, bytes).expect("it says something");
        [info.credit.author, info.credit.license, info.credit.link, info.caption.to_plain()]
    }

    #[test]
    fn a_photograph_says_who_made_it() {
        let all = ["Ana Le Gall, Ben Ito", "CC BY-SA 4.0", "https://example.org/tank", "The wave tank."];
        let xap: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
        let (exif, iptc) = (exif_data(), iptc_data());
        // XMP is taken before the others, wherever it is.
        let whole = jpeg(&[(0xE1, b"Exif\0\0", &exif), (0xE1, xap, XMP.as_bytes())]);
        assert_eq!(said("a.jpg", &whole), all);
        // What a camera wrote: its description is no description.
        assert_eq!(said("a.jpg", &jpeg(&[(0xE1, b"Exif\0\0", &exif)])), ["Zoé Marc", "© Ifremer", "", ""]);
        assert_eq!(said("a.jpg", &jpeg(&[(0xED, b"Photoshop 3.0\0", &iptc)])), ["Ana, Ben", "", "", "A tank."]);
        assert_eq!(picture_says("a.jpg", &jpeg(&[])), None);
    }

    #[test]
    fn png_webp_and_svg_pictures_say_it_too() {
        let mut png = b"\x89PNG\r\n\x1A\n".to_vec();
        for (kind, content) in
            [(b"tEXt", &b"Author\0Zo\xE9"[..]), (b"iTXt", "Copyright\0\0\0\0\0© Zoé 2019".as_bytes())]
        {
            png.extend(u32::try_from(content.len()).expect("short").to_be_bytes());
            png.extend(kind);
            png.extend(content);
            png.extend([0; 4]);
        }
        // A copyright that names the author again adds nothing.
        assert_eq!(said("a.png", &png), ["Zoé", "", "", ""]);
        let mut webp = b"RIFF\0\0\0\0WEBPXMP ".to_vec();
        webp.extend(u32::try_from(XMP.len()).expect("short").to_le_bytes());
        webp.extend(XMP.as_bytes());
        assert_eq!(said("a.webp", &webp)[1], "CC BY-SA 4.0");
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:dc="http://purl.org/dc/elements/1.1/"
            xmlns:cc="http://creativecommons.org/ns#" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
            <dc:creator>Nobody</dc:creator><metadata><rdf:RDF><cc:Work>
            <dc:creator><cc:Agent><dc:title>Ana</dc:title></cc:Agent></dc:creator></cc:Work></rdf:RDF></metadata></svg>"#;
        assert_eq!(said("a.svg", svg.as_bytes()), ["Ana", "", "", ""]);
    }

    #[test]
    fn a_picture_cut_anywhere_is_read_without_fault() {
        let (exif, iptc) = (exif_data(), iptc_data());
        let whole = jpeg(&[(0xE1, b"Exif\0\0", &exif), (0xED, b"Photoshop 3.0\0", &iptc)]);
        for end in 0..whole.len() {
            picture_says("a.jpg", &whole[..end]);
            // The lengths are those of the whole: they lead past the end.
            self::exif(&exif[..end.min(exif.len())]);
            self::iptc(&iptc[..end.min(iptc.len())]);
        }
        for byte in 0..exif.len() {
            let mut wrong = exif.clone();
            wrong[byte] = 0xFF;
            self::exif(&wrong);
        }
    }

    #[test]
    fn licenses_have_their_usual_names() {
        let page = "http://creativecommons.org/publicdomain/zero/1.0/";
        assert_eq!(commons_name(page).as_deref(), Some("CC0 1.0"));
        assert_eq!(commons_name("https://example.org/licenses/by/4.0"), None);
    }
}
