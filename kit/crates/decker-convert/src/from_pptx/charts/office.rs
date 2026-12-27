//! A chart as Office keeps it: its part (`c:chartSpace`), and the workbook its numbers are in.
//!
//! PowerPoint draws a chart from the copy of its numbers in the part, and opens the workbook, a file inside
//! the file, for **Edit data**: a table with a row for each category and a column for each series, or two columns
//! for each series of points. The order of the elements is that of the schema of Office, which refuses another.

use std::fmt::Write as _;

use decker_text::Color;

use super::write::number;
use super::{Axis, Chart, Format, Grouping, Kind, Marks, Plot, Points, Series, Written};
use crate::math::omml::xml;
use crate::ConvertError;

/// The namespaces of the part of a chart.
const SPACES: &str = "xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" \
     xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
     xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";

/// The ids of the axes: along and values, then those of the second axis of values.
const AXES: [[u32; 2]; 2] = [[111_111_111, 111_111_112], [111_111_113, 111_111_114]];

/// A chart without what Office refuses or draws as nothing: series without a value, and axes without a series, which
/// the panel leaves when it takes out their last one. `None` when there is nothing left to draw.
pub(super) fn whole(mut chart: Chart) -> Option<Chart> {
    for plot in &mut chart.plots {
        plot.series.retain(|series| series.values.iter().any(Option::is_some));
    }
    chart.plots.retain(|plot| !plot.series.is_empty());
    if !chart.plots.iter().any(|plot| plot.second) {
        chart.second = None;
    } else if chart.plots.iter().all(|plot| plot.second) {
        chart.values = chart.second.take()?;
        chart.plots.iter_mut().for_each(|plot| plot.second = false);
    }
    (!chart.plots.is_empty()).then_some(chart)
}

/// The part of a chart, whose workbook its relationships name `workbook`. A line goes on over a value that is
/// missing, as decker draws it. Its words are in `ink` when it is given,
/// else in the color of the text of the slide.
pub(super) fn part(chart: &Chart, workbook: &str, ink: Option<Color>) -> String {
    let mut plots = String::new();
    let mut first = 0;
    for plot in &chart.plots {
        plots.push_str(&drawn(plot, first));
        first += plot.series.len();
    }
    let title = titled(&chart.title, chart.words * 1.2, true);
    let legend = "<c:legend><c:legendPos val=\"b\"/><c:overlay val=\"0\"/></c:legend>";
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<c:chartSpace {SPACES}><c:date1904 val=\"0\"/>\
         <c:roundedCorners val=\"0\"/><c:chart>{title}<c:autoTitleDeleted val=\"{}\"/><c:plotArea><c:layout/>{plots}{}\
         </c:plotArea>{}<c:plotVisOnly val=\"1\"/><c:dispBlanksAs val=\"span\"/></c:chart><c:spPr><a:noFill/><a:ln>\
         <a:noFill/></a:ln></c:spPr><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz=\"{}\">{}</a:defRPr>\
         </a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr><c:externalData r:id=\"{workbook}\"><c:autoUpdate \
         val=\"0\"/></c:externalData></c:chartSpace>",
        u8::from(chart.title.is_empty()),
        axes(chart),
        if chart.legend { legend } else { "" },
        hundredths(chart.words),
        ink.map(solid).unwrap_or_default(),
    )
}

/// A size of letters as Office writes it, in hundredths of a point.
fn hundredths(points: f64) -> f64 {
    (points * 100.0).round()
}

/// A fill of one color.
fn solid(color: Color) -> String {
    format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", color.to_hex().trim_start_matches('#').to_uppercase())
}

/// A title, of the chart or of an axis; nothing for one that is empty.
fn titled(title: &str, size: f64, bold: bool) -> String {
    if title.is_empty() {
        return String::new();
    }
    let (size, bold) = (hundredths(size), u8::from(bold));
    format!(
        "<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz=\"{size}\" b=\"{bold}\"/></a:pPr><a:r>\
         <a:rPr lang=\"en-US\" sz=\"{size}\" b=\"{bold}\"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay \
         val=\"0\"/></c:title>",
        xml(title)
    )
}

/// The column of the workbook of a rank from 0: `A`, `Z`, `AA`.
fn column(mut rank: usize) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push(char::from(b'A' + u8::try_from(rank % 26).unwrap_or(0)));
        if rank < 26 {
            return letters.iter().rev().collect();
        }
        rank = rank / 26 - 1;
    }
}

/// The columns of the workbook a series is in: that of what is across, and that of its values.
fn columns(kind: Kind, rank: usize) -> (String, String) {
    if kind == Kind::Points {
        (column(2 * rank), column(2 * rank + 1))
    } else {
        (column(0), column(rank + 1))
    }
}

/// Cells of the workbook under the first row, with the copy of what they hold.
fn cells(kind: &str, column: &str, values: &[Option<String>]) -> String {
    let format = if kind == "num" { "<c:formatCode>General</c:formatCode>" } else { "" };
    let mut points = String::new();
    for (at, value) in values.iter().enumerate() {
        if let Some(value) = value {
            let _ = write!(points, "<c:pt idx=\"{at}\"><c:v>{}</c:v></c:pt>", xml(value));
        }
    }
    let count = values.len();
    format!(
        "<c:{kind}Ref><c:f>Sheet1!${column}$2:${column}${}</c:f><c:{kind}Cache>{format}<c:ptCount val=\"{count}\"/>{points}\
         </c:{kind}Cache></c:{kind}Ref>",
        count + 1
    )
}

/// Numbers, as the words of their cells.
fn numbers(values: &[Option<f64>]) -> Vec<Option<String>> {
    values.iter().map(|value| value.map(|value| number(Some(value)))).collect()
}

/// A plot and its series, the first of them of rank `first` in the chart.
fn drawn(plot: &Plot, first: usize) -> String {
    let series: String = plot.series.iter().enumerate().map(|(at, one)| of_series(plot, one, first + at)).collect();
    let grouping = match plot.grouping {
        Grouping::Apart if plot.kind == Kind::Bars => "clustered",
        Grouping::Apart => "standard",
        Grouping::Stacked => "stacked",
        Grouping::Shares => "percentStacked",
    };
    let [along, values] = AXES[usize::from(plot.second)];
    let ids = format!("<c:axId val=\"{along}\"/><c:axId val=\"{values}\"/>");
    let grouped = format!("<c:grouping val=\"{grouping}\"/><c:varyColors val=\"0\"/>{series}");
    match plot.kind {
        Kind::Bars => {
            let way = if plot.across { "bar" } else { "col" };
            // The bars of a category take seven tenths of its room.
            let (side_by_side, overlap) =
                if plot.grouping == Grouping::Apart { (plot.series.len(), "") } else { (1, "<c:overlap val=\"100\"/>") };
            let gap = (side_by_side as f64 * 30.0 / 0.7).round().min(500.0);
            format!("<c:barChart><c:barDir val=\"{way}\"/>{grouped}<c:gapWidth val=\"{gap}\"/>{overlap}{ids}</c:barChart>")
        }
        Kind::Lines => format!("<c:lineChart>{grouped}<c:marker val=\"1\"/>{ids}</c:lineChart>"),
        Kind::Areas => format!("<c:areaChart>{grouped}{ids}</c:areaChart>"),
        Kind::Points => format!(
            "<c:scatterChart><c:scatterStyle val=\"lineMarker\"/><c:varyColors val=\"0\"/>{series}{ids}</c:scatterChart>"
        ),
        Kind::Pie(hole) if hole > 0.0 => format!(
            "<c:doughnutChart><c:varyColors val=\"1\"/>{series}<c:firstSliceAng val=\"0\"/><c:holeSize val=\"{}\"/>\
             </c:doughnutChart>",
            (hole * 100.0).round().clamp(10.0, 90.0)
        ),
        Kind::Pie(_) => {
            format!("<c:pieChart><c:varyColors val=\"1\"/>{series}<c:firstSliceAng val=\"0\"/></c:pieChart>")
        }
        Kind::Radar(filled) => format!(
            "<c:radarChart><c:radarStyle val=\"{}\"/><c:varyColors val=\"0\"/>{series}{ids}</c:radarChart>",
            if filled { "filled" } else { "marker" }
        ),
    }
}

/// A series, of a rank in the chart.
fn of_series(plot: &Plot, series: &Series, rank: usize) -> String {
    let (across, up) = columns(plot.kind, rank);
    let name = format!(
        "<c:tx><c:strRef><c:f>Sheet1!${up}$1</c:f><c:strCache><c:ptCount val=\"1\"/><c:pt idx=\"0\"><c:v>{}</c:v></c:pt>\
         </c:strCache></c:strRef></c:tx>",
        xml(&series.name)
    );
    let name = if series.name.is_empty() { String::new() } else { name };
    let labels: Vec<Option<String>> = series.labels.iter().cloned().map(Some).collect();
    let categories = format!("<c:cat>{}</c:cat>", cells("str", &across, &labels));
    let values = cells("num", &up, &numbers(&series.values));
    let table = format!("{categories}<c:val>{values}</c:val>");
    let (look, written) = (look(plot.kind, series), written(plot, series));
    let smooth = format!("<c:smooth val=\"{}\"/>", u8::from(series.smooth));
    let body = match plot.kind {
        Kind::Bars => format!("{look}<c:invertIfNegative val=\"0\"/>{written}{table}"),
        Kind::Lines => format!("{look}{written}{table}{smooth}"),
        Kind::Points => {
            let places = cells("num", &across, &numbers(&series.places));
            format!("{look}{written}<c:xVal>{places}</c:xVal><c:yVal>{values}</c:yVal>{smooth}")
        }
        Kind::Areas | Kind::Pie(_) | Kind::Radar(_) => format!("{look}{written}{table}"),
    };
    format!("<c:ser><c:idx val=\"{rank}\"/><c:order val=\"{rank}\"/>{name}{body}</c:ser>")
}

/// How a series looks: its color, its line, its marks, the colors of its slices.
fn look(kind: Kind, series: &Series) -> String {
    let fill = solid(series.color);
    let line = format!("<c:spPr><a:ln w=\"19050\">{fill}</a:ln></c:spPr>");
    match kind {
        Kind::Bars | Kind::Areas => format!("<c:spPr>{fill}</c:spPr>"),
        Kind::Lines | Kind::Points => {
            let line = if series.line { line } else { String::from("<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>") };
            let marker = if series.marks {
                format!("<c:symbol val=\"circle\"/><c:size val=\"5\"/><c:spPr>{fill}<a:ln><a:noFill/></a:ln></c:spPr>")
            } else {
                String::from("<c:symbol val=\"none\"/>")
            };
            format!("{line}<c:marker>{marker}</c:marker>")
        }
        Kind::Radar(true) => {
            let seen = fill.replace("\"/>", "\"><a:alpha val=\"40000\"/></a:srgbClr>");
            format!("<c:spPr>{seen}<a:ln w=\"19050\">{fill}</a:ln></c:spPr>")
        }
        Kind::Radar(false) => format!("{line}<c:marker><c:symbol val=\"none\"/></c:marker>"),
        Kind::Pie(_) => {
            let slice = |(at, color): (usize, &Color)| {
                format!(
                    "<c:dPt><c:idx val=\"{at}\"/><c:bubble3D val=\"0\"/><c:spPr>{}<a:ln w=\"8890\"><a:solidFill><a:srgbClr \
                     val=\"FFFFFF\"/></a:solidFill></a:ln></c:spPr></c:dPt>",
                    solid(*color)
                )
            };
            series.colors.iter().enumerate().map(slice).collect()
        }
    }
}

/// The values written on a series: what all its points have, and the points that have another way, or none.
fn written(plot: &Plot, series: &Series) -> String {
    if series.marks_of_values.is_empty() {
        return String::new();
    }
    let usual = series.marks_of_values.iter().find(|marks| matches!(marks.points, Points::AllBut(_)));
    let mut apart: Vec<(usize, String)> = Vec::new();
    for marks in &series.marks_of_values {
        if let Points::Only(rows) = &marks.points {
            apart.extend(rows.iter().map(|row| (*row, said(plot, marks))));
        }
    }
    if let Some(Marks { points: Points::AllBut(rows), .. }) = usual {
        for row in rows {
            if !apart.iter().any(|(known, _)| known == row) {
                apart.push((*row, String::from("<c:delete val=\"1\"/>")));
            }
        }
    }
    apart.sort_by_key(|(row, _)| *row);
    let apart: String =
        apart.into_iter().map(|(row, said)| format!("<c:dLbl><c:idx val=\"{row}\"/>{said}</c:dLbl>")).collect();
    let usual = usual.map_or_else(|| shown(false, false), |marks| said(plot, marks));
    format!("<c:dLbls>{apart}{usual}</c:dLbls>")
}

/// What labels show: the value, or its share of the whole.
fn shown(value: bool, share: bool) -> String {
    let (value, share) = (u8::from(value), u8::from(share));
    format!(
        "<c:showLegendKey val=\"0\"/><c:showVal val=\"{value}\"/><c:showCatName val=\"0\"/><c:showSerName val=\"0\"/>\
         <c:showPercent val=\"{share}\"/><c:showBubbleSize val=\"0\"/>"
    )
}

/// What one way of writing values says, in a label or in all of them.
fn said(plot: &Plot, marks: &Marks) -> String {
    let words = match &marks.written {
        Written::Words(words) => format!(
            "<c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx>",
            xml(words)
        ),
        _ => format!("<c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/>", xml(&code(&marks.format, false))),
    };
    // PowerPoint refuses a file whose labels stand where those of the kind of chart cannot.
    let side = match (plot.kind, plot.grouping, &*marks.side) {
        (Kind::Bars, Grouping::Apart, side @ ("outEnd" | "ctr" | "inEnd" | "inBase"))
        | (Kind::Bars, _, side @ ("ctr" | "inEnd" | "inBase"))
        | (Kind::Lines | Kind::Points, _, side @ ("t" | "b" | "l" | "r" | "ctr")) => {
            format!("<c:dLblPos val=\"{side}\"/>")
        }
        _ => String::new(),
    };
    format!("{words}{side}{}", shown(marks.written != Written::Shares, marks.written == Written::Shares))
}

/// A way of writing numbers as a format of Office. The marks of an axis (`axis`) are said with two digits at most,
/// as cetz places them; Office places its own where they need none.
fn code(format: &Format, axis: bool) -> String {
    let digits = match format.digits {
        Some((0, most)) if axis || most == 0 => Some((0, 0)),
        digits => digits,
    };
    let plain = !format.percent && !format.thousands && format.thousandths == 0;
    let quoted = |words: &str| if words.is_empty() { String::new() } else { format!("\"{words}\"") };
    let (before, after) = (quoted(&format.before.replace('"', "")), quoted(&format.after.replace('"', "")));
    let after = if format.percent { format!("%{after}") } else { after };
    let (fewest, most) = match digits {
        None if plain => return format!("{before}General{after}"),
        None => (0, 0),
        Some(digits) => digits,
    };
    let mut code = String::from(if format.thousands { "#,##0" } else { "0" });
    if most > 0 {
        code.push('.');
        (0..most).for_each(|at| code.push(if at < fewest { '0' } else { '#' }));
    }
    (0..format.thousandths).for_each(|_| code.push(','));
    format!("{before}{code}{after}")
}

/// The axes of a chart, with those of its second axis of values.
fn axes(chart: &Chart) -> String {
    let Some(first) = chart.plots.first() else { return String::new() };
    if matches!(first.kind, Kind::Pie(_)) {
        return String::new();
    }
    let points = first.kind == Kind::Points;
    let (under, beside) = if first.across { ("l", "b") } else { ("b", "l") };
    let mut out = String::new();
    for (second, values) in [(false, Some(&chart.values)), (true, chart.second.as_ref())] {
        let Some(mut values) = values.cloned() else { continue };
        if chart.plots.iter().any(|plot| plot.second == second && plot.grouping == Grouping::Shares) {
            values.format = Format { percent: true, digits: Some((0, 0)), ..Format::default() };
        }
        let [along, up] = AXES[usize::from(second)];
        let own = |id, side, across, deleted, crosses| Drawn { id, side, across, deleted, crosses, words: chart.words };
        // The axes of a chart of points stand at its edges; bars start where the axes meet, at 0.
        let meets = if points { "min" } else { "autoZero" };
        let one = own(along, under, up, second, meets);
        // The categories of the second axis are those of the first, not said again.
        let title = if second { String::new() } else { chart.along.title.clone() };
        let axis = Axis { title, ..chart.along.clone() };
        out.push_str(&if points { one.numbers(&axis, "midCat") } else { one.categories(&axis) });
        let side = match (second, first.across) {
            (false, _) => beside,
            (true, true) => "t",
            (true, false) => "r",
        };
        // An area starts at the edge of the plot; bars and lines stand in the room of their categories.
        let between = if points { "midCat" } else { "between" };
        out.push_str(&own(up, side, along, false, if second { "max" } else { meets }).numbers(&values, between));
    }
    out
}

/// Where an axis is, and what it crosses.
struct Drawn {
    /// Its id.
    id: u32,
    /// The side of the plot it is on, by its letter.
    side: &'static str,
    /// The id of the axis it crosses.
    across: u32,
    /// Whether it is there without being drawn.
    deleted: bool,
    /// Where it crosses the other.
    crosses: &'static str,
    /// The size of the words of the chart.
    words: f64,
}

impl Drawn {
    /// What an axis starts with, of numbers or of categories, up to its title.
    fn start(&self, axis: &Axis) -> String {
        let limit = |name: &str, limit: Option<f64>| {
            limit.map(|limit| format!("<c:{name} val=\"{}\"/>", number(Some(limit)))).unwrap_or_default()
        };
        let way = if axis.reversed { "maxMin" } else { "minMax" };
        let grid =
            "<c:majorGridlines><c:spPr><a:ln w=\"5080\"><a:solidFill><a:srgbClr val=\"C0C0C0\"/></a:solidFill></a:ln>\
             </c:spPr></c:majorGridlines>";
        format!(
            "<c:axId val=\"{}\"/><c:scaling>{}<c:orientation val=\"{way}\"/>{}{}</c:scaling><c:delete val=\"{}\"/><c:axPos \
             val=\"{}\"/>{}{}",
            self.id,
            if axis.logarithmic { "<c:logBase val=\"10\"/>" } else { "" },
            limit("max", axis.maximum),
            limit("min", axis.minimum),
            u8::from(self.deleted),
            self.side,
            if axis.grid { grid } else { "" },
            titled(&axis.title, self.words, false),
        )
    }

    /// How an axis looks, and what it crosses.
    fn end(&self, labels: &str) -> String {
        format!(
            "<c:majorTickMark val=\"out\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"{labels}\"/><c:spPr><a:ln \
             w=\"6350\"><a:solidFill><a:srgbClr val=\"AAAAAA\"/></a:solidFill></a:ln></c:spPr><c:crossAx val=\"{}\"/>\
             <c:crosses val=\"{}\"/>",
            self.across, self.crosses
        )
    }

    /// An axis of numbers; `between` says whether the other crosses it between two categories.
    fn numbers(&self, axis: &Axis, between: &str) -> String {
        format!(
            "<c:valAx>{}<c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/>{}<c:crossBetween val=\"{between}\"/>{}</c:valAx>",
            self.start(axis),
            xml(&code(&axis.format, true)),
            self.end("nextTo"),
            axis.step.map(|step| format!("<c:majorUnit val=\"{}\"/>", number(Some(step)))).unwrap_or_default(),
        )
    }

    /// An axis of categories, whose names stand at the edge of the plot even under values below 0.
    fn categories(&self, axis: &Axis) -> String {
        format!(
            "<c:catAx>{}<c:numFmt formatCode=\"General\" sourceLinked=\"0\"/>{}<c:auto val=\"1\"/><c:lblAlgn \
             val=\"ctr\"/><c:lblOffset val=\"100\"/><c:noMultiLvlLbl val=\"0\"/></c:catAx>",
            self.start(axis),
            self.end("low")
        )
    }
}

/// The workbook of a chart: one sheet, with the cells its part names.
pub(super) fn workbook(chart: &Chart) -> Result<Vec<u8>, ConvertError> {
    let mut table: Vec<Vec<Option<Cell>>> = Vec::new();
    let mut put = |row: usize, column: usize, cell: Cell| {
        if table.len() <= row {
            table.resize_with(row + 1, Vec::new);
        }
        if table[row].len() <= column {
            table[row].resize_with(column + 1, || None);
        }
        table[row][column] = Some(cell);
    };
    let series = chart.plots.iter().flat_map(|plot| plot.series.iter().map(|series| (plot.kind, series)));
    for (rank, (kind, series)) in series.enumerate() {
        let up = if kind == Kind::Points { 2 * rank + 1 } else { rank + 1 };
        put(0, up, Cell::Words(series.name.clone()));
        for (row, value) in series.values.iter().enumerate() {
            value.iter().for_each(|value| put(row + 1, up, Cell::Number(*value)));
        }
        for (row, place) in series.places.iter().enumerate() {
            place.iter().for_each(|place| put(row + 1, up - 1, Cell::Number(*place)));
        }
        for (row, label) in series.labels.iter().enumerate().filter(|_| kind != Kind::Points) {
            put(row + 1, 0, Cell::Words(label.clone()));
        }
    }
    let mut rows = String::new();
    for (row, cells) in table.into_iter().enumerate() {
        let _ = write!(rows, "<row r=\"{}\">", row + 1);
        for (at, cell) in cells.into_iter().enumerate() {
            let place = format!("{}{}", column(at), row + 1);
            let _ = match cell {
                Some(Cell::Number(value)) => write!(rows, "<c r=\"{place}\"><v>{}</v></c>", number(Some(value))),
                Some(Cell::Words(words)) if !words.is_empty() => {
                    write!(
                        rows,
                        "<c r=\"{place}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                        xml(&words)
                    )
                }
                _ => Ok(()),
            };
        }
        rows.push_str("</row>");
    }
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let sheet = format!("{HEAD}<worksheet xmlns=\"{MAIN}\"><sheetData>{rows}</sheetData></worksheet>");
    let book = format!(
        "{HEAD}<workbook xmlns=\"{MAIN}\" xmlns:r=\"{TYPES}\"><sheets><sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/>\
         </sheets></workbook>"
    );
    let parts = [
        ("[Content_Types].xml", CONTENT_TYPES.to_string()),
        ("_rels/.rels", related("officeDocument", "xl/workbook.xml")),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", related("worksheet", "worksheets/sheet1.xml")),
        ("xl/worksheets/sheet1.xml", sheet),
    ];
    let parts: Vec<(String, Vec<u8>)> =
        parts.into_iter().map(|(name, text)| (name.to_string(), text.into_bytes())).collect();
    crate::docx::package::zip(&parts)
}

/// What a cell of the workbook holds.
enum Cell {
    /// A number.
    Number(f64),
    /// Words.
    Words(String),
}

/// The first line of a part.
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// What the types of relationships start with.
const TYPES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The types of the parts of the workbook.
const CONTENT_TYPES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types \
     xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" \
     ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" \
     ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" \
     ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override \
     PartName=\"/xl/worksheets/sheet1.xml\" \
     ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/></Types>";

/// The relationships of a part that names one other.
fn related(kind: &str, target: &str) -> String {
    format!(
        "{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship \
         Id=\"rId1\" Type=\"{TYPES}/{kind}\" Target=\"{target}\"/></Relationships>"
    )
}
