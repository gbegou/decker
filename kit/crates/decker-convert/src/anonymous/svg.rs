//! SVG drawings without what the drawing program says of its user.
//!
//! Inkscape writes the name of the file, the folder the last export went to, and sometimes the
//! author; Illustrator puts the whole of its own file in. All of it stands in elements and
//! attributes of its own namespaces, in `metadata` and in comments. They are cut out of the text;
//! the rest is not written anew, so that the drawing cannot change.

use std::ops::Range;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;

/// The namespaces of drawing programs and of what describes a file, by a part of their names.
const ADDED: [&str; 5] = ["inkscape.org", "sodipodi", "ns.adobe.com", "rdf-syntax", "purl.org/dc"];

/// Whether a namespace is one of a drawing program.
fn is_added(namespace: Option<&str>) -> bool {
    namespace.is_some_and(|namespace| ADDED.iter().any(|added| namespace.contains(added)))
}

/// The drawing, without it. The photographs inside are cleaned too.
pub(super) fn clean(content: &[u8]) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(content).map_err(|_| "it is not written in UTF-8")?;
    // With names of its own for pieces of text, a place in the tree is not one in the file.
    if text.contains("<!ENTITY") {
        return Err(String::from("it defines entities"));
    }
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..roxmltree::ParsingOptions::default() };
    let tree = roxmltree::Document::parse_with_options(text, options).map_err(|error| error.to_string())?;
    let mut cuts: Vec<Range<usize>> = Vec::new();
    for node in tree.root().descendants() {
        let element = node.is_element() && node != tree.root_element();
        if node.is_comment()
            || (element && (node.tag_name().name() == "metadata" || is_added(node.tag_name().namespace())))
        {
            cuts.push(node.range());
        }
        cuts.extend(node.attributes().filter(|one| is_added(one.namespace())).map(|one| one.range()));
    }
    cuts.sort_by_key(|cut| cut.start);
    let mut clean = String::with_capacity(text.len());
    let mut at = 0;
    for cut in cuts {
        // An attribute of an element that is cut already lies before `at`.
        if cut.start >= at {
            clean.push_str(&text[at..cut.start]);
            at = cut.end;
        }
    }
    clean.push_str(&text[at..]);
    photographs(&clean).map(String::into_bytes)
}

/// The text of an SVG with the photographs written in it (`data:image/jpeg;base64,…`) cleaned.
fn photographs(text: &str) -> Result<String, String> {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("data:image/") {
        let (before, address) = rest.split_at(start);
        clean.push_str(before);
        let end = address.find(['"', '\'', ')']).unwrap_or(address.len());
        let (address, after) = address.split_at(end);
        clean.push_str(&photograph(address)?);
        rest = after;
    }
    clean.push_str(rest);
    Ok(clean)
}

/// One address that holds a picture, the picture cleaned.
fn photograph(address: &str) -> Result<String, String> {
    let is_picture = |kinds: &[&str]| kinds.iter().any(|kind| address.starts_with(&format!("data:image/{kind}")));
    let unknown = || String::from("it holds a picture that could not be read");
    let (head, data) = address.split_once(";base64,").ok_or_else(unknown)?;
    let data: String = data.replace("&#10;", "").replace("&#xA;", "").split_whitespace().collect();
    let bytes = STANDARD.decode(data).map_err(|_| unknown())?;
    let bytes = if is_picture(&["jpeg", "jpg"]) {
        decker_typeset::clean_photograph(&bytes)
    } else if is_picture(&["png"]) {
        super::pictures::png(&bytes)?
    } else if is_picture(&["gif"]) {
        super::pictures::gif(&bytes)?
    } else if is_picture(&["webp"]) {
        super::pictures::webp(&bytes)?
    } else if is_picture(&["svg"]) {
        clean(&bytes)?
    } else {
        return Err(unknown());
    };
    Ok(format!("{head};base64,{}", STANDARD.encode(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_drawing_program_adds_is_cut_and_the_drawing_is_not_touched() {
        let photograph = STANDARD.encode(b"\xFF\xD8\xFF\xFE\0\x05Ana\xFF\xD9");
        let drawing = format!(
            r##"<?xml version="1.0"?>
<!-- Drawn by Ana -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
  xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" xmlns:s="http://sodipodi.sourceforge.net/DTD/x.dtd"
  width="10" s:docname="ana.svg" inkscape:export-filename="/home/ana/a.png" height="10">
  <s:namedview id="n" inkscape:zoom="1"><inkscape:page author="Ana"/></s:namedview>
  <metadata><creator>Ana</creator></metadata>
  <g inkscape:label="Ana's layer" id="g"><path d="M0 0h9"/><use xlink:href="#g"/></g>
  <image href="data:image/jpeg;base64,{photograph}"/><image href="other.png"/>
</svg>"##
        );
        let clean = String::from_utf8(clean(drawing.as_bytes()).expect("cleaned")).expect("a text");
        assert!(!clean.to_lowercase().contains("ana"), "{clean}");
        assert!(!clean.contains(&photograph), "{clean}");
        assert!(clean.contains(r##"id="g"><path d="M0 0h9"/><use xlink:href="#g"/></g>"##), "{clean}");
        assert!(roxmltree::Document::parse(&clean).is_ok(), "{clean}");
    }

    #[test]
    fn a_drawing_that_cannot_be_read_is_not_called_clean() {
        let with = |inside: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>");
        for wrong in ["<g>", "<image href=\"data:image/tiff;base64,AAAA\"/>", "<image href=\"data:image/png,x\"/>"] {
            assert!(clean(with(wrong).as_bytes()).is_err(), "{wrong}");
        }
        assert!(clean(b"<!DOCTYPE svg [<!ENTITY a \"Ana\">]><svg/>").is_err());
    }
}
