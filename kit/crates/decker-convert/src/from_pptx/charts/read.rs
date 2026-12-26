//! A chart from the XML of its part.

use decker_text::Color;
use roxmltree::Node;

use super::{Axis, Chart, Format, Grouping, Kind, Plot, Series, Written};
use crate::from_pptx::xml::{child, children, descendant, Scheme, A};

/// The namespace of charts (`c:`).
const C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

/// How many values a series may have: more would not be read on a chart, and would make a
/// source nobody could edit.
const MOST_VALUES: usize = 20_000;

/// The size of the words of a chart that says none, in points.
const USUAL_WORDS: f64 = 10.0;

/// How many days are between the day Office counts dates from (30 December 1899) and the
/// first of March of the year 0, from which [`date`] counts.
const DAYS_BEFORE_OFFICE: i64 = 693_899;

/// The accents of Office's own theme: the colors of a chart whose file names no theme.
const OFFICE_ACCENTS: [&str; 6] = ["#4472c4", "#ed7d31", "#a5a5a5", "#ffc000", "#5b9bd5", "#70ad47"];

/// Reads the chart of a part, its colors named in `scheme`; `None` when it is not a chart
/// this module draws, or has no value.
pub(super) fn chart(text: &str, scheme: &Scheme) -> Option<Chart> {
    let tree = roxmltree::Document::parse(text).ok()?;
    let chart = descendant(tree.root_element(), C, "chart")?;
    let area = child(chart, C, "plotArea")?;
    let mut plots: Vec<(Node<'_, '_>, Plot)> =
        area.children().filter(Node::is_element).filter_map(|node| Some((node, plot(node, scheme)?))).collect();
    let axes: Vec<Node<'_, '_>> = area.children().filter(|node| child(*node, C, "axId").is_some()).collect();
    let axes_of = |plot: Node<'_, '_>| {
        let ids: Vec<_> = children(plot, C, "axId").filter_map(|id| id.attribute("val")).collect();
        let own = axes.iter().filter(|axis| value(**axis, "axId").is_some_and(|id| ids.contains(&id)));
        // The plots have ids of axes too: only the axes themselves are wanted.
        let own = own.filter(|axis| axis.tag_name().name().ends_with("Ax"));
        let (values, along): (Vec<_>, Vec<_>) = own.copied().partition(|axis| is_of_values(*axis, plot));
        (along.first().copied(), values.first().copied())
    };
    let (along, values) = axes_of(plots.first()?.0);
    let mut second = None;
    for (node, plot) in &mut plots {
        let own = axes_of(*node).1;
        if own != values && own.is_some() {
            plot.second = true;
            second = own;
        }
    }
    let plots = together(plots.into_iter().map(|(_, plot)| plot).collect());
    let mut title = titled(chart);
    // Office titles a chart of one series with the name of the series, unless told not to.
    let untitled = matches!(value(chart, "autoTitleDeleted"), Some("1" | "true"));
    if let ([Plot { series, .. }], true, false) = (plots.as_slice(), title.is_empty(), untitled) {
        if let [only] = series.as_slice() {
            title.clone_from(&only.name);
        }
    }
    Some(Chart {
        title,
        plots,
        along: along.map(axis).unwrap_or_default(),
        values: values.map(axis).unwrap_or_default(),
        second: second.map(axis),
        legend: child(chart, C, "legend").is_some(),
        words: size_of_words(tree.root_element(), &axes),
    })
}

/// The size of the words of a chart, in points: of the numbers of its axes, else of all its
/// text, else Office's usual.
fn size_of_words(space: Node<'_, '_>, axes: &[Node<'_, '_>]) -> f64 {
    let own = axes.iter().copied().chain([space]).filter_map(|node| child(node, C, "txPr"));
    let mut sizes = own.filter_map(|text| descendant(text, A, "defRPr")?.attribute("sz").and_then(number));
    sizes.next().map_or(USUAL_WORDS, |size| (size / 100.0).clamp(6.0, 40.0))
}

/// The plots that can be drawn together: a pie, a ring or a radar is alone, and bars that run
/// across the page go with bars like them only.
fn together(plots: Vec<Plot>) -> Vec<Plot> {
    let Some(first) = plots.first().cloned() else { return plots };
    let alone = matches!(first.kind, Kind::Pie(_) | Kind::Radar(_));
    let points = first.kind == Kind::Points;
    let like = |plot: &Plot| {
        !alone
            && !matches!(plot.kind, Kind::Pie(_) | Kind::Radar(_))
            && (plot.kind == Kind::Points) == points
            && plot.across == first.across
    };
    let mut kept: Vec<Plot> = plots.into_iter().skip(1).filter(like).collect();
    kept.insert(0, first);
    kept
}

/// Whether an axis of a plot is that of its values: of the two axes of numbers of a chart of
/// points, the one that stands.
fn is_of_values(axis: Node<'_, '_>, plot: Node<'_, '_>) -> bool {
    let points = matches!(plot.tag_name().name(), "scatterChart" | "bubbleChart");
    axis.tag_name().name() == "valAx" && !(points && matches!(value(axis, "axPos"), Some("b" | "t")))
}

/// One plot of the area; `None` for what is not a plot, one of a kind that is not drawn, or
/// one without a value.
fn plot(node: Node<'_, '_>, scheme: &Scheme) -> Option<Plot> {
    let name = node.tag_name().name();
    let kind = match name {
        "barChart" | "bar3DChart" => Kind::Bars,
        "lineChart" | "line3DChart" | "stockChart" => Kind::Lines,
        "areaChart" | "area3DChart" => Kind::Areas,
        "scatterChart" | "bubbleChart" => Kind::Points,
        "pieChart" | "pie3DChart" | "ofPieChart" => Kind::Pie(0.0),
        "doughnutChart" => Kind::Pie(value(node, "holeSize").and_then(number).unwrap_or(50.0) / 100.0),
        "radarChart" => Kind::Radar(value(node, "radarStyle") == Some("filled")),
        _ => return None,
    };
    let grouping = match value(node, "grouping") {
        Some("stacked") => Grouping::Stacked,
        Some("percentStacked") => Grouping::Shares,
        _ => Grouping::Apart,
    };
    let series: Vec<Series> = children(node, C, "ser")
        .enumerate()
        .map(|(rank, node)| series(node, rank, name, scheme))
        .filter(|series| series.values.iter().any(Option::is_some))
        .collect();
    let across = value(node, "barDir") == Some("bar");
    (!series.is_empty()).then_some(Plot { kind, grouping, across, second: false, series })
}

/// One series of a plot of the kind `kind` (the name of its element).
fn series(node: Node<'_, '_>, rank: usize, kind: &str, scheme: &Scheme) -> Series {
    let values = child(node, C, "val").or_else(|| child(node, C, "yVal"));
    let along = child(node, C, "cat").or_else(|| child(node, C, "xVal"));
    let values: Vec<Option<f64>> = points(values).iter().map(|text| number(text)).collect();
    let mut labels = points(along);
    let places = labels.iter().map(|text| number(text)).collect();
    if let Some(format) = along.and_then(|along| descendant(along, C, "formatCode")).and_then(|node| node.text()) {
        labels = labels.iter().map(|label| dated(label, format)).collect();
    }
    let properties = child(node, C, "spPr");
    let line = properties.and_then(|properties| child(properties, A, "ln"));
    let marker = child(node, C, "marker");
    let rank = value(node, "idx").and_then(|rank| rank.parse().ok()).unwrap_or(rank);
    let inside = properties.and_then(|properties| filled(properties, scheme));
    let stroke = line.and_then(|line| filled(line, scheme));
    let dot = marker.and_then(|marker| child(marker, C, "spPr")).and_then(|properties| filled(properties, scheme));
    let own = match kind {
        "lineChart" | "line3DChart" | "stockChart" | "radarChart" => stroke.or(dot).or(inside),
        "scatterChart" => stroke.or(dot).or(inside),
        _ => inside.or(stroke),
    };
    let style = node.parent().and_then(|plot| value(plot, "scatterStyle")).unwrap_or_default();
    let unmarked = marker.and_then(|marker| value(marker, "symbol")) == Some("none");
    let colors = (0..values.len()).map(|at| slice(node, at, scheme)).collect();
    Series {
        name: child(node, C, "tx").map(words).unwrap_or_default(),
        labels,
        places,
        values,
        color: own.unwrap_or_else(|| accent(rank, scheme)),
        colors,
        line: line.is_none_or(|line| child(line, A, "noFill").is_none()) && kind != "bubbleChart" && style != "marker",
        marks: !unmarked && (matches!(kind, "scatterChart" | "bubbleChart") || marker.is_some()),
        smooth: child(node, C, "smooth").is_some_and(|smooth| !matches!(smooth.attribute("val"), Some("0" | "false"))),
        written: written(node),
        format: format(node),
        side: marked(node).and_then(|labels| value(labels, "dLblPos")).unwrap_or_default().to_string(),
    }
}

/// What says how the values of a series are written on it: its own marks, or those of its plot.
fn marked<'a, 'input>(series: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    child(series, C, "dLbls").or_else(|| child(series.parent()?, C, "dLbls"))
}

/// The format of the numbers written on a series: that of its marks, or of the cells they come from.
fn format(series: Node<'_, '_>) -> Format {
    let own = marked(series).and_then(|labels| child(labels, C, "numFmt"));
    let own = own.filter(|format| !matches!(format.attribute("sourceLinked"), Some("1" | "true")));
    let of_cells = || {
        let values = child(series, C, "val").or_else(|| child(series, C, "yVal"))?;
        descendant(values, C, "formatCode")?.text()
    };
    let code = own.and_then(|format| format.attribute("formatCode")).or_else(of_cells).unwrap_or_default();
    // The first part is that of the numbers above 0.
    let code = code.split(';').next().unwrap_or_default();
    let digits = code.split_once('.').map_or("", |(_, digits)| digits);
    let digits = digits.chars().take_while(|digit| matches!(digit, '0' | '#')).count();
    let known = code.contains('0');
    Format { percent: code.contains('%'), digits: known.then_some(u8::try_from(digits).unwrap_or(9)) }
}

/// How a series writes its values.
fn written(series: Node<'_, '_>) -> Option<Written> {
    let labels = marked(series)?;
    let shown = |name: &str| value(labels, name) == Some("1");
    if shown("showPercent") {
        Some(Written::Shares)
    } else {
        shown("showVal").then_some(Written::Values)
    }
}

/// The color of the slice `at` of a pie: its own (`c:dPt`), or the theme's of its rank.
fn slice(series: Node<'_, '_>, at: usize, scheme: &Scheme) -> Color {
    let own = children(series, C, "dPt")
        .find(|point| value(*point, "idx").and_then(|rank| rank.parse().ok()) == Some(at))
        .and_then(|point| child(point, C, "spPr"))
        .and_then(|properties| filled(properties, scheme));
    own.unwrap_or_else(|| accent(at, scheme))
}

/// The color a series has when the chart says none: the accents of the theme in turn, or
/// those of Office.
fn accent(rank: usize, scheme: &Scheme) -> Color {
    let rank = rank % OFFICE_ACCENTS.len();
    let usual = || Color::from_hex(OFFICE_ACCENTS[rank]);
    scheme.named(&format!("accent{}", rank + 1)).or_else(usual).unwrap_or(Color { red: 0, green: 0, blue: 0 })
}

/// The color a node is filled with; a gradient is its first color.
fn filled(node: Node<'_, '_>, scheme: &Scheme) -> Option<Color> {
    if let Some(fill) = child(node, A, "solidFill") {
        return scheme.color_in(fill);
    }
    descendant(child(node, A, "gradFill")?, A, "gs").and_then(|stop| scheme.color_in(stop))
}

/// An axis.
fn axis(node: Node<'_, '_>) -> Axis {
    let scaling = child(node, C, "scaling");
    let limit = |name: &str| scaling.and_then(|scaling| value(scaling, name)).and_then(number);
    let format = child(node, C, "numFmt").and_then(|format| format.attribute("formatCode")).unwrap_or_default();
    Axis {
        title: titled(node),
        minimum: limit("min"),
        maximum: limit("max"),
        step: value(node, "majorUnit").and_then(number).filter(|step| *step > 0.0),
        logarithmic: limit("logBase").is_some(),
        reversed: scaling.and_then(|scaling| value(scaling, "orientation")) == Some("maxMin"),
        percent: format.contains('%'),
        grid: child(node, C, "majorGridlines").is_some(),
    }
}

/// The words of the title of a chart or an axis; empty for none.
fn titled(node: Node<'_, '_>) -> String {
    child(node, C, "title").map(words).unwrap_or_default()
}

/// The words in a node, typed (`a:t`) or kept from a cell (`c:v`), on one line.
fn words(node: Node<'_, '_>) -> String {
    let mut words = String::new();
    for inner in node.descendants().filter(Node::is_element) {
        match (inner.tag_name().namespace(), inner.tag_name().name()) {
            (Some(A), "t") | (Some(C), "v") => words.push_str(inner.text().unwrap_or_default()),
            // Two paragraphs are two words at least.
            (Some(A), "p" | "br") => words.push(' '),
            _ => {}
        }
    }
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The values kept from the cells a node names, in their order; an empty one where there is
/// none. Of categories on several levels, the innermost.
fn points(node: Option<Node<'_, '_>>) -> Vec<String> {
    let Some(node) = node else { return Vec::new() };
    let node = descendant(node, C, "lvl").unwrap_or(node);
    let mut points = Vec::new();
    for point in node.descendants().filter(|inner| inner.has_tag_name((C, "pt"))) {
        let Some(at) = point.attribute("idx").and_then(|rank| rank.parse::<usize>().ok()) else { continue };
        // A number out of any measure comes from a damaged file.
        if at >= MOST_VALUES {
            continue;
        }
        if points.len() <= at {
            points.resize(at + 1, String::new());
        }
        points[at] = child(point, C, "v").and_then(|value| value.text()).unwrap_or_default().trim().to_string();
    }
    points
}

/// The value (`val`) of a child of a node.
fn value<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    child(node, C, name)?.attribute("val")
}

/// A number as Office writes it; `None` for what is not one (`#N/A`).
fn number(text: &str) -> Option<f64> {
    text.trim().parse().ok().filter(|number: &f64| number.is_finite())
}

/// The name of a category: a day when its cell is formatted as a date (Office keeps the
/// number of the day), else as it is.
fn dated(label: &str, format: &str) -> String {
    // What a format has in quotes or brackets is text, not a part of a date.
    let mut bare = String::new();
    let mut inside = false;
    for character in format.to_lowercase().chars() {
        match character {
            '"' => inside = !inside,
            '[' => inside = true,
            ']' => inside = false,
            _ if !inside => bare.push(character),
            _ => {}
        }
    }
    let is_date = bare.contains('y') || (bare.contains('d') && bare.contains('m'));
    let Some(day) = number(label).filter(|day| is_date && (1.0..2_958_466.0).contains(day)) else {
        return label.to_string();
    };
    let (year, month, day) = date(day as i64);
    if !bare.contains('m') {
        format!("{year}")
    } else if !bare.contains('d') {
        format!("{year}-{month:02}")
    } else {
        format!("{year}-{month:02}-{day:02}")
    }
}

/// The year, month and day of a day of Office, counted from 30 December 1899.
fn date(day: i64) -> (i64, i64, i64) {
    // Years counted from March put the odd day of a leap year at their end; the days are
    // cut in spans of 400, 100, 4 and 1 years.
    let days = day + DAYS_BEFORE_OFFICE;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_of_office_are_dates() {
        assert_eq!(date(1), (1899, 12, 31));
        assert_eq!(date(36_526), (2000, 1, 1));
        assert_eq!(date(36_585), (2000, 2, 29));
        assert_eq!(date(44_197), (2021, 1, 1));
        assert_eq!(dated("44197", "m/d/yyyy"), "2021-01-01");
        assert_eq!(dated("44197", "mmm\\-yy"), "2021-01");
        assert_eq!(dated("44197", "yyyy"), "2021");
        assert_eq!(dated("44197", "0.00"), "44197");
        assert_eq!(dated("44197", "[Red]0"), "44197");
        assert_eq!(dated("Spring", "yyyy"), "Spring");
    }
}
