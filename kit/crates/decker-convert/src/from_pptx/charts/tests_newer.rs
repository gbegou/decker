//! Tests of the kinds of charts of Office 2016.

use super::newer::typst;
use super::tests::problems;
use crate::from_pptx::xml::Scheme;

/// A chart of a series with its layout properties, over a list of names and values.
fn part(kind: &str, properties: &str, names: &str, values: &str, more: &str) -> String {
    let points = |list: &str| -> String {
        let list = list.split(' ').enumerate();
        list.filter(|(_, value)| *value != "-")
            .map(|(at, value)| format!("<cx:pt idx=\"{at}\">{value}</cx:pt>"))
            .collect()
    };
    let levels: String = names.split('/').map(|level| format!("<cx:lvl>{}</cx:lvl>", points(level))).collect();
    format!(
        "<cx:chartSpace xmlns:cx=\"http://schemas.microsoft.com/office/drawing/2014/chartex\" \
         xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><cx:chartData><cx:data id=\"0\">\
         <cx:strDim type=\"cat\">{levels}</cx:strDim><cx:numDim type=\"val\"><cx:lvl formatCode=\"0.0\">{}</cx:lvl>\
         </cx:numDim></cx:data></cx:chartData><cx:chart><cx:title><cx:tx><cx:txData><cx:v>The year</cx:v></cx:txData>\
         </cx:tx></cx:title><cx:plotArea><cx:plotAreaRegion><cx:series layoutId=\"{kind}\"><cx:tx><cx:txData>\
         <cx:v>Flow</cx:v></cx:txData></cx:tx><cx:dataLabels><cx:visibility value=\"1\"/></cx:dataLabels>\
         <cx:dataId val=\"0\"/><cx:layoutPr>{properties}</cx:layoutPr></cx:series>{more}</cx:plotAreaRegion>\
         </cx:plotArea><cx:legend pos=\"t\"/></cx:chart></cx:chartSpace>",
        points(values)
    )
}

/// The Typst of a chart, which draws without a problem.
fn drawn(part: &str) -> String {
    let source = typst(part, &Scheme::default(), (360.0, 220.0)).expect("a chart");
    assert_eq!(problems(&source), Vec::<String>::new(), "{source}");
    source
}

#[test]
fn a_waterfall_keeps_its_totals() {
    let totals = "<cx:subtotals><cx:idx val=\"3\"/></cx:subtotals>";
    let source = drawn(&part("waterfall", totals, "Start Rain Loss End", "10 4 -3 11", ""));
    assert!(source.contains("(\"Loss\", -3, false)") && source.contains("(\"End\", 11, true)"), "{source}");
    assert!(source.contains("The year"), "{source}");
}

#[test]
fn a_funnel_a_histogram_and_a_pareto_chart_are_drawn() {
    drawn(&part("funnel", "", "Seen Read Kept", "90 40 12", ""));
    let bins = "<cx:binning><cx:binSize val=\"2\"/></cx:binning>";
    let source = drawn(&part("clusteredColumn", bins, "a b c d e", "1 2 2.5 4 9", ""));
    assert!(source.contains("#let size = 2") && source.contains("#let summed = false"), "{source}");
    let line = "<cx:series layoutId=\"paretoLine\" ownerIdx=\"0\"/>";
    let source = drawn(&part("clusteredColumn", "<cx:aggregation/>", "Pump Tank Pipe", "3 9 5", line));
    assert!(source.contains("#let summed = true"), "{source}");
}

#[test]
fn boxes_with_whiskers_and_trees_are_drawn() {
    let said = "<cx:visibility meanMarker=\"1\"/><cx:statistics quartileMethod=\"inclusive\"/>";
    let source = drawn(&part("boxWhisker", said, "a a a a a b b b", "1 2 3 4 20 5 6 9", ""));
    assert!(source.contains("#let exclusive = false") && source.contains("#let means = true"), "{source}");
    for kind in ["treemap", "sunburst"] {
        // The innermost names first; a part may stop before the last ring.
        let source = drawn(&part(kind, "", "Tide Swell - Rain/Sea Sea Lake Sky", "4 3 2 1", ""));
        assert!(source.contains("(\"Sea\", \"Swell\", 3)") && source.contains("(\"Lake\", \"\", 2)"), "{source}");
    }
}

#[test]
fn a_map_or_a_chart_without_values_is_not_read() {
    let read = |part: &str| typst(part, &Scheme::default(), (360.0, 220.0));
    assert_eq!(read(&part("regionMap", "", "France Spain", "1 2", "")), None);
    assert_eq!(read(&part("funnel", "", "a b", "- -", "")), None);
    assert_eq!(read("<a/>"), None);
}
