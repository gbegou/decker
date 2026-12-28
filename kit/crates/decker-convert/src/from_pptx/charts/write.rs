//! The Typst of charts with axes: columns and bars, lines, areas, points.
//!
//! The source starts with what a person would change: the names of the series, their colors
//! and the numbers, in a table with a row for each category. The drawing under it takes all it
//! shows from there, so that a number, or a row, can be changed alone.

use std::fmt::Write as _;

use decker_text::Color;

use super::{Axis, Chart, Format, Grouping, Kind, Plot, Points, Series, Written};

/// Points in a centimeter, the unit of cetz.
pub(super) const CENTIMETER: f64 = 28.35;

/// The size of the words the other sizes here are given for, in points.
pub(super) const WORDS: f64 = 9.0;

/// The width of a character of that size, in points, on the average.
const CHARACTER: f64 = 4.7;

/// The height of a line of words, in points.
const LINE: f64 = 11.0;

/// The room of the numbers under or beside an axis, in points.
const NUMBERS: f64 = 16.0;

/// The smallest side a plot is drawn with, in centimeters.
const SMALLEST: f64 = 1.5;

/// The source of a chart with axes, in a box of `size` points.
pub(super) fn axes(chart: &Chart, size: (f64, f64)) -> String {
    let mut plots = chart.plots.clone();
    // Bars first: they take their colors by their rank in the plot, and lines are drawn over them.
    plots.sort_by_key(|plot| plot.kind != Kind::Bars);
    let points = plots.iter().all(|plot| plot.kind == Kind::Points);
    let mut out = head("plot", chart.words);
    let series: Vec<&Series> = plots.iter().flat_map(|plot| &plot.series).collect();
    let names: Vec<String> = series.iter().map(|series| series.name.clone()).collect();
    names_and_colors(&mut out, &names, &series.iter().map(|series| series.color).collect::<Vec<_>>());
    if points {
        pairs(&mut out, &series);
    } else {
        rows(&mut out, &series);
        helpers(&mut out, &plots);
    }
    let marked = series.iter().any(|series| !series.marks_of_values.is_empty());
    let formats = [Some(&chart.values), chart.second.as_ref()].into_iter().flatten().map(|axis| &axis.format);
    if marked || formats.into_iter().any(|format| *format != Format::default()) {
        out.push_str(NUMBER);
    }
    if marked {
        out.push_str(PICKED);
        out.push_str(WRITTEN);
        if !points {
            out.push_str(PLACES);
        }
    }
    out.push_str(STEP);
    let legend = chart.legend && names.iter().any(|name| !name.is_empty());
    let room = room(chart, &series, size, legend);
    if room.follows {
        every(&mut out, chart, &room);
    }
    out.push_str("#align(center)[\n");
    title(&mut out, &chart.title);
    out.push_str("  #canvas({\n    draw.set-style(axes: (stroke: 0.5pt + gray, grid: (stroke: 0.4pt + silver)))\n");
    out.push_str("    plot.plot(\n");
    options(&mut out, chart, &plots, &room, points);
    out.push_str("      {\n");
    let mut rank = 1;
    for plot in &plots {
        if points {
            dots(&mut out, plot, &mut rank);
        } else {
            drawn(&mut out, plot, &mut rank);
        }
    }
    labels(&mut out, &plots, points);
    out.push_str("      },\n    )\n  })\n");
    if legend {
        out.push_str(LEGEND);
    }
    out.push_str("]\n");
    out
}

/// The legend, under the chart: a square of its color before the name of each series.
pub(super) const LEGEND: &str = "\n  #for (name, color) in names.zip(colors) [#box(width: 0.7em, height: 0.7em, \
     fill: color)~#name#h(1.2em, weak: true)]\n";

/// The function that takes the points of a line out of the table.
const POINTS: &str = "\
// The points of the series in column `k` of the table.
#let points(k) = data.enumerate().filter(((i, row)) => row.at(k) != none).map(((i, row)) => (i, row.at(k)))
";

/// The function that takes all the values of some columns of the table.
const VALUES: &str = "\
// All the values of the columns `from` to `to`.
#let values(from, to) = data.map(row => row.slice(from, to + 1).filter(v => v != none)).flatten()
";

/// The function that takes the tops of series on one another.
const SUMS: &str = "\
// The sum of the columns `from` to `to`, row by row.
#let sums(from, to) = data.map(row => row.slice(from, to + 1).filter(v => v != none).sum(default: 0))
";

/// The function that takes the heights of bars out of the table.
const BARS: &str = "\
// The values of the columns `from` to `to` of the table, for bars.
#let bars(from, to) = data.enumerate().map(((i, row)) => (i, ..row.slice(from, to + 1).map(v => if v == none { 0 } else { v })))
";

/// The function that takes the points of a line that stands on others.
const STACKED: &str = "\
// The points of the series in column `k`, on top of those from column `from`; `of` columns are the whole.
#let stacked(from, k, of: none) = data.enumerate().map(((i, row)) => {
  let sum(to) = row.slice(from, to + 1).filter(v => v != none).sum(default: 0)
  (i, if of == none { sum(k) } else { 100 * sum(k) / calc.max(sum(of), 1e-9) })
})
";

/// Every function a chart with axes may have, as it is written: one that is no longer used stays in a chart changed
/// in the panel.
pub(super) const FUNCTIONS: [&str; 11] =
    [POINTS, VALUES, SUMS, BARS, STACKED, STEP, ENDS, NUMBER, PICKED, WRITTEN, PLACES];

/// The function that chooses the distance between the marks of an axis.
pub(super) const STEP: &str = "\
// The distance between the marks of an axis with `values` and room for `marks` marks: 1, 2 or 5
// times a power of ten.
#let step(values, marks) = {
  if values.len() == 0 { return auto }
  let least = (calc.max(..values) - calc.min(..values)) / marks
  if least <= 0 { return auto }
  let power = calc.pow(10.0, calc.floor(calc.log(least)))
  (1, 2, 5, 10).map(times => times * power).find(step => step >= least * 0.999)
}
";

/// The function that chooses the ends of the axis of the chart of the command Chart
/// (`kit/apps/ui/src/slides/starters.ts`).
pub(super) const ENDS: &str = "\
// The axis of `values`: from 0, or below the lowest, to a mark past the highest, and the distance between its marks:
// 1, 2 or 5 times a power of ten, `marks` of them or so.
#let axis(values, marks) = {
  let (low, high) = (calc.min(0, ..values), calc.max(0, ..values))
  if low == high { return (low: 0, high: 1, step: 0.2) }
  let least = (high - low) / marks
  let power = calc.pow(10.0, calc.floor(calc.log(least)))
  let step = (1, 2, 5, 10).map(times => times * power).find(step => step >= least * 0.999)
  let room = (high - low) / 20
  if low < 0 { low -= room }
  if high > 0 { high += room }
  (low: calc.floor(low / step) * step, high: calc.ceil(high / step) * step, step: step)
}
";

/// The function that writes a number as a format of Office says.
pub(super) const NUMBER: &str = "\
// A number as it is written: `digits`: the fewest after the point, and the most; `thousands`: with a comma before each
// three digits; `divided` by a thousand, or a million, first; the words `before` and `after` it.
#let written(value, digits: (0, 4), thousands: false, divided: 1, percent: false, before: \"\", after: \"\") = {
  let value = float(value) / divided * if percent { 100 } else { 1 }
  let (whole, ..rest) = str(calc.round(calc.abs(value), digits: digits.last())).split(\".\")
  let rest = rest.at(0, default: \"\")
  let rest = rest + \"0\" * calc.max(0, digits.first() - rest.len())
  if thousands { whole = whole.rev().replace(regex(\"\\\\d{3}\\\\B\"), three => three.text + \",\").rev() }
  let shown = whole + if rest != \"\" { \".\" + rest }
  let sign = if value < 0 and shown.contains(regex(\"[1-9]\")) { \"\\u{2212}\" }
  sign + before + shown + if percent { \"%\" } + after
}
";

/// The function that says which points of a series a call is about.
pub(super) const PICKED: &str = "\
// Whether the row `i` of the table, from 0, is one of `only` (`auto`: all of them) and none of `but`.
#let picked(i, only: auto, but: ()) = i not in but and (only == auto or i in only)
";

/// The function that writes the values of a series on its bars or by its points.
const WRITTEN: &str = "\
// Writes values on the plot: each place is (across, up, value), `side` where the words are from there; `turns`: the
// other way for a value under 0; `words`: these, in the place of the value.
#let write-values(places, side, turns: false, words: none, ..format) = for (x, y, value) in places {
  let shown = if words == none { written(value, ..format) } else { words }
  let side = if turns and value < 0 { side.inv() } else { side }
  let beside = (
    top: bottom + center, bottom: top + center, right: left + horizon, left: right + horizon, center: center + horizon,
  )
  let words = pad(2.5pt, text(size: 0.9em, shown))
  draw.content((x, y), box(width: 0pt, height: 0pt, place(beside.at(repr(side)), words)))
}
// The end of an axis with `values`, with room over the highest for the words written there.
#let headroom(values) = {
  if values.len() == 0 { return auto }
  calc.max(..values) + 0.12 * (calc.max(0, ..values) - calc.min(0, ..values))
}
";

/// The function that finds where the values of a column of the table are written.
const PLACES: &str = "\
// Where the values of the column `k` are written, with those of the columns `from` to `to`, side by side (`how` is
// \"apart\") or on one another (\"stacked\", or \"shares\" of a hundred): at the end of each, or `at` a share of it.
#let places(from, k, to, how, at: 1, bars: false, across: false, ..rows) = {
  data.enumerate().filter(((i, row)) => row.at(k) != none and picked(i, ..rows)).map(((i, row)) => {
    let sum(from, to) = row.slice(from, to).filter(v => v != none).sum(default: 0)
    let up = at * row.at(k) + if how == \"apart\" { 0 } else { sum(from, k) }
    let up = if how == \"shares\" { 100 * up / calc.max(sum(from, to + 1), 1e-9) } else { up }
    let along = i + if bars and how == \"apart\" { (k - (from + to) / 2) * 0.7 / (to - from + 1) } else { 0 }
    if across { (up, along, row.at(k)) } else { (along, up, row.at(k)) }
  })
}
";

/// The start of every source: what it is, the packages, the size of the words in points. `parts`
/// are the parts of cetz-plot used.
pub(super) fn head(parts: &str, words: f64) -> String {
    format!(
        "// A chart, read from an Office file. Its numbers are below: change them, and the drawing follows.\n\
         #import \"@preview/cetz:0.5.2\": canvas, draw\n#import \"@preview/cetz-plot:0.1.4\": {parts}\n\
         #set text(size: {words}pt)\n#set par(justify: false, \
         spacing: 0.8em, leading: 0.45em)\n"
    )
}

/// The lists of the names of the series and of their colors.
pub(super) fn names_and_colors(out: &mut String, names: &[String], colors: &[Color]) {
    let names: String = names.iter().map(|name| format!("{}, ", string(name))).collect();
    let colors: String = colors.iter().map(|color| format!("rgb(\"{}\"), ", color.to_hex())).collect();
    let _ = writeln!(out, "#let names = ({})\n#let colors = ({})", names.trim_end(), colors.trim_end());
}

/// The title of a chart, on a line of its own. It is the first line of the drawing: measured from
/// its capitals, as usual, its tall letters would be cut at the edge.
pub(super) fn title(out: &mut String, title: &str) {
    if !title.is_empty() {
        let _ = writeln!(out, "  #text(size: 1.2em, weight: \"bold\", top-edge: \"ascender\", {})\n", string(title));
    }
}

/// The table of the numbers: the name of each category, then its value in each series.
fn rows(out: &mut String, series: &[&Series]) {
    let count = series.iter().map(|series| series.values.len()).max().unwrap_or(0);
    out.push_str(
        "// A row for each category: its name, then its value in each series (none: no value).\n#let data = (\n",
    );
    for at in 0..count {
        let name = series.iter().find_map(|series| series.labels.get(at).filter(|name| !name.is_empty()));
        // Categories without names are counted, as Office does.
        let name = name.cloned().unwrap_or_else(|| (at + 1).to_string());
        let _ = write!(out, "  ({}", string(&name));
        for series in series {
            let _ = write!(out, ", {}", number(series.values.get(at).copied().flatten()));
        }
        out.push_str("),\n");
    }
    out.push_str(")\n");
}

/// The points of a chart of points: a list of pairs for each series.
fn pairs(out: &mut String, series: &[&Series]) {
    out.push_str("// The points of each series: across, then up.\n#let data = (\n");
    for series in series {
        // Without a number across, points are counted, as Office does.
        let counted = series.places.iter().all(Option::is_none);
        let mut points = String::new();
        for (at, value) in series.values.iter().enumerate() {
            let place = if counted { Some((at + 1) as f64) } else { series.places.get(at).copied().flatten() };
            if let (Some(place), Some(value)) = (place, value) {
                let _ = write!(points, "({}, {}), ", number(Some(place)), number(Some(*value)));
            }
        }
        let _ = writeln!(out, "  ({}),", points.trim_end());
    }
    out.push_str(")\n");
}

/// The functions that take the points of a line, the heights of bars and the tops of stacked
/// series out of the table; only those the chart uses.
fn helpers(out: &mut String, plots: &[Plot]) {
    let lines = |plot: &Plot| plot.kind != Kind::Bars;
    if plots.iter().any(|plot| lines(plot) && plot.grouping == Grouping::Apart) {
        out.push_str(POINTS);
    }
    if plots.iter().any(|plot| plot.grouping == Grouping::Apart) {
        out.push_str(VALUES);
    }
    if plots.iter().any(|plot| plot.grouping == Grouping::Stacked) {
        out.push_str(SUMS);
    }
    if plots.iter().any(|plot| plot.kind == Kind::Bars) {
        out.push_str(BARS);
    }
    if plots.iter().any(|plot| lines(plot) && plot.grouping != Grouping::Apart) {
        out.push_str(STACKED);
    }
}

/// The room left for the plot itself, in centimeters, once the words around it have theirs;
/// and how wide the name of a category may be, in centimeters.
struct Room {
    /// The width of the plot.
    width: f64,
    /// The height of the plot.
    height: f64,
    /// The width of the name of a category that stands beside the plot.
    name: f64,
    /// Whether the names stand under the plot: the source shares its width among them.
    follows: bool,
    /// About how many marks the axis of the values has room for.
    marks: usize,
    /// About how many marks the horizontal axis of a chart of points has room for.
    marks_along: usize,
}

/// What the source says before that number.
pub(super) const EVERY: &str = "// One name in so many is written, so that the longest word has its room.
";

/// The number that says how many names of categories are left out: worked out by the source, so
/// that it follows the rows added to the table or taken out of it.
fn every(out: &mut String, chart: &Chart, room: &Room) {
    let _ = writeln!(
        out,
        "// One name in so many is written, so that the longest word has its room.\n#let every = {{\n  let longest = \
         calc.max(1, ..data.map(row => row.first().split()).flatten().map(word => word.clusters().len()))\n  \
         calc.clamp(calc.ceil(longest * {}cm * data.len() / {}cm), 1, data.len())\n}}",
        round(CHARACTER * chart.words / WORDS / CENTIMETER),
        round(room.width),
    );
}

/// Works out the room of the plot in a box of `size` points.
fn room(chart: &Chart, series: &[&Series], size: (f64, f64), legend: bool) -> Room {
    // The words are measured at one size: the box is made smaller for larger words.
    let scale = chart.words / WORDS;
    let (width, height) = (size.0 / scale, size.1 / scale);
    let across = chart.plots.first().is_some_and(|plot| plot.across);
    let points = chart.plots.iter().all(|plot| plot.kind == Kind::Points);
    let count = series.iter().map(|series| series.values.len()).max().unwrap_or(1).max(1);
    let longest = series.iter().flat_map(|series| &series.labels).map(|name| name.chars().count()).max().unwrap_or(1);
    let longest = longest as f64 * CHARACTER;
    // The longest word cannot be cut: names are left out until those that stay have its room.
    let words = series.iter().flat_map(|series| &series.labels).flat_map(|name| name.split_whitespace());
    let word = words.map(|word| word.chars().count()).max().unwrap_or(1) as f64 * CHARACTER;
    let titled = |axis: &Axis| if axis.title.is_empty() { 0.0 } else { LINE + 3.0 };
    let (beside, under) = if across { (&chart.along, &chart.values) } else { (&chart.values, &chart.along) };
    // Beside: the numbers of the values, or the names of bars.
    let names = if across { longest.min(width * 0.35) } else { 2.0 * NUMBERS };
    let second = chart.second.as_ref().map_or(8.0, |axis| 2.0 * NUMBERS + titled(axis));
    let plot_width = (width - names - titled(beside) - 6.0 - second).max(SMALLEST * CENTIMETER);
    let one = plot_width / count as f64;
    let every = if across || points { 1 } else { ((word / one).ceil() as usize).clamp(1, count) };
    let slot = one * every as f64;
    let lines = if across || points { 1.0 } else { (longest / slot.max(CHARACTER)).ceil().clamp(1.0, 3.0) };
    let heading = if chart.title.is_empty() { 0.0 } else { LINE * 1.2 + 6.0 };
    let key = if legend { LINE + 8.0 } else { 0.0 };
    let plot_height = height - heading - key - titled(under) - lines * LINE - 8.0;
    Room {
        width: plot_width / CENTIMETER * scale,
        height: (plot_height / CENTIMETER).max(SMALLEST) * scale,
        name: names / CENTIMETER * scale,
        follows: !across && !points,
        marks: if across { marks(plot_width, longest_number(chart, series)) } else { marks(plot_height, 1.6 * LINE) },
        marks_along: marks(plot_width, 2.0 * NUMBERS),
    }
}

/// The options of the plot: its size, its axes, the colors of bars.
fn options(out: &mut String, chart: &Chart, plots: &[Plot], room: &Room, points: bool) {
    let (width, height) = (round(room.width), round(room.height));
    let _ = writeln!(
        out,
        "      size: ({width}, {height}),\n      axis-style: \"scientific-auto\",\n      legend: none, fill-below: \
         false,"
    );
    out.push_str("      plot-style: i => (stroke: none, fill: colors.at(calc.rem(i, colors.len()))),\n");
    let across = plots.first().is_some_and(|plot| plot.across);
    let (along, values) = if across { ("y", "x") } else { ("x", "y") };
    if points {
        let mut places = chart.along.clone();
        let along_values =
            || plots.iter().flat_map(|plot| &plot.series).flat_map(|series| series.places.iter().flatten());
        settle(&mut places, false, limits(along_values().copied()));
        let spread =
            format!("step(({}..data.join().map(point => point.at(0)),), {})", known(&places), room.marks_along);
        axis(out, along, &places, false, &spread);
    } else {
        let _ = writeln!(out, "      {along}-label: {},", label(&chart.along.title));
        let (from, to) = ("-0.6", "data.len() - 0.4");
        let (from, to) = if chart.along.reversed { (to, from) } else { (from, to) };
        let _ = writeln!(out, "      {along}-min: {from}, {along}-max: {to}, {along}-tick-step: none,");
        let ticks = if room.follows {
            let width = round(room.width);
            format!(
                "data.enumerate().filter(((i, row)) => calc.rem(i, every) == 0).map(((i, row)) => (i, box(width: 0.95 * \
                 {width}cm * every / data.len(), align(center, row.first()))))"
            )
        } else {
            let width = round(room.name);
            format!("data.enumerate().map(((i, row)) => (i, box(width: {width}cm, align(right, row.first()))))")
        };
        let _ = writeln!(out, "      {along}-ticks: {ticks},");
    }
    for (second, own, name) in
        [(false, Some(&chart.values), values.to_string()), (true, chart.second.as_ref(), format!("{values}2"))]
    {
        let Some(own) = own else { continue };
        let read_there: Vec<&Plot> = plots.iter().filter(|plot| plot.second == second).collect();
        let shares = read_there.iter().any(|plot| plot.grouping == Grouping::Shares);
        let mut own = own.clone();
        let all = read_there.iter().flat_map(|plot| &plot.series).flat_map(|series| series.values.iter().flatten());
        let limits = limits(all.copied());
        let filled = read_there.iter().any(|plot| matches!(plot.kind, Kind::Bars | Kind::Areas));
        settle(&mut own, limits.0 >= 0.0 && (filled || limits.1 - limits.0 > limits.1 / 6.0), limits);
        // The lines of the first axis are enough.
        own.grid &= !second;
        let spread = spread(&own, &read_there, plots, room.marks, points);
        axis(out, &name, &own, shares, &spread);
        let over = read_there.iter().any(|plot| {
            plot.grouping == Grouping::Apart && plot.series.iter().any(|series| !series.marks_of_values.is_empty())
        });
        if over && own.maximum.is_none() && !own.logarithmic {
            // Room for the value written over the highest one.
            let _ = writeln!(out, "      {name}-max: headroom(({})),", numbers(&own, &read_there, plots, points));
        }
    }
}

/// The lowest and the highest of some numbers.
fn limits(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::MAX, f64::MIN), |(low, high), value| (low.min(value), high.max(value)))
}

/// The limits the person chose for an axis, as the start of a list of Typst.
fn known(axis: &Axis) -> String {
    [axis.minimum, axis.maximum].into_iter().flatten().map(|limit| format!("{limit}, ")).collect()
}

/// The distance between the marks of the axis of the values of `plots`, some of `all`: worked
/// out by the source from its numbers, so that it follows them when they are changed.
fn spread(axis: &Axis, plots: &[&Plot], all: &[Plot], marks: usize, points: bool) -> String {
    if plots.iter().any(|plot| plot.grouping == Grouping::Shares) {
        return format!("step((0, 100), {marks})");
    }
    format!("step(({}), {marks})", numbers(axis, plots, all, points))
}

/// The numbers read on the axis of `plots`, some of `all`, as the inside of a list of Typst.
fn numbers(axis: &Axis, plots: &[&Plot], all: &[Plot], points: bool) -> String {
    let mut lists = known(axis);
    if points {
        lists.push_str("..data.join().map(point => point.at(1)), ");
    } else {
        let mut first = 1;
        for plot in all {
            let last = first + plot.series.len() - 1;
            if plots.contains(&plot) {
                let what = if plot.grouping == Grouping::Apart { "values" } else { "sums" };
                let _ = write!(lists, "..{what}({first}, {last}), ");
            }
            first = last + 1;
        }
    }
    lists.trim_end().to_string()
}

/// About how many marks fit a side of `length` points, each `mark` points wide.
fn marks(length: f64, mark: f64) -> usize {
    ((length / mark) as usize).clamp(3, 8)
}

/// The room of the widest number under the axis of bars that run across the page, in points.
fn longest_number(chart: &Chart, series: &[&Series]) -> f64 {
    let shares = chart.plots.iter().any(|plot| plot.grouping == Grouping::Shares);
    let whole = |value: &f64| format!("{value:.0}").len() + 2;
    let values = series.iter().flat_map(|series| series.values.iter().flatten());
    let longest = if shares { 4 } else { values.map(whole).max().unwrap_or(1).max(4) };
    longest as f64 * CHARACTER * 1.8
}

/// Gives an axis the start Office gives it when the person chose none: 0, when `from_nothing`
/// (bars and areas above 0, and lines whose values spread over more than a sixth of the
/// highest). An axis that runs backwards needs both its ends: they are those of its values.
fn settle(axis: &mut Axis, from_nothing: bool, (low, high): (f64, f64)) {
    if from_nothing && axis.minimum.is_none() && !(axis.logarithmic && low > 0.0) {
        axis.minimum = Some(0.0);
    }
    // A power of ten is never 0: Office refuses such an axis too.
    axis.logarithmic &= low > 0.0;
    if axis.reversed && low <= high {
        axis.minimum = axis.minimum.or(Some(low));
        axis.maximum = axis.maximum.or(Some(high));
    }
}

/// The options of an axis of numbers, `name` being its name for cetz-plot; `shares`: its
/// values are drawn as shares of a hundred; `step`: the distance between its marks, in Typst,
/// when the person chose none.
fn axis(out: &mut String, name: &str, axis: &Axis, shares: bool, step: &str) {
    let _ = writeln!(out, "      {name}-label: {},", label(&axis.title));
    // Shares are drawn out of a hundred, and Office keeps their limits out of one.
    let scale = if shares { 100.0 } else { 1.0 };
    let (low, high) = if axis.reversed { ("max", "min") } else { ("min", "max") };
    let maximum = if shares { axis.maximum.or(Some(1.0)) } else { axis.maximum };
    if axis.step.is_none() && !axis.logarithmic {
        let _ = writeln!(out, "      {name}-tick-step: {step},");
    }
    for (option, value) in [(low, axis.minimum), (high, maximum), ("tick-step", axis.step)] {
        if let Some(value) = value {
            let _ = writeln!(out, "      {name}-{option}: {},", number(Some(value * scale)));
        }
    }
    if axis.logarithmic {
        let _ = writeln!(out, "      {name}-mode: \"log\", {name}-base: 10,");
    }
    if shares {
        let _ = writeln!(out, "      {name}-format: v => [#calc.round(v, digits: 1)%],");
    } else if axis.format != Format::default() {
        // The marks are not where Office puts them: they may need a digit more to be told apart.
        let digits = axis.format.digits.map_or((0, 2), |(fewest, most)| (fewest, most.max(2)));
        let format = options_of(&Format { digits: Some(digits), ..axis.format.clone() });
        let _ = writeln!(out, "      {name}-format: v => written(v{format}),");
    }
    let _ = writeln!(out, "      {name}-grid: {},", axis.grid);
}

/// The series of a plot, drawn from the table; `rank` is the column of the first, and is
/// left at that of the next plot.
fn drawn(out: &mut String, plot: &Plot, rank: &mut usize) {
    let first = *rank;
    let last = first + plot.series.len() - 1;
    *rank = last + 1;
    let values = if plot.second { "2" } else { "" };
    let axes = if plot.across { format!("(\"y\", \"x{values}\")") } else { format!("(\"x\", \"y{values}\")") };
    if plot.kind == Kind::Bars {
        let mode = match plot.grouping {
            Grouping::Apart => "clustered",
            Grouping::Stacked => "stacked",
            Grouping::Shares => "stacked100",
        };
        let _ = writeln!(
            out,
            "        plot.add-bar(bars({first}, {last}), mode: \"{mode}\", bar-width: 0.7, axes: {axes})"
        );
        return;
    }
    let whole = if plot.grouping == Grouping::Shares { format!(", of: {last}") } else { String::new() };
    let mut series: Vec<(usize, &Series)> = plot.series.iter().enumerate().collect();
    if plot.grouping != Grouping::Apart || plot.kind == Kind::Areas {
        // The one on top is drawn first: those under it cover the rest of its area.
        series.reverse();
    }
    for (at, series) in series {
        let column = first + at;
        let points = match plot.grouping {
            Grouping::Apart => format!("points({column})"),
            _ => format!("stacked({first}, {column}{whole})"),
        };
        line(out, &points, series, column - 1, plot.kind == Kind::Areas, &axes);
    }
}

/// The series of a chart of points.
fn dots(out: &mut String, plot: &Plot, rank: &mut usize) {
    let axes = if plot.second { "(\"x\", \"y2\")" } else { "(\"x\", \"y\")" };
    for series in &plot.series {
        let at = *rank - 1;
        *rank += 1;
        line(out, &format!("data.at({at})"), series, at, false, axes);
    }
}

/// The values written on the series that ask for it, over all that is drawn: at the end of bars that stand side by side,
/// in the middle of those on one another and of areas, and by the points of a line, on the side the file says.
fn labels(out: &mut String, plots: &[Plot], points: bool) {
    let mut first = 1;
    for plot in plots {
        let last = first + plot.series.len() - 1;
        for (at, series) in plot.series.iter().enumerate() {
            for marks in &series.marks_of_values {
                let bars = plot.kind == Kind::Bars;
                let inside = plot.kind == Kind::Areas
                    || bars && (plot.grouping != Grouping::Apart || matches!(&*marks.side, "ctr" | "inEnd" | "inBase"));
                let side = match &*marks.side {
                    _ if inside => "center",
                    _ if bars && plot.across => "right",
                    _ if bars => "top",
                    "t" => "top",
                    "b" => "bottom",
                    "l" => "left",
                    "ctr" => "center",
                    _ => "right",
                };
                let (column, rows) = (first + at, rows_of(&marks.points));
                let places = if points {
                    let points = format!("data.at({})", column - 1);
                    let of_rows = if rows.is_empty() {
                        points
                    } else {
                        format!("{points}.enumerate().filter(((i, _)) => picked(i{rows})).map(((_, point)) => point)")
                    };
                    format!("{of_rows}.map(((x, y)) => (x, y, y))")
                } else {
                    let how = match plot.grouping {
                        Grouping::Apart => "apart",
                        Grouping::Stacked => "stacked",
                        Grouping::Shares => "shares",
                    };
                    let mut options = String::new();
                    for (option, said) in
                        [(", at: 0.5", inside), (", bars: true", bars), (", across: true", plot.across)]
                    {
                        options.push_str(if said { option } else { "" });
                    }
                    format!("places({first}, {column}, {last}, \"{how}\"{options}{rows})")
                };
                let mut options = format!("{side}{}", options_of(&marks.format));
                if let Written::Words(words) = &marks.written {
                    options = format!("{side}, words: {}", string(words));
                }
                options.push_str(if bars && !inside { ", turns: true" } else { "" });
                let own = if plot.second { "2" } else { "" };
                let axes = if plot.across { format!("(\"x{own}\", \"y\")") } else { format!("(\"x\", \"y{own}\")") };
                let call = format!("write-values({places}, {options})");
                let _ = writeln!(out, "        plot.annotate(axes: {axes}, resize: false, {call})");
            }
        }
        first = last + 1;
    }
}

/// The options of `written`, for a format.
pub(super) fn options_of(format: &Format) -> String {
    let mut out = String::new();
    if let Some((fewest, most)) = format.digits {
        let _ = write!(out, ", digits: ({fewest}, {most})");
    }
    if format.thousands {
        out.push_str(", thousands: true");
    }
    if format.thousandths > 0 {
        let _ = write!(out, ", divided: {}", 1000_u64.pow(format.thousandths.into()));
    }
    if format.percent {
        out.push_str(", percent: true");
    }
    for (name, words) in [("before", &format.before), ("after", &format.after)] {
        if !words.is_empty() {
            let _ = write!(out, ", {name}: {}", string(words));
        }
    }
    out
}

/// The options of `picked`, for some points.
pub(super) fn rows_of(points: &Points) -> String {
    let (name, rows) = match points {
        Points::AllBut(rows) if rows.is_empty() => return String::new(),
        Points::AllBut(rows) => ("but", rows),
        Points::Only(rows) => ("only", rows),
    };
    let rows: String = rows.iter().map(|row| format!("{row}, ")).collect();
    format!(", {name}: ({})", rows.trim_end())
}

/// A line through `points`, in the color of rank `rank`, filled to the axis or not.
fn line(out: &mut String, points: &str, series: &Series, rank: usize, filled: bool, axes: &str) {
    let color = format!("colors.at({rank})");
    let stroke = if series.line { format!("1.5pt + {color}") } else { String::from("none") };
    // A series whose values are all taken out has no point: cetz-plot refuses it.
    let may_be_empty = !points.starts_with("stacked");
    if may_be_empty {
        let _ = write!(out, "        if {points} != () {{ plot.add(");
    } else {
        out.push_str("        plot.add(");
    }
    let _ = write!(out, "{points}, axes: {axes}, style: (stroke: {stroke}, fill: {color})");
    if filled {
        out.push_str(", fill: true");
    }
    if series.smooth && series.line {
        out.push_str(", line: \"spline\"");
    }
    if series.marks && !filled {
        let _ = write!(out, ", mark: \"o\", mark-size: 0.18, mark-style: (stroke: none, fill: {color})");
    }
    out.push_str(if may_be_empty { ") }\n" } else { ")\n" });
}

/// The title of an axis; `none` for one without, which cetz-plot would name "x" or "y".
fn label(title: &str) -> String {
    if title.is_empty() {
        String::from("none")
    } else {
        string(title)
    }
}

/// A number of Typst; `none` for one that is missing. As in Office it has fifteen digits at
/// most: the last ones a computer keeps are not in what the person typed (`8.200000000000001`).
pub(super) fn number(value: Option<f64>) -> String {
    let Some(value) = value else { return String::from("none") };
    let shown: f64 = format!("{value:.14e}").parse().unwrap_or(value);
    format!("{shown}")
}

/// A length rounded to hundredths, for a source a person reads.
pub(super) fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// A string of Typst.
pub(super) fn string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '\r', '\t'], " "))
}
