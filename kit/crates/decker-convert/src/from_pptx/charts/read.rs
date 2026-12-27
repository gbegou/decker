//! A chart from the XML of its part.

use decker_text::Color;
use roxmltree::Node;

use super::{Axis, Chart, Format, Grouping, Kind, Marks, Plot, Points, Series, Written};
use crate::from_pptx::xml::{child, children, descendant, Scheme, A};

/// The namespace of charts (`c:`).
const C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

/// How many values a series may have: more would not be read on a chart, and would make a
/// source nobody could edit.
pub(super) const MOST_VALUES: usize = 20_000;

/// The size of the words of a chart that says none, in points.
pub(super) const USUAL_WORDS: f64 = 10.0;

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
    // The numbers of an axis of shares are out of a hundred, whatever its format: they are written so.
    let shares = |second| plots.iter().any(|plot| plot.second == second && plot.grouping == Grouping::Shares);
    let of_values = |node, second| {
        let axis = axis(node);
        if shares(second) {
            Axis { format: Format::default(), ..axis }
        } else {
            axis
        }
    };
    Some(Chart {
        title,
        along: along.map(axis).unwrap_or_default(),
        values: values.map(|node| of_values(node, false)).unwrap_or_default(),
        second: second.map(|node| of_values(node, true)),
        plots,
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
        marks_of_values: marks_of_values(node),
    }
}

/// The values written on a series. A point may say its own way (`c:dLbl`), and the others have that of the series, or
/// of its plot.
fn marks_of_values(series: Node<'_, '_>) -> Vec<Marks> {
    let labels = child(series, C, "dLbls").or_else(|| child(series.parent()?, C, "dLbls"));
    let Some(labels) = labels else { return Vec::new() };
    let values = child(series, C, "val").or_else(|| child(series, C, "yVal"));
    let cells = values.and_then(|values| descendant(values, C, "formatCode")).and_then(|code| code.text());
    // What a node says, else the one it is in.
    let way = |own: Node<'_, '_>| -> Option<(Written, Format, String)> {
        let said = |name: &str| value(own, name).or_else(|| value(labels, name));
        let typed =
            child(own, C, "tx").and_then(|text| child(text, C, "rich")).map(words).filter(|text| !text.is_empty());
        let written = match typed {
            _ if value(own, "delete").is_some_and(|value| value != "0" && value != "false") => return None,
            Some(text) => Written::Words(text),
            None if said("showPercent") == Some("1") => Written::Shares,
            None if said("showVal") == Some("1") => Written::Values,
            None => return None,
        };
        let code = [own, labels].into_iter().find_map(|node| {
            let format = child(node, C, "numFmt")?;
            let linked = matches!(format.attribute("sourceLinked"), Some("1" | "true"));
            (!linked).then(|| format.attribute("formatCode")).flatten()
        });
        // The format of the cells is that of the values, not of their shares.
        let code = code.or(cells.filter(|_| written != Written::Shares)).unwrap_or_default();
        let format = match written {
            // A format that is not one of percentages says nothing of a share.
            Written::Shares if !code.contains('%') => {
                Format { percent: true, digits: Some((0, 0)), ..Format::default() }
            }
            _ => format(code),
        };
        Some((written, format, said("dLblPos").unwrap_or_default().to_string()))
    };
    let usual = way(labels);
    let mut apart = Vec::new();
    let mut found: Vec<Marks> = Vec::new();
    for label in children(labels, C, "dLbl") {
        let Some(at) = value(label, "idx").and_then(|rank| rank.parse::<usize>().ok()) else { continue };
        let own = way(label);
        if own == usual || at >= MOST_VALUES {
            continue;
        }
        apart.push(at);
        let Some((written, format, side)) = own else { continue };
        let like = |marks: &&mut Marks| marks.written == written && marks.format == format && marks.side == side;
        match found.iter_mut().find(like) {
            Some(Marks { points: Points::Only(ranks), .. }) => ranks.push(at),
            _ => found.push(Marks { points: Points::Only(vec![at]), written, format, side }),
        }
    }
    if let Some((written, format, side)) = usual {
        found.insert(0, Marks { points: Points::AllBut(apart), written, format, side });
    }
    found
}

/// How a format of Office writes a number: `#,##0.00`, `0.0%`, `"$"0,,"M"`. Of its parts, the first one: that of the
/// numbers above 0.
pub(super) fn format(code: &str) -> Format {
    let mut found = Format::default();
    let (mut whole, mut fewest, mut most) = (String::new(), 0, None);
    let mut signs = code.chars();
    while let Some(sign) = signs.next() {
        let mut said =
            |text: &str| if whole.is_empty() { found.before.push_str(text) } else { found.after.push_str(text) };
        match sign {
            ';' => break,
            '"' => said(&signs.by_ref().take_while(|sign| *sign != '"').collect::<String>()),
            '\\' => said(&signs.next().map(String::from).unwrap_or_default()),
            // A sign as wide as the next one, or as many as fit the cell.
            '_' | '*' => {
                signs.next();
            }
            // A currency is `[$€-407]`; the others are colors and conditions.
            '[' => {
                let inside: String = signs.by_ref().take_while(|sign| *sign != ']').collect();
                if let Some(currency) = inside.strip_prefix('$') {
                    said(currency.split('-').next().unwrap_or_default());
                }
            }
            '0' | '#' | '?' => match &mut most {
                Some(most) => {
                    *most += 1;
                    if sign == '0' {
                        fewest = *most;
                    }
                }
                None => whole.push(sign),
            },
            ',' => whole.push(','),
            '.' => most = Some(0),
            '%' => found.percent = true,
            // Powers of ten (`0.00E+00`) are not written so here.
            'E' | 'e' if matches!(signs.clone().next(), Some('+' | '-')) => return Format::default(),
            // `General` and dates are words of the format, not of the number.
            _ if sign.is_ascii_alphabetic() => {}
            _ => said(&sign.to_string()),
        }
    }
    if !whole.contains('0') && most.is_none() {
        // `General`: what there is.
        return Format { percent: found.percent, ..Format::default() };
    }
    let digits = whole.trim_end_matches(',');
    found.thousands = digits.contains(',');
    found.thousandths = u8::try_from(whole.len() - digits.len()).unwrap_or(0).min(4);
    let most: u8 = most.unwrap_or(0);
    found.digits = Some((fewest.min(9), most.min(9)));
    found.before = found.before.trim_start_matches([' ', '-', '(']).to_string();
    found.after = found.after.trim_end_matches([' ', ')']).to_string();
    found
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
pub(super) fn accent(rank: usize, scheme: &Scheme) -> Color {
    let rank = rank % OFFICE_ACCENTS.len();
    let usual = || Color::from_hex(OFFICE_ACCENTS[rank]);
    scheme.named(&format!("accent{}", rank + 1)).or_else(usual).unwrap_or(Color { red: 0, green: 0, blue: 0 })
}

/// The color a node is filled with; a gradient is its first color.
pub(super) fn filled(node: Node<'_, '_>, scheme: &Scheme) -> Option<Color> {
    if let Some(fill) = child(node, A, "solidFill") {
        return scheme.color_in(fill);
    }
    descendant(child(node, A, "gradFill")?, A, "gs").and_then(|stop| scheme.color_in(stop))
}

/// An axis.
fn axis(node: Node<'_, '_>) -> Axis {
    let scaling = child(node, C, "scaling");
    let limit = |name: &str| scaling.and_then(|scaling| value(scaling, name)).and_then(number);
    let code = child(node, C, "numFmt").and_then(|format| format.attribute("formatCode")).unwrap_or_default();
    Axis {
        title: titled(node),
        minimum: limit("min"),
        maximum: limit("max"),
        step: value(node, "majorUnit").and_then(number).filter(|step| *step > 0.0),
        logarithmic: limit("logBase").is_some(),
        reversed: scaling.and_then(|scaling| value(scaling, "orientation")) == Some("maxMin"),
        format: format(code),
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
    // A cell that is empty is counted without being kept, the last ones too.
    let count = value(node, "ptCount").or_else(|| descendant(node, C, "ptCount")?.attribute("val"));
    let count = count.and_then(|count| count.parse().ok()).filter(|count| *count <= MOST_VALUES).unwrap_or(0);
    let mut points = vec![String::new(); count];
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
pub(super) fn number(text: &str) -> Option<f64> {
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
    fn the_formats_of_office_say_how_a_number_is_written() {
        let plain = Format::default();
        assert_eq!(format("General"), plain);
        assert_eq!(format(""), plain);
        let two = Format { digits: Some((2, 2)), ..plain.clone() };
        assert_eq!(format("0.00"), two);
        assert_eq!(format("#,##0.00"), Format { thousands: true, ..two.clone() });
        assert_eq!(format("0.0#"), Format { digits: Some((1, 2)), ..plain.clone() });
        assert_eq!(format("0.00E+00"), plain);
        assert_eq!(format("0.0%"), Format { digits: Some((1, 1)), percent: true, ..plain.clone() });
        let whole = Format { digits: Some((0, 0)), ..plain.clone() };
        assert_eq!(format("#,##0_);[Red](#,##0)"), Format { thousands: true, ..whole.clone() });
        let money = Format { before: "$".into(), thousands: true, ..whole.clone() };
        assert_eq!(format("\"$\"#,##0"), money);
        assert_eq!(format("[$$-409]#,##0"), money);
        assert_eq!(format("0,,\" M\""), Format { thousandths: 2, after: " M".into(), ..whole.clone() });
        assert_eq!(format("0\\ \"km\""), Format { after: " km".into(), ..whole });
    }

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
