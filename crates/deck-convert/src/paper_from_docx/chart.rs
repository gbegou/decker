//! Charts of a Word document (`word/charts/chart1.xml`, DrawingML
//! charts) as Typst figures drawn with the bundled cetz-plot: the data
//! is in the figure's source, to be edited there.
//!
//! Read: column and bar charts (clustered or stacked), line and area
//! charts, scatter charts, pie charts, radar charts and stock charts (as
//! lines), with their series, categories, title and axis titles; the 3-D
//! kinds are drawn flat. Surface charts (and the styling of all) are left
//! out: [`typst`] gives `None`.

use roxmltree::{Document, Node};

const NS_C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// A series: its name, the category (or x) of each point and its value.
#[derive(Debug, Default)]
struct Series {
    name: String,
    categories: Vec<String>,
    xs: Vec<Option<f64>>,
    values: Vec<Option<f64>>,
}

/// The chart of a chart part as the source of a Typst figure, or `None`
/// when its kind is not one decker draws.
pub fn typst(xml: &str) -> Option<String> {
    let doc = Document::parse(xml).ok()?;
    let chart = doc.descendants().find(|n| n.has_tag_name((NS_C, "chart")))?;
    let plot = chart.children().find(|n| n.has_tag_name((NS_C, "plotArea")))?;
    let kinds = [
        "barChart",
        "bar3DChart",
        "lineChart",
        "line3DChart",
        "stockChart",
        "areaChart",
        "area3DChart",
        "scatterChart",
        "bubbleChart",
        "pieChart",
        "pie3DChart",
        "ofPieChart",
        "doughnutChart",
        "radarChart",
    ];
    let group =
        plot.children().find(|n| n.tag_name().namespace() == Some(NS_C) && kinds.contains(&n.tag_name().name()))?;
    // The 3-D kinds drawn flat, a stock chart's prices as lines, bubbles as points.
    let kind = match group.tag_name().name() {
        "bar3DChart" => "barChart",
        "line3DChart" | "stockChart" => "lineChart",
        "area3DChart" => "areaChart",
        "bubbleChart" => "scatterChart",
        "pie3DChart" | "ofPieChart" => "pieChart",
        kind => kind,
    };
    let series: Vec<Series> = group.children().filter(|n| n.has_tag_name((NS_C, "ser"))).map(series).collect();
    if series.is_empty() || series.iter().all(|s| s.values.is_empty()) {
        return None;
    }
    let title = chart.children().find(|n| n.has_tag_name((NS_C, "title"))).map(rich_text).unwrap_or_default();
    let axis_title = |name: &str| {
        plot.children()
            .filter(|n| n.has_tag_name((NS_C, name)))
            .find_map(|a| a.children().find(|n| n.has_tag_name((NS_C, "title"))).map(rich_text))
            .unwrap_or_default()
    };
    let (category_title, value_title) = (axis_title("catAx"), axis_title("valAx"));

    let mut out = String::from(
        "// A chart read from a Word document: its data is below, to edit.\n\
         #import \"@preview/cetz:0.5.2\": canvas, draw\n\
         #import \"@preview/cetz-plot:0.1.4\": chart, plot\n",
    );
    if !title.is_empty() {
        out.push_str(&format!("#align(center, strong[{}])\n", markup(&title)));
    }
    let labels = || -> String {
        let names: Vec<String> = series.iter().map(|s| format!("[{}]", markup(&s.name))).collect();
        format!("({},)", names.join(", "))
    };
    let label =
        |text: &str, name: &str| if text.is_empty() { String::new() } else { format!(", {name}: [{}]", markup(text)) };
    match kind {
        "barChart" => {
            let horizontal = child_value(group, "barDir") == Some("bar");
            let stacked = matches!(child_value(group, "grouping"), Some("stacked" | "percentStacked"));
            let categories = &series[0].categories;
            let mut order: Vec<usize> = (0..series[0].values.len()).collect();
            // Word draws the first category of bars at the bottom, cetz at the top.
            let reversed = plot
                .children()
                .find(|n| n.has_tag_name((NS_C, "catAx")))
                .and_then(|a| a.children().find(|n| n.has_tag_name((NS_C, "scaling"))))
                .and_then(|s| child_value(s, "orientation"))
                == Some("maxMin");
            if horizontal && !reversed {
                order.reverse();
            }
            let rows: Vec<String> = order
                .into_iter()
                .map(|i| {
                    let mut row = vec![string(categories.get(i).map(String::as_str).unwrap_or(""))];
                    row.extend(series.iter().map(|s| number(s.values.get(i).copied().flatten())));
                    format!("({})", row.join(", "))
                })
                .collect();
            out.push_str(&format!("#let data = (\n  {},\n)\n", rows.join(",\n  ")));
            let keys: Vec<String> = (1..=series.len()).map(|k| k.to_string()).collect();
            let (mode, keys) = match (series.len(), stacked) {
                (1, _) => ("basic", "1".to_string()),
                (_, true) => ("stacked", format!("({})", keys.join(", "))),
                _ => ("clustered", format!("({})", keys.join(", "))),
            };
            let legend = if series.len() > 1 {
                format!(", labels: {}, legend: \"inner-north-east\"", labels())
            } else {
                String::new()
            };
            // The value axis is y for columns, x for bars.
            let (x, y) = if horizontal { (&value_title, &category_title) } else { (&category_title, &value_title) };
            out.push_str(&format!(
                "#canvas({{\n  chart.{}(data, mode: \"{mode}\", value-key: {keys}, size: (9, 5){legend}{}{})\n}})\n",
                if horizontal { "barchart" } else { "columnchart" },
                label(x, "x-label"),
                label(y, "y-label"),
            ));
        }
        "pieChart" | "doughnutChart" => {
            let s = &series[0];
            let rows: Vec<String> = s
                .values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    format!("({}, {})", string(s.categories.get(i).map(String::as_str).unwrap_or("")), number(*v))
                })
                .collect();
            out.push_str(&format!("#let data = (\n  {},\n)\n", rows.join(",\n  ")));
            out.push_str("#canvas({\n  chart.piechart(data, value-key: 1, label-key: 0, radius: 2.5, outer-label: (content: \"%\"), inner-label: (content: (value, label) => label))\n})\n");
        }
        "radarChart" => {
            let categories = &series[0].categories;
            let filled = child_value(group, "radarStyle") == Some("filled");
            let names: Vec<String> = categories.iter().map(|c| string(c)).collect();
            out.push_str(&format!(
                "#let categories = ({},)
",
                names.join(", ")
            ));
            let rows: Vec<String> = series
                .iter()
                .map(|s| {
                    let values: Vec<String> = s.values.iter().map(|v| number(*v)).collect();
                    format!("([{}], ({},))", markup(&s.name), values.join(", "))
                })
                .collect();
            out.push_str(&format!(
                "#let series = (
  {},
)
",
                rows.join(
                    ",
  "
                )
            ));
            let high = series.iter().flat_map(|s| s.values.iter().flatten().copied()).fold(0.0, f64::max);
            out.push_str(&format!(
                "#let top = {}
",
                number(Some(if high > 0.0 { round_up(high) } else { 1.0 }))
            ));
            out.push_str(&format!(
                "#let colors = (rgb(\"#4E79A7\"), rgb(\"#E15759\"), rgb(\"#59A14F\"), rgb(\"#F28E2B\"), rgb(\"#B07AA1\"), rgb(\"#76B7B2\"))
                 #align(center, canvas({{
                   import draw: *
                   let n = categories.len()
                   let r = 2.5
                   let at(i, v) = {{
                     let a = 90deg - i * 360deg / n
                     (calc.cos(a) * r * v / top, calc.sin(a) * r * v / top)
                   }}
                   for k in range(1, 5) {{
                     line(..range(n).map(i => at(i, top * k / 4)), close: true, stroke: 0.4pt + gray)
                   }}
                   for i in range(n) {{
                     line((0, 0), at(i, top), stroke: 0.4pt + gray)
                     content(at(i, top * 1.18), text(size: 8pt, categories.at(i)))
                   }}
                   content(at(0, top), anchor: \"south-west\", padding: 0.1, text(size: 7pt, str(top)))
                   for (j, s) in series.enumerate() {{
                     let color = colors.at(calc.rem(j, colors.len()))
                     line(..s.at(1).enumerate().map(((i, v)) => at(i, v)), close: true, stroke: 1pt + color{})
                   }}
                 }}))
",
                if filled { ", fill: color.transparentize(70%)" } else { "" }
            ));
            if series.len() > 1 || !series[0].name.is_empty() {
                out.push_str(
                    "#align(center, text(size: 8pt, stack(dir: ltr, spacing: 1.2em, ..series.enumerate().map(((j, s)) => [#box(width: 0.7em, height: 0.7em, fill: colors.at(calc.rem(j, colors.len())))~#s.at(0)]))))
",
                );
            }
        }
        _ => {
            // Lines, areas and points on axes.
            let scatter = kind == "scatterChart";
            let categories = &series[0].categories;
            let numeric = scatter && series.iter().all(|s| s.xs.iter().any(Option::is_some));
            let mut plots = vec![];
            for s in &series {
                let points: Vec<String> = s
                    .values
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| {
                        let x = if numeric { s.xs.get(i).copied().flatten()? } else { i as f64 };
                        Some(format!("({}, {})", number(Some(x)), number(Some((*v)?))))
                    })
                    .collect();
                let style = if scatter { ", mark: \"o\", style: (stroke: none)" } else { "" };
                let name = if s.name.is_empty() { String::new() } else { format!(", label: [{}]", markup(&s.name)) };
                plots.push(format!("    plot.add(({},){style}{name})", points.join(", ")));
            }
            let ticks = if numeric || categories.is_empty() {
                String::new()
            } else {
                let ticks: Vec<String> =
                    categories.iter().enumerate().map(|(i, c)| format!("({i}, [{}])", markup(c))).collect();
                format!(", x-tick-step: none, x-ticks: ({},)", ticks.join(", "))
            };
            let legend = if series.iter().any(|s| !s.name.is_empty()) { ", legend: \"inner-north-east\"" } else { "" };
            // Word's value axis starts at 0 for values above it, and leaves room on top.
            let values = series.iter().flat_map(|s| s.values.iter().flatten().copied());
            let (low, high) = values.fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
            let range = if low >= 0.0 && high > 0.0 {
                format!(", y-min: 0, y-max: {}", number(Some(nice(high * 1.1))))
            } else {
                String::new()
            };
            out.push_str(&format!(
                "#canvas({{\n  plot.plot(size: (9, 5){ticks}{range}{legend}{}{}, {{\n{}\n  }})\n}})\n",
                label(&category_title, "x-label"),
                label(&value_title, "y-label"),
                plots.join("\n"),
            ));
        }
    }
    Some(out)
}

fn series(ser: Node) -> Series {
    let cache_points = |node: Option<Node>| -> Vec<(usize, String)> {
        let Some(node) = node else { return vec![] };
        node.descendants()
            .filter(|n| n.has_tag_name((NS_C, "pt")))
            .filter_map(|pt| {
                let idx = pt.attribute("idx")?.parse().ok()?;
                let value = pt.children().find(|n| n.has_tag_name((NS_C, "v")))?.text()?.to_string();
                Some((idx, value))
            })
            .collect()
    };
    let element = |name: &str| ser.children().find(|n| n.has_tag_name((NS_C, name)));
    let count = |node: Option<Node>| {
        node.and_then(|n| n.descendants().find(|d| d.has_tag_name((NS_C, "ptCount"))))
            .and_then(|p| p.attribute("val"))
            .and_then(|v| v.parse::<usize>().ok())
    };
    let values_node = element("val").or_else(|| element("yVal"));
    let categories_node = element("cat").or_else(|| element("xVal"));
    let len =
        count(values_node).unwrap_or(0).max(cache_points(values_node).iter().map(|(i, _)| i + 1).max().unwrap_or(0));
    let mut values = vec![None; len];
    for (i, v) in cache_points(values_node) {
        if i < len {
            values[i] = v.trim().parse().ok();
        }
    }
    let mut categories = vec![String::new(); len];
    let mut xs = vec![None; len];
    for (i, v) in cache_points(categories_node) {
        if i < len {
            xs[i] = v.trim().parse().ok();
            categories[i] = v;
        }
    }
    let name = element("tx")
        .map(|tx| {
            tx.descendants()
                .filter(|n| n.has_tag_name((NS_C, "v")) || n.has_tag_name((NS_A, "t")))
                .filter_map(|n| n.text())
                .collect()
        })
        .unwrap_or_default();
    Series { name, categories, xs, values }
}

/// The text of a title (`c:tx/c:rich`, or a cached formula's value).
fn rich_text(node: Node) -> String {
    let text: Vec<&str> = node
        .descendants()
        .filter(|n| n.has_tag_name((NS_A, "t")) || n.has_tag_name((NS_C, "v")))
        .filter_map(|n| n.text())
        .collect();
    text.join("").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn child_value<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.children().find(|n| n.has_tag_name((NS_C, name))).and_then(|n| n.attribute("val"))
}

/// A number for Typst; a missing value is 0.
fn number(value: Option<f64>) -> String {
    let v = value.unwrap_or(0.0);
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// A round number at or above `v`: 1, 2 or 5 times a power of ten, in
/// steps of a tenth of it.
fn nice(v: f64) -> f64 {
    let step = 10f64.powf(v.log10().floor()) / 10.0;
    ((v / step).ceil() * step * 1e9).round() / 1e9
}

/// A round number at or above `v`, in steps of its power of ten.
fn round_up(v: f64) -> f64 {
    let step = 10f64.powf(v.log10().floor());
    ((v / step).ceil() * step * 1e9).round() / 1e9
}

fn string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Text as Typst markup, its special characters escaped.
pub(super) fn markup(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if "\\#*_`$<>@[]~/=-+".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(group: &str, axes: &str) -> String {
        format!(
            r#"<c:chartSpace xmlns:c="{NS_C}" xmlns:a="{NS_A}"><c:chart><c:title><c:tx><c:rich><a:p><a:r><a:t>Speeds</a:t></a:r></a:p></c:rich></c:tx></c:title><c:plotArea>{group}{axes}</c:plotArea></c:chart></c:chartSpace>"#
        )
    }

    fn ser(name: &str, cats: &[&str], vals: &[f64], x: bool) -> String {
        let pts = |items: Vec<String>| {
            items
                .iter()
                .enumerate()
                .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
                .collect::<String>()
        };
        let (cat, val) = if x { ("xVal", "yVal") } else { ("cat", "val") };
        format!(
            r#"<c:ser><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>{name}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:{cat}><c:strRef><c:strCache><c:ptCount val="{n}"/>{}</c:strCache></c:strRef></c:{cat}><c:{val}><c:numRef><c:numCache><c:ptCount val="{n}"/>{}</c:numCache></c:numRef></c:{val}></c:ser>"#,
            pts(cats.iter().map(|c| c.to_string()).collect()),
            pts(vals.iter().map(|v| v.to_string()).collect()),
            n = vals.len()
        )
    }

    /// The source, typeset by the engine of decker's figures.
    #[cfg(feature = "typst")]
    fn draws(source: &str) {
        let engine = deck_typst::Engine::new();
        let image = engine.render_figure("", source, 400.0, &deck_core::TextDefaults::default());
        assert!(image.is_ok(), "{:?}\n{source}", image.err());
    }

    #[test]
    fn columns_lines_points_and_pies() {
        let axes = r#"<c:catAx><c:title><c:tx><c:rich><a:p><a:r><a:t>Depth</a:t></a:r></a:p></c:rich></c:tx></c:title></c:catAx><c:valAx><c:title><c:tx><c:rich><a:p><a:r><a:t>Speed (m/s)</a:t></a:r></a:p></c:rich></c:tx></c:title></c:valAx>"#;
        let two = [
            ser("Run A", &["2 cm", "10 cm"], &[0.44, 0.99], false),
            ser("Run B", &["2 cm", "10 cm"], &[0.5, 1.0], false),
        ]
        .concat();
        let columns = typst(&chart(
            &format!(r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{two}</c:barChart>"#),
            axes,
        ))
        .unwrap();
        assert!(columns.contains("#align(center, strong[Speeds])"), "{columns}");
        assert!(columns.contains("(\"2 cm\", 0.44, 0.5)"), "{columns}");
        assert!(columns.contains("chart.columnchart(data, mode: \"clustered\", value-key: (1, 2)"), "{columns}");
        assert!(columns.contains("labels: ([Run A], [Run B],)") && columns.contains("x-label: [Depth]"), "{columns}");
        let bars = typst(&chart(
            &format!(r#"<c:barChart><c:barDir val="bar"/><c:grouping val="stacked"/>{two}</c:barChart>"#),
            axes,
        ))
        .unwrap();
        assert!(
            bars.contains("chart.barchart(data, mode: \"stacked\"") && bars.contains("x-label: [Speed (m\\/s)]"),
            "{bars}"
        );
        let lines = typst(&chart(&format!("<c:lineChart>{two}</c:lineChart>"), axes)).unwrap();
        assert!(lines.contains("plot.add(((0, 0.44), (1, 0.99),), label: [Run A])"), "{lines}");
        assert!(lines.contains("x-ticks: ((0, [2 cm]), (1, [10 cm]),), y-min: 0, y-max: 1.1"), "{lines}");
        assert!(bars.find("10 cm") < bars.find("2 cm"), "{bars}");
        let points = typst(&chart(
            &format!("<c:scatterChart>{}</c:scatterChart>", ser("Probe", &["1", "2.5"], &[3.0, 4.0], true)),
            "",
        ))
        .unwrap();
        assert!(points.contains("plot.add(((1, 3), (2.5, 4),), mark: \"o\""), "{points}");
        let pie =
            typst(&chart(&format!("<c:pieChart>{}</c:pieChart>", ser("Share", &["A", "B"], &[30.0, 70.0], false)), ""))
                .unwrap();
        assert!(pie.contains("(\"B\", 70)") && pie.contains("chart.piechart"), "{pie}");
        assert_eq!(typst(&chart("<c:surfaceChart/>", "")), None);
        let depths = ["2 cm", "10 cm", "20 cm", "30 cm", "40 cm"];
        let radar = typst(&chart(
            &format!(
                r#"<c:radarChart><c:radarStyle val="filled"/>{}{}</c:radarChart>"#,
                ser("Run A", &depths, &[0.44, 0.99, 0.7, 0.3, 0.5], false),
                ser("Run B", &depths, &[0.5, 0.6, 0.9, 0.8, 0.2], false),
            ),
            "",
        ))
        .unwrap();
        assert!(radar.contains("#let categories = (\"2 cm\", \"10 cm\", \"20 cm\""), "{radar}");
        assert!(radar.contains("([Run A], (0.44, 0.99, 0.7, 0.3, 0.5,))") && radar.contains("#let top = 1"), "{radar}");
        assert!(radar.contains("transparentize"), "{radar}");
        // The 3-D kinds, flat.
        let flat = typst(&chart(
            &format!(r#"<c:bar3DChart><c:barDir val="col"/><c:grouping val="clustered"/>{two}</c:bar3DChart>"#),
            axes,
        ))
        .unwrap();
        assert!(flat.contains("chart.columnchart"), "{flat}");
        let stock = typst(&chart(&format!("<c:stockChart>{two}</c:stockChart>"), axes)).unwrap();
        assert!(stock.contains("plot.add("), "{stock}");
        #[cfg(feature = "typst")]
        for source in [&columns, &bars, &lines, &points, &pie, &radar, &flat, &stock] {
            draws(source);
        }
    }
}
