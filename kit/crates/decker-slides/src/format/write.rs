//! The presentation turned into the records of its file (`records.rs`).
//!
//! One function for each structure of the file. Nothing is decided here: the records say what is
//! left out because it is empty. `read.rs` is the same road the other way, with the checks.

use decker_doc::format::editions;
use decker_doc::{Author, Picture, PictureEntry};
use decker_layout::unread::table;
use decker_text::markdown;
use decker_text::Paint;
use toml::Table;

use super::records::{
    AuthorRecord, ColumnRecord, ElementRecord, FileRecord, FillRecord, LayoutRecord, LevelRecord, NodeRecord,
    ParagraphRecord, PlaceholderRecord, RevealRecord, SlideRecord, StepRecord, StrokeRecord, StyleRecord, ThemeRecord,
};
use super::review;
use super::unread::{part, ranked};
use crate::animation::Step;
use crate::editions::SlideNumbers;
use crate::element::{Element, ElementKind};
use crate::geometry::{Point, Rect};
use crate::kinds::{Mask, Outline, PictureBox, TableBox, TextBox, Video};
use crate::presentation::Presentation;
use crate::review::{Proposal, Proposed};
use crate::shape::{Arrowheads, Shape};
use crate::slide::Slide;
use crate::style::{Dash, Stroke, Style};
use crate::text::{Paragraph, TextBody};
use crate::theme::{Layout, LevelStyle, Placeholder, Theme};

/// The whole presentation as written.
pub(super) fn file(presentation: &Presentation) -> FileRecord {
    let meta = &presentation.meta;
    let settings = &presentation.settings;
    FileRecord {
        format: format_needed(presentation),
        title: markdown::write_on_one_line(&meta.title),
        date: meta.date.clone(),
        language: meta.language.clone(),
        keywords: meta.keywords.clone(),
        affiliations: meta.affiliations.clone(),
        summary: markdown::write(&meta.summary),
        bibliography: meta.bibliography.clone(),
        track_changes: meta.track_changes,
        hide_authors: meta.hide_authors,
        editions: editions::written(&meta.editions),
        pictures: meta.pictures.iter().map(PictureEntry::from).collect(),
        width: Some(settings.size.width),
        height: Some(settings.size.height),
        preamble: settings.preamble.clone(),
        citation_style: settings.citation_style.clone(),
        pdf_standard: settings.pdf_standard.clone(),
        pdf_slides: settings.pdf_slides.word(),
        slide_numbers: settings.slide_numbers,
        file: (&meta.file).into(),
        authors: meta.authors.iter().map(author).collect(),
        themes: presentation.themes().iter().map(theme).collect(),
        layouts: presentation.layouts().iter().map(layout).collect(),
        slides: presentation.slides().iter().map(slide).collect(),
        comments: review::comments(presentation),
        proposals: review::proposals(presentation),
        unread: table(&meta.unread),
    }
}

/// The format of a presentation with colors of its theme by their role, a choice about the plate of a picture, or a
/// proposal about its design or its title block.
const THEMED: u32 = 3;

/// The format of gradients, of what is seen through, of numbered lists, of lists whose levels or points have their
/// own look, and of rows with a height.
const LISTED: u32 = 4;

/// The format of dashed lines, of the space around paragraphs, of the distance between lines, and of a handout with
/// numbers of its own.
const SPACED: u32 = 5;

/// The format of a list of symbols.
const SYMBOLS: u32 = 6;

/// The lowest number of the format that has all a presentation has, on its slides and on those proposed; `None` for
/// the first, so that every decker reads the file. The highest number is [`super::FORMAT`].
fn format_needed(presentation: &Presentation) -> Option<u32> {
    let slides = presentation.slides().iter().map(of_slide);
    let themes = presentation.themes().iter().map(of_theme);
    let layouts = presentation.layouts().iter().map(of_layout);
    let proposals = presentation.review.proposals.iter().map(of_proposal);
    let numbers = (presentation.settings.slide_numbers != SlideNumbers::default()).then_some(SPACED);
    let editions = (!presentation.meta.editions.is_empty()).then_some(super::FORMAT);
    slides.chain(themes).chain(layouts).chain(proposals).chain([numbers, editions]).max().flatten()
}

/// The format a theme needs.
fn of_theme(theme: &Theme) -> Option<u32> {
    let own = [theme.style.quiet.map(|_| THEMED), theme.background.and_then(of_paint)];
    let placed = theme.placeholders.iter().map(of_placeholder);
    own.into_iter().chain(placed).chain(theme.elements.iter().map(of_element)).max().flatten()
}

/// The format a layout needs.
fn of_layout(layout: &Layout) -> Option<u32> {
    let own = [layout.style.quiet.map(|_| THEMED), layout.background.and_then(of_paint)];
    let placed = layout.placeholders.iter().map(of_placeholder);
    own.into_iter().chain(placed).chain(layout.elements.iter().map(of_element)).max().flatten()
}

/// The format a placeholder needs.
fn of_placeholder(own: &Placeholder) -> Option<u32> {
    let style = &own.style;
    if style.space_before.or(style.space_after).or(style.line_spacing).is_some() {
        return Some(SPACED);
    }
    let listed = own.style.mark.is_some() || !own.style.levels.is_empty();
    listed.then_some(LISTED).or(own.style.color.and_then(of_paint))
}

/// The format a slide needs.
fn of_slide(slide: &Slide) -> Option<u32> {
    let tags = (!slide.attrs.only.is_empty()).then_some(super::FORMAT);
    slide.elements.iter().map(of_element).max().flatten().max(slide.attrs.background.and_then(of_paint)).max(tags)
}

/// The format a proposal needs.
fn of_proposal(proposal: &Proposal) -> Option<u32> {
    match &proposal.what {
        Proposed::Design { .. } | Proposed::Head { .. } => Some(THEMED),
        Proposed::Add { slide, .. } => of_slide(slide),
        Proposed::Change { before, slide } => of_slide(before).max(of_slide(slide)),
        Proposed::Remove { .. } | Proposed::Move { .. } => None,
    }
}

/// The format a paint needs.
fn of_paint(paint: Paint) -> Option<u32> {
    match paint {
        Paint::Blend(_) | Paint::Clear(_) => Some(LISTED),
        plain => plain.role().map(|_| THEMED),
    }
}

/// Whether an element has a dashed line or a paragraph with a spacing of its own.
fn is_spaced(kind: &ElementKind) -> bool {
    let (body, stroke) = match kind {
        ElementKind::Text(text_box) => (Some(&text_box.body), text_box.stroke),
        ElementKind::Shape(shape) => (Some(&shape.body), shape.stroke),
        ElementKind::Table(table) => (None, table.stroke),
        _ => (None, None),
    };
    let spaced = |own: &Paragraph| own.space_before.or(own.space_after).or(own.line_spacing).is_some();
    stroke.is_some_and(|stroke| stroke.dash != Dash::Solid)
        || body.is_some_and(|body| body.paragraphs.iter().any(spaced))
}

/// The format an element needs, with all it holds.
fn of_element(element: &Element) -> Option<u32> {
    if is_spaced(&element.kind) {
        return Some(SPACED);
    }
    let numbered = |body: &TextBody| {
        let numbered = body
            .paragraphs
            .iter()
            .any(|own| own.numbers.is_some() || own.start.is_some() || own.mark.is_some() || own.rtl.is_some());
        numbered.then_some(LISTED)
    };
    let mut needed = match &element.kind {
        ElementKind::Picture(one) if one.opacity.is_some() || matches!(one.mask, Mask::Path(_)) => Some(LISTED),
        ElementKind::Picture(one) => one.plate.map(|_| THEMED),
        ElementKind::Shape(shape) if shape.area.is_some() || shape.heads != Arrowheads::None => Some(LISTED),
        ElementKind::Text(text_box) => numbered(&text_box.body),
        ElementKind::Shape(shape) => numbered(&shape.body),
        ElementKind::Table(table) => (table.rtl || !table.heights.is_empty()).then_some(LISTED),
        ElementKind::Symbols(_) => Some(SYMBOLS),
        ElementKind::Group(group) => group.elements.iter().map(of_element).max().flatten(),
        _ => None,
    };
    // On a copy: the walk is the one that changes colors.
    if needed < Some(LISTED) {
        element.clone().each_paint(&mut |paint| needed = needed.max(of_paint(*paint)));
    }
    needed
}

/// A color as `#rrggbb`, or by its name in the theme.
fn color(color: Option<impl Into<Paint>>) -> Option<String> {
    color.map(|color| color.into().to_string())
}

/// A rectangle as `[x, y, width, height]`.
fn rect(rect: &Rect) -> [f64; 4] {
    [rect.x, rect.y, rect.width, rect.height]
}

/// A point as `[x, y]`.
fn point(point: Point) -> [f64; 2] {
    [point.x, point.y]
}

/// A line as written.
fn stroke(stroke: &Option<Stroke>, unread: &mut Table) -> Option<StrokeRecord> {
    let unread = part(unread, "stroke");
    stroke.map(|own| StrokeRecord { color: own.color.to_string(), width: own.width, dash: own.dash, unread })
}

/// An author as written.
fn author(author: &Author) -> AuthorRecord {
    AuthorRecord {
        name: author.name.clone(),
        // Counted from 1 in the file, as in `document.md`.
        affiliations: author.affiliations.iter().map(|rank| rank + 1).collect(),
        email: author.email.clone(),
        orcid: author.orcid.clone(),
        corresponding: author.corresponding,
        unread: table(&author.unread),
    }
}

/// Fonts and colors as written.
fn style(style: &Style, unread: Table) -> StyleRecord {
    StyleRecord {
        font: style.font.clone(),
        size: style.size,
        color: color(style.color),
        accent: color(style.accent),
        quiet: color(style.quiet),
        palette: style.palette.iter().map(|own| own.to_hex()).collect(),
        unread,
    }
}

/// The look of a level of a list as written.
fn level(level: &LevelStyle, unread: Table) -> LevelRecord {
    LevelRecord { size: level.size, color: color(level.color), mark: level.mark.clone(), unread }
}

/// A placeholder as written.
fn placeholder(placeholder: &Placeholder) -> PlaceholderRecord {
    let style = &placeholder.style;
    let mut unread = table(&placeholder.unread);
    PlaceholderRecord {
        name: placeholder.name.clone(),
        rect: placeholder.rect.as_ref().map(rect),
        size: style.size,
        bold: style.bold,
        color: color(style.color),
        font: style.font.clone(),
        align: style.align,
        bullets: style.bullets,
        vertical: style.vertical,
        space_before: style.space_before,
        space_after: style.space_after,
        line_spacing: style.line_spacing,
        mark: style.mark.clone(),
        levels: ranked(&mut unread, "levels", &style.levels, level),
        prefix: placeholder.prefix.clone(),
        unread,
    }
}

/// A theme as written.
pub(super) fn theme(theme: &Theme) -> ThemeRecord {
    let mut unread = table(&theme.unread);
    ThemeRecord {
        name: theme.name.clone(),
        background: color(theme.background),
        style: style(&theme.style, part(&mut unread, "style")),
        placeholders: theme.placeholders.iter().map(placeholder).collect(),
        elements: theme.elements.iter().map(element).collect(),
        unread,
    }
}

/// A layout as written.
pub(super) fn layout(layout: &Layout) -> LayoutRecord {
    let mut unread = table(&layout.unread);
    LayoutRecord {
        name: layout.name.clone(),
        theme: layout.theme.clone(),
        background: color(layout.background),
        hide_theme_elements: layout.hide_theme_elements,
        style: style(&layout.style, part(&mut unread, "style")),
        placeholders: layout.placeholders.iter().map(placeholder).collect(),
        elements: layout.elements.iter().map(element).collect(),
        unread,
    }
}

/// A slide as written.
pub(super) fn slide(slide: &Slide) -> SlideRecord {
    let attrs = &slide.attrs;
    SlideRecord {
        name: attrs.name.clone(),
        layout: attrs.layout.clone(),
        section: attrs.section.clone(),
        subsection: attrs.subsection.clone(),
        background: color(attrs.background),
        transition: attrs.transition.effect,
        transition_duration: attrs.transition.duration,
        only: attrs.only.clone(),
        notes: markdown::write_paragraphs(&slide.notes),
        elements: slide.elements.iter().map(element).collect(),
        unread: table(&attrs.unread),
    }
}

/// A build step as written.
fn step(step: &Step) -> StepRecord {
    let changes = &step.changes;
    StepRecord {
        at: step.at,
        rect: changes.rect.as_ref().map(rect),
        rotation: changes.rotation,
        opacity: changes.opacity,
        fill: color(changes.fill),
        color: color(changes.color),
        duration: step.duration,
        delay: step.delay,
        easing: step.easing,
        trigger: step.trigger,
        order: step.order,
        unread: table(&step.unread),
    }
}

/// The parts of an element that are records of their own, and not things of the model.
const PARTS: [&str; 5] = ["stroke", "reveal", "path", "columns", "fills"];

/// An element as written: what every element has, then what its kind has.
pub(super) fn element(placed: &Element) -> ElementRecord {
    let attrs = &placed.attrs;
    let mut unread = table(&attrs.unread);
    let common = ElementRecord {
        name: attrs.name.clone(),
        rect: Some(rect(&attrs.rect)),
        rotation: attrs.rotation,
        steps: attrs.steps.iter().map(step).collect(),
        reveal: attrs.reveal.map(|own| RevealRecord::of(own, part(&mut unread, "reveal"))),
        language: attrs.language.clone(),
        locked: attrs.locked,
        hidden: attrs.hidden,
        unread,
        ..ElementRecord::default()
    };
    let mut record = match &placed.kind {
        ElementKind::Text(text_box) => text(text_box, common),
        ElementKind::Picture(picture) => picture_box(picture, common),
        ElementKind::Video(video) => video_record(video, common),
        ElementKind::Shape(shape) => shape_record(shape, common),
        ElementKind::Table(table) => table_record(table, common),
        ElementKind::Formula(formula) => ElementRecord {
            kind: "formula".into(),
            source: formula.source.clone(),
            size: formula.size,
            color: color(formula.color),
            alt: formula.alt.clone(),
            ..common
        },
        ElementKind::Typst(typst) => ElementRecord { kind: "typst".into(), source: typst.source.clone(), ..common },
        ElementKind::Outline(outline) => outline_record(outline, common),
        ElementKind::References(references) => {
            ElementRecord { kind: "references".into(), size: references.size, ..common }
        }
        ElementKind::Symbols(symbols) => ElementRecord { kind: "symbols".into(), size: symbols.size, ..common },
        ElementKind::Credits(credits) => ElementRecord { kind: "credits".into(), size: credits.size, ..common },
        ElementKind::Group(group) => {
            ElementRecord { kind: "group".into(), elements: group.elements.iter().map(element).collect(), ..common }
        }
    };
    // What was kept for a part this kind of element does not have.
    PARTS.iter().for_each(|name| drop(part(&mut record.unread, name)));
    record
}

/// The paragraphs of a text as written.
fn paragraphs(body: &TextBody) -> Vec<ParagraphRecord> {
    let paragraph = |paragraph: &Paragraph| ParagraphRecord {
        text: markdown::write_on_one_line(&paragraph.text),
        align: paragraph.align,
        bullet: paragraph.bullet,
        numbers: paragraph.numbers.clone(),
        start: paragraph.start,
        mark: paragraph.mark.clone(),
        rtl: paragraph.rtl,
        size: paragraph.size,
        font: paragraph.font.clone(),
        space_before: paragraph.space_before,
        space_after: paragraph.space_after,
        line_spacing: paragraph.line_spacing,
        click: paragraph.click,
        unread: table(&paragraph.unread),
    };
    body.paragraphs.iter().map(paragraph).collect()
}

/// A text box as written.
fn text(text_box: &TextBox, mut common: ElementRecord) -> ElementRecord {
    ElementRecord {
        kind: "text".into(),
        placeholder: text_box.placeholder.clone(),
        paragraphs: paragraphs(&text_box.body),
        vertical: text_box.body.align,
        shrink: text_box.body.shrink,
        no_wrap: text_box.body.no_wrap,
        not_bold: text_box.body.not_bold,
        fill: color(text_box.fill),
        stroke: stroke(&text_box.stroke, &mut common.unread),
        ..common
    }
}

/// A picture as written.
fn picture_box(picture_box: &PictureBox, mut common: ElementRecord) -> ElementRecord {
    let Picture { source, caption, alt, crop, credit, .. } = &picture_box.picture;
    let (mask, radius, path) = match &picture_box.mask {
        Mask::Rectangle => ("", 0.0, Vec::new()),
        Mask::Ellipse => ("ellipse", 0.0, Vec::new()),
        Mask::Rounded(radius) => ("rounded", *radius, Vec::new()),
        Mask::Path(nodes) => ("path", 0.0, ranked(&mut common.unread, "path", nodes, node)),
    };
    ElementRecord {
        kind: "picture".into(),
        source: source.clone(),
        caption: markdown::write_on_one_line(caption),
        alt: alt.clone(),
        credit: credit.word().into(),
        crop: crop.map(|crop| [crop.left, crop.bottom, crop.right, crop.top]),
        mask: mask.into(),
        radius,
        path,
        flip_horizontal: picture_box.flip_horizontal,
        flip_vertical: picture_box.flip_vertical,
        plate: picture_box.plate,
        opacity: picture_box.opacity,
        ..common
    }
}

/// A video as written.
fn video_record(video: &Video, common: ElementRecord) -> ElementRecord {
    ElementRecord {
        kind: "video".into(),
        source: video.source.clone(),
        poster: video.poster.clone(),
        play: video.play,
        looping: video.looping,
        duration: video.duration,
        sound: video.sound,
        ..common
    }
}

/// A node of a path as written.
fn node(node: &crate::shape::PathNode, unread: Table) -> NodeRecord {
    NodeRecord { point: point(node.point), before: node.before.map(point), after: node.after.map(point), unread }
}

/// A shape as written.
fn shape_record(shape: &Shape, mut common: ElementRecord) -> ElementRecord {
    ElementRecord {
        kind: "shape".into(),
        shape: shape.kind,
        fill: color(shape.fill),
        stroke: stroke(&shape.stroke, &mut common.unread),
        paragraphs: paragraphs(&shape.body),
        vertical: shape.body.align,
        shrink: shape.body.shrink,
        no_wrap: shape.body.no_wrap,
        not_bold: shape.body.not_bold,
        flip: shape.flip,
        reverse: shape.reverse,
        path: ranked(&mut common.unread, "path", &shape.path, node),
        closed: shape.closed,
        heads: shape.heads,
        area: shape.area.as_ref().map(rect),
        ..common
    }
}

/// A table as written.
fn table_record(table_box: &TableBox, mut common: ElementRecord) -> ElementRecord {
    let grid = &table_box.table;
    let row = |row: &Vec<decker_text::Text>| row.iter().map(markdown::write_on_one_line).collect();
    let column =
        |column: &decker_doc::Column, unread| ColumnRecord { align: column.align, width: column.width, unread };
    let fill = |fill: &crate::kinds::CellFill, unread| FillRecord {
        row: fill.row,
        column: fill.column,
        color: fill.color.to_string(),
        unread,
    };
    ElementRecord {
        kind: "table".into(),
        rows: grid.rows.iter().map(row).collect(),
        columns: ranked(&mut common.unread, "columns", &grid.columns, column),
        header_rows: grid.header_rows,
        merges: grid.merges.iter().map(|merge| [merge.row, merge.column, merge.rows, merge.columns]).collect(),
        caption: markdown::write_on_one_line(&grid.caption),
        fills: ranked(&mut common.unread, "fills", &table_box.fills, fill),
        stroke: stroke(&table_box.stroke, &mut common.unread),
        size: table_box.size,
        heights: table_box.heights.clone(),
        rtl: table_box.rtl,
        ..common
    }
}

/// An outline as written.
fn outline_record(outline: &Outline, common: ElementRecord) -> ElementRecord {
    ElementRecord {
        kind: "outline".into(),
        size: outline.size,
        color: color(outline.color),
        highlight: color(outline.highlight),
        // Listing the subsections is the default: only `false` is written.
        subsections: (!outline.subsections).then_some(false),
        ..common
    }
}
