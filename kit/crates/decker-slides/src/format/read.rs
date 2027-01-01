//! The records of a file (`records.rs`) turned into a presentation.
//!
//! Every element and slide gets a new id here, from the presentation being built: ids
//! are not saved.

use decker_doc::format::editions;
use decker_doc::{tags_in, Author, Column, CreditPlace, Crop, Diagnostic, Merge, Metadata, Picture, Place, Table};
use decker_layout::unread::kept;
use decker_text::markdown::{self, Names};
use decker_text::{Color, Paint, Text};

use super::limits::Limits;
use super::records::{
    AuthorRecord, ElementRecord, FileRecord, LayoutRecord, LevelRecord, NodeRecord, ParagraphRecord, PlaceholderRecord,
    RevealRecord, SlideRecord, StepRecord, StrokeRecord, StyleRecord, ThemeRecord,
};
use super::FormatError;
use crate::animation::{Changes, Step};
use crate::edit::usual_place;
use crate::element::{Element, ElementAttrs, ElementId, ElementKind};
use crate::geometry::{Point, Rect, Size};
use crate::kinds::{
    CellFill, Credits, Formula, Group, Mask, Outline, PictureBox, References, SymbolList, TableBox, TextBox, TypstBox,
    Video,
};
use crate::presentation::{Presentation, Settings};
use crate::shape::{PathNode, Shape};
use crate::sheets::SlidesPages;
use crate::slide::{Slide, SlideAttrs, SlideId, Transition};
use crate::style::{Stroke, Style};
use crate::text::{Paragraph, TextBody};
use crate::theme::{Layout, LevelStyle, Placeholder, PlaceholderStyle, Theme};

/// What reading needs as it goes: the names `@name` may stand for, and the presentation
/// being built, which gives the ids.
///
/// `'a` (a "lifetime") says that the reader holds the names lent to it, and cannot outlive
/// them; it stays inside this module.
pub(super) struct Reader<'a> {
    /// The names of the presentation (its acronyms).
    pub names: &'a Names,
    /// The presentation being built.
    pub presentation: Presentation,
    /// What checks the numbers.
    limits: Limits,
    /// The slide being read, and its layout put together with its theme: an element with no place of its own
    /// takes that of its placeholder. `None` outside the slides of a file.
    slide: Option<(SlideId, Option<Layout>)>,
    /// How many groups the element being read is in.
    depth: usize,
}

/// A color from `#rrggbb`, or a color of the theme by its name.
fn color(text: Option<String>) -> Result<Option<Paint>, FormatError> {
    // `transpose` turns an `Option` of a `Result` into a `Result` of an `Option`, so that
    // `?` can stop at a color that cannot be read.
    text.map(|text| Paint::parse(&text).ok_or(FormatError::Color(text))).transpose()
}

/// A color a theme gives, from `#rrggbb`: it cannot be one of the theme's.
fn given(text: Option<String>) -> Result<Option<Color>, FormatError> {
    text.map(|text| Color::from_hex(&text).ok_or(FormatError::ThemeColor(text))).transpose()
}

/// The background of a theme, from `#rrggbb` or a gradient of two such colors: it gives the theme its background,
/// so it cannot be a color of the theme.
fn own(text: Option<String>) -> Result<Option<Paint>, FormatError> {
    let plain = |text: &String| Paint::parse(text).filter(|paint| paint.role().is_none());
    text.map(|text| plain(&text).ok_or(FormatError::ThemeColor(text))).transpose()
}

/// A rectangle from `[x, y, width, height]`.
fn rect(values: [f64; 4]) -> Rect {
    let [x, y, width, height] = values;
    Rect::new(x, y, width, height)
}

/// A point from `[x, y]`.
fn point(values: [f64; 2]) -> Point {
    Point { x: values[0], y: values[1] }
}

/// A node of a path from what is written.
fn node(node: NodeRecord) -> PathNode {
    PathNode { point: point(node.point), before: node.before.map(point), after: node.after.map(point) }
}

/// A line from what is written.
fn stroke(record: Option<StrokeRecord>) -> Result<Option<Stroke>, FormatError> {
    let Some(record) = record else { return Ok(None) };
    let color = Paint::parse(&record.color).ok_or(FormatError::Color(record.color))?;
    Ok(Some(Stroke { color, width: record.width, dash: record.dash }))
}

/// An author from what is written.
fn author(record: AuthorRecord) -> Author {
    Author {
        name: record.name,
        // Counted from 1 in the file, from 0 in the model.
        affiliations: record.affiliations.iter().map(|number| number.saturating_sub(1)).collect(),
        email: record.email,
        orcid: record.orcid,
        corresponding: record.corresponding,
        unread: kept(&record.unread),
    }
}

/// Fonts and colors from what is written.
fn style(record: StyleRecord) -> Result<Style, FormatError> {
    let palette = record.palette.into_iter().map(|own| given(Some(own)));
    // Collecting into a `Result` stops at the first color that cannot be read.
    let palette: Vec<Option<Color>> = palette.collect::<Result<_, _>>()?;
    Ok(Style {
        font: record.font,
        size: record.size,
        color: given(record.color)?,
        accent: given(record.accent)?,
        quiet: given(record.quiet)?,
        palette: palette.into_iter().flatten().collect(),
    })
}

/// The look of a level of a list from what is written.
fn level(record: LevelRecord) -> Result<LevelStyle, FormatError> {
    Ok(LevelStyle { size: record.size, color: color(record.color)?, mark: record.mark })
}

/// A placeholder from what is written.
fn placeholder(record: PlaceholderRecord) -> Result<Placeholder, FormatError> {
    let style = PlaceholderStyle {
        size: record.size,
        bold: record.bold,
        color: color(record.color)?,
        font: record.font,
        align: record.align,
        bullets: record.bullets,
        vertical: record.vertical,
        space_before: record.space_before,
        space_after: record.space_after,
        line_spacing: record.line_spacing,
        mark: record.mark,
        levels: record.levels.into_iter().map(level).collect::<Result<_, _>>()?,
    };
    Ok(Placeholder {
        name: record.name,
        rect: record.rect.map(rect),
        style,
        prefix: record.prefix,
        unread: kept(&record.unread),
    })
}

/// A build step from what is written.
fn step(record: StepRecord) -> Result<Step, FormatError> {
    let changes = Changes {
        rect: record.rect.map(rect),
        rotation: record.rotation,
        opacity: record.opacity,
        fill: color(record.fill)?,
        color: color(record.color)?,
    };
    Ok(Step {
        at: record.at,
        changes,
        duration: record.duration,
        delay: record.delay,
        easing: record.easing,
        trigger: record.trigger,
        order: record.order,
        unread: kept(&record.unread),
    })
}

impl<'a> Reader<'a> {
    /// A reader that puts what it reads in a presentation.
    pub(super) fn new(names: &'a Names, presentation: Presentation) -> Reader<'a> {
        Reader { names, presentation, limits: Limits::default(), slide: None, depth: 0 }
    }

    /// Keeps what was just put right for the person, with the place it is about.
    fn say(&mut self, place: &Place) {
        for one in std::mem::take(&mut self.limits.refused) {
            let said = Diagnostic::warning("slides.limits", place.clone(), one.fault);
            self.presentation.put_right.push(said.with_hint(one.used));
        }
    }

    /// Names the layout or the theme in what was said since there were `before` things: no place can.
    fn named(&mut self, before: usize, of: &str) {
        for one in &mut self.presentation.put_right[before..] {
            one.message.push_str(&format!(" It is in the {of}."));
        }
    }

    /// The rectangle of an element: the one written, else that of its placeholder, else where a new one is put.
    /// In a group, the whole group.
    fn place(&self, written: Option<[f64; 4]>, kind: &ElementKind) -> Rect {
        let of_placeholder = || {
            let ElementKind::Text(text_box) = kind else { return None };
            let layout = self.slide.as_ref()?.1.as_ref()?;
            layout.placeholder(text_box.placeholder.as_deref()?)?.rect
        };
        match written {
            Some(written) => rect(written),
            None if self.depth > 0 => Rect::UNIT,
            None => of_placeholder().unwrap_or_else(|| usual_place(kind, self.presentation.settings.size)),
        }
    }
    /// A text from its Markdown.
    fn text(&self, source: &str) -> Text {
        markdown::read(source.trim(), self.names)
    }

    /// The whole presentation from its file.
    pub(super) fn file(mut self, record: FileRecord) -> Result<Presentation, FormatError> {
        self.presentation.meta = Metadata {
            title: self.text(&record.title),
            authors: record.authors.into_iter().map(author).collect(),
            affiliations: record.affiliations,
            summary: self.text(&record.summary),
            keywords: record.keywords,
            date: record.date,
            language: record.language,
            bibliography: record.bibliography,
            track_changes: record.track_changes,
            // Nothing of a slide is numbered but its notes.
            numbers_on_demand: false,
            hide_authors: record.hide_authors,
            editions: editions::read(record.editions)?,
            // Nothing of a slide is numbered by its tags.
            tags: Vec::new(),
            file: record.file.into(),
            pictures: record.pictures.into_iter().map(|entry| entry.read(self.names)).collect(),
            unread: kept(&record.unread),
        };
        let usual = Size::default();
        let width = self.limits.side(record.width, usual.width, "slide width");
        let height = self.limits.side(record.height, usual.height, "slide height");
        self.say(&Place::Document);
        self.presentation.settings = Settings {
            size: Size { width, height },
            preamble: record.preamble,
            citation_style: record.citation_style,
            pdf_standard: record.pdf_standard,
            pdf_slides: SlidesPages::of_word(&record.pdf_slides),
            slide_numbers: record.slide_numbers,
        };
        for theme in record.themes {
            let theme = self.theme(theme)?;
            self.presentation.push_theme(theme);
        }
        for layout in record.layouts {
            let layout = self.layout(layout)?;
            self.presentation.push_layout(layout);
        }
        for slide in record.slides {
            let slide = self.slide(slide)?;
            self.presentation.slides_mut().push(slide);
        }
        self.presentation.review = self.review(record.comments, record.proposals)?;
        Ok(self.presentation)
    }

    /// Elements from what is written.
    fn elements(&mut self, records: Vec<ElementRecord>) -> Result<Vec<Element>, FormatError> {
        records.into_iter().map(|record| self.element(record)).collect()
    }

    /// A theme from what is written.
    pub(super) fn theme(&mut self, mut record: ThemeRecord) -> Result<Theme, FormatError> {
        self.limits.style(&mut record.style);
        record.placeholders.iter_mut().for_each(|one| self.limits.placeholder(one));
        let before = self.presentation.put_right.len();
        self.say(&Place::Document);
        let theme = Theme {
            name: record.name,
            style: style(record.style)?,
            background: own(record.background)?,
            elements: self.elements(record.elements)?,
            placeholders: record.placeholders.into_iter().map(placeholder).collect::<Result<_, _>>()?,
            unread: kept(&record.unread),
        };
        self.named(before, &format!("theme “{}”", theme.name));
        Ok(theme)
    }

    /// A layout from what is written.
    pub(super) fn layout(&mut self, mut record: LayoutRecord) -> Result<Layout, FormatError> {
        self.limits.style(&mut record.style);
        record.placeholders.iter_mut().for_each(|one| self.limits.placeholder(one));
        let before = self.presentation.put_right.len();
        self.say(&Place::Document);
        let layout = Layout {
            name: record.name,
            theme: record.theme,
            style: style(record.style)?,
            background: color(record.background)?,
            elements: self.elements(record.elements)?,
            placeholders: record.placeholders.into_iter().map(placeholder).collect::<Result<_, _>>()?,
            hide_theme_elements: record.hide_theme_elements,
            unread: kept(&record.unread),
        };
        self.named(before, &format!("layout “{}”", layout.name));
        Ok(layout)
    }

    /// A slide from what is written.
    pub(super) fn slide(&mut self, mut record: SlideRecord) -> Result<Slide, FormatError> {
        self.limits.transition(&mut record.transition_duration);
        let attrs = SlideAttrs {
            name: record.name,
            layout: record.layout,
            section: record.section,
            subsection: record.subsection,
            background: color(record.background)?,
            transition: Transition { effect: record.transition, duration: record.transition_duration },
            only: tags_in(&record.only),
            unread: kept(&record.unread),
        };
        // The slide takes its id before its elements: ids are given in the order of the
        // file, as [`Presentation::renumbered`] gives them.
        let mut slide = self.presentation.new_slide(attrs);
        slide.notes = markdown::read_paragraphs(record.notes.trim(), self.names);
        let layout = self.presentation.layout_of(&slide);
        self.slide = Some((slide.id, layout));
        self.say(&Place::Slide { slide: slide.id.0, element: None });
        slide.elements = self.elements(record.elements)?;
        self.slide = None;
        Ok(slide)
    }

    /// An element from what is written, with a new id.
    pub(super) fn element(&mut self, mut record: ElementRecord) -> Result<Element, FormatError> {
        // A group takes its id before the elements it holds, as in the file.
        let id = ElementId(self.presentation.fresh_id());
        self.limits.element(&mut record);
        let place = self
            .slide
            .as_ref()
            .map_or(Place::Document, |(slide, _)| Place::Slide { slide: slide.0, element: Some(id.0) });
        self.say(&place);
        let written = record.rect;
        let steps = std::mem::take(&mut record.steps).into_iter().map(step).collect::<Result<_, _>>()?;
        let mut attrs = ElementAttrs {
            name: std::mem::take(&mut record.name),
            rect: Rect::default(),
            rotation: record.rotation,
            steps,
            reveal: record.reveal.as_ref().map(RevealRecord::read),
            language: std::mem::take(&mut record.language),
            locked: record.locked,
            hidden: record.hidden,
            unread: kept(&record.unread),
        };
        let kind = match record.kind.as_str() {
            "text" => ElementKind::Text(self.text_box(record)?),
            "picture" => ElementKind::Picture(self.picture(record)?),
            "video" => ElementKind::Video(video(record)),
            "shape" => ElementKind::Shape(self.shape(record)?),
            "table" => ElementKind::Table(self.table(record)?),
            "formula" => ElementKind::Formula(Formula {
                source: record.source,
                size: record.size,
                color: color(record.color)?,
                alt: record.alt,
            }),
            "typst" => ElementKind::Typst(TypstBox { source: record.source }),
            "outline" => ElementKind::Outline(Outline {
                size: record.size,
                color: color(record.color)?,
                highlight: color(record.highlight)?,
                subsections: record.subsections.unwrap_or(true),
            }),
            "references" => ElementKind::References(References { size: record.size }),
            "credits" => ElementKind::Credits(Credits { size: record.size }),
            "symbols" => ElementKind::Symbols(SymbolList { size: record.size }),
            "group" => {
                self.depth += 1;
                let elements = self.elements(record.elements);
                self.depth -= 1;
                ElementKind::Group(Group { elements: elements? })
            }
            _ => return Err(FormatError::Kind(record.kind)),
        };
        attrs.rect = self.place(written, &kind);
        Ok(Element { id, attrs, kind })
    }

    /// The paragraphs of a text from what is written.
    fn body(&self, record: &mut ElementRecord) -> TextBody {
        let paragraph = |paragraph: ParagraphRecord| Paragraph {
            text: self.text(&paragraph.text),
            align: paragraph.align,
            bullet: paragraph.bullet,
            numbers: paragraph.numbers,
            start: paragraph.start,
            mark: paragraph.mark,
            rtl: paragraph.rtl,
            size: paragraph.size,
            font: paragraph.font,
            space_before: paragraph.space_before,
            space_after: paragraph.space_after,
            line_spacing: paragraph.line_spacing,
            click: paragraph.click,
            unread: kept(&paragraph.unread),
        };
        let paragraphs = std::mem::take(&mut record.paragraphs).into_iter().map(paragraph).collect();
        TextBody {
            paragraphs,
            align: record.vertical,
            shrink: record.shrink,
            no_wrap: record.no_wrap,
            not_bold: record.not_bold,
        }
    }

    /// A text box from what is written.
    fn text_box(&self, mut record: ElementRecord) -> Result<TextBox, FormatError> {
        Ok(TextBox {
            body: self.body(&mut record),
            placeholder: record.placeholder,
            fill: color(record.fill)?,
            stroke: stroke(record.stroke)?,
        })
    }

    /// A picture from what is written.
    fn picture(&self, record: ElementRecord) -> Result<PictureBox, FormatError> {
        let mask = match record.mask.as_str() {
            "" => Mask::Rectangle,
            "ellipse" => Mask::Ellipse,
            "rounded" => Mask::Rounded(record.radius),
            "path" => Mask::Path(record.path.into_iter().map(node).collect()),
            _ => return Err(FormatError::Mask(record.mask)),
        };
        let crop = record.crop.map(|[left, bottom, right, top]| Crop { left, bottom, right, top });
        let picture = Picture {
            source: record.source,
            caption: self.text(&record.caption),
            label: None,
            alt: record.alt,
            // Its rectangle gives its width.
            width: None,
            crop,
            credit: CreditPlace::of_word(&record.credit),
            unread: None,
        };
        Ok(PictureBox {
            picture,
            mask,
            flip_horizontal: record.flip_horizontal,
            flip_vertical: record.flip_vertical,
            plate: record.plate,
            opacity: record.opacity,
        })
    }

    /// A shape from what is written.
    fn shape(&self, mut record: ElementRecord) -> Result<Shape, FormatError> {
        Ok(Shape {
            body: self.body(&mut record),
            kind: record.shape,
            fill: color(record.fill)?,
            stroke: stroke(record.stroke)?,
            flip: record.flip,
            reverse: record.reverse,
            path: record.path.into_iter().map(node).collect(),
            closed: record.closed,
            heads: record.heads,
            area: record.area.map(rect),
        })
    }

    /// A table from what is written. The grid is full as [`Table`] wants it: a short row gets empty cells, and
    /// a longer one than the columns said gives the table more columns, so that no word of a table written by
    /// hand, which may say no columns at all, is lost.
    fn table(&self, record: ElementRecord) -> Result<TableBox, FormatError> {
        let mut columns: Vec<Column> =
            record.columns.iter().map(|column| Column { align: column.align, width: column.width }).collect();
        let longest = record.rows.iter().map(Vec::len).max().unwrap_or(0);
        columns.resize(Table::width(record.rows.len(), columns.len().max(longest)), Column::default());
        let row = |cells: Vec<String>| {
            let mut row: Vec<Text> = cells.iter().map(|cell| self.text(cell)).collect();
            row.resize(columns.len(), Text::new());
            row
        };
        let rows = record.rows.into_iter().map(row).collect();
        let merge = |[row, column, rows, columns]: [usize; 4]| Merge { row, column, rows, columns };
        let merges = record.merges.into_iter().map(merge).collect();
        let caption = self.text(&record.caption);
        let table =
            Table { columns, rows, header_rows: record.header_rows, merges, caption, ..Table::default() }.settled();
        let mut fills = Vec::new();
        for fill in record.fills {
            let color = Paint::parse(&fill.color).ok_or(FormatError::Color(fill.color))?;
            fills.push(CellFill { row: fill.row, column: fill.column, color });
        }
        let mut read = TableBox {
            table,
            fills,
            stroke: stroke(record.stroke)?,
            size: record.size,
            heights: record.heights,
            rtl: record.rtl,
        };
        read.settle_heights();
        Ok(read)
    }
}

/// A video from what is written.
fn video(record: ElementRecord) -> Video {
    Video {
        source: record.source,
        poster: record.poster,
        play: record.play,
        looping: record.looping,
        duration: record.duration,
        sound: record.sound,
    }
}
