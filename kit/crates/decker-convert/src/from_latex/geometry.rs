//! The margins a preamble sets itself: the package `geometry` (its options, and the
//! command `\geometry{…}`), the package `fullpage`, and LaTeX's own lengths changed
//! with `\setlength` (`\textwidth`, `\oddsidemargin`…).
//!
//! They change the page `article` would have (see `page.rs`), in the order of the
//! source: the packages first, as LaTeX loads them, then the commands of the preamble.
//! All lengths here are in layout points (1/72 of an inch).

use decker_layout::{Length, Margins};

use super::preamble::Preamble;

use super::page::{paper, ClassPage, INCH, MM, PT};

/// What `geometry` was told: each length is `None` when it was not given, and is then
/// worked out from the others as the package does.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Geometry {
    /// The margin at the left (`left`, `lmargin`, `inner`).
    left: Option<f64>,
    /// The margin at the right.
    right: Option<f64>,
    /// The margin at the top.
    top: Option<f64>,
    /// The margin at the bottom.
    bottom: Option<f64>,
    /// The width of the text (`textwidth`, `width`).
    width: Option<f64>,
    /// The height of the text.
    height: Option<f64>,
    /// The width of the text as a share of the paper's (`hscale`, `scale`).
    hscale: Option<f64>,
    /// The height of the text as a share of the paper's.
    vscale: Option<f64>,
    /// How the room left across is shared between the left and the right margins
    /// (`hratio=1:1`).
    hratio: Option<(f64, f64)>,
    /// How the room left down the page is shared between the top and the bottom
    /// (`vratio`, 2:3 when nothing is said).
    vratio: Option<(f64, f64)>,
}
/// LaTeX's own lengths that place the text on the page, as `article` set them and the
/// preamble changed them with `\setlength`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lengths {
    /// `\textwidth`.
    text_width: f64,
    /// `\textheight`.
    text_height: f64,
    /// `\oddsidemargin`: the left margin less one inch.
    odd_side: f64,
    /// `\topmargin`: the space above the head less one inch.
    top_margin: f64,
    /// `\headheight`: the height of the running head.
    head_height: f64,
    /// `\headsep`: from the running head to the text.
    head_sep: f64,
    /// `\hoffset`.
    hoffset: f64,
    /// `\voffset`.
    voffset: f64,
}

impl Lengths {
    /// The lengths behind margins worked out for a sheet, with `article`'s head.
    fn of(margins: Margins, sheet: (f64, f64)) -> Lengths {
        let (head_height, head_sep) = (12.0 * PT, 25.0 * PT);
        Lengths {
            text_width: sheet.0 - margins.left.points() - margins.right.points(),
            text_height: sheet.1 - margins.top.points() - margins.bottom.points(),
            odd_side: margins.left.points() - INCH,
            top_margin: margins.top.points() - INCH - head_height - head_sep,
            head_height,
            head_sep,
            hoffset: 0.0,
            voffset: 0.0,
        }
    }

    /// The margins these lengths leave on a sheet.
    fn margins(&self, sheet: (f64, f64)) -> Margins {
        let left = INCH + self.hoffset + self.odd_side;
        let top = INCH + self.voffset + self.top_margin + self.head_height + self.head_sep;
        Margins {
            top: Length::points_of(top),
            bottom: Length::points_of(sheet.1 - top - self.text_height),
            left: Length::points_of(left),
            right: Length::points_of(sheet.0 - left - self.text_width),
        }
    }
}

/// What the preamble does to the page of a class: the margins, the sheet (which
/// `geometry` may change), and the columns and paragraphs when it sets them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sheet {
    /// The class's page, with the paper and the columns the preamble chose.
    pub(super) page: ClassPage,
    /// The margins.
    pub(super) margins: Margins,
    /// The gap between columns (`\columnsep`), when the preamble sets it.
    pub(super) gutter: Option<f64>,
    /// How far paragraphs are pushed in (`\parindent`), when the preamble sets it.
    pub(super) indent: Option<f64>,
    /// The space added between paragraphs (`\parskip`), when the preamble sets it.
    pub(super) parskip: Option<f64>,
}

/// The margins of a class's page as its preamble sets them. `geometry` is applied last,
/// as LaTeX does at `\begin{document}`, with all it was told in the options of the
/// package and in `\geometry{…}` together.
pub(super) fn sheet(preamble: &Preamble, page: ClassPage) -> Sheet {
    let mut sheet = Sheet { page, margins: page.margins(), gutter: None, indent: None, parskip: None };
    // `None` until `geometry` is loaded.
    let mut geometry: Option<Geometry> = None;
    for package in &preamble.packages {
        match package.name.as_str() {
            // `fullpage` leaves an inch all around.
            "fullpage" => sheet.margins = Margins::all(Length::points_of(INCH)),
            "geometry" => {
                // `get_or_insert_with` gives what is in the `Option`, putting a new
                // value in it first when it is empty.
                let told = geometry.get_or_insert_with(Geometry::default);
                read_geometry(told, &mut sheet, &package.options.join(","));
            }
            _ => {}
        }
    }
    let mut lengths = Lengths::of(sheet.margins, sheet.page.sheet());
    let mut changed = false;
    for said in &preamble.said {
        match said.name.as_str() {
            "geometry" => read_geometry(geometry.get_or_insert_with(Geometry::default), &mut sheet, said.argument(0)),
            // `\newgeometry` forgets what `geometry` was told, but the paper.
            "newgeometry" => read_geometry(geometry.insert(Geometry::default()), &mut sheet, said.argument(0)),
            "twocolumn" => sheet.page.two_columns = true,
            "onecolumn" => sheet.page.two_columns = false,
            "setlength" | "addtolength" => {
                let add = said.name == "addtolength";
                changed |= set_length(&mut lengths, &mut sheet, said.argument(0).trim(), said.argument(1), add);
            }
            _ => {}
        }
    }
    if changed {
        sheet.margins = lengths.margins(sheet.page.sheet());
    }
    if let Some(geometry) = geometry {
        sheet.margins = geometry.margins(sheet.page.sheet());
    }
    sheet
}

/// Changes one of LaTeX's lengths (`\setlength{\textwidth}{6.5in}`), or adds to it
/// (`\addtolength`). Says whether it was one of those that place the text.
fn set_length(lengths: &mut Lengths, sheet: &mut Sheet, name: &str, value: &str, add: bool) -> bool {
    let Some(value) = length(value, sheet.page.sheet()) else { return false };
    // What the length was, for `\addtolength`.
    let set = |target: &mut f64| *target = if add { *target + value } else { value };
    match name.trim_start_matches('\\') {
        "textwidth" => set(&mut lengths.text_width),
        "textheight" => set(&mut lengths.text_height),
        // The left margin of a page printed on one side, and the inner one of a
        // two-sided document, is `\oddsidemargin`; `\evensidemargin` is that of the left
        // pages, which the layout makes the mirror of the right ones: it is not read.
        "oddsidemargin" => set(&mut lengths.odd_side),
        "topmargin" => set(&mut lengths.top_margin),
        "headheight" => set(&mut lengths.head_height),
        "headsep" => set(&mut lengths.head_sep),
        "hoffset" => set(&mut lengths.hoffset),
        "voffset" => set(&mut lengths.voffset),
        "paperwidth" => set(&mut sheet.page.paper.0),
        "paperheight" => set(&mut sheet.page.paper.1),
        "columnsep" => set(sheet.gutter.get_or_insert(10.0 * PT)),
        "parindent" => set(sheet.indent.get_or_insert(0.0)),
        "parskip" => set(sheet.parskip.get_or_insert(0.0)),
        _ => return false,
    }
    !matches!(name.trim_start_matches('\\'), "columnsep" | "parindent" | "parskip")
}

/// Reads the options of `geometry` (`margin=1in,a4paper`) into what it was told.
/// Options that do not place the text (`includehead`, `showframe`) are ignored.
fn read_geometry(geometry: &mut Geometry, sheet: &mut Sheet, options: &str) {
    for option in split_options(options) {
        let (key, value) = match option.split_once('=') {
            Some((key, value)) => (key.trim(), value.trim().trim_start_matches('{').trim_end_matches('}')),
            None => (option.trim(), ""),
        };
        read_key(geometry, sheet, key, value);
    }
}

impl Geometry {
    /// The margins `geometry` sets on a sheet with what it was told.
    fn margins(&self, sheet: (f64, f64)) -> Margins {
        let (width, height) = sheet;
        let across = self.width.or(self.hscale.map(|scale| scale * width));
        let (left, right) = complete(width, (self.left, self.right), across, self.hratio, (1.0, 1.0));
        let down = self.height.or(self.vscale.map(|scale| scale * height));
        let (top, bottom) = complete(height, (self.top, self.bottom), down, self.vratio, (2.0, 3.0));
        Margins {
            top: Length::points_of(top),
            bottom: Length::points_of(bottom),
            left: Length::points_of(left),
            right: Length::points_of(right),
        }
    }
}

/// Reads one option of `geometry` into what it was told.
fn read_key(geometry: &mut Geometry, sheet: &mut Sheet, key: &str, value: &str) {
    let room = sheet.page.sheet();
    let one = || length(value, room);
    // `hmargin={1in,2in}`, or one length for both.
    let two = || {
        let mut parts = value.split(',').map(|part| length(part, room));
        let first = parts.next().flatten();
        (first, parts.next().flatten().or(first))
    };
    match key {
        "margin" => (geometry.left, geometry.right, geometry.top, geometry.bottom) = (one(), one(), one(), one()),
        "hmargin" => (geometry.left, geometry.right) = two(),
        "vmargin" => (geometry.top, geometry.bottom) = two(),
        "left" | "lmargin" | "inner" => geometry.left = one(),
        "right" | "rmargin" | "outer" => geometry.right = one(),
        "top" | "tmargin" => geometry.top = one(),
        "bottom" | "bmargin" => geometry.bottom = one(),
        "textwidth" | "width" => geometry.width = one(),
        "textheight" | "height" => geometry.height = one(),
        "total" | "body" | "text" => (geometry.width, geometry.height) = two(),
        "scale" => (geometry.hscale, geometry.vscale) = (value.parse().ok(), value.parse().ok()),
        "hscale" => geometry.hscale = value.parse().ok(),
        "vscale" => geometry.vscale = value.parse().ok(),
        "hratio" => geometry.hratio = ratio(value),
        "vratio" => geometry.vratio = ratio(value),
        "centering" => (geometry.hratio, geometry.vratio) = (Some((1.0, 1.0)), Some((1.0, 1.0))),
        "landscape" => sheet.page.landscape = true,
        "portrait" => sheet.page.landscape = false,
        "twocolumn" => sheet.page.two_columns = true,
        "onecolumn" => sheet.page.two_columns = false,
        "columnsep" => sheet.gutter = one(),
        "paperwidth" => sheet.page.paper.0 = one().unwrap_or(sheet.page.paper.0),
        "paperheight" => sheet.page.paper.1 = one().unwrap_or(sheet.page.paper.1),
        "paper" | "papername" => sheet.page.paper = paper(value).unwrap_or(sheet.page.paper),
        _ => {
            if let Some(found) = paper(key) {
                sheet.page.paper = found;
            }
        }
    }
}

/// The two margins on one side of the page, as `geometry` completes them: both given;
/// one and the text; or the text alone (70% of the paper when nothing is said), the room
/// left shared in a ratio.
fn complete(
    total: f64,
    margins: (Option<f64>, Option<f64>),
    body: Option<f64>,
    ratio: Option<(f64, f64)>,
    usual: (f64, f64),
) -> (f64, f64) {
    let (first, second) = margins;
    let (a, b) = ratio.unwrap_or(usual);
    match (first, second, body) {
        (Some(first), Some(second), _) => (first, second),
        (Some(first), None, Some(body)) => (first, total - first - body),
        (None, Some(second), Some(body)) => (total - second - body, second),
        // One margin alone: the other in the ratio (equal across, 2:3 down the page),
        // as `geometry` does when its ratio is not given.
        (Some(first), None, None) => (first, first * b / a),
        (None, Some(second), None) => (second * a / b, second),
        (None, None, body) => {
            let rest = total - body.unwrap_or(0.7 * total);
            (rest * a / (a + b), rest * b / (a + b))
        }
    }
}

/// The options of a package, split at the commas outside braces: `hmargin={1in,2in}`
/// is one option.
fn split_options(options: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut depth = 0usize;
    for character in options.chars() {
        match character {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(last) = parts.last_mut() {
            last.push(character);
        }
    }
    parts.into_iter().map(|part| part.trim().to_string()).filter(|part| !part.is_empty()).collect()
}

/// A ratio, `2:3` (or one number, `1`, for 1:1).
fn ratio(value: &str) -> Option<(f64, f64)> {
    match value.split_once(':') {
        Some((a, b)) => Some((a.trim().parse().ok()?, b.trim().parse().ok()?)),
        None => value.trim().parse().ok().map(|a| (a, 1.0)),
    }
}

/// A length written in LaTeX, in layout points: a number and its unit (`2.5cm`,
/// `-0.5in`, `1truein`), or a share of the paper (`0.8\paperwidth`). `None` for what
/// cannot be read, such as a length that depends on another.
pub(super) fn length(text: &str, sheet: (f64, f64)) -> Option<f64> {
    let text: String = text.chars().filter(|character| !character.is_whitespace()).collect();
    // The kernel's names for nothing and for a point, which styles use.
    if text == "\\z@" {
        return Some(0.0);
    }
    let text = text.replace("\\p@", "pt");
    // The number: a sign, digits and a point.
    let end = text.find(|character: char| !(character.is_ascii_digit() || "+-.".contains(character)))?;
    let (number, unit) = text.split_at(end);
    let number: f64 = match number {
        "" | "+" => 1.0,
        "-" => -1.0,
        _ => number.parse().ok()?,
    };
    let unit = unit.strip_prefix("true").unwrap_or(unit);
    let size = match unit {
        "pt" => PT,
        "bp" => 1.0,
        "mm" => MM,
        "cm" => 10.0 * MM,
        "in" => INCH,
        "pc" => 12.0 * PT,
        "dd" => 1238.0 / 1157.0 * PT,
        "cc" => 12.0 * 1238.0 / 1157.0 * PT,
        "\\paperwidth" => sheet.0,
        "\\paperheight" => sheet.1,
        _ => return None,
    };
    Some(number * size)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sheet of an `article` with a preamble.
    fn sheet_of(class: &str, preamble: &str) -> Sheet {
        let source = format!("\\documentclass[{class}]{{article}}\n{preamble}\n\\begin{{document}}x\\end{{document}}");
        let preamble = Preamble::of(&super::super::reader().read_document(&source), &|_| None);
        sheet(&preamble, ClassPage::of(&preamble.class_options))
    }

    /// The four margins in inches, rounded to a hundredth: top, bottom, left, right.
    fn inches(margins: Margins) -> [f64; 4] {
        [margins.top, margins.bottom, margins.left, margins.right].map(|m| (m.points() / INCH * 100.0).round() / 100.0)
    }

    #[test]
    fn lengths_are_read_in_their_units() {
        let letter = (612.0, 792.0);
        assert_eq!(length("1in", letter), Some(72.0));
        assert_eq!(length(" -0.5 in", letter), Some(-36.0));
        assert_eq!(length("0.5\\paperwidth", letter), Some(306.0));
        assert!((length("2.54cm", letter).unwrap_or_default() - 72.0).abs() < 1e-9);
        assert_eq!(length("\\textwidth", letter), None);
        assert_eq!(length("\\z@", letter), Some(0.0));
        assert_eq!(length("72.27\\p@", letter), Some(72.0));
    }

    #[test]
    fn geometry_sets_the_margins_it_is_given_and_completes_the_others() {
        let sheet = sheet_of("", "\\usepackage[margin=1in]{geometry}");
        assert_eq!(inches(sheet.margins), [1.0, 1.0, 1.0, 1.0]);
        // The text alone: the rest shared equally across, 2:3 down the page.
        let sheet = sheet_of("", "\\usepackage[textwidth=6in,textheight=8in]{geometry}");
        assert_eq!(inches(sheet.margins), [1.2, 1.8, 1.25, 1.25]);
        let sheet = sheet_of("", "\\usepackage{geometry}\n\\geometry{a4paper, hmargin={2cm,3cm}, top=1in, bottom=1in}");
        assert!((sheet.page.paper.0 - 595.28).abs() < 0.01);
        assert_eq!(inches(sheet.margins)[2..], [0.79, 1.18]);
    }

    #[test]
    fn fullpage_and_the_lengths_of_latex_set_the_margins_too() {
        assert_eq!(inches(sheet_of("", "\\usepackage{fullpage}").margins), [1.0, 1.0, 1.0, 1.0]);
        let sheet = sheet_of(
            "",
            "\\setlength{\\textwidth}{6.5in}\n\\setlength{\\oddsidemargin}{0in}\n\\addtolength{\\textheight}{1in}",
        );
        let [_, _, left, right] = inches(sheet.margins);
        assert_eq!((left, right), (1.0, 1.0));
    }
}
