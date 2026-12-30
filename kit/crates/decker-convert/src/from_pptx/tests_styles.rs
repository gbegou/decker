//! What PowerPoint does not say in a slide but in a style: the colors of a table, the color of the
//! words in a shape. And the letters that show signs.

use decker_doc::{Align, Asked, Table};
use decker_slides::{
    Container, Element, ElementAttrs, ElementKind, Layout, Placeholder, Presentation, Preset, Rect, Shape, Size,
    SlideAttrs, SlidesPdf, Stroke, TableBox, TextBody, TextBox, Theme, VerticalAlign,
};
use decker_text::{Color, InlineKind, Paint, Role, Text, Tone};

use super::xml::{A, P, R};
use super::{read, Imported, Reader, Sheet};
use crate::from_docx::package::Package;
use crate::pptx::tests::{color, parts, PICTURE};
use crate::pptx::write;

/// Where the test puts the elements PowerPoint would write.
const MARK: &str = "MARK";

/// The accent of the theme of the test.
const ACCENT: Color = Color { red: 0x44, green: 0x72, blue: 0xC4 };

/// A file with one slide and `elements` on it, as PowerPoint writes them, and its table styles. The slide has
/// the background given.
fn file(elements: &str, styles: &str, background: Option<Paint>) -> Imported {
    changed(elements, styles, background, |_, _| {})
}

/// As [`file`], `change` changing the text of each part, whose name it gets.
fn changed(elements: &str, styles: &str, background: Option<Paint>, change: impl Fn(&str, &mut String)) -> Imported {
    let mut theme = Theme::standard("Sea", Size::default());
    theme.style.accent = Some(ACCENT);
    theme.style.color = Some(color(0, 0, 0));
    theme.background = Some(color(255, 255, 255).into());
    let mut presentation = Presentation::new();
    let layout = Layout::preset_of("Content", Preset::Content, &theme, Size::default());
    presentation.push_theme(theme);
    presentation.push_layout(layout);
    let attrs = SlideAttrs { layout: Some("Content".into()), background, ..SlideAttrs::default() };
    let slide = Container::Slide(presentation.push_slide(attrs));
    let mark = TextBox { body: TextBody::plain(&[MARK]), ..TextBox::default() };
    presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Text(mark));
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    let mut parts: Vec<(String, Vec<u8>)> = parts(&written.bytes).into_iter().collect();
    for (name, bytes) in &mut parts {
        if name.ends_with(".xml") {
            let mut text = String::from_utf8_lossy(bytes).into_owned();
            change(name, &mut text);
            *bytes = text.into_bytes();
        }
        if name == "ppt/slides/slide1.xml" {
            let text = String::from_utf8_lossy(bytes).into_owned();
            let at = text.find(MARK).expect("the mark");
            let start = text[..at].rfind("<p:sp>").expect("its shape");
            let end = at + text[at..].find("</p:sp>").expect("its end") + "</p:sp>".len();
            *bytes = format!("{}{elements}{}", &text[..start], &text[end..]).into_bytes();
        } else if name == "ppt/tableStyles.xml" && !styles.is_empty() {
            let list = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"";
            *bytes = format!("<a:tblStyleLst {list} def=\"\">{styles}</a:tblStyleLst>").into_bytes();
        }
    }
    read(&crate::docx::package::zip(&parts).expect("zipped")).expect("read")
}

/// A table of three rows and two columns with these properties; `cell` is what the last cell says of itself.
fn table(properties: &str, cell: &str) -> String {
    let one = |own: &str| {
        format!("<a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:t>x</a:t></a:r></a:p></a:txBody><a:tcPr>{own}</a:tcPr></a:tc>")
    };
    let row = |own: &str| format!("<a:tr h=\"100\">{}{}</a:tr>", one(""), one(own));
    format!(
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"5\" name=\"T\"/></p:nvGraphicFramePr><a:graphic><a:graphicData \
         uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl>{properties}<a:tblGrid><a:gridCol w=\"9\"/>\
         <a:gridCol w=\"9\"/></a:tblGrid>{}{}{}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>",
        row(""),
        row(""),
        row(cell)
    )
}

/// The table of a file.
fn read_table(imported: &Imported) -> &TableBox {
    let elements = &imported.presentation.slides()[0].elements;
    let tables = elements.iter().find_map(|element| match &element.kind {
        ElementKind::Table(table) => Some(table),
        _ => None,
    });
    tables.expect("a table")
}

/// The color of the text and whether it is bold, of a cell.
fn look(table: &Table, row: usize, column: usize) -> (Option<Paint>, bool) {
    let InlineKind::Run(run) = &table.rows[row][column].inlines()[0].kind else { panic!("a run") };
    (run.style.color, run.style.bold)
}

/// The accent made this much lighter.
fn paler(light: i8) -> Option<Paint> {
    Some(Paint::Toned(Tone { role: Role::Accent, light }))
}

/// "Medium Style 2 - Accent 1", with its header and its rows of two colors.
const MEDIUM: &str = "<a:tblPr firstRow=\"1\" bandRow=\"1\"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}\
     </a:tableStyleId></a:tblPr>";

#[test]
fn a_new_table_of_powerpoint_has_its_colors() {
    let imported = file(&table(MEDIUM, "<a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill>"), "", None);
    let found = read_table(&imported);
    assert_eq!(found.table.header_rows, 1);
    // decker draws the header in the accent by itself, bold and white.
    assert_eq!(found.fill(0, 0), None);
    assert_eq!(look(&found.table, 0, 0), (None, false));
    // The others are the accent, paler: the shades nearest to PowerPoint's (`CFD5EA`, `E9EBF5`).
    assert_eq!(found.fill(1, 0), paler(75));
    assert_eq!(found.fill(2, 0), paler(85));
    assert_eq!(found.fill(2, 1), Some(Paint::Fixed(color(255, 0, 0))), "a color of its own");
    assert_eq!(found.stroke, Some(Stroke::new(Paint::Theme(Role::Background), 1.0)));
    assert_eq!(look(&found.table, 1, 0), (None, false));
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
}

#[test]
fn a_style_the_file_describes_is_followed() {
    let text = |color: &str| format!("<a:tcTxStyle b=\"on\"><a:schemeClr val=\"{color}\"/></a:tcTxStyle>");
    let clear = "<a:schemeClr val=\"tx1\"><a:alpha val=\"20000\"/></a:schemeClr>";
    let styles = format!(
        "<a:tblStyle styleId=\"{{A}}\" styleName=\"Own\"><a:wholeTbl><a:tcTxStyle><a:schemeClr val=\"tx1\"/></a:tcTxStyle>\
         <a:tcStyle><a:tcBdr><a:insideH><a:ln><a:noFill/></a:ln></a:insideH></a:tcBdr><a:fill><a:noFill/></a:fill></a:tcStyle>\
         </a:wholeTbl><a:band1V><a:tcStyle><a:fill><a:solidFill>{clear}</a:solidFill></a:fill></a:tcStyle></a:band1V>\
         <a:firstRow>{}<a:tcStyle><a:fill><a:noFill/></a:fill></a:tcStyle></a:firstRow><a:lastCol>{}</a:lastCol>\
         <a:lastRow><a:tcStyle><a:fillRef idx=\"1\"><a:schemeClr val=\"accent1\"/></a:fillRef></a:tcStyle></a:lastRow>\
         </a:tblStyle>",
        text("accent1"),
        text("tx1")
    );
    let asks = "<a:tblPr firstRow=\"1\" lastRow=\"1\" lastCol=\"1\" bandCol=\"1\"><a:tableStyleId>{A}</a:tableStyleId></a:tblPr>";
    let imported = file(&table(asks, ""), &styles, None);
    let found = read_table(&imported);
    // A header without a color, in words of the accent: decker would draw the accent behind it.
    assert_eq!(found.fill(0, 0), Some(Paint::Theme(Role::Background)));
    assert_eq!(look(&found.table, 0, 0), (Some(Paint::Theme(Role::Accent)), true));
    assert_eq!(found.fill(1, 0), Paint::parse("text/20"));
    assert_eq!(found.fill(1, 1), None, "the last column is not one of the two colors");
    assert_eq!(look(&found.table, 1, 1), (None, true));
    assert_eq!(found.fill(2, 0), Some(Paint::Theme(Role::Accent)));
    assert_eq!(found.stroke, None);
}

#[test]
fn a_table_on_a_dark_slide_keeps_the_dark_words_of_its_style() {
    let night = color(0x11, 0x1c, 0x2e);
    let imported = file(&table(MEDIUM, ""), "", Some(Paint::Fixed(night)));
    let found = read_table(&imported);
    // decker writes in white there; the cells are pale.
    assert_eq!(look(&found.table, 1, 0), (Some(Paint::Fixed(color(0, 0, 0))), false));
}

#[test]
fn what_is_not_known_or_not_wanted_gives_no_color() {
    let unknown = "<a:tblPr bandRow=\"1\"><a:tableStyleId>{0}</a:tableStyleId></a:tblPr>";
    let imported = file(&table(unknown, ""), "", None);
    assert!(read_table(&imported).fills.is_empty());
    assert!(imported.diagnostics.iter().any(|one| one.code == "pptx.table-style"), "{:?}", imported.diagnostics);
    // A cell may refuse the color of its style, and borders.
    let imported = file(&table(MEDIUM, "<a:lnL><a:noFill/></a:lnL><a:noFill/>"), "", None);
    assert_eq!((read_table(&imported).fill(2, 1), read_table(&imported).stroke), (None, None));
}

#[test]
fn a_table_that_was_read_is_written_and_read_the_same() {
    let imported = file(&table(MEDIUM, ""), "", None);
    let written = write(
        &imported.presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    let again = read(&written.bytes).expect("read");
    // The size of the text of the layout is written in the cells.
    let size = read_table(&again).size;
    assert_eq!(*read_table(&again), TableBox { size, ..read_table(&imported).clone() });
}

#[test]
fn a_table_is_as_large_as_most_of_its_text() {
    assert_eq!(read_table(&file(&table(MEDIUM, ""), "", None)).size, Some(18.0), "PowerPoint's");
    let run = |size: u32, words: &str| format!("<a:r><a:rPr sz=\"{size}\"/><a:t>{words}</a:t></a:r>");
    let small = table(MEDIUM, "").replacen("<a:r><a:t>x</a:t></a:r>", &run(400, "."), 1);
    let small = small.replacen("<a:r><a:t>x</a:t></a:r>", &run(1200, "Passenger awards"), 1);
    assert_eq!(read_table(&file(&small, "", None)).size, Some(12.0));
}

/// A rectangle of PowerPoint in the accent, with these runs.
fn rectangle(runs: &str) -> String {
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"5\" name=\"R\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:prstGeom prst=\"rect\"/>\
         </p:spPr><p:style><a:lnRef idx=\"0\"><a:schemeClr val=\"accent1\"/></a:lnRef><a:fillRef idx=\"1\"><a:schemeClr \
         val=\"accent1\"/></a:fillRef><a:fontRef idx=\"minor\"><a:schemeClr val=\"lt1\"/></a:fontRef></p:style><p:txBody>\
         <a:bodyPr/><a:p>{runs}</a:p></p:txBody></p:sp>"
    )
}

/// The text of the shape of a file.
fn words(imported: &Imported) -> Text {
    let elements = &imported.presentation.slides()[0].elements;
    let shape = elements.iter().find_map(|element| match &element.kind {
        ElementKind::Shape(Shape { body, .. }) => Some(body),
        _ => None,
    });
    shape.expect("a shape").paragraphs[0].text.clone()
}

#[test]
fn the_words_in_a_shape_have_the_color_of_its_style() {
    let runs = "<a:r><a:t>Tide</a:t></a:r><a:r><a:rPr><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></a:rPr>\
                <a:t> red</a:t></a:r>";
    let text = words(&file(&rectangle(runs), "", None));
    let colors: Vec<_> = text
        .inlines()
        .iter()
        .filter_map(|inline| match &inline.kind {
            InlineKind::Run(run) => Some(run.style.color),
            _ => None,
        })
        .collect();
    assert_eq!(colors, [Some(Paint::Theme(Role::Background)), Some(Paint::Fixed(color(255, 0, 0)))]);
    // Also in a placeholder, whose own color comes after it.
    let title = rectangle("<a:r><a:t>Tide</a:t></a:r>").replace("<p:nvPr/>", "<p:nvPr><p:ph type=\"title\"/></p:nvPr>");
    let imported = file(&title, "", None);
    let ElementKind::Text(title) = &imported.presentation.slides()[0].elements[0].kind else { panic!("a text") };
    let InlineKind::Run(run) = &title.body.paragraphs[0].text.inlines()[0].kind else { panic!("a run") };
    assert_eq!(run.style.color, Some(Paint::Theme(Role::Background)));
    // White is the color decker gives by itself on a dark slide.
    let dark = words(&file(&rectangle("<a:r><a:t>Tide</a:t></a:r>"), "", Some(Paint::Fixed(color(0, 0, 40)))));
    let InlineKind::Run(run) = &dark.inlines()[0].kind else { panic!("a run") };
    assert_eq!(run.style.color, None);
}

#[test]
fn letters_of_a_font_of_signs_are_the_signs() {
    let run = |font: &str, words: &str| format!("<a:r><a:rPr>{font}</a:rPr><a:t>{words}</a:t></a:r>");
    let runs = [
        run("<a:latin typeface=\"Wingdings\"/>", "à"),
        run("<a:latin typeface=\"Calibri\"/>", " done "),
        run("<a:latin typeface=\"Symbol\"/>", "D"),
        run("<a:sym typeface=\"Wingdings\"/>", " déjà \u{f0fc}"),
    ];
    let imported = file(&rectangle(&runs.concat()), "", None);
    assert_eq!(words(&imported).to_plain(), "→ done Δ déjà ✓");
    // The font of the signs is not one of the paragraph.
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
}

#[test]
fn the_number_of_a_slide_is_counted_in_its_place_and_kept_elsewhere() {
    let field = "<a:fld id=\"{1}\" type=\"slidenum\"><a:t>9</a:t></a:fld>";
    assert_eq!(words(&file(&rectangle(field), "", None)).to_plain(), "9");
    // The place for the number is on the layout, as PowerPoint has it.
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Sea", Size::default());
    let number =
        Placeholder { name: "number".into(), rect: Some(Rect::new(0.0, 0.0, 50.0, 20.0)), ..Placeholder::default() };
    theme.placeholders.push(number);
    let mut layout = Layout::preset_of("Content", Preset::Content, &theme, Size::default());
    layout.placeholders.retain(|own| own.name != "number");
    let own = Placeholder { name: "number".into(), ..Placeholder::default() };
    layout.placeholders.push(own);
    presentation.push_theme(theme);
    presentation.push_layout(layout);
    let slide = SlideAttrs { layout: Some("Content".into()), ..SlideAttrs::default() };
    let slide = Container::Slide(presentation.push_slide(slide));
    let text =
        TextBox { placeholder: Some("number".into()), body: TextBody::plain(&["{{slide}}"]), ..TextBox::default() };
    presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Text(text));
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    let read = read(&written.bytes).expect("read").presentation;
    let ElementKind::Text(text) = &read.slides()[0].elements[0].kind else { panic!("a text") };
    assert_eq!((text.placeholder.as_deref(), text.body.to_plain().as_str()), (Some("number"), "{{slide}}"));
}

/// A reader of a file with one picture, and what it makes of a background.
fn behind(fill: &str) -> (Option<Element>, Option<Paint>, usize) {
    let text = format!(
        "<p:cSld xmlns:p=\"{P}\" xmlns:a=\"{A}\" xmlns:r=\"{R}\"><p:bg><p:bgPr>{fill}</p:bgPr></p:bg></p:cSld>"
    );
    let tree = roxmltree::Document::parse(&text).expect("well formed");
    let rels = "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" \
                Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"../media/a.png\"/>\
                </Relationships>";
    let parts = vec![
        (String::from("ppt/slides/_rels/slide1.xml.rels"), rels.as_bytes().to_vec()),
        (String::from("ppt/media/a.png"), PICTURE.to_vec()),
    ];
    let package = Package::read(&crate::docx::package::zip(&parts).expect("zipped")).expect("a package");
    let mut reader = Reader::new(&package);
    let relationships = package.relationships("ppt/slides/slide1.xml");
    let sheet = Sheet { relationships, ..Sheet::default() };
    let picture = reader.behind_all(&sheet, Some(tree.root_element()));
    let color = reader.background(&sheet, Some(tree.root_element()));
    (picture, color, reader.diagnostics.len())
}

#[test]
fn a_picture_behind_a_slide_is_an_element_behind_the_others() {
    let fill = "<a:blipFill><a:blip r:embed=\"rId1\"><a:alphaModFix amt=\"46000\"/></a:blip><a:stretch><a:fillRect \
                t=\"50000\" r=\"-10000\"/></a:stretch></a:blipFill>";
    let (picture, color, said) = behind(fill);
    let picture = picture.expect("a picture");
    let Size { width, height } = Size::default();
    assert_eq!(picture.attrs.rect, Rect::new(0.0, height / 2.0, width * 1.1, height / 2.0));
    assert!(picture.attrs.steps.is_empty());
    let ElementKind::Picture(shown) = &picture.kind else { panic!("a picture") };
    assert_eq!((shown.picture.source.as_str(), shown.plate), ("media/a.png", Some(false)));
    assert_eq!(shown.opacity, Some(0.46));
    assert_eq!((color, said), (None, 0));
}

#[test]
fn a_gradient_keeps_its_colors_and_its_form_and_says_what_it_lost() {
    let stop = |at: u32, value: &str| format!("<a:gs pos=\"{at}\"><a:srgbClr val=\"{value}\"/></a:gs>");
    let fill = |stops: &[String], more: &str| {
        let (picture, color, said) =
            behind(&format!("<a:gradFill><a:gsLst>{}</a:gsLst>{more}</a:gradFill>", stops.concat()));
        assert_eq!(picture, None);
        (color.map(|color| color.to_string()).unwrap_or_default(), said)
    };
    let is = |text: &str, said: usize| (text.to_string(), said);
    let (red, blue) = (stop(0, "FF0000"), stop(100_000, "0000FF"));
    let down = "<a:lin ang=\"5400000\" scaled=\"0\"/>";
    // The order is that of the places, not that of the file.
    assert_eq!(fill(&[blue.clone(), red.clone()], down), is("#ff0000 to #0000ff at 90", 0));
    let three = [red.clone(), stop(35_000, "00FF00"), blue.clone()];
    assert_eq!(fill(&three, down), is("#ff0000 to #00ff00 35% to #0000ff at 90", 0));
    let clear = String::from("<a:gs pos=\"100000\"><a:srgbClr val=\"0000FF\"><a:alpha val=\"0\"/></a:srgbClr></a:gs>");
    assert_eq!(fill(&[red.clone(), clear.clone()], down), is("#ff0000 to #0000ff/0 at 90", 0));
    assert_eq!(fill(&[clear.clone(), clear], down), is("", 0), "nothing is seen");
    // Around a point, which is said from the four sides.
    let around = |form: &str, sides: &str| format!("<a:path path=\"{form}\"><a:fillToRect {sides}/></a:path>");
    let ends = [red.clone(), blue.clone()];
    let above = around("circle", "l=\"50000\" t=\"-80000\" r=\"50000\" b=\"180000\"");
    assert_eq!(fill(&ends, &above), is("#ff0000 to #0000ff around 50 -80", 0));
    let corner = around("rect", "l=\"100000\" t=\"100000\"");
    assert_eq!(fill(&ends, &corner), is("#ff0000 to #0000ff around 100 100", 1), "a rectangle is made a circle");
    // Of seven, the one its neighbors would give anyway goes.
    let seven = [
        (0, "000000"),
        (10, "FF0000"),
        (20, "000000"),
        (40, "404040"),
        (60, "808080"),
        (80, "000000"),
        (100, "FFFFFF"),
    ];
    let seven = seven.map(|(at, value)| stop(at * 1000, value));
    let six = "#000000 to #ff0000 10% to #000000 20% to #808080 to #000000 to #ffffff at 90";
    assert_eq!(fill(&seven, down), is(six, 1));
    assert_eq!(fill(std::slice::from_ref(&red), down), is("#ff0000", 0));
    assert_eq!(fill(&[red.clone(), red], down), is("#ff0000", 0));
    let plain = Some(Paint::Fixed(color(255, 0, 0)));
    assert_eq!(behind("<a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill>"), (None, plain, 0));
}

/// The shape of a file.
fn shape(imported: &Imported) -> &Shape {
    let elements = &imported.presentation.slides()[0].elements;
    let shapes = elements.iter().find_map(|element| match &element.kind {
        ElementKind::Shape(shape) => Some(shape),
        _ => None,
    });
    shapes.expect("a shape")
}

#[test]
fn what_is_seen_through_stays_so_and_what_is_not_seen_is_none() {
    let of = |alpha: u32| {
        let clear = |name: &str| format!("<a:schemeClr val=\"{name}\"><a:alpha val=\"{alpha}\"/></a:schemeClr>");
        let fill = format!("<a:solidFill>{}</a:solidFill>", clear("accent1"));
        let runs = format!("<a:r><a:rPr><a:solidFill>{}</a:solidFill></a:rPr><a:t>x</a:t></a:r>", clear("tx1"));
        let shape = rectangle(&runs).replace("</p:spPr>", &format!("{fill}<a:ln w=\"12700\">{fill}</a:ln></p:spPr>"));
        file(&shape, "", None)
    };
    let look = |imported: &Imported| {
        let shape = shape(imported);
        let InlineKind::Run(run) = &shape.body.paragraphs[0].text.inlines()[0].kind else { panic!("a run") };
        [shape.fill, shape.stroke.map(|line| line.color), run.style.color].map(|paint| paint.map(|own| own.to_string()))
    };
    let clear = of(40_000);
    let said = [Some("accent/40".into()), Some("accent/40".into()), Some("text/40".into())];
    assert_eq!(look(&clear), said);
    // The same once written and read again.
    let again = write(
        &clear.presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    assert_eq!(look(&read(&again.bytes).expect("read")), said);
    assert_eq!(look(&of(0))[0], None, "it would hide what is under it");
}

#[test]
fn a_shape_has_the_fill_and_the_line_of_the_style_of_its_theme() {
    let gradient = "<a:gradFill><a:gsLst><a:gs pos=\"0\"><a:schemeClr val=\"phClr\"/></a:gs><a:gs pos=\"100000\">\
                    <a:schemeClr val=\"phClr\"><a:lumMod val=\"75000\"/></a:schemeClr></a:gs></a:gsLst>\
                    <a:lin ang=\"5400000\"/></a:gradFill>";
    let theme = |name: &str, text: &mut String| {
        if name.starts_with("ppt/theme/theme") {
            let fills = format!("<a:fillStyleLst>{gradient}");
            *text = text.replace("<a:fillStyleLst>", &fills).replace("<a:ln w=\"6350\">", "<a:ln w=\"25400\">");
        }
    };
    let styled = rectangle("").replace("lnRef idx=\"0\"", "lnRef idx=\"1\"");
    let imported = changed(&styled, "", None, theme);
    let shape = shape(&imported);
    assert_eq!(shape.fill, Paint::parse("accent to accent-25 at 90"));
    assert_eq!(shape.stroke, Some(Stroke::new(Paint::Theme(Role::Accent), 2.0)));
}

#[test]
fn a_layout_that_changes_the_names_of_the_colors_gives_its_slides_the_others() {
    let names = "<a:overrideClrMapping bg1=\"dk1\" tx1=\"lt1\" bg2=\"dk2\" tx2=\"lt2\" accent1=\"accent1\"/>";
    let dark = |name: &str, text: &mut String| {
        if name.starts_with("ppt/slideLayouts/") {
            let behind =
                "<p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill></p:bgPr></p:bg><p:spTree>";
            *text = text.replace("<a:masterClrMapping/>", names).replacen("<p:spTree>", behind, 1);
        }
    };
    let runs = "<a:r><a:t>Tide</a:t></a:r><a:r><a:rPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill></a:rPr>\
                <a:t>Moon</a:t></a:r>";
    let shape = rectangle(runs).replace("<a:schemeClr val=\"lt1\"/>", "<a:schemeClr val=\"tx1\"/>");
    let presentation = changed(&shape, "", None, dark).presentation;
    let layout = presentation.layout_named("Content").expect("the layout");
    let (white, black) = (color(255, 255, 255), color(0, 0, 0));
    let look = presentation.look_on(layout.clone(), None);
    assert_eq!((look.behind, look.colors.text), (black, white));
    let title = layout.placeholder("title").and_then(|title| title.style.color).expect("a color");
    assert_eq!(look.colors.color(title), white);
    // A text that says no color is white by itself, and the color of the background is black there.
    let ElementKind::Shape(shape) = &presentation.slides()[0].elements[0].kind else { panic!("a shape") };
    let found = shape.body.paragraphs[0].text.inlines().iter().map(|inline| match &inline.kind {
        InlineKind::Run(run) => run.style.color.map(|paint| look.colors.color(paint)),
        _ => None,
    });
    assert_eq!(found.collect::<Vec<_>>(), [None, Some(black)]);
}

#[test]
fn a_shape_without_an_alignment_has_that_of_the_file() {
    let runs = "<a:r><a:t>Tide</a:t></a:r>";
    let align = |imported: &Imported| {
        let elements = &imported.presentation.slides()[0].elements;
        let ElementKind::Shape(shape) = &elements[0].kind else { panic!("a shape") };
        (shape.body.paragraphs[0].align, shape.body.align)
    };
    assert_eq!(align(&file(&rectangle(runs), "", None)), (Some(Align::Left), Some(VerticalAlign::Top)));
    let centered = |name: &str, text: &mut String| {
        if name == "ppt/presentation.xml" {
            let at = text.find("<p:defaultTextStyle>").expect("its default") + "<p:defaultTextStyle>".len();
            let level = at + text[at..].find("<a:lvl1pPr").expect("its first level");
            let end = level + text[level..].find('>').expect("its end");
            text.replace_range(level..end, "<a:lvl1pPr algn=\"ctr\"");
        }
    };
    let found = changed(&rectangle(runs), "", None, centered);
    assert_eq!(align(&found), (Some(Align::Center), Some(VerticalAlign::Top)));
}

#[test]
fn the_direction_of_a_paragraph_is_that_of_the_file_when_it_says_none() {
    let runs = "<a:r><a:t>Navier معادلات</a:t></a:r>";
    let rtl = |imported: &Imported| {
        let ElementKind::Shape(shape) = &imported.presentation.slides()[0].elements[0].kind else { panic!("a shape") };
        shape.body.paragraphs[0].rtl
    };
    assert_eq!(rtl(&file(&rectangle(runs), "", None)), None, "the file is silent");
    let arabic = |name: &str, text: &mut String| {
        if name == "ppt/presentation.xml" {
            *text = text.replace("<a:lvl1pPr", "<a:lvl1pPr algn=\"r\" rtl=\"1\"");
        }
    };
    assert_eq!(rtl(&changed(&rectangle(runs), "", None, arabic)), Some(true));
    let own = rectangle(runs).replace("<a:p>", "<a:p><a:pPr rtl=\"0\"/>");
    assert_eq!(rtl(&changed(&own, "", None, arabic)), None, "its first letter says the same");
}

#[test]
fn a_shape_of_several_paths_is_a_group_of_them() {
    let shape = rectangle("<a:r><a:t>Inside</a:t></a:r>");
    assert!(shape.contains("<a:prstGeom"), "{shape}");
    let start = shape.find("<a:prstGeom").expect("a geometry");
    let end = shape
        .find("</a:prstGeom>")
        .map_or_else(|| start + shape[start..].find("/>").expect("an end") + 2, |end| end + "</a:prstGeom>".len());
    let with = |own: &str| format!("{}{own}{}", &shape[..start], &shape[end..]);
    // A ring: its hole is a second path, and it is outlined on both.
    let ring = with(
        "<a:custGeom><a:pathLst><a:path w=\"100\" h=\"100\"><a:moveTo><a:pt x=\"0\" y=\"50\"/></a:moveTo>\
         <a:arcTo wR=\"50\" hR=\"50\" stAng=\"10800000\" swAng=\"21600000\"/><a:close/>\
         <a:moveTo><a:pt x=\"25\" y=\"50\"/></a:moveTo>\
         <a:arcTo wR=\"25\" hR=\"25\" stAng=\"10800000\" swAng=\"-21600000\"/><a:close/></a:path></a:pathLst></a:custGeom>",
    );
    let imported = file(&ring.replace("</a:custGeom>", "</a:custGeom><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill><a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"0000FF\"/></a:solidFill></a:ln>"), "", None);
    let ElementKind::Group(group) = &imported.presentation.slides()[0].elements[0].kind else {
        panic!("{:?}", imported.presentation.slides()[0].elements[0].kind)
    };
    let shapes: Vec<_> = group
        .elements
        .iter()
        .map(|element| match &element.kind {
            ElementKind::Shape(shape) => (shape.fill.is_some(), shape.stroke.is_some(), shape.body.to_plain()),
            other => panic!("{other:?}"),
        })
        .collect();
    let words = |words: &str| words.to_string();
    assert_eq!(shapes, [(true, false, words("")), (false, true, words("")), (false, true, words("Inside"))]);
    assert_eq!(imported.diagnostics, [], "nothing is lost");
}
