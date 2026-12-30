//! What reads files from anybody, each as a function of bytes: what `cargo fuzz` calls again and again with bytes it
//! damages (`kit/fuzz/targets/`), and what a test of `decker-convert` calls with the files kept in `kit/fuzz/seeds/`.
//!
//! A reader may refuse any file. It must end soon, take little memory, not panic, and what it gives must be written and
//! read again. `docs/dev/building.md` says how to run this.

use std::io::{Cursor, Read as _, Write as _};
use std::path::PathBuf;
use std::sync::OnceLock;

use decker_convert::{from_docx, from_latex, from_pandoc, from_pptx, from_typst, html, latex, pandoc};
use decker_doc::Printed;

/// A reader: its name, which is that of its target and of its folder of seeds, and what it does with bytes.
pub type Reader = (&'static str, fn(&[u8]));

/// Every reader.
pub const READERS: [Reader; 13] = [
    ("word", word),
    ("powerpoint", powerpoint),
    ("metafile", metafile),
    ("latex", from_a_latex_file),
    ("pandoc", from_a_pandoc_file),
    ("typst", from_a_typst_file),
    ("html", from_a_web_page),
    ("document", document),
    ("slides", slides),
    ("bib", bibliography),
    ("container", container),
    ("notations", notations),
    ("code", code),
];

/// The samples of the typesetter, from whichever crate asks.
fn samples() -> PathBuf {
    let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let found =
        from.ancestors().map(|above| above.join("crates/decker-typeset/tests/samples")).find(|one| one.is_dir());
    found.expect("the samples are in the repository")
}

/// The parts of an Office file, by name.
type Parts = Vec<(String, Vec<u8>)>;

/// The parts of an archive, in order.
pub fn parts(bytes: &[u8]) -> Parts {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).expect("a zip");
    let read = |rank: usize| {
        let mut file = archive.by_index(rank).expect("a part");
        let mut content = Vec::new();
        file.read_to_end(&mut content).expect("read");
        (file.name().to_string(), content)
    };
    let count = zip::ZipArchive::new(Cursor::new(bytes)).expect("a zip").len();
    (0..count).map(read).collect()
}

/// An archive of these parts, not compressed: it is made for each input.
fn archive(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, content) in parts {
        zip.start_file(*name, options).expect("started");
        zip.write_all(content).expect("written");
    }
    zip.finish().expect("finished").into_inner()
}

/// The sample document as a Word file, by its parts.
pub fn word_parts() -> &'static Parts {
    static PARTS: OnceLock<Parts> = OnceLock::new();
    PARTS.get_or_init(|| {
        let text = std::fs::read_to_string(samples().join("everything.md")).expect("the sample is there");
        let document = decker_doc::format::read(&text, &Default::default()).expect("a document");
        parts(&decker_convert::docx::write(&Printed::of(&document), &samples()).expect("written").bytes)
    })
}

/// The sample presentation as a PowerPoint file, by its parts.
pub fn powerpoint_parts() -> &'static Parts {
    static PARTS: OnceLock<Parts> = OnceLock::new();
    PARTS.get_or_init(|| {
        let folder = samples().join("talk");
        let text = std::fs::read_to_string(folder.join("presentation.toml")).expect("the sample is there");
        let presentation = decker_slides::format::read(&text, &Default::default()).expect("a presentation");
        let printed = presentation.printed(decker_slides::SlidesPdf::Everything, decker_doc::Asked::default());
        parts(&decker_convert::pptx::write(&printed.expect("slides"), &folder).expect("written").bytes)
    })
}

/// The XML parts of a file, which an input stands for one of.
fn xml_parts(whole: &'static Parts) -> Vec<&'static str> {
    whole
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| name.ends_with(".xml") || name.ends_with(".rels"))
        .collect()
}

/// A file with one part replaced: the first line of the input is the name of the part, the rest is its content.
fn replaced(whole: &'static Parts, data: &[u8]) -> Vec<u8> {
    let end = data.iter().position(|byte| *byte == b'\n').unwrap_or(0);
    let (named, content) = (String::from_utf8_lossy(&data[..end]), data.get(end + 1..).unwrap_or_default());
    // A damaged name is still that of a part.
    let names = xml_parts(whole);
    let sum = named.bytes().map(usize::from).sum::<usize>();
    let name = names.iter().find(|name| **name == named).unwrap_or(&names[sum % names.len()]);
    let parts: Vec<(&str, &[u8])> = whole
        .iter()
        .map(|(own, before)| (own.as_str(), if own == name { content } else { before.as_slice() }))
        .collect();
    archive(&parts)
}

/// What an import gives can be kept: its text is written, and read again.
fn kept(document: &decker_doc::Document) {
    if let Ok(text) = decker_doc::format::write(document) {
        let _ = decker_doc::format::read(&text, &Default::default());
    }
}

/// A Word file.
fn word(data: &[u8]) {
    if let Ok(imported) = from_docx::read(&replaced(word_parts(), data)) {
        kept(&imported.document);
        imported.files.iter().for_each(|file| written(&file.name));
    }
}

/// A PowerPoint file.
fn powerpoint(data: &[u8]) {
    if let Ok(imported) = from_pptx::read(&replaced(powerpoint_parts(), data)) {
        let _ = decker_slides::format::write(&imported.presentation);
        imported.files.iter().for_each(|file| written(&file.name));
    }
}

/// A file an import writes in the folder of the document: its name stays in it.
fn written(name: &str) {
    let goes = |part: &str| part == ".." || part.contains(['\\', ':']);
    assert!(!name.starts_with('/') && !name.split('/').any(goes), "{name:?} leads out of the folder");
}

/// An SVG decker makes is well formed, runs nothing and asks for nothing.
fn harmless(svg: &str) {
    let tree = roxmltree::Document::parse(svg).expect("an SVG that is well formed");
    for node in tree.descendants().filter(roxmltree::Node::is_element) {
        assert!(!matches!(node.tag_name().name(), "script" | "foreignObject" | "iframe"), "a script in an SVG");
        for said in node.attributes() {
            let value = said.value();
            assert!(!said.name().starts_with("on"), "a script in an SVG");
            assert!(said.name() != "href" || value.starts_with('#') || value.starts_with("data:image/"), "{value}");
        }
    }
}

/// A picture of Windows (EMF or WMF), in a Word file.
fn metafile(data: &[u8]) {
    const BODY: &str = "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
        xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
        xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
        xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\" \
        xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:body><w:p><w:r><w:drawing>\
        <wp:inline><wp:extent cx=\"1000000\" cy=\"1000000\"/><wp:docPr id=\"1\" name=\"a\"/><a:graphic><a:graphicData>\
        <pic:pic><pic:blipFill><a:blip r:embed=\"p\"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:inline>\
        </w:drawing></w:r></w:p></w:body></w:document>";
    const LINKS: &str =
        "<Relationships><Relationship Id=\"p\" Type=\"x/image\" Target=\"media/a.emf\"/></Relationships>";
    let file = archive(&[
        ("word/document.xml", BODY.as_bytes()),
        ("word/_rels/document.xml.rels", LINKS.as_bytes()),
        ("word/media/a.emf", data),
    ]);
    let imported = from_docx::read(&file).expect("the file is sound, whatever its picture");
    // One that cannot be drawn is kept as it is, under its own name.
    for file in imported.files.iter().filter(|file| file.name.ends_with(".svg")) {
        harmless(std::str::from_utf8(&file.content).expect("text"));
    }
}

/// A LaTeX file, its macros and its notations.
fn from_a_latex_file(data: &[u8]) {
    let source = String::from_utf8_lossy(data);
    let _ = from_latex::read_macros(&source);
    kept(&from_latex::read(&source, "x.tex").document);
}

/// A Markdown file of pandoc.
fn from_a_pandoc_file(data: &[u8]) {
    kept(&from_pandoc::read(&String::from_utf8_lossy(data), "x.md").document);
}

/// A Typst file.
fn from_a_typst_file(data: &[u8]) {
    kept(&from_typst::read(&String::from_utf8_lossy(data), "x.typ").document);
}

/// A piece of a web page, or of Word, from the clipboard.
fn from_a_web_page(data: &[u8]) {
    let _ = html::write_blocks(&html::read_blocks(&String::from_utf8_lossy(data)));
}

/// A document, and what is written of it.
fn document(data: &[u8]) {
    let Ok(document) = decker_doc::format::read(&String::from_utf8_lossy(data), &Default::default()) else { return };
    kept(&document);
    let _ = latex::write(&Printed::of(&document));
    let _ = pandoc::write(&Printed::of(&document));
}

/// A presentation.
fn slides(data: &[u8]) {
    if let Ok(presentation) = decker_slides::format::read(&String::from_utf8_lossy(data), &Default::default()) {
        let _ = decker_slides::format::write(&presentation);
    }
}

/// A bibliography.
fn bibliography(data: &[u8]) {
    let source = String::from_utf8_lossy(data);
    let _ = decker_science::BibFile::parse(&source);
    assert_eq!(decker_science::bib::BibSource::parse(&source).text(), source, "what is not understood is kept");
}

/// The notations of a document.
fn notations(data: &[u8]) {
    let _ = decker_science::NotationSet::from_toml(&String::from_utf8_lossy(data));
}

/// A `.dkw` or `.dks` file. Nothing is written beside the folder it is unpacked in.
fn container(data: &[u8]) {
    let place = tempfile::tempdir().expect("a folder");
    let (file, folder) = (place.path().join("a.dkw"), place.path().join("in/folder"));
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::write(&file, data).expect("written");
    let _ = decker_container::peek(&file);
    let _ = decker_container::unpack(&file, &folder);
    let area = decker_container::Area::at(&place.path().join("area"));
    let _ = decker_container::recover(&area, &file, &place.path().join("in/folder/b.dkw"));
    let _ = std::fs::remove_dir_all(area.root());
    let names = |of: &std::path::Path| std::fs::read_dir(of).expect("listed").count();
    assert_eq!((names(place.path()), names(&place.path().join("in"))), (2, 1), "it wrote beside its folder");
}

/// Numbers that look random and are the same in every run (a "xorshift" generator): a test
/// that fails fails again.
pub struct Dice(pub u64);

impl Dice {
    /// A number under `limit`.
    pub fn under(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit.max(1) as u64) as usize
    }
}

/// A text with some pieces cut out, doubled or swapped: still nearly right, which goes
/// deeper into a reader than noise does.
pub fn mangled(text: &[u8], dice: &mut Dice) -> Vec<u8> {
    let mut out = text.to_vec();
    for _ in 0..1 + dice.under(6) {
        if out.is_empty() {
            break;
        }
        let from = dice.under(out.len());
        let to = (from + 1 + dice.under(60)).min(out.len());
        match dice.under(4) {
            0 => drop(out.drain(from..to)),
            1 => {
                let piece = out[from..to].to_vec();
                let at = dice.under(out.len());
                out.splice(at..at, piece);
            }
            2 => out.truncate(to),
            _ => {
                let signs = b"{}[]()$\\<>&\"'=#*_|`:\n";
                out[from] = signs[dice.under(signs.len())];
            }
        }
    }
    out
}

/// XML that is still well formed, with an element taken out or put elsewhere, or a value
/// changed: XML that is not well formed is refused at once and tests nothing more.
pub fn scrambled_xml(xml: &[u8], dice: &mut Dice) -> Vec<u8> {
    let text = String::from_utf8_lossy(xml).into_owned();
    let Ok(tree) = roxmltree::Document::parse(&text) else { return mangled(xml, dice) };
    let nodes: Vec<_> =
        tree.descendants().filter(|node| node.is_element() && node.parent_element().is_some()).collect();
    if nodes.is_empty() {
        return mangled(xml, dice);
    }
    let node = nodes[dice.under(nodes.len())];
    let other = nodes[dice.under(nodes.len())];
    let mut out = text.clone();
    match dice.under(4) {
        0 => out.replace_range(node.range(), ""),
        1 => out.insert_str(other.range().start, &text[node.range()]),
        2 => out.replace_range(node.range(), &text[other.range()]),
        _ => {
            let values: Vec<_> = nodes.iter().flat_map(|node| node.attributes()).map(|one| one.range_value()).collect();
            if !values.is_empty() {
                let strange = ["", "-1", "99999999999999999999", "0", "NaN", "é", "../../x", "4294967296", "1e300"];
                out.replace_range(values[dice.under(values.len())].clone(), strange[dice.under(strange.len())]);
            }
        }
    }
    out.into_bytes()
}

/// An input of a reader of Office files with its XML damaged, no longer than `most`; for `cargo fuzz`, whose own changes
/// give XML that is not well formed almost always.
#[allow(dead_code)] // The tests take the seeds as they are.
pub fn office_input(whole: &'static Parts, data: &[u8], most: usize, seed: u32) -> Vec<u8> {
    let mut dice = Dice(u64::from(seed) << 16 | 0x9e37);
    let names = xml_parts(whole);
    let end = data.iter().position(|byte| *byte == b'\n').unwrap_or(0);
    let mut out = data[..end].to_vec();
    let mut xml = data.get(end + 1..).unwrap_or_default().to_vec();
    if xml.is_empty() || dice.under(50) == 0 {
        let name = names[dice.under(names.len())];
        out = name.as_bytes().to_vec();
        xml = whole.iter().find(|(own, _)| own == name).map(|(_, content)| content.clone()).unwrap_or_default();
    }
    for _ in 0..1 + dice.under(4) {
        xml = scrambled_xml(&xml, &mut dice);
    }
    out.push(b'\n');
    out.extend(xml);
    out.truncate(most);
    out
}

/// Pieces of Typst for [`code`]: what the typesetter lets through, which the damage would seldom find by itself.
const TYPST: [&str; 72] = [
    "#block(width: 100%)[",
    "#box(inset: 3pt)[",
    "#grid(columns: 3)[",
    "#table(columns: 2)[a][",
    "#stack(dir: ltr)[",
    "#rect[",
    "#circle(radius: 9pt)[",
    "#place(top)[",
    "#move(dx: 2pt)[",
    "#rotate(9deg)[",
    "#scale(50%)[",
    "#pad(9pt)[",
    "#columns(2)[",
    "#figure(caption: [a])[",
    "#text(size: 90pt)[",
    "#footnote[",
    "#quote(block: true)[",
    "#align(center)[",
    "#par(leading: 0pt)[",
    "#highlight[",
    "#underline[",
    "#hide[",
    "#list[",
    "#enum[",
    "#terms(terms.item([a])[",
    "#raw(\"",
    "]",
    ")[",
    "])",
    ")",
    "\")",
    "$",
    "$ ",
    "frac(",
    "sqrt(",
    "mat(",
    "cases(",
    "attach(",
    "vec(",
    "binom(",
    "#set text(size: ",
    "#set page(width: ",
    "#set par(first-line-indent: ",
    "#set block(spacing: ",
    "#let a = ",
    "#let b(x) = ",
    "#let c(x, y) = ",
    "#a",
    "#b(",
    "#c(",
    "x",
    "#x",
    "#v(",
    "#h(",
    "1fr",
    "1000",
    "99999pt",
    "0.0001pt",
    "100%",
    "\n\n",
    "\n- ",
    "\n+ ",
    "\n= ",
    "#line(length: ",
    "std.",
    "#std.",
    "eval(#",
    "#let f(n) = ",
    "#f(",
    "f(",
    "#show: ",
    "calc.pow(",
];

/// Typst code that the typesetter would compile without a trial in another process: it must end, soon. A byte over 127
/// stands for a piece of [`TYPST`]; the others are themselves.
fn code(bytes: &[u8]) {
    static ENGINE: OnceLock<decker_typeset::Engine> = OnceLock::new();
    let mut source = String::new();
    for byte in bytes {
        match byte.checked_sub(128) {
            Some(rank) => source.push_str(TYPST[usize::from(rank) % TYPST.len()]),
            None => source.push(char::from(*byte)),
        }
    }
    if decker_typeset::surely_ends(&source) {
        let engine = ENGINE.get_or_init(decker_typeset::Engine::new);
        let _ = engine.compile(&source, &decker_typeset::Files::none());
    }
}
