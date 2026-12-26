//! Text bodies: the paragraphs of a text box, a shape, a cell or the notes.
//!
//! A body (`p:txBody`, `a:txBody` in a cell) has its properties (`a:bodyPr`: where the
//! text sits, whether it shrinks), then paragraphs (`a:p`): their properties (`a:pPr`:
//! alignment, bullet, level) and runs (`a:r`), line breaks (`a:br`), fields (`a:fld`)
//! and formulas (`a14:m`, Office math).
//!
//! What a paragraph does not say comes from its placeholder: its alignment, and whether
//! its paragraphs have bullets. A run's size and font are the paragraph's in decker: the
//! first run's are taken. The slide number field is `{{slide}}`; a run in a font for
//! code (`Consolas`, `Courier New`) is code.

use decker_doc::Align;
use decker_slides::{Paragraph, PlaceholderStyle, TextBody, VerticalAlign};
use decker_text::{CharStyle, Inline, InlineKind, Paint, Script, Text};
use roxmltree::Node;

use super::master::{align, vertical};
use super::xml::{child, children, number, on, relation, A};
use super::{Reader, Sheet};
use crate::languages::{from_office, same, NO_PROOFING};
use crate::pptx::lists::usual_mark;
use crate::symbol_fonts;

/// The fonts a run in code is written in.
const CODE_FONTS: [&str; 3] = ["Consolas", "Courier New", "Courier"];

/// The font of formulas, which is not a font of the paragraph.
const MATH_FONT: &str = "Cambria Math";

/// What the runs of a paragraph give it: its size and its font, from the first run that
/// has them, and whether runs disagree.
#[derive(Debug, Clone, Default)]
struct CommonStyle {
    /// The size of the characters, in points.
    size: Option<f64>,
    /// The font of the characters.
    font: Option<String>,
    /// Some run has another size or font.
    mixed: bool,
}

impl CommonStyle {
    /// Takes the size and font of a run.
    fn take(&mut self, size: Option<f64>, font: Option<String>) {
        match (self.size, size) {
            (None, Some(size)) => self.size = Some(size),
            (Some(own), Some(size)) if own != size => self.mixed = true,
            _ => {}
        }
        match (&self.font, font) {
            (None, Some(font)) => self.font = Some(font),
            (Some(own), Some(font)) if *own != font => self.mixed = true,
            _ => {}
        }
    }
}

/// A text without the color it would have by itself (see [`Sheet::chosen`]).
fn plainer(sheet: &Sheet, text: Text) -> Text {
    let mut inlines = text.inlines().to_vec();
    for inline in &mut inlines {
        if let InlineKind::Run(run) = &mut inline.kind {
            run.style.color = sheet.chosen(run.style.color);
        }
    }
    Text::from_inlines(inlines)
}

/// The words of a run as they are seen: in Wingdings or Symbol, the letters show signs. A run may also have such
/// a font for its signs alone (`a:sym`), beside the font of its words.
fn signs(properties: Option<Node<'_, '_>>, words: String) -> String {
    let font = |name: &str| child(properties?, A, name)?.attribute("typeface");
    match (font("latin").filter(|font| symbol_fonts::is_of_signs(font)), font("sym")) {
        (Some(font), _) => symbol_fonts::shown(font, &words),
        (None, Some(font)) => symbol_fonts::private_shown(font, &words),
        (None, None) => words,
    }
}

/// Gives the words of a text that say no color a color, and makes them bold when asked.
pub(super) fn dress(text: &mut Text, color: Option<Paint>, bold: bool) {
    let mut inlines = text.inlines().to_vec();
    for inline in &mut inlines {
        if let InlineKind::Run(run) = &mut inline.kind {
            run.style.color = run.style.color.or(color);
            run.style.bold |= bold;
        }
    }
    *text = Text::from_inlines(inlines);
}

impl Reader<'_> {
    /// A text body; `inherit` is the style of its placeholder, for what its paragraphs do
    /// not say.
    pub(super) fn body(
        &mut self,
        sheet: &Sheet,
        body: Node<'_, '_>,
        inherit: &PlaceholderStyle,
        rtl: Option<bool>,
    ) -> TextBody {
        let properties = child(body, A, "bodyPr");
        let anchor = properties.and_then(|properties| properties.attribute("anchor"));
        // The top is where a text stands that says nothing, unless its placeholder says another place.
        let usual = inherit.vertical.unwrap_or_default();
        let align = anchor.map_or(usual, vertical);
        let mut text = TextBody {
            paragraphs: Vec::new(),
            align: (align != usual || usual != VerticalAlign::Top).then_some(align),
            shrink: properties.is_some_and(|properties| child(properties, A, "normAutofit").is_some()),
        };
        let paragraphs: Vec<Node<'_, '_>> = children(body, A, "p").collect();
        // An empty body is written with one paragraph without text.
        if let [only] = paragraphs.as_slice() {
            let says_nothing =
                super::xml::elements(*only).iter().all(|node| matches!(node.tag_name().name(), "pPr" | "endParaRPr"));
            if says_nothing {
                return text;
            }
        }
        let list = |paragraph: &Node<'_, '_>| {
            let properties = child(*paragraph, A, "pPr");
            (super::lists::level(properties), super::lists::numbered(properties))
        };
        let points: Vec<_> = paragraphs.iter().map(list).collect();
        for paragraph in paragraphs {
            let mut read = self.paragraph(sheet, paragraph, inherit, rtl);
            // In a placeholder with a color, the color of the other texts is a choice.
            if inherit.color.is_none() && sheet.plain.is_some() {
                read.text = plainer(sheet, read.text);
            }
            text.paragraphs.push(read);
        }
        super::lists::number_points(&mut text, &points);
        text
    }

    /// One paragraph.
    pub(super) fn paragraph(
        &mut self,
        sheet: &Sheet,
        node: Node<'_, '_>,
        inherit: &PlaceholderStyle,
        rtl: Option<bool>,
    ) -> Paragraph {
        let properties = child(node, A, "pPr");
        let level = super::lists::level(properties);
        // A deeper level may have a sign where the first has none, or room and no sign.
        let of_level = inherit.level(level).mark.filter(|_| level > 0);
        let mut bullet = (inherit.bullets == Some(true) || of_level.is_some()).then_some(level);
        for mark in properties.into_iter().flat_map(|properties| properties.children().filter(Node::is_element)) {
            match mark.tag_name().name() {
                "buChar" | "buAutoNum" | "buBlip" => bullet = Some(level),
                "buNone" if of_level.as_deref() != Some("") => bullet = None,
                _ => {}
            }
        }
        // A sign is said when it is not the one the level has.
        let usual = || inherit.level(level).mark.unwrap_or_else(|| usual_mark(level).to_string());
        let mark = properties.and_then(super::lists::mark).filter(|mark| bullet.is_some() && *mark != usual());
        let align = properties.and_then(|properties| properties.attribute("algn")).map(align);
        let mut common = CommonStyle::default();
        let inlines = self.inlines(sheet, node, &mut common);
        if inlines.is_empty() {
            // PowerPoint shows no bullet before nothing.
            bullet = None;
            let end = child(node, A, "endParaRPr");
            common.take(end.and_then(|end| number(end, "sz")).map(|size| size / 100.0), None);
        }
        if common.mixed {
            let message = "A paragraph with several fonts or text sizes takes those of its first characters.";
            self.once(&sheet.place, "pptx.sizes", message);
        }
        let text = Text::from_inlines(inlines);
        // The file's word wins over the first letter: a name in Latin letters may start an Arabic sentence.
        let own = properties.and_then(|properties| on(properties, "rtl"));
        let rtl = own.or(rtl).filter(|rtl| !text.is_empty() && *rtl != text.is_rtl());
        // The left is where a text stands that says nothing, unless its placeholder says another place or it
        // is written from the right.
        let align = align.or(inherit.align).unwrap_or_default();
        let usual =
            align == Align::Left && inherit.align.unwrap_or_default() == Align::Left && rtl.is_none() && !text.is_rtl();
        Paragraph {
            text,
            align: (!usual).then_some(align),
            bullet,
            size: common.size,
            font: common.font,
            rtl,
            mark: mark.filter(|_| bullet.is_some()),
            ..Paragraph::default()
        }
    }

    /// The text of a body as one text, its paragraphs joined by line breaks: speaker
    /// notes, which are one text in decker.
    pub(super) fn plain_paragraphs(&mut self, sheet: &Sheet, body: Node<'_, '_>) -> Text {
        let mut inlines = Vec::new();
        for (rank, paragraph) in children(body, A, "p").enumerate() {
            if rank > 0 {
                inlines.push(Inline::new(InlineKind::LineBreak));
            }
            inlines.extend(self.inlines(sheet, paragraph, &mut CommonStyle::default()));
        }
        // A text that ends on breaks has empty paragraphs at its end, which are dropped.
        while inlines.last().is_some_and(|inline| matches!(inline.kind, InlineKind::LineBreak)) {
            inlines.pop();
        }
        Text::from_inlines(inlines)
    }

    /// The runs, breaks, fields and formulas of a paragraph, with the size and font of
    /// its runs given to `look`.
    fn inlines(&mut self, sheet: &Sheet, paragraph: Node<'_, '_>, common: &mut CommonStyle) -> Vec<Inline> {
        let mut inlines = Vec::new();
        for node in super::xml::elements(paragraph) {
            match node.tag_name().name() {
                "r" | "fld" => {
                    let properties = child(node, A, "rPr");
                    let (style, size, font) = self.run_style(sheet, properties);
                    common.take(size, font);
                    let words: String = children(node, A, "t").filter_map(|text| text.text()).collect();
                    // Elsewhere on a slide decker does not count: the number the file shows is kept.
                    let slide_number = node.tag_name().name() == "fld"
                        && node.attribute("type") == Some("slidenum")
                        && (self.in_number || !sheet.is_slide());
                    let words = if slide_number { String::from("{{slide}}") } else { signs(properties, words) };
                    if !words.is_empty() {
                        inlines.push(Inline::run(&words, style));
                    }
                }
                "br" => inlines.push(Inline::new(InlineKind::LineBreak)),
                "m" => {
                    for math in node.children().filter(Node::is_element) {
                        let source = self.formula_source(sheet, math);
                        inlines.push(Inline::math(&source));
                    }
                }
                _ => {}
            }
        }
        inlines
    }

    /// A formula of Office math (`m:oMath`, `m:oMathPara`) in Typst; when Typst cannot
    /// read what comes out, its text in quotes, reported.
    pub(super) fn formula_source(&mut self, sheet: &Sheet, node: Node<'_, '_>) -> String {
        let source = crate::math::from_omml::formula(node);
        let Some(error) = crate::math::mistake(&source) else { return source };
        let short: String = source.chars().take(60).collect();
        let message = format!("Could not convert a formula to Typst ({error}). The formula text is kept: {short}");
        self.warn(&sheet.place, "pptx.formula", &message);
        format!("\"{}\"", source.replace('\\', "\\\\").replace('"', "\\\""))
    }

    /// The language of a run (`lang` of `a:rPr`) when it is not the presentation's, or "no
    /// proofing" when the run switches proofing off (`noProof`). Code is checked by nobody:
    /// its language is not kept.
    fn run_language(&self, properties: Node<'_, '_>) -> Option<String> {
        if properties.attribute("noProof").is_some_and(|value| value == "1" || value == "true") {
            return Some(NO_PROOFING.to_string());
        }
        let tag = properties.attribute("lang").and_then(from_office)?;
        (!same(&tag, &self.presentation.meta.language)).then_some(tag)
    }

    /// The style of a run (`a:rPr`), with its size and its font: a font for code makes
    /// the run code, and names of the theme's fonts (`+mn-lt`) are no font.
    fn run_style(
        &mut self,
        sheet: &Sheet,
        properties: Option<Node<'_, '_>>,
    ) -> (CharStyle, Option<f64>, Option<String>) {
        let Some(properties) = properties else { return (CharStyle::default(), None, None) };
        let baseline = number(properties, "baseline").unwrap_or(0.0);
        let mut style = CharStyle {
            bold: on(properties, "b").unwrap_or(false),
            italic: on(properties, "i").unwrap_or(false),
            underline: properties.attribute("u").is_some_and(|line| line != "none"),
            strike: properties.attribute("strike").is_some_and(|line| line != "noStrike"),
            small_caps: properties.attribute("cap") == Some("small"),
            script: if baseline > 0.0 {
                Script::Superscript
            } else if baseline < 0.0 {
                Script::Subscript
            } else {
                Script::Normal
            },
            color: child(properties, A, "solidFill").and_then(|fill| sheet.scheme.paint_in(fill)),
            highlight: child(properties, A, "highlight").and_then(|fill| sheet.scheme.paint_in(fill)),
            language: self.run_language(properties),
            ..CharStyle::default()
        };
        let link = child(properties, A, "hlinkClick").and_then(|link| relation(link, "id"));
        style.link = link
            .and_then(|id| sheet.relationships.get(id))
            .filter(|found| found.external)
            .map(|found| found.target.clone());
        let size = number(properties, "sz").map(|size| size / 100.0);
        let mut font = child(properties, A, "latin").and_then(|latin| latin.attribute("typeface")).map(String::from);
        if font.as_deref().is_some_and(|font| CODE_FONTS.contains(&font)) {
            style.code = true;
            style.language = None;
            font = None;
        }
        // Of a font of signs, the signs are kept, not the font (see [`signs`]).
        let is_plain = |font: &String| !font.starts_with('+') && !font.is_empty() && !symbol_fonts::is_of_signs(font);
        let font = font.filter(|font| is_plain(font) && font != MATH_FONT);
        (style, size, font)
    }
}
