//! The presentation turned into the records of its file (`records.rs`).
//!
//! One function for each structure of the file. Nothing is decided here: the records say what is
//! left out because it is empty. `read.rs` is the same road the other way, with the checks.

use decker_doc::{Author, Picture};
use decker_text::markdown;
use decker_text::Paint;

use super::records::{
    AuthorRecord, ColumnRecord, ElementRecord, FileRecord, FillRecord, LayoutRecord, NodeRecord, ParagraphRecord,
    PlaceholderRecord, RevealRecord, SlideRecord, StepRecord, StrokeRecord, StyleRecord, ThemeRecord, VisibilityRecord,
};
use super::review;
use crate::animation::Step;
use crate::element::{Element, ElementKind};
use crate::geometry::{Point, Rect};
use crate::kinds::{Mask, Outline, PictureBox, TableBox, TextBox, Video};
use crate::presentation::Presentation;
use crate::review::{Proposal, Proposed};
use crate::shape::Shape;
use crate::slide::Slide;
use crate::style::{Stroke, Style};
use crate::text::{Paragraph, TextBody};
use crate::theme::{Layout, Placeholder, Theme};

/// The whole presentation as written.
pub(super) fn file(presentation: &Presentation) -> FileRecord {
    let meta = &presentation.meta;
    let settings = &presentation.settings;
    FileRecord {
        format: needs_newer(presentation).then_some(super::FORMAT),
        title: markdown::write_on_one_line(&meta.title),
        date: meta.date.clone(),
        language: meta.language.clone(),
        keywords: meta.keywords.clone(),
        affiliations: meta.affiliations.clone(),
        summary: markdown::write(&meta.summary),
        bibliography: meta.bibliography.clone(),
        track_changes: meta.track_changes,
        hide_authors: meta.hide_authors,
        width: settings.size.width,
        height: settings.size.height,
        preamble: settings.preamble.clone(),
        citation_style: settings.citation_style.clone(),
        pdf_standard: settings.pdf_standard.clone(),
        pdf_slides: settings.pdf_slides.word(),
        file: (&meta.file).into(),
        authors: meta.authors.iter().map(author).collect(),
        themes: presentation.themes().iter().map(theme).collect(),
        layouts: presentation.layouts().iter().map(layout).collect(),
        slides: presentation.slides().iter().map(slide).collect(),
        comments: review::comments(presentation),
        proposals: review::proposals(presentation),
    }
}

/// Whether a presentation has what the first decker does not know: colors of the theme by their role, or a
/// choice about the plate of a picture, on its slides or on those proposed; or a proposal about its design
/// or its title block.
fn needs_newer(presentation: &Presentation) -> bool {
    let (themes, layouts) = (presentation.themes(), presentation.layouts());
    let of_theme = |theme: &Theme| {
        theme.style.quiet.is_some()
            || theme.elements.iter().any(is_newer)
            || theme.placeholders.iter().any(|own| own.style.color.is_some_and(themed))
    };
    let of_layout = |layout: &Layout| {
        layout.style.quiet.is_some()
            || layout.background.is_some_and(themed)
            || layout.elements.iter().any(is_newer)
            || layout.placeholders.iter().any(|own| own.style.color.is_some_and(themed))
    };
    let of_slide = |slide: &Slide| slide.attrs.background.is_some_and(themed) || slide.elements.iter().any(is_newer);
    let of_proposal = |one: &Proposal| match &one.what {
        Proposed::Design { .. } | Proposed::Head { .. } => true,
        Proposed::Add { slide, .. } => of_slide(slide),
        Proposed::Change { before, slide } => of_slide(before) || of_slide(slide),
        Proposed::Remove { .. } | Proposed::Move { .. } => false,
    };
    presentation.review.proposals.iter().any(of_proposal)
        || themes.iter().any(of_theme)
        || layouts.iter().any(of_layout)
        || presentation.slides().iter().any(of_slide)
}

/// Whether a paint is a color of the theme.
fn themed(paint: Paint) -> bool {
    paint.role().is_some()
}

/// Whether an element has what [`needs_newer`] looks for.
fn is_newer(element: &Element) -> bool {
    let plated = match &element.kind {
        ElementKind::Picture(one) => one.plate.is_some(),
        ElementKind::Group(group) => group.elements.iter().any(is_newer),
        _ => false,
    };
    let mut found = plated;
    // On a copy: the walk is the one that changes colors.
    if !plated {
        element.clone().each_paint(&mut |paint| found |= themed(*paint));
    }
    found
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
fn stroke(stroke: &Option<Stroke>) -> Option<StrokeRecord> {
    stroke.map(|stroke| StrokeRecord { color: stroke.color.to_string(), width: stroke.width })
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
    }
}

/// Fonts and colors as written.
fn style(style: &Style) -> StyleRecord {
    StyleRecord {
        font: style.font.clone(),
        size: style.size,
        color: color(style.color),
        accent: color(style.accent),
        quiet: color(style.quiet),
        palette: style.palette.iter().map(|own| own.to_hex()).collect(),
    }
}

/// A placeholder as written.
fn placeholder(placeholder: &Placeholder) -> PlaceholderRecord {
    let style = &placeholder.style;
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
        prefix: placeholder.prefix.clone(),
    }
}

/// A theme as written.
pub(super) fn theme(theme: &Theme) -> ThemeRecord {
    ThemeRecord {
        name: theme.name.clone(),
        background: color(theme.background),
        style: style(&theme.style),
        placeholders: theme.placeholders.iter().map(placeholder).collect(),
        elements: theme.elements.iter().map(element).collect(),
    }
}

/// A layout as written.
pub(super) fn layout(layout: &Layout) -> LayoutRecord {
    LayoutRecord {
        name: layout.name.clone(),
        theme: layout.theme.clone(),
        background: color(layout.background),
        hide_theme_elements: layout.hide_theme_elements,
        style: style(&layout.style),
        placeholders: layout.placeholders.iter().map(placeholder).collect(),
        elements: layout.elements.iter().map(element).collect(),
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
        visibility: VisibilityRecord::of(attrs.visibility),
        hidden: false,
        notes: markdown::write(&slide.notes),
        elements: slide.elements.iter().map(element).collect(),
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
    }
}

/// An element as written: what every element has, then what its kind has.
pub(super) fn element(placed: &Element) -> ElementRecord {
    let attrs = &placed.attrs;
    let common = ElementRecord {
        name: attrs.name.clone(),
        rect: rect(&attrs.rect),
        rotation: attrs.rotation,
        steps: attrs.steps.iter().map(step).collect(),
        reveal: attrs.reveal.map(RevealRecord::of),
        language: attrs.language.clone(),
        locked: attrs.locked,
        hidden: attrs.hidden,
        ..ElementRecord::default()
    };
    match &placed.kind {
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
        ElementKind::Group(group) => {
            ElementRecord { kind: "group".into(), elements: group.elements.iter().map(element).collect(), ..common }
        }
    }
}

/// The paragraphs of a text as written.
fn paragraphs(body: &TextBody) -> Vec<ParagraphRecord> {
    let paragraph = |paragraph: &Paragraph| ParagraphRecord {
        text: markdown::write_on_one_line(&paragraph.text),
        align: paragraph.align,
        bullet: paragraph.bullet,
        size: paragraph.size,
        font: paragraph.font.clone(),
    };
    body.paragraphs.iter().map(paragraph).collect()
}

/// A text box as written.
fn text(text_box: &TextBox, common: ElementRecord) -> ElementRecord {
    ElementRecord {
        kind: "text".into(),
        placeholder: text_box.placeholder.clone(),
        paragraphs: paragraphs(&text_box.body),
        vertical: text_box.body.align,
        shrink: text_box.body.shrink,
        fill: color(text_box.fill),
        stroke: stroke(&text_box.stroke),
        ..common
    }
}

/// A picture as written.
fn picture_box(picture_box: &PictureBox, common: ElementRecord) -> ElementRecord {
    let Picture { source, caption, alt, crop, .. } = &picture_box.picture;
    let (mask, radius) = match picture_box.mask {
        Mask::Rectangle => ("", 0.0),
        Mask::Ellipse => ("ellipse", 0.0),
        Mask::Rounded(radius) => ("rounded", radius),
    };
    ElementRecord {
        kind: "picture".into(),
        source: source.clone(),
        caption: markdown::write_on_one_line(caption),
        alt: alt.clone(),
        crop: crop.map(|crop| [crop.left, crop.bottom, crop.right, crop.top]),
        mask: mask.into(),
        radius,
        flip_horizontal: picture_box.flip_horizontal,
        flip_vertical: picture_box.flip_vertical,
        plate: picture_box.plate,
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

/// A shape as written.
fn shape_record(shape: &Shape, common: ElementRecord) -> ElementRecord {
    let node = |node: &crate::shape::PathNode| NodeRecord {
        point: point(node.point),
        before: node.before.map(point),
        after: node.after.map(point),
    };
    ElementRecord {
        kind: "shape".into(),
        shape: shape.kind,
        fill: color(shape.fill),
        stroke: stroke(&shape.stroke),
        paragraphs: paragraphs(&shape.body),
        vertical: shape.body.align,
        shrink: shape.body.shrink,
        flip: shape.flip,
        reverse: shape.reverse,
        path: shape.path.iter().map(node).collect(),
        closed: shape.closed,
        ..common
    }
}

/// A table as written.
fn table_record(table_box: &TableBox, common: ElementRecord) -> ElementRecord {
    let table = &table_box.table;
    let row = |row: &Vec<decker_text::Text>| row.iter().map(markdown::write_on_one_line).collect();
    let column = |column: &decker_doc::Column| ColumnRecord { align: column.align, width: column.width };
    let fill = |fill: &crate::kinds::CellFill| FillRecord {
        row: fill.row,
        column: fill.column,
        color: fill.color.to_string(),
    };
    ElementRecord {
        kind: "table".into(),
        rows: table.rows.iter().map(row).collect(),
        columns: table.columns.iter().map(column).collect(),
        header_rows: table.header_rows,
        merges: table.merges.iter().map(|merge| [merge.row, merge.column, merge.rows, merge.columns]).collect(),
        caption: markdown::write_on_one_line(&table.caption),
        fills: table_box.fills.iter().map(fill).collect(),
        stroke: stroke(&table_box.stroke),
        size: table_box.size,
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
