//! The kinds of charts of Office 2016 (`cx:chartSpace`): waterfalls, funnels, histograms, Pareto charts, boxes with
//! whiskers, treemaps and sunbursts.
//!
//! They are said in a format of their own, and cetz-plot has no such charts: the Typst that draws them is in the files
//! of `newer/`, put after the numbers. What Office works out of the numbers (the bars of a histogram, the quartiles of
//! a box) the Typst works out too, so that a number can be changed alone. Maps of regions are not drawn: their
//! outlines are not in the file.

use std::collections::HashMap;
use std::fmt::Write as _;

use decker_text::Color;
use roxmltree::Node;

use super::read::{accent, filled, format, number as read_number, MOST_VALUES, USUAL_WORDS};
use super::write::{names_and_colors, number, options_of, round, string, title, LEGEND, NUMBER, STEP};
use crate::from_pptx::xml::{child, children, descendant, Scheme, A};

/// The namespace of these charts (`cx:`).
const CX: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";

/// The axes of those that have some.
const PLOT: &str = include_str!("newer/plot.typ");
/// A waterfall: what adds up, bar after bar.
const WATERFALL: &str = include_str!("newer/waterfall.typ");
/// A funnel: bars in the middle, one under the other.
const FUNNEL: &str = include_str!("newer/funnel.typ");
/// The bars of a histogram, counted from the values.
const HISTOGRAM: &str = include_str!("newer/histogram.typ");
/// The bars of a Pareto chart, from the tallest.
const PARETO: &str = include_str!("newer/pareto.typ");
/// What the two draw, and the line of the shares.
const COLUMNS: &str = include_str!("newer/columns.typ");
/// Boxes with whiskers.
const BOXES: &str = include_str!("newer/boxes.typ");
/// The branches of a table of parts, for the two that follow.
const TREE: &str = include_str!("newer/tree.typ");
/// Rectangles in rectangles.
const TREEMAP: &str = include_str!("newer/treemap.typ");
/// Rings around rings.
const SUNBURST: &str = include_str!("newer/sunburst.typ");

/// The numbers of a series, and what each is of.
#[derive(Debug, Default)]
struct Data {
    /// The names, from the innermost: a list for each depth.
    names: Vec<Vec<String>>,
    /// The values.
    values: Vec<Option<f64>>,
    /// How they are written in their cells.
    format: String,
}

impl Data {
    /// The numbers of a node of data.
    fn read(node: Node<'_, '_>) -> Data {
        let levels = |kind: &str| children(node, CX, "strDim").find(|own| own.attribute("type") == Some(kind));
        let names = levels("cat").map(|own| children(own, CX, "lvl").map(points).collect()).unwrap_or_default();
        let values = child(node, CX, "numDim").and_then(|own| child(own, CX, "lvl"));
        Data {
            names,
            values: values.map(points).unwrap_or_default().iter().map(|text| read_number(text)).collect(),
            format: values.and_then(|own| own.attribute("formatCode")).unwrap_or_default().to_string(),
        }
    }

    /// The innermost name of a value; its rank when it has none.
    fn name(&self, at: usize) -> String {
        let name = self.names.first().and_then(|names| names.get(at)).filter(|name| !name.is_empty());
        name.cloned().unwrap_or_else(|| (at + 1).to_string())
    }

    /// The names a value is under, from the outermost, without those that are missing.
    fn path(&self, at: usize) -> Vec<String> {
        let names = self.names.iter().rev().filter_map(|names| names.get(at));
        let path: Vec<String> = names.filter(|name| !name.is_empty()).cloned().collect();
        if path.is_empty() {
            vec![(at + 1).to_string()]
        } else {
            path
        }
    }

    /// The values there are, with their ranks.
    fn known(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.values.iter().enumerate().filter_map(|(at, value)| Some((at, (*value)?)))
    }
}

/// The texts of the points of a level, by their ranks.
fn points(level: Node<'_, '_>) -> Vec<String> {
    let mut out = Vec::new();
    for (rank, point) in children(level, CX, "pt").enumerate() {
        let at = point.attribute("idx").and_then(|at| at.parse().ok()).unwrap_or(rank);
        if at >= MOST_VALUES {
            break;
        }
        if out.len() <= at {
            out.resize(at + 1, String::new());
        }
        out[at] = point.text().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    }
    out
}

/// The words of a title or a name: typed, or kept from a cell.
fn words(node: Node<'_, '_>) -> String {
    let own = |inner: &Node<'_, '_>| inner.has_tag_name((A, "t")) || inner.has_tag_name((CX, "v"));
    let words: String = node.descendants().filter(own).filter_map(|inner| inner.text()).collect();
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether an attribute says yes.
fn is_on(value: Option<&str>) -> bool {
    matches!(value, Some("1" | "true"))
}

/// The names and the colors of a legend.
type Key = (Vec<String>, Vec<Color>);

/// The series of a chart, and what they are drawn with.
struct Plot<'a, 'input> {
    /// The series that are seen.
    series: Vec<Node<'a, 'input>>,
    /// The one that says the kind of the chart.
    first: Node<'a, 'input>,
    /// All the numbers, by their names.
    data: &'a HashMap<&'a str, Data>,
    /// The numbers of the first.
    numbers: &'a Data,
    /// What its kind asks.
    properties: Option<Node<'a, 'input>>,
    /// The colors of the file.
    scheme: &'a Scheme,
}

/// The kind of a series.
fn kind_of<'a>(series: Node<'a, '_>) -> &'a str {
    series.attribute("layoutId").unwrap_or_default()
}

/// The numbers of a series.
fn numbers_of<'a>(series: Node<'_, '_>, data: &'a HashMap<&str, Data>) -> Option<&'a Data> {
    data.get(child(series, CX, "dataId")?.attribute("val")?)
}

/// The source of a chart of these kinds, from the XML of its part; `None` for another part, a map of regions, or a
/// chart without values.
pub(super) fn typst(text: &str, scheme: &Scheme, size: (f64, f64)) -> Option<String> {
    let tree = roxmltree::Document::parse(text).ok()?;
    let root = tree.root_element();
    let chart = child(root, CX, "chart")?;
    let area = child(chart, CX, "plotArea")?;
    let region = child(area, CX, "plotAreaRegion")?;
    let data: HashMap<&str, Data> = children(child(root, CX, "chartData")?, CX, "data")
        .filter_map(|node| Some((node.attribute("id")?, Data::read(node))))
        .collect();
    let series: Vec<Node<'_, '_>> =
        children(region, CX, "series").filter(|own| !is_on(own.attribute("hidden"))).collect();
    let first = *series.iter().find(|own| kind_of(**own) != "paretoLine")?;
    let numbers = numbers_of(first, &data)?;
    numbers.known().next()?;
    let plot = Plot { series, first, data: &data, numbers, properties: child(first, CX, "layoutPr"), scheme };
    let ((names, colors), drawing) = plot.drawn()?;
    let heading = child(chart, CX, "title").map(words).unwrap_or_default();
    let legend = child(chart, CX, "legend").is_some();

    let letters = letters(root, chart, area);
    let mut out = format!(
        "// A chart, read from an Office file. Its numbers are below: change them, and the drawing follows.\n\
         #set text(size: {letters}pt)\n#set par(justify: false, spacing: 0.8em, leading: 0.45em)\n"
    );
    let around = if heading.is_empty() { 0.0 } else { 2.0 * letters } + if legend { 2.0 * letters } else { 0.0 };
    let _ = writeln!(
        out,
        "// The room of the drawing.\n#let (width, height) = ({}pt, {}pt)\n// Whether the values are written.\n\
         #let marked = {}\n// How they are.\n#let format = {}",
        round(size.0),
        round((size.1 - around).max(4.0 * letters)),
        plot.is_marked(),
        dictionary(&options_of(&format(&plot.format_code(area)))),
    );
    out.push_str(NUMBER);
    names_and_colors(&mut out, &names, &colors);
    title_line(&mut out, &heading);
    out.push_str(&drawing);
    if legend && names.iter().any(|name| !name.is_empty()) {
        let _ = writeln!(out, "#align(center)[{LEGEND}]");
    }
    Some(out)
}

/// The size of the words of a chart, in points: that of an axis, else of all of it.
fn letters(root: Node<'_, '_>, chart: Node<'_, '_>, area: Node<'_, '_>) -> f64 {
    let mut said = children(area, CX, "axis").chain([chart, root]).filter_map(|node| child(node, CX, "txPr"));
    let size = said.find_map(|text| descendant(text, A, "defRPr")?.attribute("sz").and_then(read_number));
    size.map_or(USUAL_WORDS, |size| (size / 100.0).clamp(6.0, 40.0))
}

impl Plot<'_, '_> {
    /// The legend of the chart, and the Typst that draws it; `None` for a map of regions.
    fn drawn(&self) -> Option<(Key, String)> {
        Some(match kind_of(self.first) {
            "waterfall" => self.waterfall(),
            "funnel" => {
                let mut out = String::new();
                pairs(&mut out, self.numbers);
                (self.of_first(), out + FUNNEL)
            }
            "clusteredColumn" => self.columns(),
            "boxWhisker" => self.boxes(),
            "treemap" => self.tree(TREEMAP),
            "sunburst" => self.tree(SUNBURST),
            _ => return None,
        })
    }

    /// Whether the values are written. Names are what a treemap shows; its values only when asked.
    fn is_marked(&self) -> bool {
        let labels = child(self.first, CX, "dataLabels");
        let shown =
            labels.and_then(|labels| child(labels, CX, "visibility")).and_then(|shown| shown.attribute("value"));
        if matches!(kind_of(self.first), "treemap" | "sunburst") {
            return is_on(shown);
        }
        labels.is_some() && shown.is_none_or(|shown| is_on(Some(shown)))
    }

    /// How values are written: as the axis says, else what is written on the bars, else their cells.
    fn format_code(&self, area: Node<'_, '_>) -> String {
        let code = |node: Node<'_, '_>| {
            let own = child(node, CX, "numFmt")?;
            (!is_on(own.attribute("sourceLinked"))).then(|| own.attribute("formatCode")).flatten().map(str::to_string)
        };
        let of_axis = children(area, CX, "axis").filter(|axis| child(*axis, CX, "valScaling").is_some()).find_map(code);
        let of_bars = || child(self.first, CX, "dataLabels").and_then(code);
        of_axis.or_else(of_bars).unwrap_or_else(|| self.numbers.format.clone())
    }

    /// The color of a series: its own, else that of its rank.
    fn color(&self, series: Node<'_, '_>, rank: usize) -> Color {
        let own = child(series, CX, "spPr").and_then(|properties| filled(properties, self.scheme));
        own.unwrap_or_else(|| accent(rank, self.scheme))
    }

    /// The name and the color of the first series.
    fn of_first(&self) -> Key {
        (vec![child(self.first, CX, "tx").map(words).unwrap_or_default()], vec![self.color(self.first, 0)])
    }

    /// A waterfall: a color for what goes up, one for what goes down, one for the totals.
    fn waterfall(&self) -> (Key, String) {
        let totals = totals(self.properties);
        let point = |at: usize| {
            let mut own = children(self.first, CX, "dataPt");
            let own = own.find(|own| own.attribute("idx").and_then(|rank| rank.parse().ok()) == Some(at))?;
            filled(child(own, CX, "spPr")?, self.scheme)
        };
        let way = |(at, value): (usize, f64)| if totals.contains(&at) { 2 } else { usize::from(value < 0.0) };
        let color = |kind: usize| {
            let mut like = self.numbers.known().filter(|known| way(*known) == kind);
            like.find_map(|(at, _)| point(at)).unwrap_or_else(|| accent(kind, self.scheme))
        };
        let key = (["Increase", "Decrease", "Total"].map(String::from).to_vec(), (0..3).map(color).collect());
        let mut out =
            String::from("// A row for each bar: its name, its value, whether it is a total.\n#let data = (\n");
        for (at, value) in self.numbers.known() {
            let row = (string(&self.numbers.name(at)), number(Some(value)), totals.contains(&at));
            let _ = writeln!(out, "  ({}, {}, {}),", row.0, row.1, row.2);
        }
        out.push_str(")\n");
        (key, out + STEP + PLOT + WATERFALL)
    }

    /// The bars of a histogram, or of the names of a Pareto chart; with the line of the shares of all when there is one.
    fn columns(&self) -> (Key, String) {
        let mut key = self.of_first();
        let line = self.series.iter().find(|own| kind_of(**own) == "paretoLine");
        if let Some(line) = line {
            key.0.push(String::from("Share of all"));
            key.1.push(self.color(*line, 1));
        }
        let mut out = format!("// Whether a line shows the share of all.\n#let summed = {}\n", line.is_some());
        let binning = self.properties.and_then(|properties| child(properties, CX, "binning"));
        if binning.is_none() && !self.numbers.names.is_empty() {
            pairs(&mut out, self.numbers);
            return (key, out + PARETO + STEP + PLOT + COLUMNS);
        }
        let own = |name: &str| {
            let node = binning.and_then(|binning| child(binning, CX, name))?;
            let value = node.attribute("val").or_else(|| node.text()).and_then(read_number)?;
            (value > 0.0).then_some(value)
        };
        let auto = |value: Option<f64>| value.map_or_else(|| String::from("auto"), |value| number(Some(value)));
        let values: String = self.numbers.known().map(|(_, value)| number(Some(value)) + ", ").collect();
        let _ = writeln!(
            out,
            "// The width of a bar and the number of bars; auto: as many as suit the values.\n#let size = {}\n\
             #let count = {}\n// The values counted.\n#let data = ({})",
            auto(own("binSize")),
            auto(own("binCount").map(f64::round)),
            values.trim_end()
        );
        (key, out + HISTOGRAM + STEP + PLOT + COLUMNS)
    }

    /// Boxes with whiskers, one for each series and name.
    fn boxes(&self) -> (Key, String) {
        let like = self.series.iter().filter(|own| kind_of(**own) == kind_of(self.first));
        let series: Vec<(Node<'_, '_>, &Data)> =
            like.filter_map(|own| Some((*own, numbers_of(*own, self.data)?))).collect();
        let named = |(rank, (node, _)): (usize, &(Node<'_, '_>, &Data))| {
            (child(*node, CX, "tx").map(words).unwrap_or_default(), self.color(*node, rank))
        };
        let key = series.iter().enumerate().map(named).unzip();
        let mut out = String::new();
        boxes(&mut out, &series.iter().map(|(_, data)| *data).collect::<Vec<_>>());
        let said = |tag: &str, name: &str| child(self.properties?, CX, tag)?.attribute(name);
        let _ = writeln!(
            out,
            "// Whether the quartiles leave out the middle value, and whether the means are marked.\n\
             #let exclusive = {}\n#let means = {}",
            said("statistics", "quartileMethod") != Some("inclusive"),
            is_on(said("visibility", "meanMarker"))
        );
        (key, out + STEP + PLOT + BOXES)
    }

    /// The parts of a whole, and theirs: the drawing is `with`. Each of the first has a color.
    fn tree(&self, with: &str) -> (Key, String) {
        let deep = self.numbers.known().map(|(at, _)| self.numbers.path(at).len()).max().unwrap_or(1);
        let mut key = Key::default();
        let mut out = String::from(
            "// A row for each part: the names it is under, from the largest, then its size.\n#let data = (\n",
        );
        for (at, value) in self.numbers.known() {
            let mut path = self.numbers.path(at);
            if !key.0.contains(&path[0]) {
                key.1.push(accent(key.0.len(), self.scheme));
                key.0.push(path[0].clone());
            }
            path.resize(deep, String::new());
            let path: String = path.iter().map(|name| string(name) + ", ").collect();
            let _ = writeln!(out, "  ({path}{}),", number(Some(value)));
        }
        out.push_str(")\n");
        let way = self.properties.and_then(|properties| child(properties, CX, "parentLabelLayout"));
        if kind_of(self.first) == "treemap" {
            let headed = way.and_then(|way| way.attribute("val")) != Some("none");
            let _ = writeln!(out, "// Whether the first names are written.\n#let headed = {headed}");
        }
        (key, out + TREE + with)
    }
}

/// The title, on a line of its own in the middle.
fn title_line(out: &mut String, words: &str) {
    if !words.is_empty() {
        out.push_str("#align(center)[\n");
        title(out, words);
        out.push_str("]\n");
    }
}

/// The options of a call as a dictionary.
fn dictionary(options: &str) -> String {
    let options = options.trim_start_matches([',', ' ']);
    if options.is_empty() {
        String::from("(:)")
    } else {
        format!("({options})")
    }
}

/// The ranks of the bars of a waterfall that are totals.
fn totals(properties: Option<Node<'_, '_>>) -> Vec<usize> {
    let own = properties.and_then(|properties| child(properties, CX, "subtotals"));
    let ranks = own.into_iter().flat_map(|own| children(own, CX, "idx"));
    ranks.filter_map(|rank| rank.attribute("val")?.parse().ok()).collect()
}

/// The table of names and values.
fn pairs(out: &mut String, data: &Data) {
    out.push_str("// A row for each value: its name, then the value.\n#let data = (\n");
    for (at, value) in data.known() {
        let _ = writeln!(out, "  ({}, {}),", string(&data.name(at)), number(Some(value)));
    }
    out.push_str(")\n");
}

/// The table of a chart of boxes: a row for each category, with the values of each series.
fn boxes(out: &mut String, series: &[&Data]) {
    let mut names: Vec<String> = Vec::new();
    let named = |data: &Data, at: usize| if data.names.is_empty() { String::new() } else { data.name(at) };
    for data in series {
        for (at, _) in data.known() {
            let name = named(data, at);
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    out.push_str("// A row for each name: the name, then the values of each series.\n#let data = (\n");
    for name in &names {
        let _ = write!(out, "  ({}", string(name));
        for data in series {
            let own = data.known().filter(|(at, _)| named(data, *at) == *name);
            let values: String = own.map(|(_, value)| number(Some(value)) + ", ").collect();
            let _ = write!(out, ", ({})", values.trim_end());
        }
        out.push_str("),\n");
    }
    out.push_str(")\n");
}
