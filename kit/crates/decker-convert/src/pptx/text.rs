//! Text bodies: the paragraphs of a text box, a shape or a cell, as DrawingML.
//!
//! A body (`p:txBody`, `a:txBody` in a cell) has its properties (`a:bodyPr`: where the
//! text sits, whether it shrinks), a list style (empty: the style comes from the
//! placeholder or the master), then paragraphs. A paragraph (`a:p`) has its properties
//! (`a:pPr`: alignment, bullet and level) and runs (`a:r`), each characters with one look
//! (`a:rPr`):
//!
//! ```xml
//! <a:p>
//!   <a:pPr lvl="1" marL="457200" indent="-228600" algn="l"><a:buChar char="•"/></a:pPr>
//!   <a:r><a:rPr lang="en" sz="2400" i="1"/><a:t>water</a:t></a:r>
//! </a:p>
//! ```
//!
//! decker gives a size and a font to a paragraph, PowerPoint to each run: every run of a
//! paragraph gets the paragraph's. The slide number is a field (`a:fld`), written where a
//! text says `{{slide}}`. A formula in the text is Office math (`a14:m`), which only the
//! programs that know Office 2010's extensions read: a shape that has one is written a
//! second time with the formulas as their source, for the others (see `elements.rs`).

use decker_doc::Align;
use decker_slides::{Paragraph, TextBody, VerticalAlign};
use decker_text::{AcronymForm, Change, CharStyle, Inline, InlineKind, Paint, Script, Text};
use decker_typeset::with_printed_quotes;

use super::lists::{automatic_numbers, bullet, paragraph_properties, usual_mark, BOX_INDENTS};
use super::markup::{hundredths, solid, spacing, xml};
use super::{Part, Writer};
use crate::languages::{office, NO_PROOFING};

/// The words that stand for the slide number in a text.
pub(super) const NUMBER: [&str; 2] = ["{{slide}}", "{{number}}"];

/// The font code is written in.
pub(super) const CODE_FONT: &str = "Consolas";

/// What all the runs of a paragraph (or a cell) are given.
#[derive(Debug, Clone, Default)]
pub(super) struct RunDefaults {
    /// The size of their characters, in points.
    pub size: Option<f64>,
    /// Their font.
    pub font: Option<String>,
    /// Their color, for those without one of their own.
    pub color: Option<Paint>,
    /// Whether they are bold.
    pub bold: bool,
}

/// The direction a paragraph says in the file: that of its first letter, but for one from the left, which is said by
/// nothing unless its letters say otherwise.
pub(super) fn direction(paragraph: &Paragraph) -> Option<bool> {
    let rtl = paragraph.is_rtl();
    (rtl || paragraph.text.is_rtl()).then_some(rtl)
}

impl Writer<'_> {
    /// A text body: `tag` is `p:txBody` for a shape, `a:txBody` for a cell.
    pub(super) fn body(&mut self, part: &mut Part, tag: &str, body: &TextBody) -> String {
        let anchor = match body.align.unwrap_or_default() {
            VerticalAlign::Top => "t",
            VerticalAlign::Middle => "ctr",
            VerticalAlign::Bottom => "b",
        };
        let fit = if body.shrink { self.autofit() } else { String::new() };
        let wrap = if body.no_wrap { "none" } else { "square" };
        self.not_bold = body.not_bold;
        let mut out =
            format!("<{tag}><a:bodyPr wrap=\"{wrap}\" rtlCol=\"0\" anchor=\"{anchor}\">{fit}</a:bodyPr><a:lstStyle/>");
        let numbers = automatic_numbers(body);
        for (paragraph, numbers) in body.paragraphs.iter().zip(numbers) {
            out.push_str(&self.paragraph(part, paragraph, numbers));
        }
        // A body has at least one paragraph.
        if body.paragraphs.is_empty() {
            out.push_str("<a:p><a:endParaRPr lang=\"en-US\"/></a:p>");
        }
        self.not_bold = false;
        out.push_str(&format!("</{tag}>"));
        out
    }

    /// One paragraph, numbered as `numbers` says (see [`automatic_numbers`]).
    pub(super) fn paragraph(&mut self, part: &mut Part, paragraph: &Paragraph, numbers: Option<String>) -> String {
        let defaults = RunDefaults { size: paragraph.size, font: paragraph.font.clone(), ..RunDefaults::default() };
        self.alone = displayed_alone(paragraph);
        let runs = self.runs(part, &paragraph.text, &defaults);
        self.alone = None;
        let end = format!("<a:endParaRPr{}/>", self.size_attributes(&CharStyle::default(), &defaults));
        let mark = |level| part.list.level(level).mark.unwrap_or_else(|| usual_mark(level).to_string());
        let rtl = direction(paragraph);
        let own = paragraph.mark.clone();
        let spaces = spacing(paragraph.line_spacing, paragraph.space_before, paragraph.space_after);
        let sign = numbers.or_else(|| paragraph.bullet.map(|level| bullet(&own.unwrap_or_else(|| mark(level)))));
        format!(
            "<a:p>{}{runs}{end}</a:p>",
            paragraph_properties(paragraph.align, rtl, paragraph.bullet.zip(sign), BOX_INDENTS, &spaces)
        )
    }

    /// The runs of a text, each with `look`.
    pub(super) fn runs(&mut self, part: &mut Part, text: &Text, defaults: &RunDefaults) -> String {
        let language = self.element_language.clone().unwrap_or_else(|| self.presentation.meta.language.clone());
        // PowerPoint changes the marks as they are typed, not those of a file it opens.
        let text = &*with_printed_quotes(text, &language);
        let mut out = String::new();
        for (inline, language) in text.inlines().iter().zip(text.languages()) {
            if inline.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted) {
                // The text as it now reads: what a tracked change took out is left out.
                self.once("pptx.revision", "Tracked changes were left out: the current text is written.");
                continue;
            }
            self.atom_language = language.map(String::from);
            out.push_str(&self.inline(part, inline, defaults));
            self.atom_language = None;
        }
        out
    }

    /// One element of a text.
    fn inline(&mut self, part: &mut Part, inline: &Inline, defaults: &RunDefaults) -> String {
        let plain = CharStyle::default();
        match &inline.kind {
            InlineKind::Run(run) => self.styled(part, &run.text, &run.style, defaults),
            InlineKind::Math(math) => self.inline_formula(part, &math.source, defaults),
            InlineKind::LineBreak => format!("<a:br>{}</a:br>", self.properties(part, &plain, defaults)),
            InlineKind::Note(note) => {
                let place = part.place.clone();
                self.warn(&place, "pptx.note", "PowerPoint has no footnotes: the footnote is written in brackets.");
                let content = crate::words::words(&note.content);
                self.styled(part, &format!(" [{content}]"), &plain, defaults)
            }
            InlineKind::Citation(citation) => self.citation(part, citation, defaults),
            InlineKind::Reference(reference) => {
                let place = part.place.clone();
                self.warn(&place, "pptx.reference", "A cross-reference has no target: the label is written.");
                let labels: Vec<&str> = reference.labels().map(String::as_str).collect();
                self.styled(part, &labels.join(", "), &plain, defaults)
            }
            InlineKind::Acronym(acronym) => {
                let shown = self.acronym(&part.place.clone(), &acronym.key, acronym.form);
                self.styled(part, &shown, &plain, defaults)
            }
            // An index mark prints nothing; slides have no index.
            InlineKind::IndexMark(_) => String::new(),
        }
    }

    /// Characters with their style; the slide number where the text names it.
    pub(super) fn styled(
        &mut self,
        part: &mut Part,
        characters: &str,
        style: &CharStyle,
        defaults: &RunDefaults,
    ) -> String {
        let mut out = String::new();
        let mut rest = characters;
        // Each turn writes the characters before the next `{{slide}}`, then its field.
        while let Some((at, word)) = NUMBER.iter().filter_map(|word| rest.find(word).map(|at| (at, *word))).min() {
            out.push_str(&self.plain_run(part, &rest[..at], style, defaults));
            out.push_str(&self.number_field(part, style, defaults));
            rest = &rest[at + word.len()..];
        }
        out.push_str(&self.plain_run(part, rest, style, defaults));
        out
    }

    /// A run of characters, without fields.
    fn plain_run(&mut self, part: &mut Part, characters: &str, style: &CharStyle, defaults: &RunDefaults) -> String {
        if characters.is_empty() {
            return String::new();
        }
        self.arabic = characters.chars().any(decker_typeset::is_arabic);
        let properties = self.properties(part, style, defaults);
        self.arabic = false;
        format!("<a:r>{properties}<a:t>{}</a:t></a:r>", xml(characters))
    }

    /// The slide number, as PowerPoint's field: it shows the number of the slide it is on,
    /// on a slide and on a layout or the master alike. Where PowerPoint would count otherwise than
    /// decker does, the number itself, as text.
    fn number_field(&mut self, part: &mut Part, style: &CharStyle, defaults: &RunDefaults) -> String {
        if let Some(rank) = part.slide.filter(|_| !self.counted_alike) {
            let number = decker_slides::slide_label(self.presentation, rank).unwrap_or_default();
            return self.plain_run(part, &number, style, defaults);
        }
        self.fields += 1;
        // What the field shows until PowerPoint works it out: the slide's number, or `‹#›`
        // on a layout, as PowerPoint writes it.
        let shown = part.slide.map_or_else(|| String::from("‹#›"), |rank| (rank + 1).to_string());
        let properties = self.properties(part, style, defaults);
        format!(
            "<a:fld id=\"{{B6F5B7C2-0000-4000-8000-{:012X}}}\" type=\"slidenum\">{properties}<a:t>{shown}</a:t></a:fld>",
            self.fields
        )
    }

    /// The size and the language of a run, as attributes: its own language, else its
    /// element's, else the presentation's, written as PowerPoint writes it (`en-GB`). "No
    /// proofing" is a switch.
    fn size_attributes(&self, style: &CharStyle, defaults: &RunDefaults) -> String {
        let language =
            style.language.as_deref().or(self.element_language.as_deref()).unwrap_or(&self.presentation.meta.language);
        let mut out = match office(language) {
            Some(tag) => format!(" lang=\"{}\"", xml(&tag)),
            None if language == NO_PROOFING => String::from(" noProof=\"1\""),
            None => String::new(),
        };
        if let Some(size) = defaults.size {
            out.push_str(&format!(" sz=\"{}\"", hundredths(size)));
        }
        out
    }

    /// The properties of a run (`a:rPr`): its defaults, then its color, highlight, font and
    /// link in the order of the schema.
    pub(super) fn properties(&mut self, part: &mut Part, style: &CharStyle, defaults: &RunDefaults) -> String {
        let mut attributes = self.size_attributes(style, defaults);
        let switches = [
            (style.bold || defaults.bold, " b=\"1\""),
            (self.not_bold && !style.bold && !defaults.bold, " b=\"0\""),
            (style.italic, " i=\"1\""),
            (style.underline, " u=\"sng\""),
            (style.strike, " strike=\"sngStrike\""),
            (style.small_caps, " cap=\"small\""),
        ];
        for (on, attribute) in switches {
            if on {
                attributes.push_str(attribute);
            }
        }
        match style.script {
            Script::Superscript => attributes.push_str(" baseline=\"30000\""),
            Script::Subscript => attributes.push_str(" baseline=\"-25000\""),
            Script::Normal => {}
        }
        let mut children = String::new();
        if let Some(color) = style.color.or(defaults.color).or(part.text.map(Paint::Fixed)) {
            children.push_str(&solid(color));
        }
        if let Some(color) = style.highlight {
            children.push_str(&format!("<a:highlight>{}</a:highlight>", super::markup::rgb(color)));
        }
        let font = if style.code { Some(CODE_FONT) } else { defaults.font.as_deref() };
        if let Some(font) = font {
            children.push_str(&format!("<a:latin typeface=\"{}\"/>", xml(font)));
        }
        if self.arabic {
            children.push_str(&format!("<a:cs typeface=\"{}\"/>", decker_typeset::ARABIC_FONT));
        }
        if let Some(link) = &style.link {
            let id = part.relations.link(link);
            children.push_str(&format!("<a:hlinkClick r:id=\"{id}\"/>"));
        }
        if style.named.is_some() {
            self.once("pptx.style", "PowerPoint has no character styles: the style names were left out.");
        }
        if children.is_empty() {
            format!("<a:rPr{attributes} dirty=\"0\"/>")
        } else {
            format!("<a:rPr{attributes} dirty=\"0\">{children}</a:rPr>")
        }
    }

    /// A formula in the line: Office math, or its source when Office math cannot hold it
    /// or the text is the stand-in for programs that do not read it.
    fn inline_formula(&mut self, part: &mut Part, source: &str, defaults: &RunDefaults) -> String {
        let code = CharStyle { code: true, ..CharStyle::default() };
        if self.math_as_text {
            return self.plain_run(part, source, &code, defaults);
        }
        let colored = self.colors_here(part).in_formula(source).into_owned();
        match crate::docx::formula::omml(&self.symbols_here(), &colored) {
            Ok(omml) => {
                self.wrote_math = true;
                let properties = self.properties(part, &CharStyle { italic: true, ..CharStyle::default() }, defaults);
                let math = format!("<m:oMath>{}</m:oMath>", with_run_properties(&omml, &properties));
                match &self.alone {
                    Some(place) => {
                        let place = format!("<m:oMathParaPr><m:jc m:val=\"{place}\"/></m:oMathParaPr>");
                        format!("<a14:m><m:oMathPara>{place}{math}</m:oMathPara></a14:m>")
                    }
                    None => format!("<a14:m>{math}</a14:m>"),
                }
            }
            Err(why) => {
                let place = part.place.clone();
                let message = format!(
                    "Could not convert a formula to Office math: {why}. The formula source is \
                 written instead."
                );
                self.warn(&place, "pptx.formula", &message);
                self.plain_run(part, source, &code, defaults)
            }
        }
    }

    /// What the names of the notations stand for where the writer is: the language of the
    /// formula's passage, else of its element, else of the presentation.
    pub(super) fn symbols_here(&mut self) -> crate::docx::formula::Definitions {
        let place = self.atom_language.clone().or_else(|| self.element_language.clone());
        self.symbols.at(place.as_deref())
    }

    /// An acronym, in the form asked, from the notations.
    fn acronym(&mut self, place: &str, key: &str, form: AcronymForm) -> String {
        let here = self.atom_language.clone().or_else(|| self.element_language.clone());
        let presentation = self.presentation.meta.language.clone();
        let found = self.notations.and_then(|set| {
            let entry = set.acronyms.iter().find(|known| known.name == key)?;
            // The forms of the language of the place: a French passage prints French ones.
            let language = set.language_at(here.as_deref(), &presentation);
            let form = |text: &decker_science::notations::Translated| {
                set.text_in(text, language).map(|rendered| rendered.typst.clone())
            };
            Some((form(&entry.short).unwrap_or_default(), form(&entry.long).unwrap_or_default(), entry.abbreviation))
        });
        let Some((short, long, abbreviation)) = found else {
            let message = format!("The acronym {key} is not in the notations: the name is written instead.");
            self.warn(place, "pptx.acronym", &message);
            return key.to_string();
        };
        // The long form at its first use in the whole presentation, as in a document.
        let first = !abbreviation && !long.is_empty() && self.expanded.insert(key.to_string());
        match form {
            AcronymForm::Short => short,
            AcronymForm::Long => long,
            AcronymForm::Auto if first => format!("{long} ({short})"),
            AcronymForm::Auto => short,
            AcronymForm::Plural if first => format!("{long}s ({short}s)"),
            AcronymForm::Plural => format!("{short}s"),
        }
    }
}

/// OMML with DrawingML's run properties put in each of its runs (`m:r`), after the math
/// properties of the run when it has some: that is where PowerPoint reads the size, the
/// color and the font of a formula.
pub(super) fn with_run_properties(omml: &str, properties: &str) -> String {
    let mut out = String::with_capacity(omml.len() * 2);
    let mut rest = omml;
    while let Some(at) = rest.find("<m:r>") {
        let (before, after) = rest.split_at(at + "<m:r>".len());
        out.push_str(before);
        rest = after;
        // `m:rPr` comes first in a run; the drawing's properties go after it.
        if rest.starts_with("<m:rPr>") {
            if let Some(end) = rest.find("</m:rPr>") {
                let (math, after) = rest.split_at(end + "</m:rPr>".len());
                out.push_str(math);
                rest = after;
            }
        }
        // The color a part of the formula has is written as Word's: it goes before the one of the whole.
        let own = rest.strip_prefix("<w:rPr>").and_then(|own| own.split_once("</w:rPr>"));
        match own {
            Some((own, after)) => {
                let color = own.split_once("<w:color w:val=\"").and_then(|(_, color)| color.split('"').next());
                out.push_str(&recolored(properties, color.unwrap_or_default()));
                rest = after;
            }
            None => out.push_str(properties),
        }
    }
    out.push_str(rest);
    out
}

/// The properties of a run (`a:rPr`) in another color.
fn recolored(properties: &str, color: &str) -> String {
    let fill = format!("<a:solidFill><a:srgbClr val=\"{color}\"/></a:solidFill>");
    if let Some((before, rest)) = properties.split_once("<a:solidFill>") {
        let after = rest.split_once("</a:solidFill>").map_or("", |(_, after)| after);
        return format!("{before}{fill}{after}");
    }
    match properties.split_once('>') {
        Some((tag, _)) if tag.ends_with('/') => format!("{}>{fill}</a:rPr>", tag.trim_end_matches('/')),
        Some((tag, rest)) => format!("{tag}>{fill}{rest}"),
        None => properties.to_string(),
    }
}

/// Where the only thing of a paragraph stands when it is a formula set as a displayed one: PowerPoint has a
/// paragraph of its own for it (`m:oMathPara`), with its own alignment.
fn displayed_alone(paragraph: &Paragraph) -> Option<&'static str> {
    let [only] = paragraph.text.inlines() else { return None };
    let InlineKind::Math(math) = &only.kind else { return None };
    crate::math::looks::is_displayed(&math.source).then_some(match paragraph.align {
        Some(Align::Left) | None => "left",
        Some(Align::Right) => "right",
        _ => "centerGroup",
    })
}

/// A text cut at its line breaks: one text a line, as the paragraphs of speaker notes.
pub(super) fn lines(text: &Text) -> Vec<Text> {
    let mut lines = vec![Vec::new()];
    for inline in text.inlines() {
        if matches!(inline.kind, InlineKind::LineBreak) {
            lines.push(Vec::new());
        } else if let Some(line) = lines.last_mut() {
            line.push(inline.clone());
        }
    }
    lines.into_iter().map(Text::from_inlines).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_properties_go_after_the_math_properties_of_each_run() {
        let omml = "<m:r><m:t>x</m:t></m:r><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>2</m:t></m:r>";
        assert_eq!(
            with_run_properties(omml, "<a:rPr/>"),
            "<m:r><a:rPr/><m:t>x</m:t></m:r><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><a:rPr/><m:t>2</m:t></m:r>"
        );
    }

    #[test]
    fn a_part_of_a_formula_keeps_its_color() {
        let own = "<w:rPr><w:color w:val=\"C00000\"/></w:rPr>";
        let omml = format!("<m:r>{own}<m:t>x</m:t></m:r>");
        let red = "<a:solidFill><a:srgbClr val=\"C00000\"/></a:solidFill>";
        for (properties, expected) in [
            ("<a:rPr i=\"1\"/>", format!("<a:rPr i=\"1\">{red}</a:rPr>")),
            ("<a:rPr><a:latin/></a:rPr>", format!("<a:rPr>{red}<a:latin/></a:rPr>")),
            ("<a:rPr><a:solidFill>b</a:solidFill><a:latin/></a:rPr>", format!("<a:rPr>{red}<a:latin/></a:rPr>")),
        ] {
            assert_eq!(with_run_properties(&omml, properties), format!("<m:r>{expected}<m:t>x</m:t></m:r>"));
        }
    }

    #[test]
    fn a_text_is_cut_at_its_line_breaks() {
        let text = Text::from_inlines(vec![
            Inline::run("one", CharStyle::default()),
            Inline::new(InlineKind::LineBreak),
            Inline::run("two", CharStyle::default()),
        ]);
        let cut: Vec<String> = lines(&text).iter().map(Text::to_plain).collect();
        assert_eq!(cut, ["one", "two"]);
    }
}
