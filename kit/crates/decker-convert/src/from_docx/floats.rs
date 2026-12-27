//! Figures, their pictures and captions, and displayed formulas.
//!
//! A picture is a `<w:drawing>` (DrawingML) or, in older files, a `<w:pict>` (VML) in a
//! run; it names its file in the package by a relationship (`a:blip r:embed`). Its
//! file is taken out of the package and written beside the document: under the name
//! decker's export gave it (the name of the picture, `pic:cNvPr`), or in `media/`.
//!
//! A caption is a paragraph in the style `Caption`, "Figure 2: text", whose number is a
//! `SEQ Figure` field. It goes with the figure, table or listing just before it, or,
//! when that has one already or is not there, with the next one (a table's caption is
//! often above it). The words "Figure 2:" are taken off: decker prints them.

use decker_doc::{
    BlockAttrs, BlockKind, Code, Credit, CreditPlace, Crop, Equation, Figure, Metadata, Paragraph, Picture, PictureInfo,
};
use decker_text::{Inline, InlineKind, Text};
use roxmltree::Node;

use super::graphics::is_boxed;
use super::inline::Line;
use super::package::{is, A, PIC, R, V, WP};
use super::shapes::Shapes;
use super::{text, File, Importer};
use crate::metafile::{self, Drawn};

/// The resolution of a picture that does not say its own, as decker's export takes it.
const USUAL_DPI: f64 = 72.0;

/// How pandoc-crossref names the bookmark of a formula it numbers.
const CROSSREF: &str = "eq:";

/// Points in an English Metric Unit, DrawingML's unit of length.
const POINTS_PER_EMU: f64 = 1.0 / 12_700.0;

/// A picture of the text, as Word draws it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Drawing {
    /// Where its file is.
    pub source: Source,
    /// Its width on the page, in points, when the file says.
    pub width: Option<f64>,
    /// Its description, for who cannot see it.
    pub description: String,
    /// Its title, which says what it is to anybody.
    pub title: String,
    /// Its name: the name of its file in decker's export.
    pub name: String,
    /// What is cut off each edge, as shares of the picture: left, top, right, bottom.
    pub crop: [f64; 4],
}

/// Where the file of a picture is.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Source {
    /// In a part of the package: `word/media/image1.png`.
    Part(String),
    /// Among the files to write already: a drawing made of a chart or a diagram.
    Made {
        /// Its folder: `figures/chart1.drawing`.
        drawing: String,
        /// Its natural width, in points.
        width: f64,
    },
}

/// A caption read, waiting for its figure, table or listing.
#[derive(Debug, Clone)]
pub(super) struct Caption {
    /// Its whole text, as the paragraph has it.
    pub whole: Text,
    /// Its text without "Figure 2:".
    pub text: Text,
    /// What it is of: `Figure`, `Table`, `Listing`, or `None` when it does not say.
    pub kind: Option<&'static str>,
    /// Its bookmarks, which name what it is of.
    pub bookmarks: Vec<String>,
}

impl Importer<'_> {
    /// A DrawingML drawing (`<w:drawing>`): its file, size, description and crop. `None` for
    /// one that is not a picture, a chart, a diagram or shapes, which is said unless it is a text box,
    /// whose paragraphs are read with those of the text.
    pub(super) fn drawing(&mut self, node: Node<'_, '_>) -> Option<Drawing> {
        match self.shapes(node) {
            Shapes::Made(drawing) => return Some(drawing),
            Shapes::Done => return None,
            Shapes::Others => {}
        }
        let own = |inner: &Node<'_, '_>| inner.has_tag_name((A, "blip")) && !is_boxed(*inner, node);
        let blip = node.descendants().find(own);
        let id = blip.and_then(|blip| blip.attribute((R, "embed")).or_else(|| blip.attribute((R, "link"))));
        let Some(part) = id.and_then(|id| self.relationships.get(id)).filter(|link| !link.external) else {
            let graphic = self.graphic(node);
            if graphic.is_none() && !node.descendants().any(|inner| is(inner, "txbxContent")) {
                let what =
                    "Some graphics of a kind decker does not read were left out. In Word, paste them as pictures, \
                            then import again.";
                self.once("docx.drawing", what);
            }
            return graphic;
        };
        let extent = node.descendants().find(|inner| inner.has_tag_name((WP, "extent")));
        let width = extent.and_then(|extent| extent.attribute("cx")).and_then(|cx| cx.parse::<f64>().ok());
        let properties = node.descendants().find(|inner| inner.has_tag_name((WP, "docPr")));
        let name = node.descendants().find(|inner| inner.has_tag_name((PIC, "cNvPr")));
        let cut = node.descendants().find(|inner| inner.has_tag_name((A, "srcRect")));
        let share = |side: &str| {
            let value = cut.and_then(|cut| cut.attribute(side)).and_then(|value| value.parse::<f64>().ok());
            value.unwrap_or(0.0) / 100_000.0
        };
        Some(Drawing {
            source: Source::Part(part.target.clone()),
            width: width.map(|cx| cx * POINTS_PER_EMU),
            description: properties.and_then(|node| node.attribute("descr")).unwrap_or_default().trim().to_string(),
            title: properties.and_then(|node| node.attribute("title")).unwrap_or_default().trim().to_string(),
            name: name.and_then(|node| node.attribute("name")).unwrap_or_default().to_string(),
            crop: [share("l"), share("t"), share("r"), share("b")],
        })
    }

    /// A picture of VML (`<w:pict>`, `<w:object>`), as older files have.
    pub(super) fn vml(&mut self, node: Node<'_, '_>) -> Option<Drawing> {
        let own = |inner: &Node<'_, '_>| inner.has_tag_name((V, "imagedata")) && !is_boxed(*inner, node);
        let data = node.descendants().find(own)?;
        let id = data.attribute((R, "id"))?;
        let part = self.relationships.get(id)?.target.clone();
        let title = data.attribute((attr_namespace(), "title")).or_else(|| data.attribute("title"));
        Some(Drawing {
            source: Source::Part(part),
            width: None,
            description: title.unwrap_or_default().to_string(),
            title: String::new(),
            name: String::new(),
            crop: [0.0; 4],
        })
    }

    /// The picture of a drawing, its file written beside the document, and its natural
    /// width in points; `None` when its file is not in the package.
    pub(super) fn picture(&mut self, drawing: &Drawing) -> Option<(Picture, f64)> {
        let part = match &drawing.source {
            Source::Part(part) => part.clone(),
            Source::Made { drawing: source, width } => {
                let picture =
                    Picture { source: source.clone(), alt: drawing.description.clone(), ..Picture::default() };
                return Some((picture, *width));
            }
        };
        let Some(bytes) = self.package.bytes(&part).map(<[u8]>::to_vec) else {
            self.once("docx.picture", "Some pictures are missing: the file only links to them.");
            return None;
        };
        let mut drawing = drawing.clone();
        if let Some(name) = self.kept.pictures.get(&crc32fast::hash(&bytes)) {
            drawing.name.clone_from(name);
        }
        let drawn = if metafile::is_metafile(&part) { self.metafile(&bytes) } else { None };
        let kept_as = if drawn.is_some() {
            format!("{}.svg", part.rsplit_once('.').map_or(&*part, |(stem, _)| stem))
        } else {
            part.clone()
        };
        let source = match self.written.get(&part) {
            Some(name) => name.clone(),
            None => {
                let name = self.file_name(&drawing.name, &kept_as);
                self.written.insert(part, name.clone());
                let content = drawn.as_ref().map_or_else(|| bytes.clone(), |drawn| drawn.svg.clone().into_bytes());
                self.files.push(File { name: name.clone(), content });
                name
            }
        };
        let size = crate::docx::pictures::size(&bytes);
        let natural = size.map_or(drawn.map_or((0.0, 0.0), |drawn| drawn.size), |size| {
            let dpi = size.dpi.filter(|dpi| *dpi > 0.0).unwrap_or(USUAL_DPI);
            (f64::from(size.width) * 72.0 / dpi, f64::from(size.height) * 72.0 / dpi)
        });
        let [left, top, right, bottom] = drawing.crop;
        let cropped = left + top + right + bottom > 0.0 && natural.0 > 0.0;
        let crop = cropped.then(|| Crop {
            left: round(left * natural.0),
            bottom: round(bottom * natural.1),
            right: round(right * natural.0),
            top: round(top * natural.1),
        });
        if !drawing.title.is_empty() {
            let known = self.document.meta.picture(&source).cloned().unwrap_or_default();
            let caption = Text::plain(&drawing.title);
            self.document.meta.set_picture(PictureInfo { file: source.clone(), caption, ..known });
        }
        // decker's export describes a picture without words of its own by its file.
        let alt = if drawing.description == drawing.name { String::new() } else { drawing.description.clone() };
        let picture = Picture { source, caption: Text::new(), label: None, alt, crop, credit: CreditPlace::Hidden };
        Some((picture, natural.0 * (1.0 - left - right)))
    }

    /// A picture of Windows (EMF or WMF) as an SVG; `None` when it cannot be drawn. What is missing is said.
    fn metafile(&mut self, bytes: &[u8]) -> Option<Drawn> {
        let drawn = metafile::svg(bytes).ok();
        match &drawn {
            Some(drawn) if drawn.incomplete => self.once(
                "docx.metafile-part",
                "Some pictures of Windows (EMF or WMF) hold things decker does not draw: compare them with the original.",
            ),
            Some(_) => {}
            None => self.once(
                "docx.metafile",
                "Some pictures of Windows (EMF or WMF) could not be drawn. In Word, save them as PNG or SVG pictures, and \
                 insert those in their place.",
            ),
        }
        drawn
    }

    /// The name to write a picture's file under: its own name when decker's export gave
    /// it one (a path inside the folder, with the extension of the file), else the name
    /// of its part in `media/`.
    fn file_name(&self, own: &str, part: &str) -> String {
        let own = own.trim();
        let inside = !own.starts_with('/')
            && !own.contains(['\\', ':'])
            && own.split('/').all(|part| !part.is_empty() && part != "." && part != "..");
        let safe = inside && extension(own).is_some() && extension(own) == extension(part);
        let taken = |name: &str| self.files.iter().any(|file| file.name == name);
        if safe && !taken(own) {
            return own.to_string();
        }
        let file = part.rsplit('/').next().unwrap_or("picture");
        let mut name = format!("media/{file}");
        let mut rank = 2;
        while taken(&name) {
            name = format!("media/{rank}-{file}");
            rank += 1;
        }
        name
    }

    /// A paragraph that holds pictures: a figure of the first one (the others each a
    /// figure of their own), with the words after a line break as the picture's
    /// caption, as decker's export writes it. Words before the picture stay a
    /// paragraph.
    pub(super) fn figure_paragraph(&mut self, line: &Line, bookmarks: Vec<String>) {
        let text = line.text();
        let (before, after) = split_at_break(&text);
        let before = text::trimmed(before);
        if !text::is_blank(&before) {
            self.push(BlockAttrs::default(), BlockKind::Paragraph(Paragraph { text: before }), Vec::new());
            self.once("docx.picture-in-text", "Some pictures inside paragraphs were converted to figures.");
        }
        let mut bookmarks = Some(bookmarks);
        for drawing in &line.drawings {
            let Some((mut picture, natural)) = self.picture(drawing) else { continue };
            let width = self.figure_width(drawing.width, natural, self.text_width);
            if bookmarks.is_some() {
                picture.caption = text::trimmed(after.clone());
            }
            let figure = Figure { pictures: vec![picture], caption: Text::new(), width };
            self.float(BlockKind::Figure(figure), bookmarks.take().unwrap_or_default());
        }
    }

    /// The width of a figure as a share of `room`: `None` when the picture has its
    /// natural size, as decker's export draws a figure without a width.
    pub(super) fn figure_width(&self, shown: Option<f64>, natural: f64, room: f64) -> Option<f64> {
        let shown = shown?;
        let usual = if natural > 0.0 { natural.min(room) } else { room };
        if (shown - usual).abs() < 0.75 || room <= 0.0 {
            return None;
        }
        Some((shown / room * 100.0).round() / 100.0)
    }

    /// Adds a figure, a table or a listing, with the caption read before it if it is
    /// of its kind.
    pub(super) fn float(&mut self, kind: BlockKind, bookmarks: Vec<String>) -> usize {
        let wanted = kind_of(&kind);
        let caption = self.pending_caption.take();
        let (caption, early) = match caption {
            Some(caption) if caption.kind.is_none_or(|kind| Some(kind) == wanted) => (None, Some(caption)),
            other => (other, None),
        };
        if let Some(caption) = caption {
            self.lost_caption(caption);
        }
        let at = self.push(BlockAttrs::default(), kind, bookmarks);
        if let Some(caption) = early {
            self.give_caption(at, caption);
        }
        self.last_float = Some(at);
        at
    }

    /// A caption paragraph: given to the float before it, or kept for the next.
    pub(super) fn caption(&mut self, line: &Line) {
        let whole = text::trimmed(line.text());
        let (text, word) = match text::cut_head(&whole, caption_head) {
            Some(text) => (text, caption_word(&whole.to_plain())),
            None => (whole.clone(), None),
        };
        let kind = line.sequence.as_deref().and_then(sequence_kind).or(word.and_then(|word| self.word_kind(&word)));
        let caption = Caption { whole, text: text::trimmed(text), kind, bookmarks: line.bookmarks.clone() };
        let before = self.last_float.filter(|at| {
            let block = &self.blocks[*at];
            caption_of(&block.kind).is_some_and(Text::is_empty)
                && caption.kind.is_none_or(|kind| Some(kind) == kind_of(&block.kind))
        });
        match before {
            Some(at) => self.give_caption(at, caption),
            None => {
                if let Some(earlier) = self.pending_caption.replace(caption) {
                    self.lost_caption(earlier);
                }
            }
        }
    }

    /// A credit under a picture: what is known of the picture of the figure before, and that it is shown. After
    /// anything else, it is a paragraph.
    pub(super) fn picture_credit(&mut self, line: &Line, attrs: BlockAttrs) {
        let figure = self.blocks.last_mut().map(|block| &mut block.kind);
        if let Some(BlockKind::Figure(Figure { pictures, .. })) = figure {
            if let [picture] = pictures.as_mut_slice() {
                credited(picture, &line.text(), &mut self.document.meta);
                return;
            }
        }
        let text = text::trimmed(line.text());
        self.push(attrs, BlockKind::Paragraph(Paragraph { text }), line.bookmarks.clone());
    }

    /// Gives a caption to the float at `at`.
    fn give_caption(&mut self, at: usize, caption: Caption) {
        let block = &mut self.blocks[at];
        block.bookmarks.extend(caption.bookmarks);
        match &mut block.kind {
            BlockKind::Figure(figure) => figure.caption = caption.text,
            BlockKind::Table(table) => table.caption = caption.text,
            BlockKind::Code(code) => code.caption = caption.text,
            _ => {}
        }
    }

    /// A caption that found nothing to go with: a paragraph, as it was.
    pub(super) fn lost_caption(&mut self, caption: Caption) {
        self.once("docx.caption", "Some captions without a figure or table were converted to paragraphs.");
        self.push(BlockAttrs::default(), BlockKind::Paragraph(Paragraph { text: caption.whole }), caption.bookmarks);
    }

    /// What a caption's word ("Figure", "Tableau") says it is of.
    fn word_kind(&self, word: &str) -> Option<&'static str> {
        let words = decker_layout::words(&self.document.meta.language);
        let word = word.trim_end_matches('.').to_lowercase();
        if word == words.table.to_lowercase() || ["table", "tab", "tableau", "tabelle", "tabla"].contains(&&*word) {
            Some("Table")
        } else if word == words.listing.to_lowercase() || ["listing", "code", "algorithm"].contains(&&*word) {
            Some("Listing")
        } else if word == words.figure.to_lowercase() || ["figure", "fig", "abbildung", "figura"].contains(&&*word) {
            Some("Figure")
        } else {
            None
        }
    }

    /// The displayed formulas of a paragraph, each an equation: numbered when the
    /// paragraph also holds a number, "(1)", or Word's own numbering (`…#(1)`).
    pub(super) fn equations(&mut self, line: &Line, attrs: BlockAttrs, bookmarks: Vec<String>) {
        let words = line.plain();
        let mut numbered = !words.is_empty() && is_number_in_brackets(&words);
        if !words.is_empty() && !numbered {
            let text = text::trimmed(line.text());
            self.push(attrs.clone(), BlockKind::Paragraph(Paragraph { text }), Vec::new());
        }
        let mut bookmarks = Some(bookmarks);
        let count = line.display.len();
        for (rank, source) in line.display.iter().enumerate() {
            let labelled = line.bookmarks.iter().any(|name| name.starts_with(CROSSREF));
            let (source, own) = word_number(source, labelled);
            numbered |= own;
            let equation = Equation { source, numbered: numbered && rank + 1 == count, ..Equation::default() };
            self.push(attrs.clone(), BlockKind::Equation(equation), bookmarks.take().unwrap_or_default());
        }
    }

    /// Adds a line of code: to the code block just before, or as a new one.
    pub(super) fn code_line(&mut self, line: &Line, attrs: BlockAttrs) {
        let source = Text::from_inlines(line.inlines.clone()).to_plain().replace('\u{fffc}', "");
        let last = self.blocks.len().checked_sub(1);
        let open = last.is_some() && self.last_float == last;
        if let Some(BlockKind::Code(code)) = self.blocks.last_mut().map(|block| &mut block.kind) {
            if open && code.caption.is_empty() {
                code.source.push('\n');
                code.source.push_str(&source);
                return;
            }
        }
        let code = Code { source, language: String::new(), caption: Text::new() };
        let at = self.float(BlockKind::Code(code), line.bookmarks.clone());
        self.blocks[at].attrs = attrs;
    }
}

/// The namespace of Office's attributes on VML (`o:title`).
fn attr_namespace() -> &'static str {
    "urn:schemas-microsoft-com:office:office"
}

/// The extension of a name, in lower case; `jpg` for a JPEG, which is written two ways.
fn extension(name: &str) -> Option<String> {
    let found = name.rsplit_once('.').map(|(_, extension)| extension.to_lowercase());
    found.map(|extension| if extension == "jpeg" { String::from("jpg") } else { extension })
}

/// A length in points rounded to hundredths.
fn round(points: f64) -> f64 {
    (points * 100.0).round() / 100.0
}

/// The text before the first line break, and after it.
fn split_at_break(text: &Text) -> (Text, Text) {
    let at = text.inlines().iter().position(|inline| matches!(inline.kind, InlineKind::LineBreak));
    let Some(at) = at else { return (text.clone(), Text::new()) };
    let inlines: Vec<Inline> = text.inlines().to_vec();
    let before = Text::from_inlines(inlines[..at].to_vec());
    let after = Text::from_inlines(inlines[at + 1..].to_vec());
    (before, after)
}

/// What kind of float a block is, by the counter of its captions.
fn kind_of(kind: &BlockKind) -> Option<&'static str> {
    match kind {
        BlockKind::Figure(_) => Some("Figure"),
        BlockKind::Table(_) => Some("Table"),
        BlockKind::Code(_) => Some("Listing"),
        _ => None,
    }
}

/// Shows the credit of a picture under it, and keeps the credit the words say.
pub(super) fn credited(picture: &mut Picture, words: &Text, meta: &mut Metadata) {
    let link = words.inlines().iter().find_map(|inline| match &inline.kind {
        InlineKind::Run(run) => run.style.link.as_deref(),
        _ => None,
    });
    let credit = Credit::of_line(&words.to_plain(), link);
    if !credit.is_empty() {
        picture.credit = CreditPlace::Under;
        let known = meta.picture(&picture.source).cloned().unwrap_or_default();
        meta.set_picture(PictureInfo { file: picture.source.clone(), credit, ..known });
    }
}

/// The caption of a float.
fn caption_of(kind: &BlockKind) -> Option<&Text> {
    match kind {
        BlockKind::Figure(figure) => Some(&figure.caption),
        BlockKind::Table(table) => Some(&table.caption),
        BlockKind::Code(code) => Some(&code.caption),
        _ => None,
    }
}

/// What a `SEQ` counter counts.
fn sequence_kind(sequence: &str) -> Option<&'static str> {
    match sequence.to_lowercase().as_str() {
        "figure" | "fig" | "abbildung" | "figura" => Some("Figure"),
        "table" | "tableau" | "tabelle" | "tabla" | "tabella" => Some("Table"),
        "listing" | "code" | "algorithm" => Some("Listing"),
        _ => None,
    }
}

/// The first word of a caption, before its number.
fn caption_word(plain: &str) -> Option<String> {
    plain.split_whitespace().next().map(str::to_string)
}

/// The number of characters of a caption's head, "Figure 2:", "Table 3.", "Fig. 1 –";
/// `None` when the caption does not start with a word and a number.
fn caption_head(plain: &str) -> Option<usize> {
    let characters: Vec<char> = plain.chars().collect();
    let mut at = characters.iter().take_while(|c| c.is_whitespace()).count();
    let word = characters[at..].iter().take_while(|c| c.is_alphabetic() || **c == '.').count();
    if word == 0 {
        return None;
    }
    at += word;
    let spaces = characters[at..].iter().take_while(|c| c.is_whitespace()).count();
    if spaces == 0 {
        return None;
    }
    at += spaces;
    let number = characters[at..]
        .iter()
        .take_while(|c| c.is_ascii_digit() || c.is_ascii_uppercase() || matches!(c, '.' | '-' | '–'))
        .count();
    if number == 0 || !characters[at..at + number].iter().any(|c| c.is_ascii_digit() || c.is_ascii_uppercase()) {
        return None;
    }
    at += number;
    // A panel's letter: "Figure 2a".
    if characters.get(at).is_some_and(char::is_ascii_lowercase)
        && characters.get(at + 1).is_none_or(|c| !c.is_alphabetic())
    {
        at += 1;
    }
    let spaces = characters[at..].iter().take_while(|c| c.is_whitespace()).count();
    if characters.get(at + spaces).is_some_and(|c| matches!(c, ':' | '.' | '–' | '—' | '-' | '|')) {
        at += spaces + 1;
    }
    Some(at)
}

/// Whether the words beside a displayed formula are its number: "(1)", "(2.3)".
pub(super) fn is_number_in_brackets(words: &str) -> bool {
    let words = words.trim();
    words.starts_with('(')
        && words.ends_with(')')
        && words.len() <= 12
        && super::fields::is_number(&words[1..words.len() - 1])
}

/// A formula without the number Word 365 puts at its end (`E = m c#(1)`), and whether it
/// had one. `labelled`: by pandoc-crossref, which puts the number after a space only, `E = m c (1)`; in
/// another formula, that is a product.
fn word_number(source: &str, labelled: bool) -> (String, bool) {
    if let Some(at) = source.rfind('(').filter(|at| labelled && *at > 0) {
        if is_number_in_brackets(&source[at..]) {
            return (source[..at].trim_end().to_string(), true);
        }
    }
    if let Some(at) = source.rfind('#') {
        let rest = source[at + 1..].trim();
        let number = rest.strip_prefix('(').and_then(|rest| rest.strip_suffix(')'));
        if number.is_some_and(|number| super::fields::is_number(number.trim())) {
            let kept = source[..at].trim_end().trim_end_matches('\\').trim_end();
            return (kept.to_string(), true);
        }
    }
    (source.to_string(), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heads_of_captions_are_found() {
        assert_eq!(caption_head("Figure 2: The tank."), Some(9));
        assert_eq!(caption_head("Fig. 3. A wave"), Some(7));
        assert_eq!(caption_head("Table A.1 – Results"), Some(11));
        assert_eq!(caption_head("The tank."), None);
        assert!(is_number_in_brackets("(12)") && !is_number_in_brackets("(a word)"));
        assert_eq!(word_number("E = m c#(1)", false), (String::from("E = m c"), true));
        assert_eq!(word_number("E = m c^2 (1)", true), (String::from("E = m c^2"), true));
        assert_eq!(word_number("y = f (1)", false), (String::from("y = f (1)"), false));
    }
}
