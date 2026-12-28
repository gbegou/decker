//! A chart back from the Typst that draws it, the other way of `write.rs` and `round.rs`.
//!
//! The lists at the top (names, colors, numbers) are read as they are: a person changes them, by hand or in the
//! table of the panel. The drawing under them is looked at for what it says of the chart (which series are bars,
//! the limits of an axis). Then the chart read is written again: when that gives the same drawing, all of it was
//! understood. When it does not, somebody wrote in it, and only Typst can draw it.

use std::collections::HashMap;

use decker_text::Color;

use super::write::{EVERY, FUNCTIONS, LEGEND};
use super::{drawing, Axis, Chart, Format, Grouping, Kind, Marks, Plot, Points, Series, Written, ANY_BOX};

/// The chart a source draws; `None` when it is not the source of a chart, or was changed under its lists.
/// `role` gives the color of a role of the theme.
pub(super) fn chart(source: &str, role: &dyn Fn(&str) -> Option<Color>) -> Option<Chart> {
    let words = between(source, "#set text(size: ", "pt)")?.parse().ok()?;
    let lists = Lists::read(source, role)?;
    let read = if source.contains("chart.piechart(") {
        pie(source, lists, words)
    } else if source.contains("chart.radarchart(") {
        radar(source, lists, words)
    } else {
        axes(source, lists, words)
    }?;
    (compared(&drawing(&read, ANY_BOX)?) == compared(source)).then_some(read)
}

/// The lines of a source that say what a chart is: without the functions it takes its numbers with; its lists, read
/// as they are; the sizes and the names left out, which follow from its box; the distances between marks and the
/// room over the values, which follow from its numbers.
fn compared(source: &str) -> Vec<String> {
    let mut text = source.trim_end().to_string();
    for function in FUNCTIONS {
        text = text.replacen(function, "", 1);
    }
    if let Some((before, rest)) = text.split_once(EVERY) {
        text = format!("{before}{}", rest.split_once("\n}\n").map_or(rest, |(_, after)| after));
    }
    let left_out = [
        "#let names = ",
        "#let colors = ",
        "#let ends = ",
        "#let plot-size = ",
        "size: (",
        "radius: ",
        "inner-radius: ",
    ];
    // What is after these follows from the rest.
    let cut = ["-ticks: ", "-max: headroom("];
    let mut in_data = false;
    let mut kept = Vec::new();
    for line in text.lines() {
        let start = line.trim_start();
        // Without a value under 0, an axis starts there.
        let from_nothing =
            start.split_once("-min: ").is_some_and(|(_, least)| least == "0," || least.starts_with("calc.min(0, "));
        if in_data {
            in_data = line != ")";
        } else if start == "#let data = (" {
            in_data = true;
        } else if !from_nothing
            && !start.starts_with("//")
            && !start.contains("-tick-step: ")
            && !start.starts_with("#let data = (")
            && !left_out.iter().any(|out| start.starts_with(out))
        {
            let end = cut.iter().find_map(|end| line.find(end).map(|at| at + end.len()));
            kept.push(line[..end.unwrap_or(line.len())].to_string());
        }
    }
    kept
}

/// What stands between two texts, the first time.
fn between<'s>(source: &'s str, before: &str, after: &str) -> Option<&'s str> {
    let (_, rest) = source.split_once(before)?;
    rest.split_once(after).map(|(inside, _)| inside)
}

/// A value of Typst, of the kinds the lists hold.
#[derive(Debug, Clone, PartialEq)]
enum Item {
    /// Words.
    Text(String),
    /// A number.
    Number(f64),
    /// `none`, or `auto`.
    Nothing,
    /// A color, by its hexadecimal digits.
    Hex(String),
    /// A color of the theme, by its role.
    Role(String),
    /// A list.
    List(Vec<Item>),
}

impl Item {
    /// The number it is.
    fn number(&self) -> Option<f64> {
        if let Item::Number(number) = self {
            Some(*number)
        } else {
            None
        }
    }

    /// The words it is.
    fn text(&self) -> Option<&str> {
        if let Item::Text(text) = self {
            Some(text)
        } else {
            None
        }
    }

    /// What is in it, when it is a list.
    fn list(&self) -> Option<&[Item]> {
        if let Item::List(items) = self {
            Some(items)
        } else {
            None
        }
    }
}

/// Reads the value at the start of `rest`, and leaves what is after it.
fn item(rest: &mut &str) -> Option<Item> {
    *rest = rest.trim_start();
    if let Some(inside) = rest.strip_prefix('"') {
        *rest = inside;
        return words(rest).map(Item::Text);
    }
    if let Some(inside) = rest.strip_prefix('(') {
        *rest = inside;
        let mut items = Vec::new();
        loop {
            *rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix(')') {
                *rest = after;
                return Some(Item::List(items));
            }
            items.push(item(rest)?);
            *rest = rest.trim_start();
            *rest = rest.strip_prefix(',').unwrap_or(rest);
        }
    }
    let end = rest.find(|sign: char| !(sign.is_ascii_alphanumeric() || "+-.".contains(sign))).unwrap_or(rest.len());
    let (word, after) = rest.split_at(end);
    *rest = after;
    match word {
        "none" | "auto" => Some(Item::Nothing),
        "rgb" => match item(rest)? {
            Item::List(inside) => inside.first()?.text().map(|hex| Item::Hex(hex.to_string())),
            _ => None,
        },
        _ => match word.strip_prefix("theme.") {
            Some(role) => Some(Item::Role(role.to_string())),
            None => word.parse().ok().map(Item::Number),
        },
    }
}

/// The words of a string of Typst, after its first quote.
fn words(rest: &mut &str) -> Option<String> {
    let mut words = String::new();
    let mut signs = rest.char_indices();
    while let Some((at, sign)) = signs.next() {
        match sign {
            '"' => {
                *rest = &rest[at + 1..];
                return Some(words);
            }
            '\\' => words.push(signs.next()?.1),
            _ => words.push(sign),
        }
    }
    None
}

/// The value written after `before`, the first time.
fn after(source: &str, before: &str) -> Option<Item> {
    item(&mut source.split_once(before)?.1)
}

/// The three lists at the top of a source.
struct Lists {
    /// The names of the series, or of the slices.
    names: Vec<String>,
    /// Their colors.
    colors: Vec<Color>,
    /// The numbers.
    data: Vec<Item>,
}

impl Lists {
    /// Reads them.
    fn read(source: &str, role: &dyn Fn(&str) -> Option<Color>) -> Option<Lists> {
        let list = |name: &str| match after(source, &format!("\n#let {name} = "))? {
            Item::List(items) => Some(items),
            _ => None,
        };
        let names = list("names")?.iter().map(|name| name.text().map(String::from)).collect::<Option<_>>()?;
        let color = |item: Item| match item {
            Item::Hex(hex) => Color::from_hex(&hex),
            Item::Role(name) => role(&name),
            _ => None,
        };
        let colors = list("colors")?.into_iter().map(color).collect::<Option<_>>()?;
        Some(Lists { names, colors, data: list("data")? })
    }

    /// The names of the rows of a table, and the values of its column `at`, from 1.
    fn column(&self, at: usize) -> Option<(Vec<String>, Vec<Option<f64>>)> {
        let row = |row: &Item| {
            let row = row.list()?;
            Some((row.first()?.text()?.to_string(), row.get(at)?.number()))
        };
        self.data.iter().map(row).collect()
    }

    /// The series of a column of the table, or of the points of that rank, from 1, in its color; drawn as a line.
    fn series(&self, at: usize, points: bool) -> Option<Series> {
        let (mut labels, mut places, mut values) = (Vec::new(), Vec::new(), Vec::new());
        if points {
            for point in self.data.get(at.checked_sub(1)?)?.list()? {
                let [across, up] = point.list()? else { return None };
                places.push(Some(across.number()?));
                values.push(Some(up.number()?));
            }
        } else {
            (labels, values) = self.column(at)?;
        }
        Some(Series {
            name: self.names.get(at.checked_sub(1)?)?.clone(),
            labels,
            places,
            values,
            color: *self.colors.get((at - 1) % self.colors.len().max(1))?,
            colors: Vec::new(),
            line: true,
            marks: false,
            smooth: false,
            marks_of_values: Vec::new(),
        })
    }
}

/// The title of a chart.
fn title(source: &str) -> String {
    let title = after(source, "  #text(size: 1.2em, weight: \"bold\", top-edge: \"ascender\", ");
    title.and_then(|title| title.text().map(String::from)).unwrap_or_default()
}

/// A chart with one plot and no axis of its own.
fn alone(source: &str, words: f64, kind: Kind, series: Vec<Series>) -> Chart {
    Chart {
        title: title(source),
        plots: vec![Plot { kind, grouping: Grouping::Apart, across: false, second: false, series }],
        along: Axis::default(),
        values: Axis::default(),
        second: None,
        legend: source.contains(LEGEND),
        words,
    }
}

/// A pie, or a ring.
fn pie(source: &str, lists: Lists, words: f64) -> Option<Chart> {
    let size = |name: &str| after(source, &format!("    {name}: "))?.number();
    let hole = size("inner-radius")? / size("radius")?;
    let mut marks_of_values = Vec::new();
    for line in source.lines().filter_map(|line| line.strip_prefix("  if picked(i")) {
        let (rows, body) = line.split_once(") { ")?;
        let (written, format) = match body.strip_prefix("written(value") {
            Some(shares) if shares.starts_with(" / data.sum()") => (Written::Shares, format(shares)),
            Some(own) => (Written::Values, format(own)),
            None => (Written::Words(item(&mut { body })?.text()?.to_string()), Format::default()),
        };
        marks_of_values.push(Marks { points: points(rows)?, written, format, side: String::new() });
    }
    let values = lists.data.iter().map(|value| Some(Some(value.number()?))).collect::<Option<_>>()?;
    let series = Series {
        name: String::new(),
        labels: lists.names,
        places: Vec::new(),
        values,
        color: *lists.colors.first()?,
        colors: lists.colors,
        line: true,
        marks: false,
        smooth: false,
        marks_of_values,
    };
    Some(alone(source, words, Kind::Pie(hole), vec![series]))
}

/// A radar.
fn radar(source: &str, lists: Lists, words: f64) -> Option<Chart> {
    let series = (1..=lists.names.len()).map(|at| lists.series(at, false)).collect::<Option<_>>()?;
    let filled = source.contains("fill: color.transparentize(");
    let maximum = after(source, "\n#let top = ")?.number();
    let chart = alone(source, words, Kind::Radar(filled), series);
    Some(Chart { values: Axis { maximum, ..Axis::default() }, ..chart })
}

/// The points a call of `picked` is about, from its options.
fn points(options: &str) -> Option<Points> {
    let rows = |name: &str| -> Option<Vec<usize>> {
        let rows = after(options, name)?;
        // A rank is a small whole number, which a comparison of the two sources makes sure of.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        rows.list()?.iter().map(|row| row.number().map(|row| row as usize)).collect()
    };
    if options.contains(", only: (") {
        rows(", only: ").map(Points::Only)
    } else if options.contains(", but: (") {
        rows(", but: ").map(Points::AllBut)
    } else {
        Some(Points::AllBut(Vec::new()))
    }
}

/// The way of writing numbers the options of a call of `written` say.
fn format(options: &str) -> Format {
    let said = |name: &str| after(options, &format!(", {name}: "));
    let words = |name: &str| said(name).and_then(|words| words.text().map(String::from)).unwrap_or_default();
    // Digits and powers of a thousand are small whole numbers.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let digit = |item: &Item| item.number().map(|digit| digit as u8);
    let digits = said("digits").and_then(|digits| match digits.list()? {
        [fewest, most] => digit(fewest).zip(digit(most)),
        _ => None,
    });
    let thousandths = match said("divided").and_then(|divided| divided.number()) {
        Some(divided) => (divided.log10() / 3.0).round() as u8,
        None => 0,
    };
    Format {
        percent: options.contains(", percent: true"),
        digits,
        thousands: options.contains(", thousands: true"),
        thousandths,
        before: words("before"),
        after: words("after"),
    }
}

/// The options of the plot of a chart with axes: the first of each line, by its name.
struct Options<'s>(HashMap<&'s str, &'s str>);

impl Options<'_> {
    /// An axis of numbers, by its name for cetz-plot; `shares`: its values are drawn out of a hundred.
    fn axis(&self, name: &str, shares: bool) -> Option<Axis> {
        let said = |option: &str| self.0.get(format!("{name}-{option}").as_str()).copied();
        let number = |option: &str| said(option).and_then(|value| item(&mut { value })?.number());
        let scale = if shares { 100.0 } else { 1.0 };
        let limits = [number("min"), number("max")].map(|limit| limit.map(|limit| limit / scale));
        let reversed = matches!(limits, [Some(from), Some(to)] if from > to);
        let [minimum, maximum] = if reversed { [limits[1], limits[0]] } else { limits };
        let title = said("label").and_then(|title| item(&mut { title })?.text().map(String::from));
        Some(Axis {
            title: title.unwrap_or_default(),
            minimum,
            maximum,
            step: number("tick-step").map(|step| step / scale),
            logarithmic: said("mode").is_some(),
            reversed,
            format: said("format").filter(|_| !shares).map(format).unwrap_or_default(),
            grid: said("grid")? == "true",
        })
    }
}

/// A chart with axes.
fn axes(source: &str, lists: Lists, words: f64) -> Option<Chart> {
    let of_points = source.contains("\n// The points of each series: across, then up.\n");
    let (_, inside) = source.split_once("    plot.plot(\n")?;
    let (options, drawn) = inside.split_once("\n      {\n")?;
    let options = options.lines().filter_map(|line| line.trim().trim_end_matches(',').split_once(": "));
    let options = Options(options.collect());
    // The categories are named one by one along their axis: up the page, the bars run across it.
    let across = options.0.contains_key("y-ticks");
    let mut plots: Vec<(usize, Plot)> = Vec::new();
    for line in drawn.lines().take_while(|line| line.starts_with("        ")) {
        if line.contains("plot.annotate(") {
            values_written(line, &mut plots)?;
        } else {
            series(line, &lists, of_points, across, &mut plots)?;
        }
    }
    let plots: Vec<Plot> = plots.into_iter().map(|(_, plot)| plot).collect();
    let shares = |second| plots.iter().any(|plot| plot.second == second && plot.grouping == Grouping::Shares);
    let (along, values, other) = if across { ("y", "x", "x2") } else { ("x", "y", "y2") };
    let along = if of_points {
        options.axis(along, false)?
    } else {
        let title = after(source, &format!("      {along}-label: "))?.text().map(String::from).unwrap_or_default();
        let reversed = options.0.get(format!("{along}-min").as_str())?.starts_with("data.len()");
        Axis { title, reversed, ..Axis::default() }
    };
    // It stays when the panel took out the last series on it.
    let has_second = options.0.contains_key(format!("{other}-label").as_str());
    let second = if has_second { Some(options.axis(other, shares(true))?) } else { None };
    let values = options.axis(values, shares(false))?;
    let legend = source.contains(LEGEND);
    Some(Chart { title: title(source), along, values, second, legend, words, plots })
}

/// Reads a line that draws series, and adds them to the plot they are of: the last one when it is drawn alike, or a
/// new one. Each plot comes with the column of its first series.
fn series(line: &str, lists: &Lists, of_points: bool, across: bool, plots: &mut Vec<(usize, Plot)>) -> Option<()> {
    let second = line.contains("2\")");
    if let Some(columns) = line.split_once("plot.add-bar(bars").and_then(|(_, rest)| item(&mut { rest })) {
        let [first, last] = columns.list()? else { return None };
        let (first, last) = (rank(first)?, rank(last)?);
        let grouping = match after(line, ", mode: ")?.text()? {
            "clustered" => Grouping::Apart,
            "stacked" => Grouping::Stacked,
            _ => Grouping::Shares,
        };
        let series = (first..=last).map(|at| lists.series(at, false)).collect::<Option<_>>()?;
        plots.push((first, Plot { kind: Kind::Bars, grouping, across, second, series }));
        return Some(());
    }
    let column = rank(&after(line, "fill: colors.at")?.list()?.first()?.clone())? + 1;
    let filled = line.contains(", fill: true");
    let kind = match (of_points, filled) {
        (true, _) => Kind::Points,
        (_, true) => Kind::Areas,
        _ => Kind::Lines,
    };
    let (first, grouping) = match line.split_once("plot.add(stacked(") {
        None => (column, Grouping::Apart),
        Some((_, rest)) => {
            let shares = rest.split_once(')').is_some_and(|(inside, _)| inside.contains(", of: "));
            (rank(&item(&mut { rest })?)?, if shares { Grouping::Shares } else { Grouping::Stacked })
        }
    };
    let mut series = lists.series(column, of_points)?;
    series.line = !line.contains(", style: (stroke: none,");
    series.smooth = line.contains(", line: \"spline\"");
    series.marks = line.contains(", mark: \"o\"");
    let stacked = grouping != Grouping::Apart;
    match plots.last_mut() {
        // Those on one another are drawn from the last, and so are areas.
        Some((from, plot))
            if (plot.kind, plot.grouping, plot.second) == (kind, grouping, second) && (!stacked || *from == first) =>
        {
            if stacked || column < *from {
                plot.series.insert(0, series);
            } else {
                plot.series.push(series);
            }
            *from = first.min(*from);
        }
        _ => plots.push((first, Plot { kind, grouping, across, second, series: vec![series] })),
    }
    Some(())
}

/// A small whole number: a column, or a rank.
fn rank(item: &Item) -> Option<usize> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    item.number().map(|number| number as usize)
}

/// Reads a line that writes the values of a series, and gives them to it.
fn values_written(line: &str, plots: &mut [(usize, Plot)]) -> Option<()> {
    let (_, call) = line.split_once("write-values(")?;
    // The places, then the side and how the numbers are written.
    let (places, column) = match call.strip_prefix("places(") {
        Some(places) => (places, rank(&item(&mut places.split_once(", ")?.1)?)?),
        None => (call, rank(&item(&mut call.strip_prefix("data.at(")?)?)? + 1),
    };
    let sides = ["top", "bottom", "left", "right", "center"];
    let found = sides.into_iter().filter_map(|side| Some((places.rfind(&format!("), {side}"))?, side))).max()?;
    let (options, places) = (&places[found.0 + 3 + found.1.len()..], &places[..found.0]);
    let (from, plot) = plots.iter_mut().find(|(from, plot)| (*from..*from + plot.series.len()).contains(&column))?;
    let side = match (plot.kind, found.1) {
        (Kind::Bars, "top" | "right") => "outEnd",
        (_, "top") => "t",
        (_, "bottom") => "b",
        (_, "left") => "l",
        (_, "right") => "r",
        _ => "ctr",
    };
    let written = match after(options, ", words: ") {
        Some(words) => Written::Words(words.text()?.to_string()),
        None => Written::Values,
    };
    let format = if written == Written::Values { format(options) } else { Format::default() };
    let marks = Marks { points: points(places)?, written, format, side: side.to_string() };
    plot.series.get_mut(column - *from)?.marks_of_values.push(marks);
    Some(())
}
