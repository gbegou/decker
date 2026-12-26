//! What PowerPoint does not say in a slide but in a style: the colors of a table, the color of the
//! words in a shape. And the letters that show signs.

use decker_doc::Table;
use decker_slides::{
    Container, Element, ElementAttrs, ElementKind, Layout, Placeholder, Presentation, Preset, Rect, Shape, Size,
    SlideAttrs, Stroke, TableBox, TextBody, TextBox, Theme,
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
    let written = write(&presentation, None, std::path::Path::new(".")).expect("written");
    let mut parts: Vec<(String, Vec<u8>)> = parts(&written.bytes).into_iter().collect();
    for (name, bytes) in &mut parts {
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
    assert_eq!(found.stroke, Some(Stroke { color: Paint::Theme(Role::Background), width: 1.0 }));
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
    // Black seen through at 20 % on white is a gray.
    assert_eq!(found.fill(1, 0), Some(Paint::Toned(Tone { role: Role::Text, light: 80 })));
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
    let written = write(&imported.presentation, None, std::path::Path::new(".")).expect("written");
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
    let written = write(&presentation, None, std::path::Path::new(".")).expect("written");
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
    assert_eq!(picture.attrs.steps[0].changes.opacity, Some(0.46));
    let ElementKind::Picture(shown) = &picture.kind else { panic!("a picture") };
    assert_eq!((shown.picture.source.as_str(), shown.plate), ("media/a.png", Some(false)));
    assert_eq!((color, said), (None, 0));
}

#[test]
fn a_gradient_behind_a_slide_keeps_two_colors_and_says_what_it_lost() {
    let stop = |at: u32, value: &str| format!("<a:gs pos=\"{at}\"><a:srgbClr val=\"{value}\"/></a:gs>");
    let fill = |stops: &[String], more: &str| {
        behind(&format!("<a:gradFill><a:gsLst>{}</a:gsLst>{more}</a:gradFill>", stops.concat()))
    };
    let (red, blue) = (stop(0, "FF0000"), stop(100_000, "0000FF"));
    let down = "<a:lin ang=\"5400000\" scaled=\"0\"/>";
    let both = Paint::parse("#ff0000 to #0000ff at 90");
    // The order is that of the places, not that of the file.
    assert_eq!(fill(&[blue.clone(), red.clone()], down), (None, both, 0));
    assert_eq!(fill(&[red.clone(), stop(50_000, "00FF00"), blue.clone()], down), (None, both, 1));
    let first = Some(Paint::Fixed(color(255, 0, 0)));
    assert_eq!(fill(&[red.clone(), blue], "<a:path path=\"circle\"/>"), (None, first, 1));
    assert_eq!(fill(std::slice::from_ref(&red), down), (None, first, 0));
    assert_eq!(behind("<a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill>"), (None, first, 0));
}

#[test]
fn a_color_seen_through_is_mixed_with_the_slide_or_is_none() {
    let of = |alpha: u32| {
        let shape = format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"5\" name=\"Veil\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm>\
             <a:off x=\"0\" y=\"0\"/><a:ext cx=\"900000\" cy=\"900000\"/></a:xfrm><a:prstGeom prst=\"rect\"/><a:solidFill>\
             <a:srgbClr val=\"FF0000\"><a:alpha val=\"{alpha}\"/></a:srgbClr></a:solidFill></p:spPr></p:sp>"
        );
        let blue = Some(color(0, 0, 255).into());
        match &file(&shape, "", blue).presentation.slides()[0].elements[0].kind {
            ElementKind::Shape(shape) => shape.fill,
            _ => panic!("a shape"),
        }
    };
    assert_eq!(of(100_000), Some(color(255, 0, 0).into()));
    assert_eq!(of(40_000), Some(color(102, 0, 153).into()));
    assert_eq!(of(0), None, "it would hide what is under it");
}
