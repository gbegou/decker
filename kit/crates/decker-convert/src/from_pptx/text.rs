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
use decker_text::{CharStyle, Color, Inline, InlineKind, Paint, Script, Text};
use decker_typeset::with_typed_quotes;
use roxmltree::Node;

use super::master::{align, body_style, vertical};
use super::xml::{child, children, descendant, number, on, relation, A};
use super::{Reader, Sheet};
use crate::languages::{from_office, same, NO_PROOFING};
use crate::math::from_omml::MATH;
use crate::math::looks;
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

/// Whether a node is the properties of a run.
fn is_run(node: Node<'_, '_>) -> bool {
    super::xml::is(node, A, "rPr")
}

/// Takes the tabs a text starts with out of it, and gives how many there were: PowerPoint starts the text as many
/// steps farther.
fn tabs_before(text: &mut Text) -> usize {
    let mut tabs = 0;
    let mut inlines = text.inlines().to_vec();
    for inline in &mut inlines {
        let InlineKind::Run(run) = &mut inline.kind else { break };
        let words = run.text.trim_start_matches('\t');
        tabs += run.text.len() - words.len();
        run.text = words.to_string();
        if !run.text.is_empty() {
            break;
        }
    }
    if tabs > 0 {
        *text = Text::from_inlines(inlines);
    }
    tabs
}

/// The color a run of a formula says, when it is not the one it would have by itself.
pub(super) fn math_color(sheet: &Sheet, run: Node<'_, '_>) -> Option<Paint> {
    let fill = child(child(run, A, "rPr")?, A, "solidFill")?;
    sheet.chosen(sheet.scheme.paint_in(fill)).and_then(|paint| sheet.text_color(paint))
}

/// Whether a formula is displayed, on a line of its own (`m:oMathPara`).
fn is_displayed(node: Node<'_, '_>) -> bool {
    node.tag_name().name() == "oMathPara"
}

/// Where the formula of a paragraph stands when the paragraph is one displayed formula, whose place is its own and
/// not the paragraph's.
fn displayed_alone(paragraph: Node<'_, '_>) -> Option<Align> {
    let mut content = super::xml::elements(paragraph)
        .into_iter()
        .filter(|node| !matches!(node.tag_name().name(), "pPr" | "endParaRPr"));
    let (math, None) = (content.next()?, content.next()) else { return None };
    let display = math.children().find(|node| is_displayed(*node))?;
    let place = descendant(display, MATH, "oMathParaPr").and_then(|properties| child(properties, MATH, "jc"));
    Some(match place.and_then(|place| place.attribute((MATH, "val"))) {
        Some("left") => Align::Left,
        Some("right") => Align::Right,
        _ => Align::Center,
    })
}

/// Gives the words of a text that say no color a color, and makes them bold when asked.
pub(super) fn dress(sheet: &Sheet, text: &mut Text, color: Option<Paint>, bold: bool) {
    let mut inlines = text.inlines().to_vec();
    for inline in &mut inlines {
        if let InlineKind::Run(run) = &mut inline.kind {
            run.style.color = run.style.color.or(color);
            run.style.bold |= bold;
        }
        if let (InlineKind::Math(math), Some(color)) = (&mut inline.kind, color) {
            math.source = looks::painted(&math.source, sheet.color_of(color));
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
        let inherited = std::mem::take(&mut self.shrinks);
        let mut text = TextBody {
            paragraphs: Vec::new(),
            align: (align != usual || usual != VerticalAlign::Top).then_some(align),
            shrink: super::fitted::shrinks(body).unwrap_or(inherited),
            not_bold: false,
            no_wrap: properties.and_then(|properties| properties.attribute("wrap")) == Some("none"),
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
        let own = body_style(body, &sheet.scheme);
        let says_light = |node: Node<'_, '_>| is_run(node) && on(node, "b") == Some(false);
        // decker's words are bold where they say so, or where their placeholder makes them all: a text that is bold
        // in part, in such a placeholder, says each.
        text.not_bold = inherit.bold == Some(true) && body.descendants().any(says_light);
        self.usual_bold = text.not_bold || own.bold == Some(true);
        let spaces = super::spaces::Levels::of(child(body, A, "lstStyle")).over(std::mem::take(&mut self.spaces));
        for paragraph in paragraphs {
            let mut read = self.paragraph(sheet, paragraph, inherit, rtl);
            super::lists::listed(&mut read, child(paragraph, A, "pPr"), &own, inherit);
            let level = own.level(super::lists::level(child(paragraph, A, "pPr")));
            read.size = read.size.or(level.size).or(own.size);
            let properties = child(paragraph, A, "pPr");
            spaces.give(&mut read, properties, super::lists::level(properties), inherit);
            let is_plain = |font: &String| !font.starts_with('+') && !symbol_fonts::is_of_signs(font);
            read.font = read.font.or_else(|| own.font.clone().filter(is_plain));
            let color = sheet.chosen(level.color.or(own.color)).and_then(|color| sheet.text_color(color));
            dress(sheet, &mut read.text, color, false);
            // In a placeholder with a color, the color of the other texts is a choice.
            if inherit.color.is_none() && sheet.plain.is_some() {
                read.text = plainer(sheet, read.text);
            }
            text.paragraphs.push(read);
        }
        self.usual_bold = false;
        super::lists::number_points(&mut text, &points);
        if let Some(reached) = super::fitted::reached(body) {
            self.reached.push((text.to_plain(), reached));
        }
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
        let mut unsigned = false;
        let mut bullet = (inherit.bullets == Some(true) || of_level.is_some()).then_some(level);
        for mark in properties.into_iter().flat_map(|properties| properties.children().filter(Node::is_element)) {
            match mark.tag_name().name() {
                "buChar" | "buAutoNum" | "buBlip" => bullet = Some(level),
                "buNone" if of_level.as_deref() != Some("") => (bullet, unsigned) = (None, true),
                _ => {}
            }
        }
        // A sign is said when it is not the one the level has.
        let usual = || inherit.level(level).mark.unwrap_or_else(|| usual_mark(level).to_string());
        let mark = properties.and_then(super::lists::mark).filter(|mark| bullet.is_some() && *mark != usual());
        let align = properties.and_then(|properties| properties.attribute("algn")).map(align);
        let align = displayed_alone(node).or(align);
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
        let mut text = Text::from_inlines(inlines);
        let mut tabs = if bullet.is_none() { tabs_before(&mut text) } else { 0 };
        // A deeper level without a sign is as far as its level, unless it says that it is not.
        if unsigned && tabs == 0 && properties.and_then(|properties| number(properties, "marL")) != Some(0.0) {
            tabs = usize::from(level);
        }
        // Farther without a sign.
        let mark = if tabs > 0 && !text.is_empty() { Some(String::new()) } else { mark };
        if tabs > 0 && !text.is_empty() {
            bullet = u8::try_from(tabs.min(8)).ok();
        }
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
                    let sizes = node.descendants().filter(|run| is_run(*run)).filter_map(|run| number(run, "sz"));
                    common.take(sizes.map(|size| size / 100.0).reduce(f64::max), None);
                    for math in node.children().filter(Node::is_element) {
                        let mut source = self.formula_source(sheet, math, None);
                        if is_displayed(math) && !source.is_empty() {
                            source = looks::displayed(&source);
                        }
                        inlines.push(Inline::math(&source));
                    }
                }
                _ => {}
            }
        }
        // The marks as they are typed in decker, which the export changed for those of the language: a
        // presentation that comes back from PowerPoint then has the texts it had.
        let text = Text::from_inlines(inlines);
        with_typed_quotes(&text, &self.presentation.meta.language).inlines().to_vec()
    }

    /// A formula of Office math (`m:oMath`, `m:oMathPara`) in Typst, its characters in their colors but for those
    /// of the color `around`; when Typst cannot read what comes out, its text in quotes, reported.
    pub(super) fn formula_source(&mut self, sheet: &Sheet, node: Node<'_, '_>, around: Option<Color>) -> String {
        let color = |run: Node<'_, '_>| math_color(sheet, run).map(|paint| sheet.color_of(paint));
        let source = crate::math::from_omml::colored(node, &color, around);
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
        let Some(properties) = properties else {
            return (CharStyle { bold: self.usual_bold, ..CharStyle::default() }, None, None);
        };
        let baseline = number(properties, "baseline").unwrap_or(0.0);
        let mut style = CharStyle {
            bold: on(properties, "b").unwrap_or(self.usual_bold),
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
