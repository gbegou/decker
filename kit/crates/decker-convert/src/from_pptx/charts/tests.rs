//! Tests of the charts: what is read, and that Typst draws what is written.

use decker_slides::{format, new_drawing, Container, ElementAttrs, ElementKind, Rect, TypstBox, DRAWING_SIZE};

use super::read::chart;
use super::*;

/// The namespaces of a part of chart.
const NS: &str = "xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" \
     xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"";

/// Two axes with titles, the first of categories.
const AXES: &str =
    "<c:catAx><c:axId val=\"1\"/><c:title><c:tx><c:rich><a:p><a:r><a:t>Depth</a:t></a:r></a:p></c:rich></c:tx>\
     </c:title></c:catAx><c:valAx><c:axId val=\"2\"/><c:majorGridlines/><c:title><c:tx><c:rich><a:p><a:r><a:t>Speed \
     \"up\"</a:t></a:r></a:p></c:rich></c:tx></c:title></c:valAx>";

/// The ids of the two axes, as a plot names them.
const IDS: &str = "<c:axId val=\"1\"/><c:axId val=\"2\"/>";

/// The points of a cache.
fn cache(name: &str, values: &[&str]) -> String {
    let points: String = values
        .iter()
        .enumerate()
        .filter(|(_, value)| !value.is_empty())
        .map(|(at, value)| format!("<c:pt idx=\"{at}\"><c:v>{value}</c:v></c:pt>"))
        .collect();
    format!(
        "<c:{name}><c:strRef><c:strCache><c:ptCount val=\"{}\"/>{points}</c:strCache></c:strRef></c:{name}>",
        values.len()
    )
}

/// A series of three categories.
fn series(name: &str, values: &[&str]) -> String {
    format!(
        "<c:ser>{}{}{}</c:ser>",
        cache("tx", &[name]),
        cache("cat", &["2 cm", "10 cm", "a\\b"]),
        cache("val", values)
    )
}

/// A part of chart with a title and a legend around some plots and axes.
fn part(plots: &str) -> String {
    format!(
        "<c:chartSpace {NS}><c:chart><c:title><c:tx><c:rich><a:p><a:r><a:t>Speeds</a:t></a:r></a:p></c:rich></c:tx></c:title>\
         <c:plotArea>{plots}</c:plotArea><c:legend/></c:chart></c:chartSpace>"
    )
}

/// The source of a part.
fn source(part: &str) -> String {
    drawing(&chart(part, &Scheme::default()).expect("a chart"), SIZE).expect("a plot")
}

/// The size of the box the charts of these tests are drawn in.
const SIZE: (f64, f64) = (DRAWING_SIZE.width, DRAWING_SIZE.height);

/// Reads the chart of a source, writes it as a part of Office, reads that, and compares the two.
fn there_and_back(text: &str) -> Result<(), String> {
    let read = source::chart(text, &|_| Color::from_hex("#123456")).ok_or("not understood")?;
    let Some(mut read) = office::whole(read) else { return Ok(()) };
    // Nor does a way of writing values that no point has.
    for one in read.plots.iter_mut().flat_map(|plot| &mut plot.series) {
        one.marks_of_values.retain(|marks| !matches!(&marks.points, Points::Only(rows) if rows.is_empty()));
    }
    let part = office::part(&read, WORKBOOK_ID, None);
    let back = chart(&part, &Scheme::default()).ok_or("no chart in the part")?;
    let (one, other) = (drawing(&read, SIZE).expect("a plot"), drawing(&back, SIZE).expect("a plot"));
    match one.lines().zip(other.lines()).find(|(one, other)| one != other) {
        Some((one, other)) => Err(format!(
            "{one}
   {other}"
        )),
        None => Ok(()),
    }
}

#[test]
fn the_chart_of_the_command_chart_is_understood() {
    let starters = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/ui/src/slides/starters.ts");
    let text = std::fs::read_to_string(starters).expect("the starters");
    let (_, rest) = text.split_once("const CHART = `").expect("the chart");
    let (source, _) = rest.split_once("\n`;").expect("its end");
    let source = source.replace("${CETZ}", "@preview/cetz:0.5.2").replace("${CETZ_PLOT}", "@preview/cetz-plot:0.1.4");
    let chart = source::chart(&source.replace("\\`", "`"), &|_| Color::from_hex("#123456")).expect("understood");
    assert_eq!(chart.plots[0].series.len(), 2);
}

#[test]
fn the_source_of_a_chart_gives_the_same_chart_back_through_a_part_of_office() {
    let samples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/from_pptx/charts/samples");
    let (mut count, mut wrong) = (0, Vec::new());
    for folder in [samples.clone(), samples.join("edited")] {
        for file in std::fs::read_dir(folder).expect("the samples").filter_map(Result::ok) {
            let name = file.file_name().to_string_lossy().to_string();
            if name.ends_with(".typ") {
                count += 1;
                let text = std::fs::read_to_string(file.path()).expect("a sample");
                wrong.extend(there_and_back(&text).err().map(|why| format!("{name}: {why}")));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{}",
        wrong.join(
            "

"
        )
    );
    assert!(count > 30, "{count} samples");
}

/// Checks that Typst draws a source.
fn draws(source: &str) {
    assert_eq!(problems(source), Vec::<String>::new(), "{source}");
}

/// What Typst refuses in a source.
pub(super) fn problems(source: &str) -> Vec<String> {
    let mut drawing = new_drawing(DRAWING_SIZE);
    let slide = drawing.slides()[0].id;
    let rect = Rect::new(0.0, 0.0, DRAWING_SIZE.width, DRAWING_SIZE.height);
    let attrs = ElementAttrs { rect, ..ElementAttrs::default() };
    drawing.push_element(&Container::Slide(slide), attrs, ElementKind::Typst(TypstBox { source: source.to_string() }));
    let text = format::write(&drawing).expect("written");
    let engine = decker_typeset::Engine::new();
    let done = decker_typeset::typeset_drawing(&engine, &text, None, "a.drawing", &[]).expect("typeset");
    done.problems
}

#[test]
fn columns_have_their_numbers_in_a_table() {
    let two = series("Run A", &["0.44", "0.99", "1"]) + &series("Run B", &["0.5", "", "#N/A"]);
    let text = source(&part(&format!("<c:barChart><c:barDir val=\"col\"/>{two}{IDS}</c:barChart>{AXES}")));
    assert!(text.contains("#let names = (\"Run A\", \"Run B\",)"), "{text}");
    assert!(
        text.contains("  (\"2 cm\", 0.44, 0.5),\n  (\"10 cm\", 0.99, none),\n  (\"a\\\\b\", 1, none),\n"),
        "{text}"
    );
    assert!(text.contains("y-label: \"Speed \\\"up\\\"\"") && text.contains("y-min: 0,"), "{text}");
    assert!(text.contains("mode: \"clustered\""), "{text}");
    draws(&text);
    // The names keep their room when rows are added, and a table without numbers is drawn too.
    let row = "  (\"10 cm\", 0.99, none),\n";
    draws(&text.replace(row, &row.repeat(40)));
    draws(&text.replace("0.44, 0.5", "none, none").replace("0.99", "none").replace(", 1, none", ", none, none"));
}

#[test]
fn every_kind_with_axes_is_drawn() {
    let two = series("Run A", &["0.44", "0.99", "1"]) + &series("Run B", &["0.5", "2", "3"]);
    for grouping in ["standard", "stacked", "percentStacked"] {
        let grouping = format!("<c:grouping val=\"{grouping}\"/>");
        for kind in ["lineChart", "areaChart", "bar3DChart"] {
            draws(&source(&part(&format!("<c:{kind}>{grouping}{two}{IDS}</c:{kind}>{AXES}"))));
        }
        let across = format!("<c:barChart><c:barDir val=\"bar\"/>{grouping}{two}{IDS}</c:barChart>{AXES}");
        let text = source(&part(&across));
        assert!(text.contains("y-ticks: data") && text.contains("axes: (\"y\", \"x\")"), "{text}");
        draws(&text);
    }
}

#[test]
fn a_line_on_a_second_axis_goes_with_its_columns() {
    let plots = format!(
        "<c:lineChart>{}<c:axId val=\"3\"/><c:axId val=\"4\"/></c:lineChart><c:barChart>{}{IDS}</c:barChart>{AXES}<c:catAx>\
         <c:axId val=\"3\"/></c:catAx><c:valAx><c:axId val=\"4\"/><c:numFmt formatCode=\"0%\"/></c:valAx>",
        series("Share", &["0.1", "0.2", "0.4"]),
        series("Run A", &["10", "20", "30"]),
    );
    let read = chart(&part(&plots), &Scheme::default()).expect("a chart");
    assert_eq!(read.plots.iter().map(|plot| plot.second).collect::<Vec<_>>(), [false, true]);
    draws(&source(&part(&plots)));
}

#[test]
fn an_axis_may_run_down_or_be_logarithmic() {
    let axes = |scaling: &str| {
        format!(
            "<c:catAx><c:axId val=\"1\"/></c:catAx><c:valAx><c:axId val=\"2\"/><c:scaling>{scaling}</c:scaling></c:valAx>"
        )
    };
    let one = series("Depth", &["10", "200", "3000"]);
    let down = part(&format!("<c:lineChart>{one}{IDS}</c:lineChart>{}", axes("<c:orientation val=\"maxMin\"/>")));
    let text = source(&down);
    assert!(text.contains("y-max: 0,") && text.contains("y-min: 3000,"), "{text}");
    draws(&text);
    let powers = part(&format!("<c:lineChart>{one}{IDS}</c:lineChart>{}", axes("<c:logBase val=\"10\"/>")));
    let text = source(&powers);
    assert!(text.contains("y-mode: \"log\"") && !text.contains("y-min"), "{text}");
    draws(&text);
}

#[test]
fn points_pies_and_radars_are_drawn() {
    let axes = "<c:valAx><c:axId val=\"1\"/><c:axPos val=\"b\"/></c:valAx><c:valAx><c:axId val=\"2\"/><c:axPos val=\"l\"/></c:valAx>";
    let points = format!("<c:ser>{}{}</c:ser>", cache("xVal", &["0.5", "1.5"]), cache("yVal", &["3", "-4"]));
    let text =
        source(&part(&format!("<c:scatterChart><c:scatterStyle val=\"marker\"/>{points}{IDS}</c:scatterChart>{axes}")));
    assert!(text.contains("  ((0.5, 3), (1.5, -4),),\n") && text.contains("stroke: none"), "{text}");
    draws(&text);
    let one = series("Share", &["1", "2", "3"]);
    draws(&source(&part(&format!("<c:pieChart><c:dLbls><c:showPercent val=\"1\"/></c:dLbls>{one}</c:pieChart>"))));
    draws(&source(&part(&format!("<c:doughnutChart>{one}<c:holeSize val=\"60\"/></c:doughnutChart>"))));
    draws(&source(&part(&format!("<c:radarChart><c:radarStyle val=\"filled\"/>{one}{IDS}</c:radarChart>{AXES}"))));
}

/// The folder of the sources the panel of charts is tested with (`apps/ui/src/slides/chart.test.ts`).
const SAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/from_pptx/charts/samples");

/// A chart of each form the panel edits, by name.
fn samples() -> Vec<(&'static str, String)> {
    let two = series("Run A", &["0.44", "0.99", "1"]) + &series("Run B", &["0.5", "", "3"]);
    let second = format!(
        "<c:barChart>{two}{IDS}</c:barChart><c:lineChart>{}<c:axId val=\"3\"/><c:axId val=\"4\"/></c:lineChart>{AXES}\
         <c:catAx><c:axId val=\"3\"/></c:catAx><c:valAx><c:axId val=\"4\"/><c:numFmt formatCode=\"0%\"/></c:valAx>",
        series("Share", &["0.1", "0.2", "0.4"]),
    );
    let axes = "<c:valAx><c:axId val=\"1\"/><c:axPos val=\"b\"/></c:valAx><c:valAx><c:axId val=\"2\"/><c:axPos val=\"l\"/></c:valAx>";
    let points = |name: &str, across: &[&str], up: &[&str]| {
        format!("<c:ser>{}{}{}</c:ser>", cache("tx", &[name]), cache("xVal", across), cache("yVal", up))
    };
    let points = points("Run A", &["0.5", "1.5", "2"], &["3", "-4", "1"]) + &points("Run B", &["1", "2"], &["2", "5"]);
    let one = series("Share", &["1", "2", "3"]);
    [
        ("columns", format!("<c:barChart><c:barDir val=\"col\"/>{two}{IDS}</c:barChart>{AXES}")),
        ("second_axis", second),
        ("stacked", format!("<c:areaChart><c:grouping val=\"percentStacked\"/>{two}{IDS}</c:areaChart>{AXES}")),
        ("points", format!("<c:scatterChart>{points}{IDS}</c:scatterChart>{axes}")),
        ("labels", {
            let marks = "<c:dLbls><c:showVal val=\"1\"/></c:dLbls>";
            format!("<c:barChart><c:barDir val=\"col\"/>{two}{marks}{IDS}</c:barChart>{AXES}")
        }),
        ("pie", format!("<c:pieChart>{one}</c:pieChart>")),
        ("single", format!("<c:lineChart>{}{IDS}</c:lineChart>{AXES}", single(&["1234.5", "2", "3000"]))),
        ("single_slices", format!("<c:pieChart>{}</c:pieChart>", single(&["1234.5", "2", "3000"]))),
        ("radar", format!("<c:radarChart>{two}{IDS}</c:radarChart>{AXES}")),
    ]
    .map(|(name, plots)| (name, source(&part(&plots))))
    .to_vec()
}

#[test]
fn the_panel_edits_what_is_written_here() {
    for (name, text) in samples() {
        let path = format!("{SAMPLES}/{name}.typ");
        if std::env::var("DECKER_GOLDEN").is_ok_and(|value| value == "write") {
            std::fs::write(&path, &text).unwrap();
        }
        let kept = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(text, kept, "{name}: run with DECKER_GOLDEN=write, then the tests of apps/ui");
        draws(&text);
    }
}

#[test]
fn what_the_panel_writes_is_drawn() {
    // Written by apps/ui/src/slides/chart.test.ts: rows, series and tables added and taken out.
    let edited: Vec<_> =
        std::fs::read_dir(format!("{SAMPLES}/edited")).unwrap().map(|file| file.unwrap().path()).collect();
    assert!(edited.len() >= 10, "{edited:?}");
    let refused: Vec<_> = edited
        .iter()
        .map(|path| (path.file_name(), problems(&std::fs::read_to_string(path).unwrap())))
        .filter(|(_, problems)| !problems.is_empty())
        .collect();
    assert_eq!(refused, []);
}

/// A series that writes its values, on a side when it says one, in a format.
fn written(values: &[&str], side: &str, format: &str) -> String {
    let side = if side.is_empty() { String::new() } else { format!("<c:dLblPos val=\"{side}\"/>") };
    let labels = format!(
        "<c:dLbls><c:numFmt formatCode=\"{format}\" sourceLinked=\"0\"/>{side}<c:showVal val=\"1\"/></c:dLbls><c:cat>"
    );
    series("Run", values).replacen("<c:cat>", &labels, 1)
}

#[test]
fn values_are_written_on_bars_and_by_points() {
    let bars = |grouping: &str, across: &str, side: &str| {
        let (one, other) = (written(&["0.5", "", "0.25"], side, "0.0%"), written(&["1", "-2", "3"], side, "General"));
        part(&format!(
            "<c:barChart><c:barDir val=\"{across}\"/><c:grouping val=\"{grouping}\"/>{one}{other}{IDS}</c:barChart>{AXES}"
        ))
    };
    let text = source(&bars("clustered", "col", ""));
    assert!(
        text.contains("places(1, 1, 2, \"apart\", bars: true), top, digits: (1, 1), percent: true, turns: true)"),
        "{text}"
    );
    assert!(text.contains("places(1, 2, 2, \"apart\", bars: true), top, turns: true)"), "{text}");
    draws(&text);
    for (grouping, across, side) in [
        ("clustered", "bar", "outEnd"),
        ("clustered", "col", "ctr"),
        ("stacked", "col", ""),
        ("percentStacked", "bar", ""),
    ] {
        draws(&source(&bars(grouping, across, side)));
    }
    for (kind, side) in [("lineChart", "t"), ("areaChart", ""), ("scatterChart", "r")] {
        let one = written(&["1", "", "3"], side, "0.00");
        let one =
            if kind == "scatterChart" { one.replace("c:cat>", "c:xVal>").replace("c:val>", "c:yVal>") } else { one };
        let text = source(&part(&format!("<c:{kind}>{one}{IDS}</c:{kind}>{AXES}")));
        assert!(text.contains("write-values("), "{text}");
        draws(&text);
    }
}

/// A series whose third value is written in bold words, whose second is not, and the others as money.
fn single(values: &[&str]) -> String {
    let labels =
        "<c:dLbls><c:dLbl><c:idx val=\"1\"/><c:delete val=\"1\"/></c:dLbl><c:dLbl><c:idx val=\"2\"/><c:tx><c:rich>\
                  <a:p><a:r><a:t>The \"top\"</a:t></a:r></a:p></c:rich></c:tx><c:showVal val=\"1\"/></c:dLbl><c:numFmt \
                  formatCode=\"[$€-407]#,##0.00\" sourceLinked=\"0\"/><c:showVal val=\"1\"/></c:dLbls><c:cat>";
    series("Run", values).replacen("<c:cat>", labels, 1)
}

#[test]
fn a_point_may_have_a_value_of_its_own() {
    let one = single(&["1234.5", "2", "3000"]);
    let text = source(&part(&format!("<c:lineChart>{one}{IDS}</c:lineChart>{AXES}")));
    let usual = "places(1, 1, 1, \"apart\", but: (1, 2,)), right, digits: (2, 2), thousands: true, before: \"€\")";
    assert!(text.contains(usual), "{text}");
    assert!(text.contains("places(1, 1, 1, \"apart\", only: (2,)), right, words: \"The \\\"top\\\"\")"), "{text}");
    draws(&text);
    let points = one.replace("c:cat>", "c:xVal>").replace("c:val>", "c:yVal>");
    let points = source(&part(&format!("<c:scatterChart>{points}{IDS}</c:scatterChart>{AXES}")));
    assert!(points.contains("picked(i, only: (2,))"), "{points}");
    draws(&points);
    let pie = source(&part(&format!("<c:pieChart>{one}</c:pieChart>")));
    assert!(pie.contains("if picked(i, but: (1, 2,)) { written(value, digits: (2, 2)"), "{pie}");
    draws(&pie);
}

#[test]
fn numbers_are_written_as_office_does() {
    let shown = |number: &str, format: &str| {
        let asked = format!("{}#assert.eq(written({number}{format}), ", write::NUMBER);
        move |wanted: &str| assert_eq!(problems(&format!("{asked}\"{wanted}\")")), Vec::<String>::new())
    };
    shown("1234567.891", ", digits: (2, 2), thousands: true")("1,234,567.89");
    shown("-123.4", ", digits: (2, 2), thousands: true, before: \"$\"")("\u{2212}$123.40");
    shown("0.5", ", digits: (1, 1), percent: true")("50.0%");
    shown("2500000", ", digits: (1, 1), divided: 1000000, after: \" M\"")("2.5 M");
    shown("-0.001", ", digits: (0, 2)")("0");
    shown("7.25", "")("7.25");
}

#[test]
fn a_chart_without_numbers_is_not_read() {
    let empty = part(&format!("<c:barChart>{}{IDS}</c:barChart>{AXES}", series("Run A", &["", ""])));
    assert_eq!(chart(&empty, &Scheme::default()), None);
    assert_eq!(chart(&part("<c:surfaceChart/>"), &Scheme::default()), None);
    assert_eq!(chart("<c:chart", &Scheme::default()), None);
}
