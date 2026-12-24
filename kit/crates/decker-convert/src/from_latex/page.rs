//! The page a LaTeX document is printed on, as its class and its preamble set it.
//!
//! A journal's class has a record that gives its page (see `front.rs`). LaTeX's own
//! classes (`article`, `report`) and the classes no record names compute theirs from
//! their options: the paper (`a4paper`, US Letter when nothing is said), the size of the
//! type (`11pt`, 10 pt when nothing is said), one column or two. This module works the
//! page out as `article` does, so that a paper imported looks as its author saw it:
//! LaTeX's lines are short (345 pt at 10 pt, about 12 cm) and its margins wide, which
//! decker's own "A4 article" is not.
//!
//! The preamble may change that page: `geometry` and `fullpage` (in `geometry.rs`), and
//! the space between lines, `\linespread` or `setspace` ([`line_stretch`]), which
//! applies to a journal's page too.
//!
//! Lengths: a layout counts in Typst points, 1/72 of an inch, which LaTeX calls `bp`;
//! LaTeX's own `pt` is 1/72.27 of an inch. The constants below convert.

use decker_layout::{Layout, Length, Margins};
use decker_tex::{Node, NodeKind};

use super::preamble::Preamble;

/// One TeX point (`pt`) in layout points.
pub(super) const PT: f64 = 72.0 / 72.27;
/// One millimeter in layout points.
pub(super) const MM: f64 = 72.0 / 25.4;
/// One inch in layout points.
pub(super) const INCH: f64 = 72.0;

/// The height of the capital letters of the text font, as a share of its size. Typst
/// measures the space between lines from the top of the capitals of a line to the
/// baseline of the one above, where LaTeX measures from baseline to baseline: the
/// difference is this height (0.67 of the size in Computer Modern and in Times).
const CAP: f64 = 0.67;

/// The papers LaTeX's classes and `geometry` name, upright, in layout points: the name
/// of the option without `paper` (`a4` for `a4paper`), its width and its height.
const PAPERS: [(&str, f64, f64); 6] = [
    ("a4", 210.0 * MM, 297.0 * MM),
    ("letter", 8.5 * INCH, 11.0 * INCH),
    ("a5", 148.0 * MM, 210.0 * MM),
    ("b5", 176.0 * MM, 250.0 * MM),
    ("legal", 8.5 * INCH, 14.0 * INCH),
    ("executive", 7.25 * INCH, 10.5 * INCH),
];

/// The size of a paper an option names (`a4paper`, or `a4` as `geometry` also takes
/// it), upright, in layout points.
pub(super) fn paper(option: &str) -> Option<(f64, f64)> {
    let name = option.trim();
    let name = name.strip_suffix("paper").unwrap_or(name);
    PAPERS.iter().find(|(paper, _, _)| *paper == name).map(|(_, width, height)| (*width, *height))
}

/// What `article` sets for one size of type (its files `size10.clo`, `size11.clo` and
/// `size12.clo`), all in TeX points.
struct SizeOfType {
    /// The size of the text.
    size: f64,
    /// The longest line `article` sets in one column (`\textwidth` on a wide paper).
    line: f64,
    /// The space from one baseline to the next, `\baselineskip`.
    baseline: f64,
    /// How far a paragraph is pushed in, `\parindent`.
    indent: f64,
    /// The sizes of `\section`, `\subsection` and `\subsubsection` (`\Large`, `\large`,
    /// `\normalsize`).
    headings: [f64; 3],
    /// From the bottom of the text to the baseline of the page number, `\footskip`.
    footskip: f64,
}

/// The sizes `article` has options for: 10, 11 and 12 pt. Another size is set as the
/// nearest of these.
const SIZES: [SizeOfType; 3] = [
    SizeOfType { size: 10.0, line: 345.0, baseline: 12.0, indent: 15.0, headings: [14.4, 12.0, 10.0], footskip: 30.0 },
    SizeOfType {
        size: 10.95,
        line: 360.0,
        baseline: 13.6,
        indent: 17.0,
        headings: [14.4, 12.0, 10.95],
        footskip: 30.0,
    },
    SizeOfType { size: 12.0, line: 390.0, baseline: 14.5, indent: 18.0, headings: [17.28, 14.4, 12.0], footskip: 30.0 },
];

/// The size `article` has an option for (10, 11 or 12) nearest to a size of type in TeX
/// points.
pub(super) fn nominal(size: f64) -> u8 {
    if size < 10.5 {
        10
    } else if size < 11.5 {
        11
    } else {
        12
    }
}

/// What `article` does with the options of its class.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ClassPage {
    /// The paper, upright, in layout points.
    pub(super) paper: (f64, f64),
    /// Turned on its side (`landscape`).
    pub(super) landscape: bool,
    /// The size of type: 10, 11 or 12 (the size of the option).
    pub(super) nominal: u8,
    /// Two columns (`twocolumn`).
    pub(super) two_columns: bool,
    /// Printed on both sides (`twoside`).
    pub(super) two_sided: bool,
}

impl ClassPage {
    /// The page of a standard class with these options. US Letter and 10 pt when they
    /// do not say.
    pub(super) fn of(options: &[String]) -> ClassPage {
        let given = |name: &str| options.iter().any(|option| option.trim() == name);
        // The last option said wins: `rev` walks them from the end, `find_map` stops at
        // the first that gives something.
        let nominal = options
            .iter()
            .rev()
            .find_map(|option| option.trim().strip_suffix("pt")?.parse::<f64>().ok())
            .map_or(10, nominal);
        ClassPage {
            paper: options.iter().rev().find_map(|option| paper(option)).unwrap_or((8.5 * INCH, 11.0 * INCH)),
            landscape: given("landscape"),
            nominal,
            two_columns: given("twocolumn") && !given("onecolumn"),
            two_sided: given("twoside"),
        }
    }

    /// The sheet as it lies: its width and its height.
    pub(super) fn sheet(&self) -> (f64, f64) {
        if self.landscape {
            (self.paper.1, self.paper.0)
        } else {
            self.paper
        }
    }

    /// What `article` sets for this size of type.
    fn size(&self) -> &'static SizeOfType {
        // The three sizes are there: the index is 0, 1 or 2.
        &SIZES[usize::from(self.nominal.clamp(10, 12) - 10)]
    }

    /// The margins `article` leaves, worked out as its size files do (`size10.clo`):
    /// the text as wide as its line, or the paper less two inches when that is
    /// narrower; as many lines as fit in the paper less three and a half inches; the
    /// text centered across (two fifths of the room at the left when two-sided), and
    /// down the page with the head above it and the foot below.
    pub(super) fn margins(&self) -> Margins {
        let (width, height) = self.sheet();
        let (width, height) = (width / PT, height / PT);
        let size = self.size();
        let room = width - 2.0 * 72.27;
        let line = if self.two_columns { 2.0 * size.line } else { size.line };
        // `\@settopoint` drops the fractions of a point.
        let text_width = room.min(line).trunc();
        let lines = ((height - 3.5 * 72.27) / size.baseline).floor();
        let text_height = lines * size.baseline + size.size.round();
        let share = if self.two_sided { 0.4 } else { 0.5 };
        // `\oddsidemargin`, rounded down to a point, and the inch LaTeX adds to it.
        let left = (share * (width - text_width) - 72.27).trunc() + 72.27;
        // `\topmargin`, then the head (12 pt) and the space under it (25 pt).
        let top_margin = ((height - 2.0 * 72.27 - 12.0 - 25.0 - text_height - size.footskip) / 2.0).trunc();
        let top = 72.27 + top_margin + 12.0 + 25.0;
        Margins {
            top: Length::points_of(top * PT),
            bottom: Length::points_of((height - top - text_height) * PT),
            left: Length::points_of(left * PT),
            right: Length::points_of((width - left - text_width) * PT),
        }
    }

    /// The layout of a document of this class: its page, its type, its headings, set
    /// as `article` sets them, in Computer Modern.
    pub(super) fn layout(&self) -> Layout {
        let mut layout = Layout::default();
        let (width, height) = self.sheet();
        let size = self.size();
        layout.page.width = Length::points_of(width);
        layout.page.height = Length::points_of(height);
        layout.page.margins = self.margins();
        layout.page.two_sided = self.two_sided;
        if self.two_columns {
            layout.page.columns = 2;
            // `\columnsep`.
            layout.page.gutter = Length::points_of(10.0 * PT);
        }
        layout.text.font = String::from("New Computer Modern");
        layout.text.size = Length::points_of(size.size * PT);
        layout.text.leading = leading(size.baseline / size.size);
        layout.text.indent = Length::points_of(size.indent * PT);
        layout.headings.sizes = size.headings.map(|points| Length::points_of(points * PT));
        // `\section` leaves 3.5 ex above its title and 2.3 ex below, about one and a
        // half and one times the size of the text.
        layout.headings.above = Length::points_of(1.5 * size.size * PT);
        layout.headings.below = Length::points_of(size.size * PT);
        layout
    }
}

/// The layout of a document of LaTeX's own classes, or of a class no record names: the
/// page `article` makes of the class's options, changed by the preamble and the styles
/// beside the source (`geometry`, `fullpage`, LaTeX's lengths, `\twocolumn`, a font).
pub(super) fn standard_layout(preamble: &Preamble) -> Layout {
    let sheet = super::geometry::sheet(preamble, ClassPage::of(&preamble.class_options));
    let mut layout = sheet.page.layout();
    layout.page.margins = sheet.margins;
    if let Some(gutter) = sheet.gutter {
        layout.page.gutter = Length::points_of(gutter);
    }
    if let Some(indent) = sheet.indent {
        layout.text.indent = Length::points_of(indent.max(0.0));
    }
    if let Some(skip) = sheet.parskip.filter(|skip| *skip > 0.0) {
        // Paragraphs set apart: the space between two is a line's, and the skip.
        let size = layout.text.size.points();
        layout.text.paragraph_spacing = Some(((layout.text.leading + skip / size) * 100.0).round() / 100.0);
    }
    if let Some((font, fallback)) = font_of(preamble) {
        layout.text.font = font.to_string();
        layout.text.fallback = fallback;
    }
    tidy(&mut layout);
    layout
}

/// Rounds the lengths worked out here to a hundredth of a point, which cannot be seen,
/// so that the document's file says `12.6pt` and not `12.601992528019925pt`.
fn tidy(layout: &mut Layout) {
    let round = |length: &mut Length| *length = Length::points_of((length.points() * 100.0).round() / 100.0);
    let margins = &mut layout.page.margins;
    for length in [&mut margins.top, &mut margins.bottom, &mut margins.left, &mut margins.right] {
        round(length);
    }
    round(&mut layout.page.gutter);
    round(&mut layout.text.size);
    round(&mut layout.text.indent);
    round(&mut layout.headings.above);
    round(&mut layout.headings.below);
    layout.headings.sizes.iter_mut().for_each(round);
}

/// The leading of a layout (the space between lines, from the baseline of one to the
/// capitals of the next, a share of the size) for a distance between baselines given as
/// a share of the size.
fn leading(baselines: f64) -> f64 {
    // Rounded to a thousandth: the file of the document keeps it short.
    ((baselines - CAP).max(0.0) * 1000.0).round() / 1000.0
}

/// How much the space between lines is stretched, as `\linespread{1.5}` (or
/// `\baselinestretch` redefined), `setspace`'s
/// `\doublespacing` and `\onehalfspacing` (the commands or the options of the package)
/// or `\setstretch{2}` say; `None` when nothing says. The last one said wins.
///
/// `setspace`'s double spacing is not twice LaTeX's spacing: it makes the space
/// between lines twice the size of the type, which is 1.667 times `article`'s at 10 pt.
pub(super) fn line_stretch(preamble: &Preamble, nominal: u8) -> Option<f64> {
    // From `setspace.sty`, for 10, 11 and 12 pt.
    let (double, one_and_half) = match nominal {
        11 => (1.618, 1.213),
        12 => (1.655, 1.241),
        _ => (1.667, 1.25),
    };
    let mut stretch = preamble.baselinestretch.as_deref().and_then(|text| text.parse::<f64>().ok());
    for option in preamble.package("setspace").unwrap_or_default() {
        match option.trim() {
            "doublespacing" => stretch = Some(double),
            "onehalfspacing" => stretch = Some(one_and_half),
            "singlespacing" => stretch = Some(1.0),
            _ => {}
        }
    }
    for said in preamble.said.iter().chain(&preamble.body) {
        match said.name.as_str() {
            "doublespacing" => stretch = Some(double),
            "onehalfspacing" => stretch = Some(one_and_half),
            "singlespacing" => stretch = Some(1.0),
            "linespread" | "setstretch" => {
                stretch = said.argument(0).trim().parse::<f64>().ok().filter(|number| *number > 0.0).or(stretch);
            }
            _ => {}
        }
    }
    stretch
}

/// Stretches the space between the lines of a layout: the distance from one baseline to
/// the next becomes `stretch` times what it was.
pub(super) fn stretch_lines(layout: &mut Layout, stretch: f64) {
    layout.text.leading = leading(stretch * (layout.text.leading + CAP));
}

/// The font of the text a preamble chooses, by a package (`times`, `mathptmx`,
/// `palatino`…) or by redefining `\rmdefault`: the font, and the fonts tried after it.
/// `None` for a font decker does not know, or none: the text keeps Computer Modern.
pub(super) fn font_of(preamble: &Preamble) -> Option<(&'static str, Vec<String>)> {
    // Typst has no Times nor Palatino of its own: Libertinus Serif is the nearest it
    // comes with, and is tried when they are not installed.
    let times = ("Times New Roman", vec![String::from("TeX Gyre Termes"), String::from("Libertinus Serif")]);
    let palatino = ("TeX Gyre Pagella", vec![String::from("Libertinus Serif")]);
    let family = |name: &str| match name {
        "times" | "mathptmx" | "newtxtext" | "txfonts" | "ptm" | "tgtermes" | "pslatex" => Some(times.clone()),
        "palatino" | "mathpazo" | "newpxtext" | "pxfonts" | "ppl" | "tgpagella" => Some(palatino.clone()),
        "libertine" | "libertinus" => Some(("Libertinus Serif", Vec::new())),
        _ => None,
    };
    let redefined = preamble.roman.as_deref().and_then(family);
    redefined.or_else(|| preamble.packages.iter().rev().find_map(|package| family(&package.name)))
}

/// A node written back as LaTeX, near enough to read the values of options in it:
/// `1in`, `{2cm,3cm}`, `0.8\textwidth`.
pub(super) fn source_of(nodes: &[Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        match &node.kind {
            NodeKind::Group(inside) => {
                out.push('{');
                out.push_str(&source_of(inside));
                out.push('}');
            }
            NodeKind::Command(command) => {
                out.push('\\');
                out.push_str(&command.name);
                for value in command.arguments.iter().filter_map(|argument| argument.value.as_deref()) {
                    out.push('{');
                    out.push_str(&source_of(value));
                    out.push('}');
                }
            }
            _ => out.push_str(&node.text()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The options of a class, from a list of words.
    fn options(list: &[&str]) -> Vec<String> {
        list.iter().map(|option| option.to_string()).collect()
    }

    /// A length in TeX points, rounded to a tenth.
    fn tex(length: Length) -> f64 {
        (length.points() / PT * 10.0).round() / 10.0
    }

    #[test]
    fn article_sets_a_short_line_in_the_middle_of_letter_paper() {
        let page = ClassPage::of(&[]);
        assert_eq!((page.nominal, page.paper), (10, (612.0, 792.0)));
        let margins = page.margins();
        // 345 pt of text, the rest shared equally.
        let width = 612.0 / PT - tex(margins.left) - tex(margins.right);
        assert!((width - 345.0).abs() < 0.2, "{margins:?}");
        assert!((tex(margins.left) - tex(margins.right)).abs() < 1.0, "{margins:?}");
    }

    #[test]
    fn the_options_choose_the_paper_the_size_and_the_columns() {
        let page = ClassPage::of(&options(&["a4paper", "12pt", "twocolumn"]));
        assert_eq!((page.nominal, page.two_columns), (12, true));
        let layout = page.layout();
        assert_eq!(layout.page.columns, 2);
        assert!((layout.page.width.points() - 595.28).abs() < 0.01);
        assert!((tex(layout.text.size) - 12.0).abs() < 0.01);
        // Two columns of 390 pt would not fit: the text is the paper less two inches.
        let text = layout.page.width.points() - layout.page.margins.left.points() - layout.page.margins.right.points();
        assert!((text / PT - (595.28 / PT - 144.54).trunc()).abs() < 0.1, "{text}");
    }

    #[test]
    fn spacing_is_read_from_setspace_and_linespread() {
        // The preamble of a document with these lines, and no style beside it.
        let preamble = |lines: &str| {
            let source = format!("\\documentclass{{article}}{lines}\\begin{{document}}x\\end{{document}}");
            Preamble::of(&super::super::reader().read_document(&source), &|_| None)
        };
        assert_eq!(line_stretch(&preamble("\\usepackage{setspace}\\doublespacing"), 10), Some(1.667));
        assert_eq!(line_stretch(&preamble("\\usepackage[onehalfspacing]{setspace}"), 12), Some(1.241));
        assert_eq!(line_stretch(&preamble("\\linespread{1.3}"), 12), Some(1.3));
        assert_eq!(line_stretch(&preamble(""), 12), None);
        let mut layout = ClassPage::of(&[]).layout();
        stretch_lines(&mut layout, 2.0);
        // From 1.2 times the size between baselines to 2.4 times.
        assert!((layout.text.leading - (2.4 - CAP)).abs() < 0.001);
    }
}
