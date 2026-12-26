//! The Typst of the charts without axes: pies, rings and radars.

use std::fmt::Write as _;

use super::write::{
    head, names_and_colors, number, options_of, round, rows_of, string, title, CENTIMETER, LEGEND, NUMBER, PICKED,
    WORDS,
};
use super::{Chart, Marks, Written};

/// The height of the title and of the legend of a pie or a radar, each, in points.
const AROUND: f64 = 24.0;

/// The room of the names around a radar, in points, on each side.
const NAMES: f64 = 18.0;

/// The smallest radius drawn, in centimeters: cetz-plot takes no value above the radius of a
/// radar, and those written here go up to 1.
const SMALLEST: f64 = 1.0;

/// The radius that fits a box of `size` points, in centimeters, with `margin` points left on
/// each side.
fn radius(chart: &Chart, (width, height): (f64, f64), margin: f64) -> f64 {
    let scale = chart.words / WORDS;
    let title = if chart.title.is_empty() { 0.0 } else { AROUND };
    let legend = if chart.legend { AROUND } else { 0.0 };
    let side = width.min(height - (title + legend) * scale) / 2.0 - margin * scale;
    round((side / CENTIMETER).max(SMALLEST))
}

/// The source of a pie, or of a ring when `hole` (a share of the radius) is not 0. As in
/// Office, only the first series of a pie is drawn; of a ring, the first too.
pub(super) fn pie(chart: &Chart, hole: f64, size: (f64, f64)) -> String {
    let mut out = head("chart", chart.words);
    let Some(series) = chart.plots.first().and_then(|plot| plot.series.first()) else { return out };
    let label = |at: usize| series.labels.get(at).filter(|name| !name.is_empty()).cloned();
    let names: Vec<String> =
        (0..series.values.len()).map(|at| label(at).unwrap_or_else(|| (at + 1).to_string())).collect();
    names_and_colors(&mut out, &names, &series.colors);
    let values: String =
        series.values.iter().map(|value| format!("{}, ", number(Some(value.unwrap_or(0.0).abs())))).collect();
    let _ = writeln!(out, "// The size of each slice, in the order of the names.\n#let data = ({})", values.trim_end());
    let radius = radius(chart, size, 6.0);
    if !series.marks_of_values.is_empty() {
        out.push_str(NUMBER);
        out.push_str(PICKED);
        out.push_str("// What is written on the slice `i`, from 0.\n#let words-on(value, i) = {\n");
        for Marks { points, written, format, .. } in &series.marks_of_values {
            let words = match written {
                Written::Shares => format!("written(value / data.sum(){})", options_of(format)),
                Written::Values => format!("written(value{})", options_of(format)),
                Written::Words(words) => string(words),
            };
            let _ = writeln!(out, "  if picked(i{}) {{ {words} }}", rows_of(points));
        }
        out.push_str("}\n");
    }
    let words = if series.marks_of_values.is_empty() { "none" } else { "words-on" };
    out.push_str("#align(center)[\n");
    // A pie without a title of its own has the name of its series, as Office writes it.
    title(&mut out, &chart.title);
    let _ = write!(
        out,
        "  #if data.sum(default: 0) > 0 {{ canvas(chart.piechart(\n    data.enumerate().map(((i, value)) => (value, i)),\n    value-key: 0, label-key: 1,\n    radius: {radius},\n    inner-radius: {},\n    slice-style: colors,\n    \
         stroke: 0.7pt + white,\n    inner-label: (content: {words}, radius: 120%),\n    outer-label: (content: none),\n    \
         legend: (label: none),\n  )) }}\n",
        round(radius * hole.clamp(0.0, 0.9)),
    );
    if chart.legend {
        out.push_str(LEGEND);
    }
    out.push_str("]\n");
    out
}

/// The source of a radar; filled or in lines.
pub(super) fn radar(chart: &Chart, filled: bool, size: (f64, f64)) -> String {
    let mut out = head("chart", chart.words);
    let Some(plot) = chart.plots.first() else { return out };
    let names: Vec<String> = plot.series.iter().map(|series| series.name.clone()).collect();
    names_and_colors(&mut out, &names, &plot.series.iter().map(|series| series.color).collect::<Vec<_>>());
    // cetz-plot draws no radar with fewer than three branches.
    let count = plot.series.iter().map(|series| series.values.len()).max().unwrap_or(0).max(3);
    out.push_str("// A row for each branch: its name, then its value in each series.\n#let data = (\n");
    for at in 0..count {
        let name = plot.series.iter().find_map(|series| series.labels.get(at)).cloned().unwrap_or_default();
        let _ = write!(out, "  ({}", string(&name));
        for series in &plot.series {
            let value = series.values.get(at).copied().flatten().unwrap_or(0.0).max(0.0);
            let _ = write!(out, ", {}", number(Some(value)));
        }
        out.push_str("),\n");
    }
    let top =
        chart.values.maximum.filter(|top| *top > 0.0).map_or_else(|| String::from("auto"), |top| number(Some(top)));
    let _ = writeln!(
        out,
        ")\n// The value at the end of the branches; auto: the largest.\n#let top = {top}\n#let top = if top == auto {{ \
         calc.max(1e-9, ..data.map(row => row.slice(1)).flatten()) }} else {{ top }}"
    );
    out.push_str("#align(center)[\n");
    title(&mut out, &chart.title);
    let inside = if filled { ", fill: color.transparentize(60%)" } else { ", fill: none" };
    let _ = write!(
        out,
        "  #canvas(chart.radarchart(\n    data.map(row => row.first()),\n    names.enumerate().map(((k, name)) => \
         data.map(row => calc.min(row.at(k + 1) / top, 1))),\n    data-style: colors.map(color => (stroke: 1.5pt + \
         color{inside})),\n    web-style: (stroke: 0.4pt + silver),\n    radius: {},\n  ))\n",
        radius(chart, size, NAMES),
    );
    if chart.legend && names.iter().any(|name| !name.is_empty()) {
        out.push_str(LEGEND);
    }
    out.push_str("]\n");
    out
}
