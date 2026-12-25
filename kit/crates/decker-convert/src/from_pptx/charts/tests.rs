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
    let chart = chart(part, &Scheme::default()).expect("a chart");
    let size = (DRAWING_SIZE.width, DRAWING_SIZE.height);
    match chart.plots[0].kind {
        Kind::Pie(hole) => round::pie(&chart, hole, size),
        Kind::Radar(filled) => round::radar(&chart, filled, size),
        _ => write::axes(&chart, size),
    }
}

/// Checks that Typst draws a source.
fn draws(source: &str) {
    let mut drawing = new_drawing(DRAWING_SIZE);
    let slide = drawing.slides()[0].id;
    let rect = Rect::new(0.0, 0.0, DRAWING_SIZE.width, DRAWING_SIZE.height);
    let attrs = ElementAttrs { rect, ..ElementAttrs::default() };
    drawing.push_element(&Container::Slide(slide), attrs, ElementKind::Typst(TypstBox { source: source.to_string() }));
    let text = format::write(&drawing).expect("written");
    let engine = decker_typeset::Engine::new();
    let done = decker_typeset::typeset_drawing(&engine, &text, None, "a.drawing", &[]).expect("typeset");
    assert_eq!(done.problems, Vec::<String>::new(), "{source}");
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
    assert!(text.contains("  ((0.5, 3), (1.5, -4), ),\n") && text.contains("stroke: none"), "{text}");
    draws(&text);
    let one = series("Share", &["1", "2", "3"]);
    draws(&source(&part(&format!("<c:pieChart><c:dLbls><c:showPercent val=\"1\"/></c:dLbls>{one}</c:pieChart>"))));
    draws(&source(&part(&format!("<c:doughnutChart>{one}<c:holeSize val=\"60\"/></c:doughnutChart>"))));
    draws(&source(&part(&format!("<c:radarChart><c:radarStyle val=\"filled\"/>{one}{IDS}</c:radarChart>{AXES}"))));
}

#[test]
fn a_chart_without_numbers_is_not_read() {
    let empty = part(&format!("<c:barChart>{}{IDS}</c:barChart>{AXES}", series("Run A", &["", ""])));
    assert_eq!(chart(&empty, &Scheme::default()), None);
    assert_eq!(chart(&part("<c:surfaceChart/>"), &Scheme::default()), None);
    assert_eq!(chart("<c:chart", &Scheme::default()), None);
}
