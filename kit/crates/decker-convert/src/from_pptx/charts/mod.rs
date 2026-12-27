//! Charts of Office (`c:chartSpace`, in a part of their own), as Typst drawn by cetz-plot.
//!
//! PowerPoint, Word and Excel share one format of charts. A chart names a workbook inside the
//! file for its numbers, and keeps a copy of the numbers as they were last drawn (`c:numCache`,
//! `c:strCache`): the copy is what is read here. The chart becomes the source of a Typst element,
//! with its numbers in a table at the top, so that it can still be changed.
//!
//! Read: columns and bars, lines, areas, points (and bubbles, as points), pies and rings, radars;
//! several of them on one pair of axes, or with a second axis of values; stacked or not; the
//! titles, the legend, the limits of the axes, the colors. The kinds in relief are drawn flat.
//! Surfaces are not read, nor maps of regions. The kinds of Office 2016 (a waterfall, a treemap) have a format of
//! their own.
//!
//! | file | does |
//! |------|------|
//! | `mod.rs` (this file) | what a chart is, once read |
//! | `read.rs` | from the XML of the part |
//! | `write.rs` | the Typst of charts with axes |
//! | `round.rs` | the Typst of pies and radars |
//! | `newer.rs` | the kinds of Office 2016: from their XML to their Typst, whose drawing is in `newer/` |
//! | `source.rs` | back from the Typst, for a chart that goes in a PowerPoint file |
//! | `office.rs` | the part of Office and its workbook |

mod newer;
mod office;
mod read;
mod round;
mod source;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_newer;
mod write;

use decker_text::Color;

use super::xml::Scheme;
use crate::from_docx::package::Package;

/// A chart, as its part gives it.
#[derive(Debug, Clone, PartialEq)]
struct Chart {
    /// Its title; empty for none.
    title: String,
    /// What it draws, from the back.
    plots: Vec<Plot>,
    /// The axis of the categories, or the horizontal one of a chart of points.
    along: Axis,
    /// The axis of the values.
    values: Axis,
    /// The axis on the other side, for the plots that have values of another size.
    second: Option<Axis>,
    /// Whether it has a legend.
    legend: bool,
    /// The size of its words, in points.
    words: f64,
}

/// An axis.
#[derive(Debug, Clone, PartialEq, Default)]
struct Axis {
    /// Its title; empty for none.
    title: String,
    /// Where it starts, when the person chose it.
    minimum: Option<f64>,
    /// Where it ends, when the person chose it.
    maximum: Option<f64>,
    /// The distance between its marks, when the person chose it.
    step: Option<f64>,
    /// Whether it is logarithmic.
    logarithmic: bool,
    /// Whether it runs from its end to its start.
    reversed: bool,
    /// How its numbers are written.
    format: Format,
    /// Whether lines cross the chart at its marks.
    grid: bool,
}

/// Series drawn in one way.
#[derive(Debug, Clone, PartialEq)]
struct Plot {
    /// How they are drawn.
    kind: Kind,
    /// How they stand together.
    grouping: Grouping,
    /// Whether bars run across the page.
    across: bool,
    /// Whether the values are read on the second axis.
    second: bool,
    /// The series.
    series: Vec<Series>,
}

/// A way of drawing series.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Columns, or bars across the page.
    Bars,
    /// Lines from a category to the next.
    Lines,
    /// Lines, filled to the axis.
    Areas,
    /// Points placed by two numbers.
    Points,
    /// Slices of a disk, with a hole of this share of its radius.
    Pie(f64),
    /// Lines around a center; filled or not.
    Radar(bool),
}

/// How the series of a plot stand together.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grouping {
    /// Side by side, each from the axis.
    Apart,
    /// Each on the one before.
    Stacked,
    /// Each on the one before, as shares of a hundred.
    Shares,
}

/// A series: a name and its values.
#[derive(Debug, Clone, PartialEq)]
struct Series {
    /// Its name; empty for none.
    name: String,
    /// The names of its categories.
    labels: Vec<String>,
    /// The horizontal places of its points, for a chart of points.
    places: Vec<Option<f64>>,
    /// Its values; `None` for one that is missing.
    values: Vec<Option<f64>>,
    /// Its color.
    color: Color,
    /// The colors of its values one by one, for the slices of a pie.
    colors: Vec<Color>,
    /// Whether a line joins its points.
    line: bool,
    /// Whether its points are marked.
    marks: bool,
    /// Whether its line is curved.
    smooth: bool,
    /// The values written on it: all in one way, or some points in ways of their own.
    marks_of_values: Vec<Marks>,
}

/// Values written on some points of a series, all in the same way.
#[derive(Debug, Clone, PartialEq)]
struct Marks {
    /// The points, by their ranks.
    points: Points,
    /// As shares, or as they are.
    written: Written,
    /// How the numbers are written.
    format: Format,
    /// On which side of its point a value is written, by the letter of Office (`t`, `ctr`, `outEnd`); empty for the
    /// usual one.
    side: String,
}

/// Points of a series, by their ranks from 0.
#[derive(Debug, Clone, PartialEq)]
enum Points {
    /// All but these.
    AllBut(Vec<usize>),
    /// These only.
    Only(Vec<usize>),
}

/// How a chart writes its numbers.
#[derive(Debug, Clone, PartialEq, Default)]
struct Format {
    /// As percentages.
    percent: bool,
    /// The fewest digits after the point, and the most; `None` for as many as there are, up to four.
    digits: Option<(u8, u8)>,
    /// Whether a comma stands before each three digits.
    thousands: bool,
    /// How many times the number is divided by a thousand before it is written.
    thousandths: u8,
    /// The words before the number: a currency.
    before: String,
    /// Those after it: a unit. The `%` of a percentage is not in it.
    after: String,
}

/// How the values of a series are written on it.
#[derive(Debug, Clone, PartialEq)]
enum Written {
    /// As percentages of the whole.
    Shares,
    /// As they are.
    Values,
    /// Words typed in the place of the value.
    Words(String),
}

/// The source of a Typst element that draws the chart of the part `part`, in a box of
/// `width` by `height` points; `scheme` has the colors of its theme.
/// `None` when the part is not there, or is of a kind that is not read.
pub(super) fn typst(package: &Package, part: &str, scheme: &Scheme, (width, height): (f64, f64)) -> Option<String> {
    let text = package.text(part)?;
    match read::chart(&text, scheme) {
        Some(chart) => drawing(&chart, (width, height)),
        None => newer::typst(&text, scheme, (width, height)),
    }
}

/// The source that draws a chart in a box of `size` points; `None` when it has no plot.
fn drawing(chart: &Chart, size: (f64, f64)) -> Option<String> {
    Some(match chart.plots.first()?.kind {
        Kind::Pie(hole) => round::pie(chart, hole, size),
        Kind::Radar(filled) => round::radar(chart, filled, size),
        _ => write::axes(chart, size),
    })
}

/// Whether the part of a chart still says what `source`, which it was written from, says.
pub(super) fn unchanged(source: &str, package: &Package, part: &str, scheme: &Scheme) -> bool {
    let role = |name: &str| scheme.named(crate::pptx::slot(crate::pptx::role_named(name)?));
    let drawn = |text: &str| drawing(&read::chart(text, scheme)?, ANY_BOX);
    let written = office(source, &role, None).and_then(|chart| drawn(&chart.part));
    written.is_some() && written == package.text(part).and_then(|text| drawn(&text))
}

/// The size of the box two charts are drawn in to be compared: any will do.
const ANY_BOX: (f64, f64) = (400.0, 300.0);

/// A chart for a file of Office.
pub(crate) struct OfficeChart {
    /// Its part, whose workbook has the relationship [`WORKBOOK_ID`].
    pub(crate) part: String,
    /// Its workbook, an Excel file.
    pub(crate) workbook: Vec<u8>,
}

/// The id of the relationship of a chart to its workbook.
pub(crate) const WORKBOOK_ID: &str = "rId1";

/// The chart a Typst source draws, for a file of Office; `None` when the source is not that of a chart, or when
/// somebody changed more than its lists: only Typst can draw it then. `role` gives the color of a role of the
/// theme, `ink` is that of the words when it is not that of the text of the file.
pub(crate) fn office(source: &str, role: &dyn Fn(&str) -> Option<Color>, ink: Option<Color>) -> Option<OfficeChart> {
    let chart = office::whole(source::chart(source, role)?)?;
    Some(OfficeChart { part: office::part(&chart, WORKBOOK_ID, ink), workbook: office::workbook(&chart).ok()? })
}
