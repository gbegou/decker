//! A layout to and from LaTeX: the class and preamble that set it up, and
//! the layout a LaTeX document's preamble describes.
//!
//! The export writes what precedes `\begin{document}` for the layout
//! alone. A layout that names a journal's or an institution's class
//! (`jfm`, `elsarticle`) gets that class and its preamble and nothing
//! else, since the class decides the look. Any other layout gets a
//! standard class (`article` unless the layout names `report`,
//! `scrartcl`…) and the settings that reproduce it: `geometry` for the
//! page, a font package, `\linespread`, the paragraphs, the headings.
//!
//! The import reads the same things back from any LaTeX document or
//! template, starting from what the class does when nothing is said (the
//! margins of `article` are computed as the class computes them; the
//! journal classes it knows have an approximate look in a table).
//!
//! Lengths: a layout counts in Typst points, 1/72 in, which LaTeX calls
//! `bp`; LaTeX's own `pt` is 1/72.27 in.
//!
//! Line spacing: the layout's `leading` is the gap between two lines as a
//! multiple of the text size, and a Typst line is as tall as the capital
//! letters ([`CAP`] of the size), so two baselines are `(CAP + leading) ×
//! size` apart. LaTeX puts them `\linespread × \baselineskip` apart, the
//! class's `\baselineskip` being 12 pt at 10 pt, 13.6 pt at 11 pt and
//! 14.5 pt at 12 pt. Hence `\linespread = (CAP + leading) × size /
//! \baselineskip`: LaTeX's single spacing is a leading of 0.53 to 0.56,
//! and Typst's default of 0.65 a `\linespread` of 1.07 to 1.1.
//!
//! Comment lines `% decker: key = value` keep what LaTeX cannot say (the
//! layout's name, the exact name of a font); the import reads them.

use deck_core::paper::{LatexClass, Layout, Margins, Running};

/// One TeX point in layout points.
const PT: f64 = 72.0 / 72.27;
/// One millimetre in layout points.
const MM: f64 = 72.0 / 25.4;
/// The height of a line of text in Typst, as a part of the text size:
/// the height of the capital letters of a text font.
const CAP: f64 = 0.67;

/// A paper: its LaTeX name, its usual one, its width and height.
type Paper = (&'static str, &'static str, f64, f64);

/// The paper sizes LaTeX names, upright, in millimetres.
const PAPERS: &[Paper] = &[
    ("a4", "A4", 210.0, 297.0),
    ("letter", "Letter", 215.9, 279.4),
    ("a5", "A5", 148.0, 210.0),
    ("b5", "B5", 176.0, 250.0),
    ("legal", "Legal", 215.9, 355.6),
    ("executive", "Executive", 184.15, 266.7),
    ("a3", "A3", 297.0, 420.0),
    ("a6", "A6", 105.0, 148.0),
    ("b4", "B4", 250.0, 353.0),
    ("b6", "B6", 125.0, 176.0),
];

/// The papers a standard class takes as an option.
const CLASS_PAPERS: &[&str] = &["a4", "letter", "a5", "b5", "legal", "executive"];

/// How a standard class is told about its headings.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Family {
    /// `article`, `report`, `book`: `\@startsection`.
    Standard,
    /// KOMA-Script: `\setkomafont`.
    Koma,
    /// `memoir`: `\setsecheadstyle`.
    Memoir,
}

/// The family of a standard class; `None` for a journal's or an
/// institution's class, which is used as it is.
fn family(class: &str) -> Option<Family> {
    match class {
        "article" | "report" | "book" | "extarticle" | "extreport" | "extbook" => Some(Family::Standard),
        "scrartcl" | "scrreprt" | "scrbook" | "scrarticle" | "scrreport" => Some(Family::Koma),
        "memoir" => Some(Family::Memoir),
        _ => None,
    }
}

/// Whether a class has chapters above its sections.
/// The size of a chapter's title in the standard classes (`\huge`), for
/// a text of that size.
fn chapter_size(size: f64) -> f64 {
    size_command("huge", nominal(size)).unwrap_or(2.0 * size) * PT
}

/// Level 1 headings become chapters, the sizes of the others move down a
/// level: a layout read from a document whose text has `\chapter`s.
pub(crate) fn with_chapters(layout: &mut Layout) {
    if !layout.chapters {
        let h = layout.heading_sizes;
        layout.heading_sizes = [round(chapter_size(layout.size), 2), h[0], h[1]];
        layout.chapters = true;
    }
}

pub(crate) fn has_chapters(class: &str) -> bool {
    matches!(class, "report" | "book" | "extreport" | "extbook" | "scrreprt" | "scrbook" | "scrreport" | "memoir")
}

/// A font the export knows a pdfLaTeX package for.
struct FontEntry {
    /// The name the import gives it.
    name: &'static str,
    /// The other names it goes by, in lower case.
    aliases: &'static [&'static str],
    /// The preamble lines that make it the text font.
    setup: &'static str,
    /// The packages that stand for it in an imported preamble.
    packages: &'static [&'static str],
    sans: bool,
    /// Its family for `\fontfamily`, when it is usable without a package.
    nfss: Option<&'static str>,
}

const FONTS: &[FontEntry] = &[
    FontEntry {
        name: "TeX Gyre Termes",
        aliases: &["times", "times new roman", "nimbus roman", "nimbus roman no9 l", "liberation serif", "termes"],
        setup: "\\IfFileExists{newtxtext.sty}{\\usepackage{newtxtext,newtxmath}}{\\usepackage{mathptmx}}",
        packages: &["newtxtext", "newtx", "mathptmx", "times", "txfonts", "tgtermes", "mathptm"],
        sans: false,
        nfss: Some("ptm"),
    },
    FontEntry {
        name: "TeX Gyre Pagella",
        aliases: &["palatino", "palatino linotype", "book antiqua", "pagella", "urw palladio l", "palladio"],
        setup: "\\IfFileExists{newpxtext.sty}{\\usepackage{newpxtext,newpxmath}}{\\usepackage{mathpazo}}",
        packages: &["newpxtext", "newpx", "palatino", "mathpazo", "pxfonts", "tgpagella", "mathpple"],
        sans: false,
        nfss: Some("ppl"),
    },
    FontEntry {
        name: "TeX Gyre Heros",
        aliases: &["helvetica", "helvetica neue", "arial", "heros", "nimbus sans", "nimbus sans l", "liberation sans"],
        setup: "\\usepackage[scaled=0.92]{helvet}\n\\renewcommand{\\familydefault}{\\sfdefault}",
        packages: &["helvet", "tgheros"],
        sans: true,
        nfss: Some("phv"),
    },
    FontEntry {
        name: "New Computer Modern",
        aliases: &[
            "latin modern",
            "latin modern roman",
            "lm roman 10",
            "computer modern",
            "computer modern roman",
            "cmu serif",
            "newcomputermodern",
        ],
        setup: "\\usepackage{lmodern}",
        packages: &["lmodern", "newcomputermodern"],
        sans: false,
        nfss: Some("lmr"),
    },
    FontEntry {
        name: "New Computer Modern Sans",
        aliases: &["latin modern sans", "lm sans 10", "computer modern sans", "cmu sans serif"],
        setup: "\\usepackage{lmodern}\n\\renewcommand{\\familydefault}{\\sfdefault}",
        packages: &[],
        sans: true,
        nfss: Some("lmss"),
    },
    FontEntry {
        name: "Libertinus Serif",
        aliases: &["libertinus", "linux libertine", "linux libertine o", "libertine"],
        setup: "\\usepackage{libertinus}",
        packages: &["libertinus", "libertine", "libertinus-type1", "libertinus-otf"],
        sans: false,
        nfss: None,
    },
    FontEntry {
        name: "TeX Gyre Bonum",
        aliases: &["bookman", "bookman old style", "itc bookman", "bonum"],
        setup: "\\usepackage{tgbonum}",
        packages: &["tgbonum", "bookman"],
        sans: false,
        nfss: Some("pbk"),
    },
    FontEntry {
        name: "TeX Gyre Schola",
        aliases: &["new century schoolbook", "century schoolbook", "schola"],
        setup: "\\usepackage{tgschola}",
        packages: &["tgschola", "newcent"],
        sans: false,
        nfss: Some("pnc"),
    },
    FontEntry {
        name: "TeX Gyre Adventor",
        aliases: &["avant garde", "itc avant garde gothic", "adventor"],
        setup: "\\usepackage{tgadventor}\n\\renewcommand{\\familydefault}{\\sfdefault}",
        packages: &["tgadventor", "avant"],
        sans: true,
        nfss: Some("pag"),
    },
    FontEntry {
        name: "XCharter",
        aliases: &["charter", "bitstream charter", "charis sil"],
        setup: "\\usepackage{XCharter}",
        packages: &["XCharter", "charter"],
        sans: false,
        nfss: None,
    },
    FontEntry {
        name: "EB Garamond",
        aliases: &["garamond", "adobe garamond pro", "cormorant garamond"],
        setup: "\\usepackage{ebgaramond}",
        packages: &["ebgaramond", "garamondx"],
        sans: false,
        nfss: None,
    },
    FontEntry {
        name: "STIX Two Text",
        aliases: &["stix", "stix two", "stixgeneral"],
        setup: "\\usepackage{stix2}",
        packages: &["stix2", "stix"],
        sans: false,
        nfss: None,
    },
    FontEntry {
        name: "Utopia",
        aliases: &["fourier", "adobe utopia"],
        setup: "\\usepackage{fourier}",
        packages: &["fourier", "utopia"],
        sans: false,
        nfss: None,
    },
    FontEntry {
        name: "Source Serif 4",
        aliases: &["source serif", "source serif pro"],
        setup: "\\usepackage{sourceserifpro}",
        packages: &["sourceserifpro"],
        sans: false,
        nfss: None,
    },
    FontEntry {
        name: "Noto Serif",
        aliases: &[],
        setup: "\\usepackage{noto-serif}",
        packages: &["noto-serif"],
        sans: false,
        nfss: None,
    },
    FontEntry {
        name: "DejaVu Serif",
        aliases: &[],
        setup: "\\usepackage{DejaVuSerif}",
        packages: &["DejaVuSerif"],
        sans: false,
        nfss: None,
    },
    FontEntry {
        name: "Source Sans 3",
        aliases: &["source sans", "source sans pro"],
        setup: "\\usepackage[default]{sourcesanspro}",
        packages: &["sourcesanspro"],
        sans: true,
        nfss: None,
    },
    FontEntry {
        name: "Fira Sans",
        aliases: &[],
        setup: "\\usepackage[sfdefault]{FiraSans}",
        packages: &["FiraSans"],
        sans: true,
        nfss: None,
    },
    FontEntry {
        name: "Roboto",
        aliases: &[],
        setup: "\\usepackage[sfdefault]{roboto}",
        packages: &["roboto"],
        sans: true,
        nfss: None,
    },
    FontEntry {
        name: "Noto Sans",
        aliases: &[],
        setup: "\\usepackage[sfdefault]{noto-sans}",
        packages: &["noto-sans"],
        sans: true,
        nfss: None,
    },
    FontEntry {
        name: "Open Sans",
        aliases: &[],
        setup: "\\usepackage[default]{opensans}",
        packages: &["opensans"],
        sans: true,
        nfss: None,
    },
    FontEntry {
        name: "Lato",
        aliases: &[],
        setup: "\\usepackage[default]{lato}",
        packages: &["lato"],
        sans: true,
        nfss: None,
    },
    FontEntry {
        name: "Carlito",
        aliases: &["calibri"],
        setup: "\\usepackage[sfdefault]{carlito}",
        packages: &["carlito"],
        sans: true,
        nfss: None,
    },
    FontEntry {
        name: "DejaVu Sans",
        aliases: &["verdana", "bitstream vera sans"],
        setup: "\\usepackage{DejaVuSans}\n\\renewcommand{\\familydefault}{\\sfdefault}",
        packages: &["DejaVuSans"],
        sans: true,
        nfss: None,
    },
];

/// The entry of a font, by its name or one of its other names.
fn font_entry(name: &str) -> Option<&'static FontEntry> {
    let wanted = name.trim().to_lowercase();
    FONTS.iter().find(|f| f.name.to_lowercase() == wanted || f.aliases.contains(&wanted.as_str()))
}

/// The packages that have nothing to do with a layout, and are left out
/// of an import without a word.
const QUIET_PACKAGES: &[&str] = &[
    "amsmath",
    "amssymb",
    "amsfonts",
    "amsthm",
    "amsopn",
    "mathtools",
    "bm",
    "physics",
    "upgreek",
    "nicefrac",
    "siunitx",
    "graphicx",
    "graphics",
    "epstopdf",
    "epsfig",
    "tikz",
    "pgfplots",
    "xcolor",
    "color",
    "hyperref",
    "url",
    "doi",
    "cleveref",
    "inputenc",
    "fontenc",
    "textcomp",
    "babel",
    "polyglossia",
    "csquotes",
    "microtype",
    "natbib",
    "biblatex",
    "cite",
    "booktabs",
    "array",
    "tabularx",
    "longtable",
    "multirow",
    "caption",
    "subcaption",
    "subfig",
    "float",
    "placeins",
    "wrapfig",
    "rotating",
    "enumitem",
    "listings",
    "minted",
    "verbatim",
    "fancyvrb",
    "algorithm",
    "algorithm2e",
    "algorithmic",
    "algpseudocode",
    "lipsum",
    "blindtext",
    "iftex",
    "fix-cm",
    "ifpdf",
    "ifxetex",
    "ifluatex",
    "etoolbox",
    "xparse",
    "calc",
    "xspace",
    "fontspec",
    "unicode-math",
    "newtxmath",
    "newpxmath",
    "titlesec",
    "multicol",
    "appendix",
    "authblk",
    "footmisc",
    "lineno",
    "soul",
    "ulem",
    "pdfpages",
    "glossaries",
    "acro",
    "acronym",
    "nomencl",
    "makeidx",
    "imakeidx",
    "changes",
    "tocloft",
    "tocbibind",
    "abstract",
    "orcidlink",
    "lastpage",
    "draftwatermark",
    "hyphenat",
    "scrlayer-scrpage",
    "typearea",
];

/// The commands that give a document its title block: they belong to
/// the document, not to the layout.
const TITLE_COMMANDS: &[&str] = &[
    "title",
    "subtitle",
    "author",
    "date",
    "affiliation",
    "affil",
    "address",
    "email",
    "ead",
    "institute",
    "shorttitle",
    "shortauthor",
    "shortauthors",
    "titlerunning",
    "authorrunning",
    "cortext",
    "corauth",
];

/// A number without needless zeros, at most `decimals` of them.
fn num(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

/// A length of the layout, for LaTeX.
fn bp(v: f64) -> String {
    format!("{}bp", num(v, 3))
}

/// A text on one line, without what would end a comment or a group.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '{' | '}' | '\\' | '%'))
        .collect::<String>()
        .trim()
        .to_string()
}

/// The size a standard class has an option for that is nearest to a text
/// size.
fn nominal(size: f64) -> u8 {
    if size < 10.5 {
        10
    } else if size < 11.5 {
        11
    } else {
        12
    }
}

/// The `\baselineskip` of the standard classes, in TeX points.
fn class_baseline(nominal: u8) -> f64 {
    match nominal {
        10 => 12.0,
        11 => 13.6,
        _ => 14.5,
    }
}

/// The distance between baselines `\linespread` multiplies, in layout
/// points: the class's for the sizes it has an option for, 1.2 times the
/// size otherwise (what the export writes for such a size).
fn baseline(size: f64) -> f64 {
    let n = nominal(size);
    if (size - f64::from(n)).abs() > 0.05 {
        1.2 * size
    } else {
        class_baseline(n) * PT
    }
}

/// The size of a size command (`\Large`) in a standard class, in TeX
/// points.
fn size_command(name: &str, nominal: u8) -> Option<f64> {
    let row = match name {
        "tiny" => [5.0, 6.0, 6.0],
        "scriptsize" => [7.0, 8.0, 8.0],
        "footnotesize" => [8.0, 9.0, 10.0],
        "small" => [9.0, 10.0, 10.95],
        "normalsize" => [10.0, 10.95, 12.0],
        "large" => [12.0, 12.0, 14.4],
        "Large" => [14.4, 14.4, 17.28],
        "LARGE" => [17.28, 17.28, 20.74],
        "huge" => [20.74, 20.74, 24.88],
        "Huge" => [24.88, 24.88, 24.88],
        _ => return None,
    };
    Some(row[usize::from(nominal - 10)])
}

/// The size of a paper by its LaTeX name (`a4paper`, `a4`), upright, in
/// layout points.
fn paper_size(name: &str) -> Option<(f64, f64)> {
    let key = name.trim().to_lowercase();
    let key = key.strip_suffix("paper").unwrap_or(&key);
    PAPERS.iter().find(|p| p.0 == key).map(|p| (p.2 * MM, p.3 * MM))
}

/// The paper a page is, and whether it lies on its side.
fn paper_of(width: f64, height: f64) -> Option<(&'static Paper, bool)> {
    let near = |a: f64, b: f64| (a - b).abs() < 1.0;
    PAPERS.iter().find_map(|p| {
        let (w, h) = (p.2 * MM, p.3 * MM);
        if near(width, w) && near(height, h) {
            Some((p, false))
        } else if near(width, h) && near(height, w) {
            Some((p, true))
        } else {
            None
        }
    })
}

/// Whether a class option says something the layout says itself (the
/// size, the paper, the columns).
fn is_layout_option(option: &str) -> bool {
    let o = option.trim();
    let key = o.split('=').next().unwrap_or("").trim();
    option_size(o).is_some()
        || paper_size(o).is_some()
        || matches!(key, "twocolumn" | "onecolumn" | "landscape" | "portrait" | "fontsize" | "paper" | "DIV" | "BCOR")
        || matches!(key, "twoside" | "oneside" | "openright" | "openany" | "titlepage" | "notitlepage" | "leqno")
        || matches!(key, "parskip")
}

/// The text size a class option gives (`11pt`, `fontsize=11pt`).
fn option_size(option: &str) -> Option<f64> {
    let o = option.trim();
    let value = match o.split_once('=') {
        Some((k, v)) if k.trim() == "fontsize" => v.trim(),
        Some(_) => return None,
        None => o.strip_suffix("pt")?,
    };
    let value = value.strip_suffix("pt").unwrap_or(value);
    value.trim().parse::<f64>().ok().filter(|v| *v > 0.0 && value.chars().all(|c| c.is_ascii_digit() || c == '.'))
}

/// What pandoc's LaTeX template takes of a layout, as decker's own
/// preamble sets it: `fontsize`, `papersize`, `classoption`, `geometry`,
/// `linestretch`, `indent`, `header-includes` (the watermark), each with
/// its values. Nothing for a journal's class, which sets them itself.
pub(crate) fn pandoc_variables(layout: &Layout) -> Vec<(&'static str, Vec<String>)> {
    if layout.latex_class.as_ref().is_some_and(|c| !c.name.trim().is_empty() && family(c.name.trim()).is_none()) {
        return vec![];
    }
    let tex = to_latex(layout);
    let mut out: Vec<(&'static str, Vec<String>)> = vec![];
    let argument = |command: &str| -> Option<String> {
        let at = tex.find(command)? + command.len();
        let rest = tex[at..].strip_prefix('[')?;
        let end = rest.find(']')?;
        Some(rest[..end].to_string())
    };
    if let Some(options) = argument("\\documentclass") {
        let mut class_options = vec![];
        for option in split_top(&options, ',') {
            let option = option.trim().to_string();
            if option_size(&option).is_some() && !option.contains('=') {
                out.push(("fontsize", vec![option]));
            } else if let Some(paper) =
                option.strip_suffix("paper").filter(|p| paper_size(&format!("{p}paper")).is_some())
            {
                out.push(("papersize", vec![paper.to_string()]));
            } else if !option.is_empty() {
                class_options.push(option);
            }
        }
        if !class_options.is_empty() {
            out.push(("classoption", class_options));
        }
    }
    if let Some(geometry) = tex.find("]{geometry}").and_then(|end| {
        let start = tex[..end].rfind("\\usepackage[")? + "\\usepackage[".len();
        Some(tex[start..end].to_string())
    }) {
        out.push(("geometry", split_top(&geometry, ',').into_iter().map(|g| g.trim().to_string()).collect()));
    }
    if let Some(stretch) = tex.find("\\linespread{").map(|at| &tex[at + "\\linespread{".len()..]) {
        if let Some(end) = stretch.find('}') {
            out.push(("linestretch", vec![stretch[..end].to_string()]));
        }
    }
    if layout.indent > 0.0 {
        out.push(("indent", vec!["true".into()]));
    }
    let mut includes: Vec<String> = vec![];
    if !layout.watermark.trim().is_empty() {
        includes.extend([
            "\\usepackage{draftwatermark}".into(),
            format!("\\SetWatermarkText{{{}}}", running_latex(layout.watermark.trim())),
            "\\SetWatermarkScale{1}".into(),
            "\\SetWatermarkLightness{0.88}".into(),
        ]);
    }
    if !layout.hyphenate {
        includes.push("\\usepackage[none]{hyphenat}".into());
    }
    // The numbering of headings and lists, as decker's preamble writes it.
    let class = layout.latex_class.as_ref().map(|c| c.name.trim()).filter(|c| !c.is_empty()).unwrap_or("article");
    let chapters = layout.chapters && has_chapters(class);
    let mut numbering = String::new();
    if layout.heading_numbers {
        numbering += &numbering_setup(layout, family(class).unwrap_or(Family::Standard), chapters);
    }
    if layout.list_numbering.trim() != "1." {
        numbering += &enumerate_labels(layout);
    }
    numbering += &footnote_setup(layout);
    includes.extend(numbering.lines().map(str::to_string));
    if !includes.is_empty() {
        out.push(("header-includes", includes));
    }
    out
}

/// The LaTeX preamble pandoc's template writes for these variables (see
/// [`pandoc_variables`]), to be read as a layout.
pub(crate) fn pandoc_preamble(class: &str, get: &dyn Fn(&str) -> Vec<String>) -> String {
    let mut options: Vec<String> = get("fontsize");
    options.extend(get("papersize").into_iter().map(|p| format!("{}paper", p.trim_end_matches("paper"))));
    options.extend(get("classoption"));
    let class = if class.trim().is_empty() { "article" } else { class.trim() };
    let mut out = document_class(class, &options);
    let geometry = get("geometry");
    if !geometry.is_empty() {
        out += &format!("\\usepackage[{}]{{geometry}}\n", geometry.join(","));
    }
    if let Some(stretch) = get("linestretch").first() {
        out += &format!("\\linespread{{{}}}\n", stretch.trim());
    }
    if let Some(font) = get("mainfont").first() {
        out += &format!("\\usepackage{{fontspec}}\n\\setmainfont{{{}}}\n", font.trim());
    }
    // pandoc spaces paragraphs unless told to indent them.
    if get("indent").first().is_none_or(|i| i.trim() != "true") {
        out += "\\setlength{\\parindent}{0pt}\n\\setlength{\\parskip}{6pt plus 2pt minus 1pt}\n";
    }
    for line in get("header-includes") {
        out += &line;
        out.push('\n');
    }
    out
}

/// Whether a class is one decker sets the layout of (`article`, KOMA…),
/// not a journal's.
pub(crate) fn is_standard_class(name: &str) -> bool {
    family(name.trim()).is_some()
}

/// Whether a class puts the title on a page of its own by default.
fn titled_class(class: &str) -> bool {
    matches!(class, "report" | "book" | "extreport" | "extbook" | "scrreprt" | "scrbook" | "scrreport")
}

/// `\documentclass[options]{name}`.
fn document_class(name: &str, options: &[String]) -> String {
    let options: Vec<&str> = options.iter().map(|o| o.trim()).filter(|o| !o.is_empty()).collect();
    if options.is_empty() {
        format!("\\documentclass{{{name}}}\n")
    } else {
        format!("\\documentclass[{}]{{{name}}}\n", options.join(","))
    }
}

/// The start of a LaTeX document for a layout: `\documentclass` (the
/// layout's class, else `article`) and the settings the class does not
/// make (page, margins, columns, fonts, spacing). It stops before
/// `\begin{document}` and says nothing of the title or the authors.
pub fn to_latex(layout: &Layout) -> String {
    let mut out = String::new();
    let name = one_line(&layout.name);
    if !name.is_empty() {
        out += &format!("% decker: layout = {name}\n");
    }
    let class = layout.latex_class.as_ref().filter(|c| !c.name.trim().is_empty());
    if let Some(c) = class.filter(|c| family(c.name.trim()).is_none()) {
        let class_name = c.name.trim();
        out += &document_class(class_name, &c.options);
        out += &format!(
            "% The class {class_name} sets the page, the margins and the fonts: nothing is overridden here.\n"
        );
        push_block(&mut out, &c.preamble);
        out += &line_numbers_setup(layout);
        out += &names_setup(layout, layout.chapters && has_chapters(class_name));
        return out;
    }
    let (class_name, extra, preamble) = match class {
        Some(c) => (c.name.trim(), c.options.as_slice(), c.preamble.as_str()),
        None => ("article", &[][..], ""),
    };
    // Chapters need a class that has them: `report` for `article`.
    let class_name =
        if layout.chapters && !has_chapters(class_name) && class_name == "article" { "report" } else { class_name };
    if layout.chapters {
        out += "% decker: chapters = yes\n";
        out += &format!("% decker: chapter-size = {}\n", num(layout.heading_sizes[0], 2));
    } else if has_chapters(class_name) {
        out += "% decker: chapters = no\n";
    }
    let family = family(class_name).unwrap_or(Family::Standard);

    // The class, with the nearest size it has and the paper when it has a name.
    let size = if layout.size > 0.0 { layout.size } else { 11.0 };
    let n = nominal(size);
    let mut options = vec![format!("{n}pt")];
    if let Some((paper, sideways)) = paper_of(layout.width, layout.height) {
        if CLASS_PAPERS.contains(&paper.0) {
            options.push(format!("{}paper", paper.0));
            if sideways {
                options.push("landscape".into());
            }
        }
    }
    if layout.columns >= 2 {
        options.push("twocolumn".into());
    }
    // Two-sided: chapters open on a right-hand page.
    if layout.two_sided {
        options.push("twoside".into());
        if layout.chapters {
            options.push("openright".into());
        }
    } else if matches!(class_name, "book" | "scrbook" | "memoir") {
        options.push("oneside".into());
    }
    // Equation numbers at the left.
    if layout.equation_numbers_left {
        options.push("leqno".into());
    }
    // The title on a page of its own, which some classes have by default.
    match (family, layout.title_page, titled_class(class_name)) {
        (Family::Standard, true, false) => options.push("titlepage".into()),
        (Family::Standard, false, true) => options.push("notitlepage".into()),
        (Family::Koma, true, false) => options.push("titlepage=true".into()),
        (Family::Koma, false, true) => options.push("titlepage=false".into()),
        _ => {}
    }
    options.extend(extra.iter().filter(|o| !is_layout_option(o)).map(|o| o.trim().to_string()));
    let font = layout.font.as_deref().map(one_line).filter(|f| !f.is_empty());
    if family == Family::Koma && layout.indent <= 0.0 {
        options.push("parskip=half".into());
    }
    // Computer Modern, of the text or of its formulas, only comes in a few
    // sizes without this.
    out += "\\RequirePackage{fix-cm}\n";
    out += &document_class(class_name, &options);

    // The page.
    out += "% The page and its margins (bp is the layout's point, 1/72 in).\n";
    let m = layout.margins;
    // Two-sided: the left margin is the inner one.
    let (left, right) = if layout.two_sided { ("inner", "outer") } else { ("left", "right") };
    let mut geometry = format!(
        "paperwidth={},paperheight={},{left}={},{right}={},top={},bottom={}",
        bp(layout.width),
        bp(layout.height),
        bp(m.left),
        bp(m.right),
        bp(m.top),
        bp(m.bottom)
    );
    let running = !layout.header.is_empty() || !layout.footer.is_empty();
    if running {
        // Where Typst sets them: at 30% of the margin from the text.
        geometry += &format!(
            ",headheight={},headsep={},footskip={}",
            bp(1.4 * size),
            bp(0.3 * m.top),
            bp(0.3 * m.bottom + 0.7 * size)
        );
    } else if layout.page_numbers && m.bottom < 45.0 {
        geometry += &format!(",footskip={}", bp(m.bottom / 2.0));
    }
    out += &format!("\\usepackage[{geometry}]{{geometry}}\n");
    if layout.columns >= 2 || (layout.gutter - Layout::default().gutter).abs() > 0.005 {
        out += &format!("\\setlength{{\\columnsep}}{{{}}}\n", bp(layout.gutter));
    }

    // The text: font, size, line spacing.
    out += &font_setup(font.as_deref());
    let exact = (size - f64::from(n)).abs() > 0.05;
    if exact {
        out += "% The text size, which the class has no option for.\n";
        out += "\\makeatletter\n";
        out += &format!(
            "\\renewcommand\\normalsize{{\\@setfontsize\\normalsize{{{}}}{{{}}}}}\n",
            bp(size),
            bp(1.2 * size)
        );
        out += "\\makeatother\n\\normalsize\n";
    }
    let stretch = (CAP + layout.leading) * size / baseline(size);
    if (stretch - 1.0).abs() > 0.0005 && stretch > 0.0 {
        out += &format!("\\linespread{{{}}}\n", num(stretch, 4));
    }

    // The paragraphs.
    if !layout.justify {
        out += "\\raggedright\n";
    }
    if !layout.hyphenate {
        out += "\\usepackage[none]{hyphenat}\n";
    }
    if layout.indent > 0.0 {
        out += &format!("\\setlength{{\\parindent}}{{{}}}\n", bp(layout.indent));
    } else if family != Family::Koma {
        out += "\\usepackage{parskip}\n";
    }

    // The headings.
    if !layout.heading_numbers {
        let depth = if has_chapters(class_name) { -1 } else { 0 };
        out += &format!("\\setcounter{{secnumdepth}}{{{depth}}}\n");
    }
    out += &heading_setup(layout, family, size, baseline(size) * stretch.max(0.1));
    if layout.heading_numbers {
        out += &numbering_setup(layout, family, layout.chapters && has_chapters(class_name));
    }
    if layout.list_numbering.trim() != "1." {
        out += &enumerate_labels(layout);
    }
    out += &footnote_setup(layout);

    out += &running_setup(layout);
    out += &line_numbers_setup(layout);
    if !layout.watermark.trim().is_empty() {
        out += &format!(
            "% A word across every page.\n\\usepackage{{draftwatermark}}\n\\SetWatermarkText{{{}}}\n\\SetWatermarkScale{{1}}\n\\SetWatermarkLightness{{0.88}}\n",
            running_latex(layout.watermark.trim())
        );
    }
    out += &names_setup(layout, layout.chapters && has_chapters(class_name));
    push_block(&mut out, preamble);
    out
}

/// What captions call figures and tables, and Roman table numbers: set
/// at the start of the document, where babel would set its own words.
fn names_setup(layout: &Layout, chapters: bool) -> String {
    let mut names = within_sections(layout, chapters).replace('\n', "");
    if !layout.figure_name.trim().is_empty() {
        names += &format!("\\renewcommand{{\\figurename}}{{{}}}", layout.figure_name.trim());
    }
    if !layout.table_name.trim().is_empty() {
        names += &format!("\\renewcommand{{\\tablename}}{{{}}}", layout.table_name.trim());
    }
    names += &roman_tables(layout, chapters).replace('\n', "");
    if names.is_empty() {
        String::new()
    } else {
        format!("\\AtBeginDocument{{{names}}}\n")
    }
}

/// Equations, figures and tables numbered within sections (2.1), with
/// the kernel's `\counterwithin`.
/// With chapters (`chapters`: the class has them), within chapters, and
/// through the document when not, as the layout has it (the classes with
/// chapters number within them).
pub(crate) fn within_sections(layout: &Layout, chapters: bool) -> String {
    let mut out = String::new();
    let level = if chapters { "chapter" } else { "section" };
    if layout.equations_by_section {
        out += &format!("\\counterwithin{{equation}}{{{level}}}\n");
    } else if chapters {
        out += "\\counterwithout{equation}{chapter}\n";
    }
    if layout.figures_by_section {
        out += &format!("\\counterwithin{{figure}}{{{level}}}\n\\counterwithin{{table}}{{{level}}}\n");
    } else if chapters {
        out += "\\counterwithout{figure}{chapter}\n\\counterwithout{table}{chapter}\n";
    }
    out
}

/// Tables numbered I, II, III (2.I within sections), after
/// `\counterwithin`, which sets `\thetable` too.
pub(crate) fn roman_tables(layout: &Layout, chapters: bool) -> String {
    let level = if chapters { "chapter" } else { "section" };
    match (layout.roman_tables, layout.figures_by_section) {
        (true, true) => format!("\\renewcommand{{\\thetable}}{{\\the{level}.\\Roman{{table}}}}\n"),
        (true, false) => "\\renewcommand{\\thetable}{\\Roman{table}}\n".into(),
        _ => String::new(),
    }
}

/// Line numbers in the margin, with lineno (`\linenumbers` works in the
/// preamble too).
fn line_numbers_setup(layout: &Layout) -> String {
    if layout.line_numbers {
        "% The lines are numbered in the margin.\n\\usepackage{lineno}\n\\linenumbers\n".into()
    } else {
        String::new()
    }
}

/// The fields of a running head, and the LaTeX that prints each.
const RUNNING_FIELDS: [(&str, &str); 5] = [
    ("{title}", "\\deckertitle{}"),
    ("{authors}", "\\deckerauthors{}"),
    ("{section}", "\\leftmark{}"),
    ("{pages}", "\\pageref{LastPage}"),
    ("{page}", "\\thepage{}"),
];

/// The text of a running head as LaTeX: its fields as commands, the rest
/// escaped.
fn running_latex(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    'text: while !rest.is_empty() {
        for (field, code) in RUNNING_FIELDS {
            if let Some(after) = rest.strip_prefix(field) {
                out.push_str(code);
                rest = after;
                continue 'text;
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '{' | '}' | '%' | '&' | '#' | '$' | '_' => {
                out.push('\\');
                out.push(c);
            }
            // Two hyphens are not a dash.
            '-' if out.ends_with('-') => out.push_str("{}-"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// The text of a running head from its LaTeX, with its fields as
/// `{page}`…, and whether a command in it was not understood.
fn running_text(latex: &str) -> (String, bool) {
    const SWITCHES: [&str; 22] = [
        "small",
        "footnotesize",
        "scriptsize",
        "tiny",
        "normalsize",
        "large",
        "Large",
        "itshape",
        "bfseries",
        "scshape",
        "sffamily",
        "rmfamily",
        "ttfamily",
        "normalfont",
        "upshape",
        "mdseries",
        "slshape",
        "em",
        "it",
        "bf",
        "sc",
        "sl",
    ];
    const WRAPPERS: [&str; 12] = [
        "textit",
        "textbf",
        "textsc",
        "textsf",
        "textrm",
        "textsl",
        "texttt",
        "emph",
        "nouppercase",
        "MakeUppercase",
        "uppercase",
        "textup",
    ];
    let chars: Vec<char> = latex.chars().collect();
    let mut out = String::new();
    let mut unknown = false;
    let mut i = 0;
    // `{}` after a command ends its name.
    let skip_empty = |i: &mut usize| {
        if chars.get(*i) == Some(&'{') && chars.get(*i + 1) == Some(&'}') {
            *i += 2;
        }
    };
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '\\' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '@') {
                    i += 1;
                }
                if i == start {
                    // A character on its own: `\%`, `\&`, `\ `…
                    if let Some(&c) = chars.get(i) {
                        out.push(if c == ',' || c == ';' { ' ' } else { c });
                        i += 1;
                    }
                    continue;
                }
                let name: String = chars[start..i].iter().collect();
                let field = match name.as_str() {
                    "thepage" => Some("{page}"),
                    "leftmark" | "rightmark" => Some("{section}"),
                    "deckertitle" | "@title" => Some("{title}"),
                    "deckerauthors" | "@author" => Some("{authors}"),
                    "textbackslash" => Some("\\"),
                    "textasciicircum" => Some("^"),
                    "textasciitilde" => Some("~"),
                    "textendash" => Some("–"),
                    "textemdash" => Some("—"),
                    _ => None,
                };
                if let Some(field) = field {
                    out.push_str(field);
                    skip_empty(&mut i);
                    continue;
                }
                if name == "pageref" {
                    if chars.get(i) == Some(&'*') {
                        i += 1;
                    }
                    let end = chars[i..].iter().position(|&c| c == '}').map(|n| i + n + 1).unwrap_or(chars.len());
                    let label: String = chars[i..end].iter().filter(|c| !matches!(c, '{' | '}')).collect();
                    if label.trim() == "LastPage" {
                        out.push_str("{pages}");
                    } else {
                        unknown = true;
                    }
                    i = end;
                    continue;
                }
                if SWITCHES.contains(&name.as_str()) {
                    skip_empty(&mut i);
                    while chars.get(i) == Some(&' ') {
                        i += 1;
                    }
                } else if !WRAPPERS.contains(&name.as_str()) {
                    unknown = true;
                }
            }
            '{' | '}' => {}
            '~' => out.push(' '),
            '-' if chars.get(i) == Some(&'-') && chars.get(i + 1) == Some(&'-') => {
                out.push('—');
                i += 2;
            }
            '-' if chars.get(i) == Some(&'-') => {
                out.push('–');
                i += 1;
            }
            '\n' | '\r' | '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    (out.split_whitespace().collect::<Vec<_>>().join(" "), unknown)
}

/// The page style: the running head and foot with fancyhdr, else the
/// class's `plain` or `empty`.
fn running_setup(layout: &Layout) -> String {
    let (h, f) = (&layout.header, &layout.footer);
    if h.is_empty() && f.is_empty() {
        return if layout.page_numbers { "\\pagestyle{plain}\n" } else { "\\pagestyle{empty}\n" }.into();
    }
    let texts = [&h.left, &h.center, &h.right, &f.left, &f.center, &f.right];
    let uses = |field: &str| texts.iter().any(|t| t.contains(field));
    let mut out = String::from("% The running head and foot.\n\\usepackage{fancyhdr}\n");
    if uses("{pages}") {
        out += "\\usepackage{lastpage}\n";
    }
    if uses("{title}") {
        out += "\\providecommand{\\deckertitle}{}\n";
    }
    if uses("{authors}") {
        out += "\\providecommand{\\deckerauthors}{}\n";
    }
    out += "\\pagestyle{fancy}\n\\fancyhf{}\n\\renewcommand{\\headrulewidth}{0pt}\n";
    if uses("{section}") {
        out += "\\renewcommand{\\sectionmark}[1]{\\markboth{#1}{}}\n";
    }
    for (command, running) in [("fancyhead", h), ("fancyfoot", f)] {
        // Two-sided: the left text at the inner edge, the right one at the
        // outer edge, of odd and even pages.
        let (left, right) = if layout.two_sided { ("LO,RE", "RO,LE") } else { ("L", "R") };
        for (side, text) in [(left, &running.left), ("C", &running.center), (right, &running.right)] {
            if !text.is_empty() {
                out += &format!("\\{command}[{side}]{{{}}}\n", running_latex(text));
            }
        }
    }
    if f.is_empty() && layout.page_numbers {
        out += "\\fancyfoot[C]{\\thepage{}}\n";
    }
    out += "% The first page, with the title, has no header.\n\\fancypagestyle{plain}{\\fancyhead{}}\n";
    if !layout.page_numbers {
        out += "% decker: page-numbers = no\n";
    }
    out
}

/// The LaTeX counter command of a symbol of a Typst numbering pattern.
/// How footnotes are numbered, where not 1, 2, 3: `\fnsymbol` for `*`.
pub(crate) fn footnote_setup(layout: &Layout) -> String {
    let style = match layout.footnote_numbering.trim().chars().next() {
        Some('*') => "fnsymbol",
        Some(symbol @ ('a' | 'A' | 'i' | 'I')) => counter_style(symbol),
        _ => return String::new(),
    };
    format!("\\renewcommand{{\\thefootnote}}{{\\{style}{{footnote}}}}\n")
}

fn counter_style(symbol: char) -> &'static str {
    match symbol {
        'a' => "alph",
        'A' => "Alph",
        'i' => "roman",
        'I' => "Roman",
        _ => "arabic",
    }
}

/// The symbols of a numbering pattern for three levels (`I.A.1`: I, A,
/// 1; the last one repeated) and whether it ends with a dot.
fn numbering_symbols(pattern: &str) -> ([char; 3], bool) {
    let pattern = pattern.trim();
    let dot = pattern.ends_with('.');
    let symbols: Vec<char> = pattern.chars().filter(|c| matches!(c, '1' | 'a' | 'A' | 'i' | 'I')).collect();
    let at = |i: usize| symbols.get(i).or(symbols.last()).copied().unwrap_or('1');
    ([at(0), at(1), at(2)], dot)
}

/// How the headings are numbered, when not 1.1: `\thesection` and the
/// rest, and a dot after the number.
fn numbering_setup(layout: &Layout, family: Family, chapters: bool) -> String {
    let pattern = layout.heading_numbering.trim();
    if pattern.is_empty() || pattern == "1.1" {
        return String::new();
    }
    let (symbols, dot) = numbering_symbols(pattern);
    let names: [&str; 3] =
        if chapters { ["chapter", "section", "subsection"] } else { ["section", "subsection", "subsubsection"] };
    let mut out = format!("% decker: heading-numbering = {}\n", one_line(pattern));
    if symbols != ['1'; 3] {
        for (i, name) in names.iter().enumerate() {
            let within = if i == 0 { String::new() } else { format!("\\the{}.", names[i - 1]) };
            out += &format!("\\renewcommand{{\\the{name}}}{{{within}\\{}{{{name}}}}}\n", counter_style(symbols[i]));
        }
    }
    if dot {
        out += match family {
            Family::Koma => "\\renewcommand*{\\autodot}{.}\n",
            Family::Memoir => "\\setsecnumformat{\\csname the#1\\endcsname.\\quad}\n",
            Family::Standard => {
                "\\makeatletter\n\\renewcommand\\@seccntformat[1]{\\csname the#1\\endcsname.\\quad}\n\\makeatother\n"
            }
        };
    }
    out
}

/// The labels of numbered lists at their four depths, as the layout
/// numbers them (`\labelenumii` is `(\alph{enumii})` for `(1)(a)`).
pub(crate) fn enumerate_labels(layout: &Layout) -> String {
    let (prefix, symbols, suffix) = layout.list_label_parts();
    let escape = |text: &str| text.replace('\\', "").replace(['{', '}'], "");
    let mut out = String::from("% Numbered lists.\n");
    for (depth, counter) in ["i", "ii", "iii", "iv"].iter().enumerate() {
        let symbol = symbols.get(depth).or(symbols.last()).copied().unwrap_or('1');
        out += &format!(
            "\\renewcommand{{\\labelenum{counter}}}{{{}\\{}{{enum{counter}}}{}}}\n",
            escape(&prefix),
            counter_style(symbol),
            escape(&suffix)
        );
    }
    out
}

/// Adds lines to a text, ending them with a line break.
fn push_block(out: &mut String, block: &str) {
    let block = block.trim_matches(['\n', '\r']);
    if !block.trim().is_empty() {
        out.push_str(block);
        out.push('\n');
    }
}

/// The preamble lines that set the text font.
fn font_setup(font: Option<&str>) -> String {
    let Some(font) = font else {
        return "% decker: font = default\n".into();
    };
    match font_entry(font) {
        Some(entry) => {
            let mut out = format!("\\usepackage[T1]{{fontenc}}\n{}\n", entry.setup);
            if entry.name != font {
                out += &format!("% decker: font = {font}\n");
            }
            out
        }
        None => format!(
            "% The font \"{font}\" has no pdfLaTeX package known here: pdfLaTeX keeps its default font.\n\
             % XeLaTeX and LuaLaTeX load it by its name with fontspec.\n\
             \\usepackage{{iftex}}\n\
             \\ifPDFTeX\\else\n  \\usepackage{{fontspec}}\n  \\setmainfont{{{font}}}\n\\fi\n"
        ),
    }
}

/// The preamble lines that set the size and the font of the headings.
fn heading_setup(layout: &Layout, family: Family, size: f64, line: f64) -> String {
    let mut out = String::new();
    let defaults = Layout::default();
    let spaced = (layout.heading_above - defaults.heading_above).abs() > 0.005
        || (layout.heading_below - defaults.heading_below).abs() > 0.005;
    if spaced {
        out += &format!("% decker: heading-above = {}\n", num(layout.heading_above, 2));
        out += &format!("% decker: heading-below = {}\n", num(layout.heading_below, 2));
    }
    let mut switch = String::new();
    if let Some(font) = layout.heading_font.as_deref().map(one_line).filter(|f| !f.is_empty()) {
        out += &format!("% decker: heading-font = {font}\n");
        match font_entry(&font) {
            Some(FontEntry { nfss: Some(code), .. }) => switch = format!("\\fontfamily{{{code}}}\\selectfont"),
            Some(FontEntry { sans: true, .. }) => switch = "\\sffamily".into(),
            _ => out += &format!("% The font \"{font}\" of the headings is not known here: they keep the text font.\n"),
        }
    }
    let style = |size: f64| {
        format!("\\normalfont{switch}\\fontsize{{{}}}{{{}}}\\selectfont\\bfseries", bp(size), bp(1.2 * size))
    };
    let names = ["section", "subsection", "subsubsection"];
    // With chapters, the first size is the chapters' and sections take the second.
    let h = layout.heading_sizes;
    let sizes = if layout.chapters { [h[1], h[2], h[2]] } else { h };
    match family {
        Family::Standard => {
            let mut spaces = [
                ("-3.5ex \\@plus -1ex \\@minus -.2ex".to_string(), "2.3ex \\@plus .2ex".to_string()),
                ("-3.25ex \\@plus -1ex \\@minus -.2ex".to_string(), "1.5ex \\@plus .2ex".to_string()),
                ("-3.25ex \\@plus -1ex \\@minus -.2ex".to_string(), "1.5ex \\@plus .2ex".to_string()),
            ];
            if spaced {
                // The layout's spaces are between the heading and the
                // text around it; LaTeX's skips are between their lines.
                for (i, space) in spaces.iter_mut().enumerate() {
                    let heading = sizes[i];
                    let before = (layout.heading_above + CAP * heading - 1.2 * heading).max(1.0);
                    let after = (layout.heading_below + CAP * size - line).max(1.0);
                    *space =
                        (format!("-{} \\@plus -1ex \\@minus -.2ex", bp(before)), format!("{} \\@plus .2ex", bp(after)));
                }
            }
            out += "\\makeatletter\n";
            for (i, name) in names.iter().enumerate() {
                out += &format!(
                    "\\renewcommand\\{name}{{\\@startsection{{{name}}}{{{}}}{{\\z@}}{{{}}}{{{}}}{{{}}}}}\n",
                    i + 1,
                    spaces[i].0,
                    spaces[i].1,
                    style(sizes[i])
                );
            }
            out += "\\makeatother\n";
        }
        Family::Koma => {
            if layout.chapters {
                out += &format!("\\setkomafont{{chapter}}{{{}}}\n", style(h[0]));
            }
            for (i, name) in names.iter().enumerate() {
                out += &format!("\\setkomafont{{{name}}}{{{}}}\n", style(sizes[i]));
            }
        }
        Family::Memoir => {
            if layout.chapters {
                out += &format!("\\renewcommand{{\\chaptitlefont}}{{{}}}\n", style(h[0]));
            }
            for (i, name) in ["sec", "subsec", "subsubsec"].iter().enumerate() {
                out += &format!("\\set{name}headstyle{{{}}}\n", style(sizes[i]));
            }
        }
    }
    out
}

/// A reader of LaTeX source: comments are skipped, `\%` and the like are
/// kept as they are, groups are read to their matching brace.
struct Scanner<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// Skips the rest of a line, with its end.
    fn skip_line(&mut self) {
        while let Some(c) = self.bump() {
            if c == '\n' {
                break;
            }
        }
    }

    /// Skips spaces, line ends and comments.
    fn skip_space(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.bump();
            } else if c == '%' {
                self.skip_line();
            } else {
                break;
            }
        }
    }

    /// The name of a command whose backslash was just read: its letters
    /// (`@` counts as one), or the one character of `\%`, `\\`.
    fn name(&mut self) -> String {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() || c == '@' {
                name.push(c);
                self.bump();
            } else {
                break;
            }
        }
        if name.is_empty() {
            if let Some(c) = self.bump() {
                name.push(c);
            }
        }
        name
    }

    /// What is between an opening delimiter (the next character) and the
    /// one that closes it, without its comments. A bracket only closes
    /// outside braces.
    fn delimited(&mut self, close: char) -> String {
        let mut inner = String::new();
        let mut depth = 0usize;
        self.bump();
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    inner.push(c);
                    if let Some(next) = self.bump() {
                        inner.push(next);
                    }
                }
                '%' => {
                    self.skip_line();
                    while self.peek().is_some_and(|c| c == ' ' || c == '\t') {
                        self.bump();
                    }
                }
                '{' => {
                    depth += 1;
                    inner.push(c);
                }
                '}' if close == '}' && depth == 0 => return inner,
                '}' => {
                    depth = depth.saturating_sub(1);
                    inner.push(c);
                }
                ']' if close == ']' && depth == 0 => return inner,
                _ => inner.push(c),
            }
        }
        inner
    }

    /// The group in braces that comes next, if one does.
    fn group(&mut self) -> Option<String> {
        let start = self.pos;
        self.skip_space();
        if self.peek() == Some('{') {
            Some(self.delimited('}'))
        } else {
            self.pos = start;
            None
        }
    }

    /// The optional argument in brackets that comes next, if one does.
    fn optional(&mut self) -> Option<String> {
        let start = self.pos;
        self.skip_space();
        if self.peek() == Some('[') {
            Some(self.delimited(']'))
        } else {
            self.pos = start;
            None
        }
    }

    /// The next argument as TeX takes it: a group, a command or one
    /// character.
    fn argument(&mut self) -> Option<String> {
        self.skip_space();
        match self.peek()? {
            '{' => Some(self.delimited('}')),
            '\\' => {
                self.bump();
                Some(format!("\\{}", self.name()))
            }
            c => {
                self.bump();
                Some(c.to_string())
            }
        }
    }

    /// The length that follows a register in a plain assignment
    /// (`\parindent=0pt`, `\parindent 1.5em`, `\textwidth=.8\paperwidth`).
    fn assigned(&mut self) -> String {
        while self.peek().is_some_and(|c| c == ' ' || c == '\t') {
            self.bump();
        }
        if self.peek() == Some('=') {
            self.bump();
        }
        let mut text = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | ' ' | '\t') {
                text.push(c);
                self.bump();
            } else if c == '\\' && !text.chars().any(|c| c.is_ascii_alphabetic()) {
                self.bump();
                text.push('\\');
                text += &self.name();
                break;
            } else {
                break;
            }
        }
        text
    }
}

/// The parts of a list separated by a character outside braces.
fn split_top(text: &str, separator: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                current.push(c);
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            '{' => {
                depth += 1;
                current.push(c);
            }
            '}' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            c if c == separator && depth == 0 => parts.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    parts.push(current);
    parts.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// A text without the braces that wrap all of it.
fn unbrace(text: &str) -> &str {
    let mut t = text.trim();
    while t.starts_with('{') && t.ends_with('}') && t.len() >= 2 {
        // The first brace must be the one the last closes.
        let mut depth = 0usize;
        let mut wraps = true;
        for (i, c) in t.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 && i + 1 < t.len() {
                        wraps = false;
                        break;
                    }
                }
                _ => {}
            }
        }
        if !wraps {
            break;
        }
        t = t[1..t.len() - 1].trim();
    }
    t
}

/// The key and the value of `key=value` (the value is empty for a bare
/// key).
fn key_value(item: &str) -> (String, String) {
    match item.split_once('=') {
        Some((k, v)) => (k.trim().to_string(), unbrace(v).to_string()),
        None => (item.trim().to_string(), String::new()),
    }
}

/// Whether the value of a key switches it on (`key`, `key=true`).
fn is_on(value: &str) -> bool {
    !matches!(value.trim(), "false" | "off" | "no")
}

/// The two numbers of a ratio (`2:3`).
fn ratio(value: &str) -> Option<(f64, f64)> {
    let (a, b) = value.split_once(':')?;
    let (a, b) = (a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?);
    (a > 0.0 && b > 0.0).then_some((a, b))
}

/// The margins on one axis as `geometry` completes them: from the two
/// margins, or one and the body, or the body alone, the rest shared in a
/// ratio.
fn complete(total: f64, first: Option<f64>, second: Option<f64>, body: Option<f64>, ratio: (f64, f64)) -> (f64, f64) {
    match (first, second, body) {
        (Some(a), Some(b), _) => (a, b),
        (Some(a), None, Some(t)) => (a, total - a - t),
        (None, Some(b), Some(t)) => (total - b - t, b),
        (Some(a), None, None) => (a, a * ratio.1 / ratio.0),
        (None, Some(b), None) => (b * ratio.0 / ratio.1, b),
        (None, None, t) => {
            let rest = total - t.unwrap_or(0.7 * total);
            (rest * ratio.0 / (ratio.0 + ratio.1), rest * ratio.1 / (ratio.0 + ratio.1))
        }
    }
}

/// What a class does when nothing more is said.
struct Look {
    /// A name for the layout, when the class is a known journal's.
    title: Option<&'static str>,
    /// The page, upright, in layout points.
    paper: (f64, f64),
    /// The width and height of the text.
    text: (f64, f64),
    left: f64,
    top: f64,
    columns: u8,
    gutter: f64,
    size: f64,
    /// The distance between baselines.
    baseline: f64,
    stretch: f64,
    indent: f64,
    font: Option<&'static str>,
}

impl Look {
    /// A text block centred across the page and a little above its
    /// middle, as journal classes print on office paper.
    fn centred(title: &'static str, paper: (f64, f64), text: (f64, f64), size: f64) -> Self {
        Self {
            title: Some(title),
            paper,
            text,
            left: (paper.0 - text.0) / 2.0,
            top: (paper.1 - text.1) * 0.45,
            columns: 1,
            gutter: 10.0 * PT,
            size,
            baseline: 1.2 * size * PT,
            stretch: 1.0,
            indent: size,
            font: None,
        }
    }
}

const A4: (f64, f64) = (210.0 * MM, 297.0 * MM);
const LETTER: (f64, f64) = (612.0, 792.0);

/// Whether the look of `class` is known here: its own `.cls` need not
/// be read.
pub(crate) fn has_journal_look(class: &str) -> bool {
    journal_look(class, &[]).is_some()
}

/// The approximate look of the journal classes known here, from their
/// options.
fn journal_look(class: &str, options: &[String]) -> Option<Look> {
    let has = |name: &str| options.iter().any(|o| o.trim() == name);
    let size = options.iter().find_map(|o| option_size(o));
    let paper = options.iter().find_map(|o| paper_size(o));
    let look = match class {
        "jfm" => Look { font: Some("TeX Gyre Termes"), ..Look::centred("JFM", A4, (384.0 * PT, 586.0 * PT), 10.0) },
        "elsarticle" => {
            let size = size.unwrap_or(10.0);
            let text = if has("5p") {
                (522.0, 682.0)
            } else if has("3p") {
                (468.0, 622.0)
            } else if has("1p") {
                (384.0, 562.0)
            } else {
                let (w, h, _, _) = article_text(A4.0 / PT, A4.1 / PT, nominal(size), false, false);
                (w, h)
            };
            let mut look = Look::centred("Elsevier article", A4, (text.0 * PT, text.1 * PT), size);
            look.baseline = baseline(size);
            if has("5p") || has("twocolumn") {
                look.columns = 2;
                look.gutter = if has("5p") { 18.0 * PT } else { 24.0 * PT };
            }
            if has("review") {
                look.stretch = 1.5;
            }
            if has("times") {
                look.font = Some("TeX Gyre Termes");
            }
            look
        }
        "revtex4" | "revtex4-1" | "revtex4-2" => {
            let paper = paper.unwrap_or(LETTER);
            let two = (has("reprint") || has("twocolumn")) && !has("onecolumn") && !has("preprint");
            let size = size.unwrap_or(if has("preprint") { 12.0 } else { 10.0 });
            let side = if two { 54.0 } else { 72.0 };
            let mut look = Look::centred("REVTeX", paper, (paper.0 - 2.0 * side, paper.1 - 144.0), size);
            look.top = 72.0;
            look.baseline = baseline(size);
            if two {
                look.columns = 2;
                look.gutter = 18.0;
            }
            if has("preprint") {
                look.stretch = 1.5;
            }
            look
        }
        "IEEEtran" => {
            let paper = paper.unwrap_or(LETTER);
            let size = size.unwrap_or(10.0);
            let mut look = Look::centred("IEEE", paper, (paper.0 - 90.0, paper.1 - 126.0), size);
            look.top = 54.0;
            if !has("onecolumn") {
                look.columns = 2;
                look.gutter = 12.0 * PT;
            }
            look.font = Some("TeX Gyre Termes");
            look
        }
        "svjour3" => {
            let two = has("twocolumn");
            let text = if two { (174.0 * MM, 234.0 * MM) } else { (119.0 * MM, 195.0 * MM) };
            let mut look = Look::centred("Springer journal", A4, text, 10.0);
            if two {
                look.columns = 2;
                look.gutter = 6.0 * MM;
            }
            look
        }
        "llncs" => Look::centred("Springer LNCS", A4, (122.0 * MM, 193.0 * MM), 10.0),
        // Astronomy & Astrophysics: a text 184 mm wide, in two columns.
        "aa" => {
            let paper = paper.unwrap_or(A4);
            let two = !has("referee") && !has("onecolumn");
            let width = if has("referee") { 0.75 * 184.0 * MM } else { 184.0 * MM };
            let mut look = Look::centred("A&A", paper, (width, 705.0 * PT), size.unwrap_or(10.0));
            look.top = (paper.1 - look.text.1) * 0.4;
            look.baseline = baseline(look.size);
            if two {
                look.columns = 2;
                look.gutter = 4.0 * MM;
            }
            look
        }
        // Monthly Notices of the RAS: a page of 210 by 276 mm.
        "mnras" => {
            let two = !has("onecolumn") && !has("referee");
            let paper = (210.0 * MM, 276.0 * MM);
            let mut look = Look::centred("MNRAS", paper, (508.0 * PT, 682.0 * PT), size.unwrap_or(9.0));
            look.left = 72.0 - 2.5 * 12.0 * PT;
            look.top = 72.0 - 4.0 * 12.0 * PT + (14.0 + 15.0) * PT;
            look.baseline = baseline(look.size);
            if two {
                look.columns = 2;
                look.gutter = 20.0 * PT;
            }
            look.font = Some("TeX Gyre Termes");
            look
        }
        "acmart" => {
            let two = has("sigconf") || has("sigplan") || has("sigchi");
            let size = size.unwrap_or(if two || has("manuscript") { 9.0 } else { 10.0 });
            let mut look = Look::centred("ACM", LETTER, (506.0 * PT, 676.0 * PT), size);
            if two {
                look.columns = 2;
                look.gutter = 24.0 * PT;
            }
            look.font = Some("Libertinus Serif");
            look
        }
        "amsart" | "amsproc" => Look::centred("AMS article", LETTER, (360.0 * PT, 584.0 * PT), size.unwrap_or(10.0)),
        "new-aiaa" | "aiaa-tc" => {
            let mut look = Look::centred("AIAA", LETTER, (468.0, 648.0), 10.0);
            look.top = 72.0;
            look.font = Some("TeX Gyre Termes");
            look
        }
        _ => return None,
    };
    Some(look)
}

/// The text block of `article` as its size files compute it, all in TeX
/// points: the text's width and height, `\oddsidemargin`, `\topmargin`.
fn article_text(
    paper_width: f64,
    paper_height: f64,
    nominal: u8,
    two_columns: bool,
    two_sided: bool,
) -> (f64, f64, f64, f64) {
    const INCH: f64 = 72.27;
    let (line, baseline) = match nominal {
        10 => (345.0, 12.0),
        11 => (360.0, 13.6),
        _ => (390.0, 14.5),
    };
    let room = paper_width - 2.0 * INCH;
    let line = if two_columns { 2.0 * line } else { line };
    let width = room.min(line).trunc();
    let lines = ((paper_height - 3.5 * INCH) / baseline).floor();
    let height = lines * baseline + f64::from(nominal);
    let share = if two_sided { 0.4 } else { 0.5 };
    let odd = (share * (paper_width - width) - INCH).trunc();
    let top = ((paper_height - 2.0 * INCH - 12.0 - 25.0 - height - 30.0) / 2.0).trunc();
    (width, height, odd, top)
}

/// The font of the headings a heading style asks for.
#[derive(Debug, Clone, PartialEq)]
enum HeadingFont {
    Sans,
    Nfss(String),
}

/// What `geometry` was told.
#[derive(Default)]
struct Geometry {
    used: bool,
    /// `pass`: the package leaves the class's page alone.
    pass: bool,
    left: Option<f64>,
    right: Option<f64>,
    top: Option<f64>,
    bottom: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    hscale: Option<f64>,
    vscale: Option<f64>,
    hratio: Option<(f64, f64)>,
    vratio: Option<(f64, f64)>,
    binding: f64,
}

/// The state of an import: what the class and the preamble said so far.
struct Importer<'a> {
    src: &'a str,
    notes: Vec<String>,
    class: Option<String>,
    options: Vec<String>,
    /// Where the class's line ends and where the preamble does.
    class_end: usize,
    /// The parts of the preamble that belong to the document (title,
    /// authors), not to the layout.
    dropped: Vec<(usize, usize)>,
    title: Option<&'static str>,
    look_font: Option<&'static str>,
    /// The page, upright.
    paper: (f64, f64),
    landscape: bool,
    two_sided: bool,
    title_page: bool,
    /// `leqno`: equation numbers at the left.
    equations_left: bool,
    /// How footnotes are numbered (`\thefootnote`).
    footnote_numbering: Option<String>,
    /// The word of `draftwatermark`, when it is used.
    watermark: Option<String>,
    columns: u8,
    columnsep: Option<f64>,
    default_gutter: f64,
    size: f64,
    baseline: f64,
    stretch: f64,
    // The lengths of LaTeX's page, in layout points.
    textwidth: f64,
    textheight: f64,
    oddsidemargin: f64,
    topmargin: f64,
    headheight: f64,
    headsep: f64,
    hoffset: f64,
    voffset: f64,
    geometry: Geometry,
    indent: f64,
    parskip: f64,
    justify: bool,
    /// `\usepackage[none]{hyphenat}`: no word hyphenated.
    hyphenate: bool,
    heading_numbers: bool,
    /// The counters redefined: `section` and the body of `\thesection`.
    numbered: Vec<(String, String)>,
    /// A dot after the numbers of headings.
    numbering_dot: bool,
    /// The labels of numbered lists redefined at each depth: what is
    /// before the numeral, its symbol, what is after.
    list_labels: Vec<Option<(String, char, String)>>,
    page_numbers: bool,
    line_numbers: bool,
    figure_name: String,
    table_name: String,
    roman_tables: bool,
    equations_by_section: bool,
    figures_by_section: bool,
    roman: Option<&'static str>,
    sans: Option<&'static str>,
    sans_text: bool,
    named_font: Option<String>,
    named_sans: Option<String>,
    heading_sizes: [Option<f64>; 3],
    heading_font: Option<HeadingFont>,
    header: Running,
    footer: Running,
    unknown_packages: Vec<String>,
}

impl<'a> Importer<'a> {
    /// The numbering pattern of numbered lists, from their labels
    /// redefined: the symbols of the depths, around them what the first
    /// has.
    fn list_numbering(&self) -> String {
        let Some(Some((prefix, _, suffix))) = self.list_labels.first() else { return "1.".into() };
        // LaTeX's own labels where they are not redefined.
        let defaults = ['1', 'a', 'i', 'A'];
        let symbols: Vec<char> = (0..3)
            .map(|i| self.list_labels.get(i).cloned().flatten().map_or(defaults[i], |(_, symbol, _)| symbol))
            .collect();
        Layout::list_pattern(prefix, &symbols, suffix)
    }

    /// The numbering pattern of the headings, from the counters redefined:
    /// `I.A.1` from `\Roman{section}`, `\Alph{subsection}`…
    fn heading_numbering(&self) -> String {
        let chapters = self.numbered.iter().any(|(name, _)| name == "chapter");
        let names: [&str; 3] =
            if chapters { ["chapter", "section", "subsection"] } else { ["section", "subsection", "subsubsection"] };
        let symbols: Vec<char> = names
            .iter()
            .map(|name| {
                let body = self.numbered.iter().rev().find(|(n, _)| n == name).map_or("", |(_, b)| b.as_str());
                let style = format!("{{{name}}}");
                [("\\Roman", 'I'), ("\\roman", 'i'), ("\\Alph", 'A'), ("\\alph", 'a')]
                    .iter()
                    .find(|(command, _)| body.contains(&format!("{command}{style}")))
                    .map_or('1', |(_, symbol)| *symbol)
            })
            .collect();
        let mut pattern = if symbols.iter().all(|c| *c == '1') {
            "1.1".to_string()
        } else if symbols[1] == symbols[2] {
            format!("{}.{}", symbols[0], symbols[1])
        } else {
            format!("{}.{}.{}", symbols[0], symbols[1], symbols[2])
        };
        if self.numbering_dot {
            pattern.push('.');
        }
        pattern
    }

    fn new(src: &'a str) -> Self {
        let mut importer = Self {
            src,
            notes: Vec::new(),
            class: None,
            options: Vec::new(),
            class_end: 0,
            dropped: Vec::new(),
            title: None,
            look_font: None,
            paper: LETTER,
            landscape: false,
            two_sided: false,
            watermark: None,
            title_page: false,
            equations_left: false,
            footnote_numbering: None,
            columns: 1,
            columnsep: None,
            default_gutter: 10.0 * PT,
            size: 10.0,
            baseline: 12.0 * PT,
            stretch: 1.0,
            textwidth: 0.0,
            textheight: 0.0,
            oddsidemargin: 0.0,
            topmargin: 0.0,
            headheight: 12.0 * PT,
            headsep: 25.0 * PT,
            hoffset: 0.0,
            voffset: 0.0,
            geometry: Geometry::default(),
            indent: 15.0 * PT,
            parskip: 0.0,
            justify: true,
            hyphenate: true,
            heading_numbers: true,
            numbered: Vec::new(),
            numbering_dot: false,
            list_labels: Vec::new(),
            page_numbers: true,
            line_numbers: false,
            figure_name: String::new(),
            table_name: String::new(),
            roman_tables: false,
            equations_by_section: false,
            figures_by_section: false,
            roman: None,
            sans: None,
            sans_text: false,
            named_font: None,
            named_sans: None,
            heading_sizes: [None; 3],
            heading_font: None,
            header: Running::default(),
            footer: Running::default(),
            unknown_packages: Vec::new(),
        };
        importer.set_class("article", &[]);
        importer
    }

    fn note(&mut self, note: String) {
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    /// The page as it is turned.
    fn page(&self) -> (f64, f64) {
        let (w, h) = self.paper;
        if self.landscape && w < h {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// Starts from what a class does with its options.
    fn set_class(&mut self, class: &str, options: &[String]) {
        let has = |name: &str| options.iter().any(|o| o.trim() == name || key_value(o) == (name.into(), "true".into()));
        let family = family(class);
        self.landscape = has("landscape");
        self.two_sided =
            has("twoside") || (matches!(class, "book" | "extbook" | "scrbook" | "memoir") && !has("oneside"));
        self.columns = if has("twocolumn") { 2 } else { 1 };
        self.equations_left = has("leqno");
        let untitled = has("notitlepage")
            || options.iter().any(|o| {
                let (key, value) = key_value(o);
                key == "titlepage" && !value.is_empty() && !is_on(&value) && value != "firstiscover"
            });
        self.title_page = family.is_some_and(|f| f != Family::Memoir)
            && !untitled
            && (has("titlepage") || options.iter().any(|o| key_value(o).0 == "titlepage") || titled_class(class));
        self.columnsep = None;
        self.stretch = 1.0;
        self.hoffset = 0.0;
        self.voffset = 0.0;
        self.headheight = 12.0 * PT;
        self.headsep = 25.0 * PT;
        if let Some(look) = journal_look(class, options) {
            self.title = look.title;
            self.look_font = look.font;
            self.paper = look.paper;
            self.columns = look.columns;
            self.default_gutter = look.gutter;
            self.size = look.size;
            self.baseline = look.baseline;
            self.stretch = look.stretch;
            self.indent = look.indent;
            self.textwidth = look.text.0;
            self.textheight = look.text.1;
            let (width, height) = self.page();
            let (left, top) = if self.landscape {
                ((width - look.text.0) / 2.0, (height - look.text.1) * 0.45)
            } else {
                (look.left, look.top)
            };
            self.oddsidemargin = left - 72.0;
            self.topmargin = top - 72.0 - self.headheight - self.headsep;
            return;
        }
        let koma = family == Some(Family::Koma);
        self.title = None;
        self.look_font = None;
        let paper = options.iter().find_map(|o| {
            let (key, value) = key_value(o);
            if key == "paper" {
                paper_size(&value)
            } else {
                paper_size(o)
            }
        });
        self.paper = paper.unwrap_or(if koma { A4 } else { LETTER });
        self.size = options.iter().find_map(|o| option_size(o)).unwrap_or(if koma { 11.0 } else { 10.0 });
        self.baseline = baseline(self.size);
        self.default_gutter = 10.0 * PT;
        let n = nominal(self.size);
        let (width, height) = self.page();
        if koma {
            // The type area of KOMA-Script: the page cut in DIV strips, one
            // above the text, two below, three shared between the sides.
            let div = options
                .iter()
                .find_map(|o| match key_value(o) {
                    (key, value) if key == "DIV" => value.parse::<f64>().ok(),
                    _ => None,
                })
                .filter(|d| *d >= 4.0)
                .unwrap_or(match n {
                    10 => 8.0,
                    11 => 10.0,
                    _ => 12.0,
                });
            self.textwidth = width * (1.0 - 3.0 / div);
            self.textheight = height * (1.0 - 3.0 / div);
            let left = if self.two_sided { width / div } else { 1.5 * width / div };
            self.oddsidemargin = left - 72.0;
            self.topmargin = height / div - 72.0 - self.headheight - self.headsep;
            self.indent = if has("parskip") || options.iter().any(|o| o.trim().starts_with("parskip=")) {
                0.0
            } else {
                self.size
            };
        } else {
            let (text_width, text_height, odd, top) =
                article_text(width / PT, height / PT, n, self.columns == 2, self.two_sided);
            self.textwidth = text_width * PT;
            self.textheight = text_height * PT;
            self.oddsidemargin = odd * PT;
            self.topmargin = top * PT;
            self.indent = match (self.columns, n) {
                (2, _) => self.size,
                (_, 10) => 15.0 * PT,
                (_, 11) => 17.0 * PT,
                _ => 1.5 * self.size,
            };
        }
    }

    /// A LaTeX length in layout points (`2.5cm`, `1.5em`, `.8\textwidth`,
    /// `10pt plus 2pt`).
    fn length(&self, text: &str) -> Option<f64> {
        let t = unbrace(text);
        let end = t
            .char_indices()
            .find(|(_, c)| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | ' ')))
            .map_or(t.len(), |(i, _)| i);
        let (number, rest) = t.split_at(end);
        let number: String = number.chars().filter(|c| !c.is_whitespace()).collect();
        let rest = rest.trim_start();
        let factor = match number.as_str() {
            "" | "+" => None,
            "-" => Some(-1.0),
            n => Some(n.parse::<f64>().ok()?),
        };
        if let Some(register) = rest.strip_prefix('\\') {
            let name: String = register.chars().take_while(|c| c.is_ascii_alphabetic() || *c == '@').collect();
            let (width, height) = self.page();
            let unit = match name.as_str() {
                "paperwidth" => width,
                "paperheight" => height,
                "textwidth" | "linewidth" | "hsize" => self.textwidth,
                "columnwidth" if self.columns == 2 => {
                    (self.textwidth - self.columnsep.unwrap_or(self.default_gutter)) / 2.0
                }
                "columnwidth" => self.textwidth,
                "textheight" => self.textheight,
                "baselineskip" => self.baseline,
                "parindent" => self.indent,
                "p@" => PT,
                "z@" => 0.0,
                _ => return None,
            };
            return Some(factor.unwrap_or(1.0) * unit);
        }
        let unit: String = rest.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase();
        let unit = unit.strip_prefix("true").unwrap_or(&unit);
        let value = factor?;
        let per = match unit {
            "pt" => PT,
            "bp" => 1.0,
            "mm" => MM,
            "cm" => 10.0 * MM,
            "in" => 72.0,
            "pc" => 12.0 * PT,
            "dd" => 1238.0 / 1157.0 * PT,
            "cc" => 12.0 * 1238.0 / 1157.0 * PT,
            "sp" => PT / 65536.0,
            "em" => self.size,
            "ex" => 0.43 * self.size,
            "" if value == 0.0 => 0.0,
            _ => return None,
        };
        Some(value * per)
    }

    /// A length, with a note when it cannot be read.
    fn length_of(&mut self, what: &str, text: &str) -> Option<f64> {
        let value = self.length(text);
        if value.is_none() {
            self.note(format!("The length \"{}\" given for {what} was not understood.", text.trim()));
        }
        value
    }

    /// The one or two lengths of a `geometry` value (`2cm`, `{2cm,3cm}`).
    fn lengths(&mut self, key: &str, value: &str) -> Vec<f64> {
        let what = format!("the geometry setting \"{key}\"");
        split_top(value, ',').iter().filter_map(|v| self.length_of(&what, v)).collect()
    }

    /// The settings of `geometry`, from the package's options or from
    /// `\geometry{…}`.
    fn geometry(&mut self, text: &str) {
        self.geometry.used = true;
        for item in split_top(text, ',') {
            let (key, value) = key_value(&item);
            if let Some(paper) = paper_size(&key) {
                self.paper = paper;
                continue;
            }
            match key.as_str() {
                "paper" | "papername" => match paper_size(&value) {
                    Some(paper) => self.paper = paper,
                    None => self.note(format!("The paper \"{value}\" is not known.")),
                },
                "landscape" => self.landscape = is_on(&value),
                "portrait" => self.landscape = !is_on(&value),
                "paperwidth" | "paperheight" | "papersize" => {
                    let v = self.lengths(&key, &value);
                    match (key.as_str(), v.as_slice()) {
                        ("paperwidth", [w]) => self.paper.0 = *w,
                        ("paperheight", [h]) => self.paper.1 = *h,
                        ("papersize", [w, h]) => self.paper = (*w, *h),
                        _ => {}
                    }
                    // An explicit page is not turned again.
                    if self.paper.0 > self.paper.1 {
                        self.landscape = false;
                    }
                }
                "margin" | "hmargin" | "vmargin" => {
                    let v = self.lengths(&key, &value);
                    let (first, second) = match v.as_slice() {
                        [a] => (*a, *a),
                        [a, b] => (*a, *b),
                        _ => continue,
                    };
                    let g = &mut self.geometry;
                    match key.as_str() {
                        "margin" => {
                            (g.left, g.right) = (Some(first), Some(first));
                            (g.top, g.bottom) = (Some(second), Some(second));
                        }
                        "hmargin" => (g.left, g.right) = (Some(first), Some(second)),
                        _ => (g.top, g.bottom) = (Some(first), Some(second)),
                    }
                }
                "left" | "lmargin" | "inner" => self.geometry.left = self.lengths(&key, &value).first().copied(),
                "right" | "rmargin" | "outer" => self.geometry.right = self.lengths(&key, &value).first().copied(),
                "top" | "tmargin" => self.geometry.top = self.lengths(&key, &value).first().copied(),
                "bottom" | "bmargin" => self.geometry.bottom = self.lengths(&key, &value).first().copied(),
                "width" | "totalwidth" | "textwidth" => {
                    self.geometry.width = self.lengths(&key, &value).first().copied()
                }
                "height" | "totalheight" | "textheight" => {
                    self.geometry.height = self.lengths(&key, &value).first().copied()
                }
                "total" | "text" | "body" => {
                    let v = self.lengths(&key, &value);
                    match v.as_slice() {
                        [a] => (self.geometry.width, self.geometry.height) = (Some(*a), Some(*a)),
                        [a, b] => (self.geometry.width, self.geometry.height) = (Some(*a), Some(*b)),
                        _ => {}
                    }
                }
                "scale" | "hscale" | "vscale" => {
                    let v: Vec<f64> = split_top(&value, ',').iter().filter_map(|v| v.parse().ok()).collect();
                    match (key.as_str(), v.as_slice()) {
                        ("scale", [s]) => (self.geometry.hscale, self.geometry.vscale) = (Some(*s), Some(*s)),
                        ("scale", [h, v]) => (self.geometry.hscale, self.geometry.vscale) = (Some(*h), Some(*v)),
                        ("hscale", [s]) => self.geometry.hscale = Some(*s),
                        ("vscale", [s]) => self.geometry.vscale = Some(*s),
                        _ => self.note(format!("The geometry setting \"{item}\" was not understood.")),
                    }
                }
                "hmarginratio" => self.geometry.hratio = ratio(&value),
                "vmarginratio" => self.geometry.vratio = ratio(&value),
                "marginratio" | "ratio" => {
                    let v: Vec<(f64, f64)> = split_top(&value, ',').iter().filter_map(|v| ratio(v)).collect();
                    if let Some(h) = v.first() {
                        self.geometry.hratio = Some(*h);
                    }
                    if let Some(v) = v.get(1) {
                        self.geometry.vratio = Some(*v);
                    }
                }
                "centering" if is_on(&value) => {
                    self.geometry.hratio = Some((1.0, 1.0));
                    self.geometry.vratio = Some((1.0, 1.0));
                }
                "hcentering" if is_on(&value) => self.geometry.hratio = Some((1.0, 1.0)),
                "vcentering" if is_on(&value) => self.geometry.vratio = Some((1.0, 1.0)),
                "twoside" => self.two_sided = is_on(&value),
                "twocolumn" => self.columns = if is_on(&value) { 2 } else { 1 },
                "onecolumn" => self.columns = if is_on(&value) { 1 } else { 2 },
                "columnsep" => self.columnsep = self.lengths(&key, &value).first().copied().or(self.columnsep),
                "bindingoffset" => self.geometry.binding = self.lengths(&key, &value).first().copied().unwrap_or(0.0),
                "pass" => self.geometry.pass = is_on(&value),
                "includehead" | "includefoot" | "includeheadfoot" | "includeall" | "includemp" if is_on(&value) => {
                    self.note(format!(
                        "The geometry setting \"{key}\" counts the header or the footer in the text block: \
                         the top and bottom margins read here are a little too small."
                    ));
                }
                "headheight" | "headsep" | "footskip" | "head" | "foot" | "marginparwidth" | "marginparsep"
                | "marginpar" | "nohead" | "nofoot" | "noheadfoot" | "heightrounded" | "showframe" | "verbose"
                | "pdftex" | "xetex" | "luatex" | "dvips" | "dvipdfm" | "dvipdfmx" | "reset" | "centering"
                | "hcentering" | "vcentering" | "includehead" | "includefoot" | "includeheadfoot" | "includeall"
                | "includemp" | "ignoreall" | "ignorehead" | "ignorefoot" | "ignoreheadfoot" | "showcrop"
                | "footnotesep" | "nomarginpar" | "reversemarginpar" | "asymmetric" | "oneside" => {}
                _ => self.note(format!("The geometry setting \"{item}\" was not understood.")),
            }
        }
    }

    /// `\setlength`, `\addtolength` or a plain assignment of a length.
    fn set_length(&mut self, name: &str, value: &str, add: bool) {
        let name = unbrace(name).trim_start_matches('\\').to_string();
        let known = [
            "parindent",
            "parskip",
            "columnsep",
            "textwidth",
            "textheight",
            "oddsidemargin",
            "topmargin",
            "headheight",
            "headsep",
            "hoffset",
            "voffset",
            "paperwidth",
            "paperheight",
            "pdfpagewidth",
            "pdfpageheight",
        ];
        if !known.contains(&name.as_str()) {
            // The lengths a layout has no room for go without a word when
            // they are of the usual kind.
            let quiet = [
                "evensidemargin",
                "footskip",
                "marginparwidth",
                "marginparsep",
                "marginparpush",
                "topskip",
                "columnseprule",
                "tabcolsep",
                "arraycolsep",
                "fboxsep",
                "fboxrule",
                "arrayrulewidth",
                "floatsep",
                "textfloatsep",
                "intextsep",
                "abovecaptionskip",
                "belowcaptionskip",
                "bibsep",
                "itemsep",
                "parsep",
                "topsep",
                "unitlength",
                "emergencystretch",
                "footnotesep",
                "jot",
                "mathindent",
                "abovedisplayskip",
                "belowdisplayskip",
                "headwidth",
            ];
            if !quiet.contains(&name.as_str()) && self.is_standard() {
                self.note(format!("The length \\{name} is not part of a layout: its setting is left out."));
            }
            return;
        }
        let Some(value) = self.length_of(&format!("\\{name}"), value) else { return };
        // geometry lays the page out when it is loaded: a length of the
        // body set afterwards (as a journal's class does after
        // `\usepackage[a4paper]{geometry}`) changes the page it gave.
        let body = ["textwidth", "textheight", "oddsidemargin", "topmargin", "hoffset", "voffset"];
        if body.contains(&name.as_str()) && self.geometry.used && !self.geometry.pass {
            let (width, height) = self.page();
            let m = self.geometry_margins();
            self.textwidth = width - m.left - m.right;
            self.textheight = height - m.top - m.bottom;
            self.oddsidemargin = m.left - 72.0 - self.hoffset;
            self.topmargin = m.top - 72.0 - self.voffset - self.headheight - self.headsep;
            self.geometry = Geometry::default();
        }
        let slot = match name.as_str() {
            "parindent" => &mut self.indent,
            "parskip" => &mut self.parskip,
            "columnsep" => self.columnsep.get_or_insert(self.default_gutter),
            "textwidth" => &mut self.textwidth,
            "textheight" => &mut self.textheight,
            "oddsidemargin" => &mut self.oddsidemargin,
            "topmargin" => &mut self.topmargin,
            "headheight" => &mut self.headheight,
            "headsep" => &mut self.headsep,
            "hoffset" => &mut self.hoffset,
            "voffset" => &mut self.voffset,
            "paperwidth" | "pdfpagewidth" => &mut self.paper.0,
            _ => &mut self.paper.1,
        };
        *slot = if add { *slot + value } else { value };
    }

    /// A fancyhdr command: `\fancyhead[LO,RE]{text}`, `\lhead{text}`…
    /// The pages printed on one side (the odd ones) are the ones read.
    fn running(&mut self, command: &str, places: &str, text: &str) {
        let (text, unknown) = running_text(text);
        if unknown {
            self.note(format!(
                "A command in the running head or foot is not understood: check \"{text}\" in the layout's header and footer."
            ));
        }
        let mut set = |head: bool, side: char| {
            let running = if head { &mut self.header } else { &mut self.footer };
            match side {
                'L' => running.left = text.clone(),
                'C' => running.center = text.clone(),
                _ => running.right = text.clone(),
            }
        };
        match command {
            "lhead" => set(true, 'L'),
            "chead" => set(true, 'C'),
            "rhead" => set(true, 'R'),
            "lfoot" => set(false, 'L'),
            "cfoot" => set(false, 'C'),
            "rfoot" => set(false, 'R'),
            _ => {
                let places = places.to_uppercase();
                let mut any = false;
                for place in places.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    // Even pages only: a two-sided layout, which is not kept.
                    if place.contains('E') && !place.contains('O') {
                        any = true;
                        continue;
                    }
                    let heads: &[bool] = match (command, place.contains('H'), place.contains('F')) {
                        ("fancyhead", ..) => &[true],
                        ("fancyfoot", ..) => &[false],
                        (_, true, false) => &[true],
                        (_, false, true) => &[false],
                        _ => &[true, false],
                    };
                    let sides: Vec<char> = place.chars().filter(|c| matches!(c, 'L' | 'C' | 'R')).collect();
                    let sides = if sides.is_empty() { vec!['L', 'C', 'R'] } else { sides };
                    for &head in heads {
                        for &side in &sides {
                            set(head, side);
                        }
                    }
                    any = true;
                }
                if !any {
                    let heads: &[bool] = match command {
                        "fancyhead" => &[true],
                        "fancyfoot" => &[false],
                        _ => &[true, false],
                    };
                    for &head in heads {
                        for side in ['L', 'C', 'R'] {
                            set(head, side);
                        }
                    }
                }
            }
        }
    }

    fn is_standard(&self) -> bool {
        self.class.as_deref().is_none_or(|c| family(c).is_some())
    }

    /// One package of a `\usepackage` line.
    fn package(&mut self, name: &str, options: &str) {
        let options_list = split_top(options, ',');
        let has = |key: &str| options_list.iter().any(|o| key_value(o).0 == key && is_on(&key_value(o).1));
        match name {
            "geometry" => self.geometry(options),
            "setspace" => {
                if has("onehalfspacing") {
                    self.spacing("onehalfspacing");
                } else if has("doublespacing") {
                    self.spacing("doublespacing");
                }
            }
            "parskip" => {
                if !has("indent") {
                    self.indent = 0.0;
                }
            }
            "hyphenat" => {
                if has("none") {
                    self.hyphenate = false;
                }
            }
            "ragged2e" => {
                if has("document") {
                    self.justify = false;
                }
            }
            "fullpage" => {
                let margin = if has("cm") { 15.0 * MM } else { 72.0 };
                self.geometry.used = true;
                let g = &mut self.geometry;
                (g.left, g.right, g.top, g.bottom) = (Some(margin), Some(margin), Some(margin), Some(margin));
            }
            "fancyhdr" | "lastpage" | "lineno" => {}
            "draftwatermark" => {
                // `\usepackage[text=DRAFT]{draftwatermark}`, or `DRAFT` by default.
                let text = split_top(options, ',')
                    .iter()
                    .map(|o| key_value(o))
                    .find(|(k, _)| k == "text")
                    .map_or_else(|| "DRAFT".to_string(), |(_, v)| running_text(unbrace(&v)).0);
                self.watermark = Some(text);
            }
            _ => {
                if let Some(entry) = FONTS.iter().find(|f| f.packages.contains(&name)) {
                    if entry.sans {
                        self.sans = Some(entry.name);
                        if has("sfdefault") || has("default") {
                            self.sans_text = true;
                        }
                    } else {
                        self.roman = Some(entry.name);
                    }
                } else if !QUIET_PACKAGES.contains(&name) && !self.unknown_packages.iter().any(|p| p == name) {
                    self.unknown_packages.push(name.to_string());
                }
            }
        }
    }

    /// The line spacing commands of `setspace`.
    fn spacing(&mut self, command: &str) {
        let n = usize::from(nominal(self.size) - 10);
        self.stretch = match command {
            "onehalfspacing" => [1.25, 1.213, 1.241][n],
            "doublespacing" => [1.667, 1.618, 1.655][n],
            _ => 1.0,
        };
    }

    /// What a heading style (the last argument of `\@startsection`, the
    /// format of `\titleformat`) says of the size and the font.
    fn heading_style(&mut self, level: Option<usize>, style: &str) {
        let mut sc = Scanner::new(style);
        while let Some(c) = sc.bump() {
            if c != '\\' {
                continue;
            }
            let name = sc.name();
            match name.as_str() {
                "fontsize" => {
                    let size = sc.argument().and_then(|a| self.length(&a));
                    sc.argument();
                    if let (Some(level), Some(size)) = (level, size) {
                        self.heading_sizes[level] = Some(size);
                    }
                }
                "fontfamily" => {
                    if let Some(code) = sc.argument() {
                        self.heading_font = Some(HeadingFont::Nfss(code.trim().to_string()));
                    }
                }
                "sffamily" | "textsf" => self.heading_font = Some(HeadingFont::Sans),
                "rmfamily" => self.heading_font = None,
                _ => {
                    let size = if name == "normalsize" {
                        Some(self.size)
                    } else {
                        size_command(&name, nominal(self.size)).map(|s| s * PT)
                    };
                    if let (Some(level), Some(size)) = (level, size) {
                        self.heading_sizes[level] = Some(size);
                    }
                }
            }
        }
    }

    /// `\renewcommand` and `\def` of the commands that carry a layout.
    fn redefine(&mut self, target: &str, body: &str) {
        let target = unbrace(target).trim_start_matches('\\');
        match target {
            "familydefault" => self.sans_text = body.contains("\\sfdefault"),
            "rmdefault" | "sfdefault" => {
                let code = unbrace(body);
                if let Some(entry) = FONTS.iter().find(|f| f.nfss == Some(code)) {
                    if target == "sfdefault" {
                        self.sans = Some(entry.name);
                    } else {
                        self.roman = Some(entry.name);
                    }
                }
            }
            "figurename" => self.figure_name = unbrace(body).trim().to_string(),
            "tablename" => self.table_name = unbrace(body).trim().to_string(),
            "thechapter" | "thesection" | "thesubsection" | "thesubsubsection" => {
                self.numbered.push((target.trim_start_matches("the").to_string(), body.to_string()));
            }
            "thefootnote" => {
                let symbol = match body {
                    b if b.contains("\\fnsymbol") => "*",
                    b if b.contains("\\alph") => "a",
                    b if b.contains("\\Alph") => "A",
                    b if b.contains("\\roman") => "i",
                    b if b.contains("\\Roman") => "I",
                    _ => "1",
                };
                self.footnote_numbering = Some(symbol.into());
            }
            "@seccntformat" | "autodot" => self.numbering_dot = body.contains('.'),
            "labelenumi" | "labelenumii" | "labelenumiii" | "labelenumiv" => {
                let body = unbrace(body);
                // `(\alph{enumii})`: what is around the numeral, and its style.
                if let Some(at) = body.find('\\') {
                    let after = body[at..].find('}').map_or(body.len(), |i| at + i + 1);
                    let symbol = match &body[at + 1..body[at..].find('{').map_or(at + 1, |i| at + i)] {
                        "alph" => 'a',
                        "Alph" => 'A',
                        "roman" => 'i',
                        "Roman" => 'I',
                        _ => '1',
                    };
                    let i = match target {
                        "labelenumi" => 0,
                        "labelenumii" => 1,
                        "labelenumiii" => 2,
                        _ => 3,
                    };
                    if self.list_labels.len() <= i {
                        self.list_labels.resize(i + 1, None);
                    }
                    self.list_labels[i] = Some((body[..at].to_string(), symbol, body[after..].to_string()));
                }
            }
            "thetable" => {
                self.roman_tables = body.contains("\\Roman");
                self.figures_by_section |= body.contains("\\thesection") || body.contains("\\thechapter");
            }
            "baselinestretch" => {
                if let Ok(stretch) = unbrace(body).parse::<f64>() {
                    self.stretch = stretch;
                }
            }
            "normalsize" => {
                let mut sc = Scanner::new(body);
                while let Some(c) = sc.bump() {
                    if c != '\\' {
                        continue;
                    }
                    let name = sc.name();
                    if name == "@setfontsize" {
                        sc.argument();
                    }
                    if name == "@setfontsize" || name == "fontsize" {
                        let size = sc.argument().and_then(|a| self.text_size(&a));
                        let skip = sc.argument().and_then(|a| self.text_size(&a));
                        if let Some(size) = size {
                            self.size = size;
                            self.baseline = skip.unwrap_or(1.2 * size);
                        }
                        break;
                    }
                }
            }
            "section" | "subsection" | "subsubsection" => {
                let level = ["section", "subsection", "subsubsection"].iter().position(|n| *n == target);
                let mut sc = Scanner::new(body);
                while let Some(c) = sc.bump() {
                    if c == '\\' && sc.name() == "@startsection" {
                        let arguments: Vec<String> = (0..6).filter_map(|_| sc.argument()).collect();
                        if let Some(style) = arguments.get(5) {
                            self.heading_style(level, style);
                        }
                        break;
                    }
                }
            }
            _ => {}
        }
    }

    /// A text size: a length, or one of the classes' names for one
    /// (`\@xpt`, `\@xiipt`).
    fn text_size(&self, text: &str) -> Option<f64> {
        let points = match unbrace(text) {
            "\\@viiipt" => 8.0,
            "\\@ixpt" => 9.0,
            "\\@xpt" => 10.0,
            "\\@xipt" => 10.95,
            "\\@xiipt" => 12.0,
            "\\@xivpt" => 14.4,
            "\\@xviipt" => 17.28,
            other => return self.length(other).or_else(|| other.parse::<f64>().ok().map(|v| v * PT)),
        };
        Some(points * PT)
    }

    /// A command of the preamble, its backslash and name just read.
    /// Returns `false` at `\begin{document}`.
    fn command(&mut self, sc: &mut Scanner, name: &str, start: usize) -> bool {
        match name {
            "documentclass" | "documentstyle" | "LoadClass" | "LoadClassWithOptions" => {
                let options = sc.optional().map(|o| split_top(&o, ',')).unwrap_or_default();
                let Some(class) = sc.group() else { return true };
                let class = class.trim().to_string();
                if name.starts_with("document") || self.class.is_none() {
                    self.set_class(&class, &options);
                    self.class = Some(class);
                    self.options = options;
                    self.class_end = sc.pos;
                }
            }
            "usepackage" | "RequirePackage" => {
                let options = sc.optional().unwrap_or_default();
                let names = sc.group().unwrap_or_default();
                for package in split_top(&names, ',') {
                    self.package(&package, &options);
                }
            }
            "geometry" => {
                if let Some(text) = sc.group() {
                    self.geometry(&text);
                }
            }
            // The margins again, from geometry's defaults; the paper stays.
            "newgeometry" => {
                if let Some(text) = sc.group() {
                    self.geometry = Geometry::default();
                    self.geometry(&text);
                }
            }
            "setlength" | "addtolength" => {
                let register = sc.argument().unwrap_or_default();
                let value = sc.argument().unwrap_or_default();
                self.set_length(&register, &value, name == "addtolength");
            }
            "parindent" | "parskip" | "columnsep" | "textwidth" | "textheight" | "oddsidemargin" | "topmargin"
            | "headheight" | "headsep" | "hoffset" | "voffset" | "paperwidth" | "paperheight" | "pdfpagewidth"
            | "pdfpageheight" => {
                let value = sc.assigned();
                if !value.trim().is_empty() {
                    self.set_length(name, &value, false);
                }
            }
            "linespread" | "setstretch" => {
                if let Some(Ok(stretch)) = sc.group().map(|v| v.trim().parse::<f64>()) {
                    self.stretch = stretch;
                }
            }
            "onehalfspacing" | "doublespacing" | "singlespacing" => self.spacing(name),
            "renewcommand" | "newcommand" | "providecommand" | "DeclareRobustCommand" => {
                let target = sc.argument().unwrap_or_default();
                while sc.optional().is_some() {}
                let body = sc.group().unwrap_or_default();
                self.redefine(&target, &body);
            }
            "def" | "gdef" | "edef" | "xdef" => {
                let target = sc.argument().unwrap_or_default();
                while sc.peek().is_some_and(|c| c != '{' && c != '\n') {
                    sc.bump();
                }
                let body = sc.group().unwrap_or_default();
                self.redefine(&target, &body);
            }
            "linenumbers" => self.line_numbers = true,
            // Counters numbered within sections (or chapters).
            "counterwithin" | "numberwithin" => {
                if sc.peek() == Some('*') {
                    sc.bump();
                }
                while sc.optional().is_some() {}
                let counter = sc.group().unwrap_or_default();
                let within = sc.group().unwrap_or_default();
                if matches!(within.trim(), "section" | "chapter") {
                    match counter.trim() {
                        "equation" => self.equations_by_section = true,
                        "figure" | "table" => self.figures_by_section = true,
                        _ => {}
                    }
                }
            }
            // Words set when the document starts (where babel sets its own).
            "AtBeginDocument" => {
                let body = sc.group().unwrap_or_default();
                let mut inner = Scanner::new(&body);
                // Whether the layout says all it does: then a class kept
                // as it is does not keep it in its preamble too.
                let mut known = true;
                while let Some(c) = inner.bump() {
                    if c == '\\' {
                        let name = inner.name();
                        if matches!(name.as_str(), "renewcommand" | "def" | "counterwithin" | "numberwithin") {
                            let at = inner.pos;
                            let target = inner.argument().unwrap_or_default();
                            inner.pos = at;
                            let target = unbrace(&target).trim_start_matches('\\').to_string();
                            known &= matches!(
                                target.as_str(),
                                "figurename" | "tablename" | "thetable" | "equation" | "figure" | "table" | "*"
                            );
                            self.command(&mut inner, &name, start);
                        } else {
                            known = false;
                        }
                    } else if !c.is_whitespace() {
                        known = false;
                    }
                }
                if known {
                    let rest = &self.src[sc.pos..];
                    let line_end = rest.find('\n').map_or(rest.len(), |i| i + 1);
                    if rest[..line_end].trim().is_empty() {
                        sc.pos += line_end;
                    }
                    self.dropped.push((start, sc.pos));
                }
            }
            "SetWatermarkText" => {
                if let Some(text) = sc.group() {
                    self.watermark = Some(running_text(&text).0);
                }
            }
            "SetWatermarkScale"
            | "SetWatermarkLightness"
            | "SetWatermarkAngle"
            | "SetWatermarkFontSize"
            | "SetWatermarkColor" => {
                sc.optional();
                sc.group();
            }
            "pagestyle" => {
                if let Some(style) = sc.group() {
                    self.page_numbers = style.trim() != "empty";
                }
            }
            "fancyhf" | "fancyhead" | "fancyfoot" | "lhead" | "chead" | "rhead" | "lfoot" | "cfoot" | "rfoot" => {
                let places = sc.optional().unwrap_or_default();
                // The old commands take the text of the even pages first.
                let text = sc.group().unwrap_or_default();
                self.running(name, &places, &text);
            }
            "fancypagestyle" => {
                // Another page style (the first page's): not the running one.
                sc.group();
                while sc.optional().is_some() {}
                sc.group();
            }
            "pagenumbering" => {
                if sc.group().is_some_and(|s| s.trim() == "gobble") {
                    self.page_numbers = false;
                }
            }
            "setcounter" => {
                let counter = sc.group().unwrap_or_default();
                let value = sc.group().unwrap_or_default();
                if counter.trim() == "secnumdepth" {
                    if let Ok(depth) = value.trim().parse::<i32>() {
                        self.heading_numbers = depth > 0;
                    }
                }
            }
            "raggedright" | "RaggedRight" => self.justify = false,
            "justifying" => self.justify = true,
            "twocolumn" => self.columns = 2,
            "onecolumn" => self.columns = 1,
            "setmainfont" | "setromanfont" | "setsansfont" => {
                sc.optional();
                if let Some(font) = sc.group().map(|f| one_line(&f)).filter(|f| !f.is_empty()) {
                    if name == "setsansfont" {
                        self.named_sans = Some(font);
                    } else {
                        self.named_font = Some(font);
                    }
                }
                sc.optional();
            }
            "titleformat" => {
                let target = sc.argument().unwrap_or_default();
                sc.optional();
                let style = sc.group().unwrap_or_default();
                let target = unbrace(&target).trim_start_matches('\\').to_string();
                let level = ["section", "subsection", "subsubsection"].iter().position(|n| *n == target);
                if level.is_some() {
                    self.heading_style(level, &style);
                }
            }
            "setkomafont" | "addtokomafont" => {
                let element = sc.group().unwrap_or_default();
                let style = sc.group().unwrap_or_default();
                let level = ["section", "subsection", "subsubsection"].iter().position(|n| *n == element.trim());
                if level.is_some() || matches!(element.trim(), "disposition" | "sectioning") {
                    self.heading_style(level, &style);
                }
            }
            "setsecheadstyle" | "setsubsecheadstyle" | "setsubsubsecheadstyle" => {
                let level =
                    ["setsecheadstyle", "setsubsecheadstyle", "setsubsubsecheadstyle"].iter().position(|n| *n == name);
                let style = sc.group().unwrap_or_default();
                self.heading_style(level, &style);
            }
            "KOMAoptions" => {
                for option in split_top(&sc.group().unwrap_or_default(), ',') {
                    self.koma_option(&option);
                }
            }
            "KOMAoption" => {
                let key = sc.group().unwrap_or_default();
                let value = sc.group().unwrap_or_default();
                self.koma_option(&format!("{}={}", key.trim(), value.trim()));
            }
            "input" | "include" => {
                let file = sc.group().unwrap_or_else(|| sc.assigned());
                self.note(format!("The file \"{}\" the preamble reads was not looked at.", file.trim()));
            }
            // What is done when the file exists is read as if it were there.
            "IfFileExists" => {
                sc.group();
                sc.skip_space();
                if sc.peek() == Some('{') {
                    sc.bump();
                }
            }
            "begin" => {
                if sc.group().is_some_and(|e| e.trim() == "document") {
                    return false;
                }
            }
            // The title block, and the authors of tracked changes (with
            // the colours decker gives them): the document's.
            _ if TITLE_COMMANDS.contains(&name)
                || name == "definechangesauthor"
                || (name == "definecolor" && self.src[sc.pos..].starts_with("{decker-")) =>
            {
                while sc.optional().is_some() || sc.group().is_some() {}
                // The rest of a line the command had to itself goes with it.
                let rest = &self.src[sc.pos..];
                let line_end = rest.find('\n').map_or(rest.len(), |i| i + 1);
                if rest[..line_end].trim().is_empty() {
                    sc.pos += line_end;
                }
                self.dropped.push((start, sc.pos));
            }
            _ => {}
        }
        true
    }

    /// An option of KOMA-Script given after the class.
    fn koma_option(&mut self, option: &str) {
        let (key, value) = key_value(option);
        match key.as_str() {
            "twocolumn" => self.columns = if is_on(&value) { 2 } else { 1 },
            "parskip" if is_on(&value) && value != "never" => self.indent = 0.0,
            "fontsize" => {
                if let Some(size) = option_size(option) {
                    self.size = size;
                    self.baseline = baseline(size);
                }
            }
            "paper" => {
                if let Some(paper) = paper_size(&value) {
                    self.paper = paper;
                }
            }
            _ => {}
        }
    }

    /// Reads the source up to `\begin{document}`; returns the preamble
    /// lines a journal's class keeps.
    fn read(&mut self) -> String {
        let mut sc = Scanner::new(self.src);
        let mut end = self.src.len();
        while let Some(c) = sc.peek() {
            match c {
                '%' => sc.skip_line(),
                '\\' => {
                    let start = sc.pos;
                    sc.bump();
                    let name = sc.name();
                    if sc.peek() == Some('*') && name.chars().all(|c| c.is_ascii_alphabetic()) {
                        sc.bump();
                    }
                    if !self.command(&mut sc, &name, start) {
                        end = start;
                        break;
                    }
                }
                // A group on its own (the body of a definition) is not read
                // as settings.
                '{' => {
                    sc.delimited('}');
                }
                _ => {
                    sc.bump();
                }
            }
        }
        self.kept_preamble(end)
    }

    /// The preamble lines a journal's class keeps: all of them but the
    /// title block and the comments.
    fn kept_preamble(&self, end: usize) -> String {
        let mut kept = String::new();
        let mut at = self.class_end.min(end);
        for &(from, to) in &self.dropped {
            if from >= at && to <= end {
                kept += &self.src[at..from];
                at = to;
            }
        }
        kept += &self.src[at..end];
        let lines: Vec<&str> = kept
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('%'))
            .collect();
        lines.join("\n")
    }

    /// The margins `geometry` works out from what it was told.
    fn geometry_margins(&self) -> Margins {
        let g = &self.geometry;
        let (width, height) = self.page();
        let across = width - g.binding;
        let sides = g.hratio.unwrap_or(if self.two_sided { (2.0, 3.0) } else { (1.0, 1.0) });
        let (left, right) = complete(across, g.left, g.right, g.width.or(g.hscale.map(|s| s * across)), sides);
        let (top, bottom) = complete(
            height,
            g.top,
            g.bottom,
            g.height.or(g.vscale.map(|s| s * height)),
            g.vratio.unwrap_or((2.0, 3.0)),
        );
        Margins { top, bottom, left: left + g.binding, right }
    }

    /// The margins LaTeX's own lengths give, with their offset of one
    /// inch from the corner of the page.
    fn latex_margins(&self) -> Margins {
        let (width, height) = self.page();
        let left = 72.0 + self.hoffset + self.oddsidemargin;
        let top = 72.0 + self.voffset + self.topmargin + self.headheight + self.headsep;
        Margins { top, bottom: height - top - self.textheight, left, right: width - left - self.textwidth }
    }

    /// The layout, once the preamble is read.
    fn finish(mut self, kept: String, markers: &Markers) -> (Layout, Vec<String>) {
        let class = self.class.clone();
        let standard = self.is_standard();
        let class_family = class.as_deref().and_then(family);
        let (width, height) = self.page();
        let by_geometry = self.geometry.used && !self.geometry.pass;
        let mut margins = if by_geometry { self.geometry_margins() } else { self.latex_margins() };
        if margins.left + margins.right >= width || margins.top + margins.bottom >= height {
            self.note("The margins read leave no room for the text: check them.".into());
        }
        for margin in [&mut margins.top, &mut margins.bottom, &mut margins.left, &mut margins.right] {
            *margin = round(margin.max(0.0), 2);
        }
        let columns = self.columns;
        let gutter =
            self.columnsep.unwrap_or(if columns == 2 { self.default_gutter } else { Layout::default().gutter });
        let size = self.size;
        let leading = (self.stretch * self.baseline / size - CAP).max(0.0);
        let indent = self.indent.max(0.0);
        if indent > 0.0 && self.parskip > 0.5 {
            self.note(
                "The paragraphs are both indented and spaced: a layout does one or the other, the indent is kept."
                    .into(),
            );
        }

        // The fonts.
        let sans_name = self.named_sans.clone().or(self.sans.map(String::from));
        let font = match markers.font.as_deref() {
            Some("default") => None,
            Some(font) => Some(font.to_string()),
            None if self.sans_text => Some(sans_name.clone().unwrap_or_else(|| "New Computer Modern Sans".into())),
            None => Some(
                self.named_font
                    .clone()
                    .or(self.roman.map(String::from))
                    .or(self.look_font.map(String::from))
                    .unwrap_or_else(|| "New Computer Modern".into()),
            ),
        };
        let heading_font = match (&markers.heading_font, self.heading_font.take()) {
            (Some(font), _) => Some(font.clone()),
            (None, Some(HeadingFont::Sans)) if !self.sans_text => {
                Some(sans_name.unwrap_or_else(|| "New Computer Modern Sans".into()))
            }
            (None, Some(HeadingFont::Nfss(code))) => {
                let entry = FONTS.iter().find(|f| f.nfss == Some(code.as_str()));
                if entry.is_none() {
                    self.note(format!(
                        "The font family \"{code}\" of the headings is not known: they keep the text font."
                    ));
                }
                entry.map(|f| f.name.to_string())
            }
            _ => None,
        };
        let n = nominal(size);
        // The headings of the standard classes: \Large, \large and the text size.
        let defaults =
            [size_command("Large", n).unwrap_or(size) * PT, size_command("large", n).unwrap_or(size) * PT, size];
        let mut heading_sizes = defaults;
        for (i, read) in self.heading_sizes.iter().enumerate() {
            heading_sizes[i] = round(read.unwrap_or(defaults[i]), 2);
        }
        // Chapters, as decker's export says: the sizes read are those of
        // sections. (A document's `\chapter`s are seen by its import.)
        let chapters = markers.chapters.unwrap_or(false);
        if chapters {
            let chapter = markers.chapter_size.unwrap_or(chapter_size(size));
            heading_sizes = [round(chapter, 2), heading_sizes[0], heading_sizes[1]];
        }

        // The class the LaTeX export goes back to.
        let latex_class = match class.as_deref() {
            None => {
                self.note(
                    "No \\documentclass was found: the settings were read over a 10 pt article on Letter paper.".into(),
                );
                None
            }
            Some(name) if standard => {
                let options: Vec<String> = self
                    .options
                    .iter()
                    .filter(|o| !is_layout_option(o) && !matches!(o.trim(), "final" | "onecolumn"))
                    .filter(|o| !(o.trim() == "oneside" && !has_chapters(name)))
                    .map(|o| o.trim().to_string())
                    .collect();
                // `report` stands for `article` when the export needed chapters.
                let chosen = name == "report" && markers.chapters == Some(true);
                if (name == "article" || chosen) && options.is_empty() {
                    None
                } else {
                    Some(LatexClass { name: name.to_string(), options, ..LatexClass::default() })
                }
            }
            Some(name) => {
                let mut journal = LatexClass {
                    name: name.to_string(),
                    options: self.options.iter().map(|o| o.trim().to_string()).collect(),
                    ..LatexClass::default()
                };
                journal.preamble = kept;
                Some(journal)
            }
        };

        // What the user should know.
        if let Some(name) = class.as_deref() {
            if self.title.is_some() {
                self.note(format!(
                    "The look of the class {name} is approximate here (page, margins, columns, size): \
                     the LaTeX export uses the class itself."
                ));
            } else if !standard {
                self.note(format!(
                    "The class {name} is not known here: its look is read from its options and its preamble \
                     as if it were article, and the LaTeX export uses the class itself."
                ));
            } else if !by_geometry && matches!(class_family, Some(Family::Koma | Family::Memoir)) {
                self.note(format!("The margins the class {name} sets by itself are approximate here."));
            }
        }
        if standard && !self.unknown_packages.is_empty() {
            let packages = self.unknown_packages.join(", ");
            self.note(if self.unknown_packages.len() == 1 {
                format!("The package {packages} is not understood as part of a layout: it is left out.")
            } else {
                format!("The packages {packages} are not understood as part of a layout: they are left out.")
            });
        }

        let name = markers.name.clone().unwrap_or_else(|| match (self.title, class.as_deref()) {
            (Some(title), _) => title.to_string(),
            (None, class) => {
                let class = class.unwrap_or("article");
                match paper_of(width, height) {
                    Some((paper, false)) => format!("{} {class}", paper.1),
                    Some((paper, true)) => format!("{} {class}, landscape", paper.1),
                    None => class.to_string(),
                }
            }
        });
        let defaults = Layout::default();
        // A footer that only numbers the pages is the layout's page numbers.
        let numbers_only = Running { center: "{page}".into(), ..Running::default() };
        let mut footer = std::mem::take(&mut self.footer);
        let mut page_numbers = markers.page_numbers.unwrap_or(self.page_numbers);
        if footer == numbers_only {
            footer = Running::default();
            page_numbers = true;
        }
        let list_numbering = self.list_numbering();
        let layout = Layout {
            name,
            width: round(width, 2),
            height: round(height, 2),
            margins,
            columns,
            gutter: round(gutter, 2),
            font,
            size: round(size, 2),
            leading: round(leading, 3),
            justify: self.justify,
            hyphenate: self.hyphenate,
            indent: round(indent, 2),
            heading_numbers: self.heading_numbers,
            heading_numbering: markers.heading_numbering.clone().unwrap_or_else(|| self.heading_numbering()),
            heading_font,
            heading_sizes,
            page_numbers,
            line_numbers: self.line_numbers,
            figure_name: self.figure_name,
            table_name: self.table_name,
            roman_tables: self.roman_tables,
            equations_by_section: self.equations_by_section,
            figures_by_section: self.figures_by_section,
            chapters,
            two_sided: self.two_sided,
            watermark: self.watermark.clone().unwrap_or_default(),
            title_page: self.title_page,
            equation_numbers_left: self.equations_left,
            list_numbering,
            footnote_numbering: self.footnote_numbering.clone().unwrap_or_else(|| "1".into()),
            header: self.header,
            footer,
            heading_above: markers.heading_above.unwrap_or(defaults.heading_above),
            heading_below: markers.heading_below.unwrap_or(defaults.heading_below),
            latex_class,
            ..defaults
        };
        (layout, self.notes)
    }
}

/// A number rounded to some decimals.
fn round(v: f64, decimals: i32) -> f64 {
    let scale = 10f64.powi(decimals);
    (v * scale).round() / scale
}

/// What the comment lines `% decker: key = value` of an exported
/// preamble say.
#[derive(Default)]
struct Markers {
    name: Option<String>,
    font: Option<String>,
    heading_font: Option<String>,
    heading_above: Option<f64>,
    heading_below: Option<f64>,
    page_numbers: Option<bool>,
    chapters: Option<bool>,
    chapter_size: Option<f64>,
    heading_numbering: Option<String>,
}

impl Markers {
    fn read(source: &str) -> Self {
        let mut markers = Self::default();
        for line in source.lines() {
            let Some(text) = line.trim().strip_prefix('%') else { continue };
            let Some(text) = text.trim_start_matches('%').trim().strip_prefix("decker:") else { continue };
            let Some((key, value)) = text.split_once('=') else { continue };
            let value = value.trim().to_string();
            if value.is_empty() {
                continue;
            }
            match key.trim() {
                "layout" => markers.name = Some(value),
                "font" => markers.font = Some(value),
                "heading-font" => markers.heading_font = Some(value),
                "heading-above" => markers.heading_above = value.parse().ok().filter(|v: &f64| *v >= 0.0),
                "heading-below" => markers.heading_below = value.parse().ok().filter(|v: &f64| *v >= 0.0),
                "page-numbers" => markers.page_numbers = Some(value != "no"),
                "chapters" => markers.chapters = Some(value != "no"),
                "chapter-size" => markers.chapter_size = value.parse().ok().filter(|v: &f64| *v > 0.0),
                "heading-numbering" => markers.heading_numbering = Some(value),
                _ => {}
            }
        }
        markers
    }
}

/// The layout a LaTeX source describes (a document or a template: what is
/// before `\begin{document}`; a preamble alone is read over `article`),
/// with what was not understood, one sentence each. A journal's or an
/// institution's class is kept in the layout with its preamble, for the
/// export to use as it is; the look is then an approximation.
pub fn from_latex(source: &str) -> Result<(Layout, Vec<String>), String> {
    if !source.contains('\\') {
        return Err("This does not look like LaTeX: no command was found.".into());
    }
    let markers = Markers::read(source);
    let mut importer = Importer::new(source);
    let kept = importer.read();
    let (layout, notes) = importer.finish(kept, &markers);
    Ok((built_in(layout, markers.name.as_deref()), notes))
}

/// decker's own export of one of its journal layouts (named so, with the
/// same class): that layout, with what the export writes for a journal's
/// class (the line numbers, the names and numbering of figures and
/// tables) as it is read; the class sets the rest, as decker's layout has
/// it.
fn built_in(layout: Layout, name: Option<&str>) -> Layout {
    let class = |l: &Layout| l.latex_class.as_ref().map(|c| c.name.trim().to_string());
    let Some(name) = name else { return layout };
    let found = deck_core::paper::presets()
        .into_iter()
        .find(|p| p.name == name && class(p).is_some_and(|c| family(&c).is_none()) && class(p) == class(&layout));
    match found {
        Some(preset) => Layout {
            latex_class: layout.latex_class,
            line_numbers: layout.line_numbers,
            figure_name: layout.figure_name,
            table_name: layout.table_name,
            roman_tables: layout.roman_tables,
            equations_by_section: layout.equations_by_section,
            figures_by_section: layout.figures_by_section,
            ..preset
        },
        None => layout,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn near(what: &str, got: f64, wanted: f64, tolerance: f64) {
        assert!((got - wanted).abs() <= tolerance, "{what}: {got} instead of {wanted}");
    }

    /// Everything LaTeX can say of a layout is the same in both.
    #[track_caller]
    fn same_look(got: &Layout, wanted: &Layout) {
        assert_eq!(got.name, wanted.name);
        near("width", got.width, wanted.width, 0.02);
        near("height", got.height, wanted.height, 0.02);
        near("top", got.margins.top, wanted.margins.top, 0.02);
        near("bottom", got.margins.bottom, wanted.margins.bottom, 0.02);
        near("left", got.margins.left, wanted.margins.left, 0.02);
        near("right", got.margins.right, wanted.margins.right, 0.02);
        assert_eq!(got.columns, wanted.columns);
        near("gutter", got.gutter, wanted.gutter, 0.02);
        assert_eq!(got.font, wanted.font);
        near("size", got.size, wanted.size, 0.01);
        near("leading", got.leading, wanted.leading, 0.002);
        assert_eq!(got.justify, wanted.justify);
        near("indent", got.indent, wanted.indent, 0.02);
        assert_eq!(got.heading_numbers, wanted.heading_numbers);
        assert_eq!(got.heading_font, wanted.heading_font);
        for i in 0..3 {
            near("heading size", got.heading_sizes[i], wanted.heading_sizes[i], 0.02);
        }
        assert_eq!(got.page_numbers, wanted.page_numbers);
        assert_eq!(got.line_numbers, wanted.line_numbers);
        assert_eq!(
            (&got.figure_name, &got.table_name, got.roman_tables),
            (&wanted.figure_name, &wanted.table_name, wanted.roman_tables)
        );
        assert_eq!(
            (got.equations_by_section, got.figures_by_section),
            (wanted.equations_by_section, wanted.figures_by_section)
        );
        assert_eq!(got.latex_class, wanted.latex_class);
        assert_eq!(got.chapters, wanted.chapters);
    }

    fn import(source: &str) -> (Layout, Vec<String>) {
        from_latex(source).expect("the source is read")
    }

    /// Layouts of many kinds, which use a standard class.
    fn varied() -> Vec<Layout> {
        let report = LatexClass { name: "report".into(), ..LatexClass::default() };
        vec![
            Layout::default(),
            Layout {
                name: "Letter, two columns".into(),
                width: 612.0,
                height: 792.0,
                margins: Margins { top: 54.0, bottom: 72.0, left: 45.0, right: 50.0 },
                columns: 2,
                gutter: 20.0,
                font: Some("Times New Roman".into()),
                size: 10.0,
                leading: 0.55,
                justify: false,
                indent: 12.0,
                heading_numbers: false,
                heading_font: Some("Helvetica".into()),
                heading_sizes: [13.0, 11.0, 10.0],
                page_numbers: false,
                ..Layout::default()
            },
            Layout {
                name: "A book's page".into(),
                width: 500.0,
                height: 700.0,
                margins: Margins { top: 60.5, bottom: 30.0, left: 55.25, right: 48.0 },
                font: Some("Some Unknown Font".into()),
                size: 10.5,
                leading: 1.0,
                indent: 15.75,
                heading_sizes: [24.0, 15.0, 12.5],
                chapters: true,
                line_numbers: true,
                figure_name: "Fig.".into(),
                table_name: "Tab.".into(),
                roman_tables: true,
                equations_by_section: true,
                figures_by_section: true,
                ..Layout::default()
            },
            Layout {
                name: "A5 on its side".into(),
                width: 595.28,
                height: 419.53,
                margins: Margins::all(40.0),
                font: Some("Libertinus Serif".into()),
                size: 12.0,
                leading: 0.8,
                gutter: 24.0,
                ..Layout::default()
            },
            Layout {
                name: "Technical report".into(),
                font: Some("TeX Gyre Pagella".into()),
                heading_font: Some("TeX Gyre Heros".into()),
                heading_numbers: false,
                latex_class: Some(report),
                two_sided: true,
                watermark: "Draft 50%".into(),
                title_page: true,
                ..Layout::default()
            },
            Layout {
                name: "KOMA".into(),
                font: Some("TeX Gyre Heros".into()),
                size: 9.0,
                latex_class: Some(LatexClass { name: "scrartcl".into(), ..LatexClass::default() }),
                equation_numbers_left: true,
                footnote_numbering: "*".into(),
                ..Layout::default()
            },
            Layout {
                name: "Memoir".into(),
                font: Some("New Computer Modern".into()),
                indent: 18.0,
                hyphenate: false,
                latex_class: Some(LatexClass { name: "memoir".into(), ..LatexClass::default() }),
                ..Layout::default()
            },
        ]
    }

    fn jfm() -> Layout {
        Layout {
            name: "JFM".into(),
            latex_class: Some(LatexClass {
                name: "jfm".into(),
                options: vec!["lineno".into()],
                preamble: "\\usepackage{graphicx}\n\\newcommand{\\Rey}{\\mathit{Re}}".into(),
            }),
            ..Layout::default()
        }
    }

    #[test]
    fn export_of_the_default_layout() {
        let expected = r"% decker: layout = A4 article
\RequirePackage{fix-cm}
\documentclass[11pt,a4paper]{article}
% The page and its margins (bp is the layout's point, 1/72 in).
\usepackage[paperwidth=595.28bp,paperheight=841.89bp,left=70.87bp,right=70.87bp,top=70.87bp,bottom=70.87bp]{geometry}
% decker: font = default
\linespread{1.0717}
\usepackage{parskip}
\makeatletter
\renewcommand\section{\@startsection{section}{1}{\z@}{-3.5ex \@plus -1ex \@minus -.2ex}{2.3ex \@plus .2ex}{\normalfont\fontsize{14bp}{16.8bp}\selectfont\bfseries}}
\renewcommand\subsection{\@startsection{subsection}{2}{\z@}{-3.25ex \@plus -1ex \@minus -.2ex}{1.5ex \@plus .2ex}{\normalfont\fontsize{12bp}{14.4bp}\selectfont\bfseries}}
\renewcommand\subsubsection{\@startsection{subsubsection}{3}{\z@}{-3.25ex \@plus -1ex \@minus -.2ex}{1.5ex \@plus .2ex}{\normalfont\fontsize{11bp}{13.2bp}\selectfont\bfseries}}
\makeatother
\pagestyle{plain}
";
        assert_eq!(to_latex(&Layout::default()), expected);
    }

    /// Headings numbered I, I.A, I.A.1 with a dot: the counters
    /// redefined, read back; from another preamble too.
    #[test]
    fn heading_numbering_styles() {
        let mut layout = Layout { heading_numbering: "I.A.1.".into(), ..Layout::default() };
        let source = to_latex(&layout);
        assert!(source.contains("\\renewcommand{\\thesection}{\\Roman{section}}\n"), "{source}");
        assert!(source.contains("\\renewcommand{\\thesubsection}{\\thesection.\\Alph{subsection}}\n"), "{source}");
        assert!(source.contains("\\renewcommand\\@seccntformat[1]{\\csname the#1\\endcsname.\\quad}"), "{source}");
        assert_eq!(import(&source).0.heading_numbering, "I.A.1.");
        // Chapters: the chapters' counter first.
        layout.chapters = true;
        let source = to_latex(&layout);
        assert!(source.contains("\\renewcommand{\\thechapter}{\\Roman{chapter}}\n"), "{source}");
        // Without decker's marks.
        let foreign = "\\documentclass{article}\n\\renewcommand{\\thesection}{\\Alph{section}}\n\\begin{document}\n";
        assert_eq!(import(foreign).0.heading_numbering, "A.1");
        // 1.1: nothing.
        assert!(!to_latex(&Layout::default()).contains("thesection"));
    }

    #[test]
    fn export_of_settings() {
        let layouts = varied();
        let two = to_latex(&layouts[1]);
        let lines: Vec<&str> = two.lines().collect();
        for expected in [
            r"\RequirePackage{fix-cm}",
            r"\documentclass[10pt,letterpaper,twocolumn]{article}",
            r"\usepackage[paperwidth=612bp,paperheight=792bp,left=45bp,right=50bp,top=54bp,bottom=72bp]{geometry}",
            r"\setlength{\columnsep}{20bp}",
            r"\usepackage[T1]{fontenc}",
            r"\IfFileExists{newtxtext.sty}{\usepackage{newtxtext,newtxmath}}{\usepackage{mathptmx}}",
            r"% decker: font = Times New Roman",
            r"\linespread{1.0205}",
            r"\raggedright",
            r"\setlength{\parindent}{12bp}",
            r"\setcounter{secnumdepth}{0}",
            r"% decker: heading-font = Helvetica",
            r"\pagestyle{empty}",
        ] {
            assert!(lines.contains(&expected), "no line {expected} in\n{two}");
        }
        assert!(two.contains(r"{\normalfont\fontfamily{phv}\selectfont\fontsize{13bp}{15.6bp}\selectfont\bfseries}"));
        // The indent is set after \raggedright, which clears it.
        assert!(two.find(r"\raggedright").unwrap() < two.find(r"\setlength{\parindent}").unwrap());

        let odd = to_latex(&layouts[2]);
        for expected in [
            r"\documentclass[11pt,notitlepage]{report}",
            r"% decker: chapters = yes",
            r"\renewcommand\normalsize{\@setfontsize\normalsize{10.5bp}{12.6bp}}",
            r"\normalsize",
            r"\linespread{1.3917}",
            r"  \setmainfont{Some Unknown Font}",
            r"\usepackage[paperwidth=500bp,paperheight=700bp,left=55.25bp,right=48bp,top=60.5bp,bottom=30bp,footskip=15bp]{geometry}",
        ] {
            assert!(odd.lines().any(|l| l == expected), "no line {expected} in\n{odd}");
        }
        assert!(odd.contains("fontspec"));

        let sideways = to_latex(&layouts[3]);
        assert!(sideways.contains("\\documentclass[12pt,a5paper,landscape]{article}\n"));
        assert!(sideways.contains("\\usepackage{libertinus}\n"));
        assert!(sideways.contains("\\setlength{\\columnsep}{24bp}\n"));

        let report = to_latex(&layouts[4]);
        assert!(report.contains("\\documentclass[11pt,a4paper,twoside]{report}\n"));
        assert!(report.contains("\\setcounter{secnumdepth}{-1}\n"));
        let koma = to_latex(&layouts[5]);
        assert!(
            koma.contains("\\documentclass[10pt,a4paper,leqno,parskip=half]{scrartcl}\n")
                && !koma.contains("{parskip}")
        );
        assert!(koma.contains("\\setkomafont{section}{\\normalfont\\fontsize{14bp}{16.8bp}\\selectfont\\bfseries}\n"));
        assert!(koma.contains("\\renewcommand{\\familydefault}{\\sfdefault}\n"));
        let memoir = to_latex(&layouts[6]);
        assert!(memoir.contains("\\setsubsecheadstyle{\\normalfont\\fontsize{12bp}{14.4bp}\\selectfont\\bfseries}\n"));
    }

    #[test]
    fn export_with_a_journal_class() {
        let expected = r"% decker: layout = JFM
\documentclass[lineno]{jfm}
% The class jfm sets the page, the margins and the fonts: nothing is overridden here.
\usepackage{graphicx}
\newcommand{\Rey}{\mathit{Re}}
";
        assert_eq!(to_latex(&jfm()), expected);
    }

    #[test]
    fn round_trips() {
        for layout in varied() {
            let (back, notes) = import(&to_latex(&layout));
            same_look(&back, &layout);
            assert!(notes.is_empty(), "{}: {notes:?}", layout.name);
        }
    }

    /// The layouts the document model offers (`deck_core::paper::presets`),
    /// not only the layouts made here: those of a standard class come back
    /// from their LaTeX as they were, for what the export writes.
    #[test]
    fn the_built_in_layouts_round_trip() {
        let mut checked = 0;
        for layout in deck_core::paper::presets() {
            if layout.latex_class.is_some() {
                continue;
            }
            let source = to_latex(&layout);
            let (back, notes) = import(&source);
            same_look(&back, &layout);
            assert!(notes.is_empty(), "{}: {notes:?}", layout.name);
            assert_eq!(to_latex(&back), source, "{}: a second export writes the same text", layout.name);
            checked += 1;
        }
        assert_eq!(checked, 4, "A4, US Letter, two columns, technical report");
    }

    #[test]
    fn the_built_in_layouts_keep_their_running_heads_and_heading_spaces() {
        for layout in deck_core::paper::presets().into_iter().filter(|l| l.latex_class.is_none()) {
            let source = to_latex(&layout);
            let (back, _) = import(&source);
            assert_eq!(back.header, layout.header, "{}:\n{source}", layout.name);
            assert_eq!(back.footer, layout.footer, "{}:\n{source}", layout.name);
            near("heading above", back.heading_above, layout.heading_above, 0.5);
            near("heading below", back.heading_below, layout.heading_below, 0.5);
        }
    }

    /// decker's JFM layout comes back from its own LaTeX as it is, not as
    /// the class's look is guessed from another source.
    #[test]
    fn the_built_in_journal_layout_round_trips() {
        let journals: Vec<Layout> = deck_core::paper::presets()
            .into_iter()
            .filter(|l| l.latex_class.as_ref().is_some_and(|c| family(&c.name).is_none()))
            .collect();
        assert!(journals.iter().any(|l| l.name == "JFM"));
        for layout in journals {
            let (back, _) = import(&to_latex(&layout));
            assert_eq!(back, layout, "{}", layout.name);
        }
        // Line numbers asked for come back too.
        let mut jfm = deck_core::paper::presets().into_iter().find(|l| l.name == "JFM").unwrap();
        jfm.line_numbers = true;
        assert!(import(&to_latex(&jfm)).0.line_numbers);
    }

    /// What the two descriptions of JFM do agree on: the class, the width
    /// of the text, its size.
    #[test]
    fn the_built_in_journal_layout_keeps_its_text_block() {
        let layout = deck_core::paper::presets().into_iter().find(|l| l.name == "JFM").unwrap();
        let (back, notes) = import(&to_latex(&layout));
        assert_eq!(back.latex_class, layout.latex_class);
        assert_eq!((back.name.as_str(), back.columns, back.size), ("JFM", 1, 10.0));
        // 32 picas: of TeX there (382.6), of PostScript in the built-in layout (384).
        near("text width", back.text_width(), layout.text_width(), 2.0);
        assert!(notes.len() == 1 && notes[0].contains("approximate"), "{notes:?}");
    }

    #[test]
    fn round_trip_of_a_journal_class() {
        let layout = jfm();
        let (back, notes) = import(&to_latex(&layout));
        assert_eq!(back.name, "JFM");
        assert_eq!(back.latex_class, layout.latex_class);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("approximate"));
        // A second export writes the same text.
        assert_eq!(to_latex(&back), to_latex(&layout));
    }

    #[test]
    fn line_spacing_goes_both_ways() {
        // LaTeX's single spacing at 10 pt: baselines 12 pt apart.
        let (single, _) = import("\\documentclass{article}");
        near("leading", single.leading, 1.2 * PT - CAP, 0.001);
        let (stretched, _) = import("\\documentclass[12pt]{article}\\linespread{1.3}");
        near("leading", stretched.leading, 1.3 * 14.5 * PT / 12.0 - CAP, 0.001);
        for source in [
            "\\documentclass[11pt]{article}\\usepackage{setspace}\\onehalfspacing",
            "\\documentclass[11pt]{article}\\usepackage[onehalfspacing]{setspace}",
            "\\documentclass[11pt]{article}\\usepackage{setspace}\\setstretch{1.213}",
            "\\documentclass[11pt]{article}\\renewcommand{\\baselinestretch}{1.213}",
        ] {
            let (layout, notes) = import(source);
            // One and a half times the text size between baselines.
            near("leading", layout.leading, 1.5 - CAP, 0.01);
            assert!(notes.is_empty(), "{notes:?}");
        }
        let (double, _) = import("\\documentclass{article}\\usepackage{setspace}\\doublespacing");
        near("leading", double.leading, 2.0 - CAP, 0.01);
    }

    #[test]
    fn the_margins_of_article() {
        // Letter, 10 pt: the text is 345 pt by 550 pt, \oddsidemargin 62 pt
        // and \topmargin 16 pt.
        let (letter, notes) = import("\\documentclass{article}\n\\begin{document}\nText\n\\end{document}");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(letter.name, "Letter article");
        assert_eq!((letter.width, letter.height), (612.0, 792.0));
        near("left", letter.margins.left, 72.0 + 62.0 * PT, 0.01);
        near("right", letter.margins.right, 612.0 - 72.0 - (62.0 + 345.0) * PT, 0.01);
        near("top", letter.margins.top, 72.0 + (16.0 + 12.0 + 25.0) * PT, 0.01);
        near("bottom", letter.margins.bottom, 792.0 - 72.0 - (16.0 + 12.0 + 25.0 + 550.0) * PT, 0.01);
        near("indent", letter.indent, 15.0 * PT, 0.01);
        assert_eq!(letter.size, 10.0);
        assert_eq!(letter.font.as_deref(), Some("New Computer Modern"));
        near("section", letter.heading_sizes[0], 14.4 * PT, 0.01);
        near("subsection", letter.heading_sizes[1], 12.0 * PT, 0.01);
        assert_eq!(letter.latex_class, None);

        // A4, 12 pt: 390 pt wide, centred; 43 lines of 14.5 pt.
        let (a4, _) = import("\\documentclass[a4paper,12pt]{article}");
        assert_eq!(a4.name, "A4 article");
        near("width", a4.width, 595.28, 0.01);
        let text = a4.width - a4.margins.left - a4.margins.right;
        near("text width", text, 390.0 * PT, 0.02);
        near("left and right", a4.margins.left, a4.margins.right, 1.0);
        near("text height", a4.height - a4.margins.top - a4.margins.bottom, (40.0 * 14.5 + 12.0) * PT, 0.02);
        near("indent", a4.indent, 18.0, 0.01);

        // Two columns fill the page up to one inch from its edges.
        let (two, _) = import("\\documentclass[a4paper,twocolumn]{article}");
        assert_eq!(two.columns, 2);
        near("text width", two.width - two.margins.left - two.margins.right, 452.0 * PT, 0.02);
        near("gutter", two.gutter, 10.0 * PT, 0.01);

        // LaTeX's lengths count from one inch off the corner of the page.
        let (set, notes) = import(
            "\\documentclass[a4paper]{article}\n\\setlength{\\oddsidemargin}{0pt}\n\\setlength\\textwidth{16cm}\n\
             \\topmargin=-1in \\headheight 0pt\\headsep=0pt\n\\addtolength{\\textheight}{2cm}\n\\hoffset=-5mm\n",
        );
        assert!(notes.is_empty(), "{notes:?}");
        near("left", set.margins.left, 72.0 - 5.0 * MM, 0.01);
        near("right", set.margins.right, 210.0 * MM - 72.0 + 5.0 * MM - 160.0 * MM, 0.01);
        near("top", set.margins.top, 0.0, 0.01);
        near("bottom", set.margins.bottom, 297.0 * MM - (598.0 * PT + 20.0 * MM), 0.01);
    }

    #[test]
    fn import_of_an_article_with_geometry() {
        let source = r"% A plain article
\documentclass[11pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[left=2.5cm, right=2cm, top=30mm, bottom=1in]{geometry} % the page
\usepackage{mathptmx}
\usepackage{amsmath,graphicx}
\usepackage{hyperref}
\setlength{\parindent}{1.5em}
\title{A study of 100\% of the cases}
\author{A. Author}
\begin{document}
\maketitle
\pagestyle{empty}
\end{document}
";
        let (layout, notes) = import(source);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(layout.name, "A4 article");
        near("width", layout.width, 595.28, 0.01);
        near("height", layout.height, 841.89, 0.01);
        near("left", layout.margins.left, 70.87, 0.01);
        near("right", layout.margins.right, 56.69, 0.01);
        near("top", layout.margins.top, 85.04, 0.01);
        near("bottom", layout.margins.bottom, 72.0, 0.01);
        assert_eq!(layout.columns, 1);
        assert_eq!(layout.font.as_deref(), Some("TeX Gyre Termes"));
        assert_eq!(layout.size, 11.0);
        near("leading", layout.leading, 13.6 * PT / 11.0 - CAP, 0.001);
        near("indent", layout.indent, 16.5, 0.01);
        assert!(layout.justify && layout.heading_numbers);
        // What follows \begin{document} is not read.
        assert!(layout.page_numbers);
        assert_eq!(layout.latex_class, None);
    }

    #[test]
    fn geometry_in_its_forms() {
        let margins = |settings: &str| {
            let (layout, notes) = import(&format!("\\documentclass[a4paper]{{article}}\n{settings}\n"));
            assert!(notes.is_empty(), "{settings}: {notes:?}");
            let m = layout.margins;
            [m.left / MM, m.right / MM, m.top / MM, m.bottom / MM].map(|v| (v * 10.0).round() / 10.0)
        };
        assert_eq!(margins(r"\usepackage[margin=2cm]{geometry}"), [20.0, 20.0, 20.0, 20.0]);
        assert_eq!(margins(r"\usepackage{geometry}\geometry{margin={1cm,3cm}}"), [10.0, 10.0, 30.0, 30.0]);
        assert_eq!(
            margins(r"\usepackage{geometry}\geometry{hmargin={1cm,3cm},vmargin=15mm}"),
            [10.0, 30.0, 15.0, 15.0]
        );
        assert_eq!(
            margins(r"\usepackage[inner=3cm,outer=2cm,tmargin=1cm,bmargin=4cm]{geometry}"),
            [30.0, 20.0, 10.0, 40.0]
        );
        // A text block alone is centred across, and shared 2:3 down the page.
        assert_eq!(margins(r"\usepackage[total={170mm,257mm}]{geometry}"), [20.0, 20.0, 16.0, 24.0]);
        assert_eq!(
            margins(r"\usepackage[textwidth=150mm,textheight=247mm,centering]{geometry}"),
            [30.0, 30.0, 25.0, 25.0]
        );
        assert_eq!(
            margins(r"\usepackage[left=3cm,textwidth=15cm,top=2cm,textheight=25cm]{geometry}"),
            [30.0, 30.0, 20.0, 27.0]
        );
        // One margin gives the other; nothing at all leaves 70 % of the page.
        assert_eq!(margins(r"\usepackage[left=25mm,top=20mm]{geometry}"), [25.0, 25.0, 20.0, 30.0]);
        assert_eq!(margins(r"\usepackage{geometry}"), [31.5, 31.5, 35.6, 53.5]);
        assert_eq!(
            margins(r"\usepackage[width=.8\paperwidth,height=0.8\paperheight]{geometry}"),
            [21.0, 21.0, 23.8, 35.6]
        );
        assert_eq!(margins(r"\usepackage{fullpage}"), [25.4, 25.4, 25.4, 25.4]);
        // geometry lays the page out when loaded: lengths set afterwards
        // change it.
        let (page, _) = import(
            "\\documentclass[a4paper]{article}\\usepackage[margin=2cm]{geometry}\\setlength{\\textwidth}{100mm}",
        );
        near("left", page.margins.left, 20.0 * MM, 0.01);
        near("right", page.margins.right, 90.0 * MM, 0.01);
        near("top", page.margins.top, 20.0 * MM, 0.01);

        let (page, notes) = import(
            "\\documentclass{article}\\usepackage[paperwidth=17cm, paperheight=24cm, margin=72.27pt, twocolumn, columnsep=1pc]{geometry}",
        );
        assert!(notes.is_empty(), "{notes:?}");
        near("width", page.width, 170.0 * MM, 0.01);
        near("height", page.height, 240.0 * MM, 0.01);
        near("left", page.margins.left, 72.0, 0.01);
        assert_eq!(page.columns, 2);
        near("gutter", page.gutter, 12.0 * PT, 0.01);
        assert_eq!(page.name, "article");

        let (sideways, _) = import("\\documentclass[landscape]{article}\\usepackage[a5paper,margin=1in]{geometry}");
        near("width", sideways.width, 210.0 * MM, 0.01);
        near("height", sideways.height, 148.0 * MM, 0.01);
        assert_eq!(sideways.name, "A5 article, landscape");

        let (_, notes) = import("\\documentclass{article}\\usepackage[margin=2furlong,foo=3]{geometry}");
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes[0].contains("2furlong") && notes[1].contains("foo=3"), "{notes:?}");
    }

    #[test]
    fn import_of_a_two_column_report() {
        let source = r"\documentclass[10pt,a4paper,twocolumn,twoside]{report}
\usepackage[top=2cm,bottom=2.5cm,inner=2cm,outer=1.5cm]{geometry}
\usepackage{palatino}
\usepackage[scaled]{helvet}
\usepackage{titlesec}
\usepackage{fancyhdr}
\usepackage{mystyle}
\setlength{\columnsep}{8mm}
\titleformat{\section}{\sffamily\Large\bfseries}{\thesection}{1em}{}
\titleformat*{\subsection}{\sffamily\fontsize{11pt}{13pt}\selectfont}
\setcounter{secnumdepth}{2}
\pagestyle{fancy}
\input{macros}
\begin{document}
";
        let (layout, notes) = import(source);
        assert_eq!(layout.name, "A4 report");
        assert_eq!(layout.columns, 2);
        near("gutter", layout.gutter, 8.0 * MM, 0.01);
        near("left", layout.margins.left, 20.0 * MM, 0.01);
        near("right", layout.margins.right, 15.0 * MM, 0.01);
        near("top", layout.margins.top, 20.0 * MM, 0.01);
        near("bottom", layout.margins.bottom, 25.0 * MM, 0.01);
        assert_eq!(layout.font.as_deref(), Some("TeX Gyre Pagella"));
        assert_eq!(layout.heading_font.as_deref(), Some("TeX Gyre Heros"));
        near("section", layout.heading_sizes[0], 14.4 * PT, 0.01);
        near("subsection", layout.heading_sizes[1], 11.0 * PT, 0.01);
        near("subsubsection", layout.heading_sizes[2], 10.0, 0.01);
        near("indent", layout.indent, 10.0, 0.01);
        assert!(layout.heading_numbers && layout.page_numbers);
        let class = layout.latex_class.clone().expect("the report class is kept");
        assert_eq!((class.name.as_str(), class.options.as_slice(), class.preamble.as_str()), ("report", &[][..], ""));
        assert!(layout.two_sided);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes[0].contains("macros"));
        assert!(notes[1].contains("mystyle"));
        assert!(to_latex(&layout).contains("\\documentclass[10pt,a4paper,twocolumn,twoside]{report}\n"));
    }

    #[test]
    fn import_of_a_jfm_template() {
        let source = r"% This is file JFM2esam.tex
% first release v1.0, 20th October 1996
\documentclass{jfm}
\usepackage{graphicx}
\usepackage{epstopdf, epsfig}

% See if the author has AMS Euler fonts installed.
\newtheorem{lemma}{Lemma}
\newcommand{\RomanNumeralCaps}[1]{\MakeUppercase{\romannumeral #1}}

\shorttitle{Guidelines for authors}
\shortauthor{A. N. Other, H.-C. Smith and J. Q. Public}

\title{Guidelines for authors and submission of manuscripts}

\author{A. N. Other\aff{1}
  \corresp{\email{jfm@damtp.cam.ac.uk}},
  H. - C. Smith\aff{1}
 \and J. Q. Public\aff{2}}

\affiliation{\aff{1}Journal of Fluid Mechanics Journals Office, 100\% of {Cambridge} % a comment
University Press\aff{2}DAMTP, Centre for Mathematical Sciences}

\begin{document}
\maketitle
\section{Introduction}
\end{document}
";
        let (layout, notes) = import(source);
        assert_eq!(layout.name, "JFM");
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("jfm") && notes[0].contains("approximate"));
        near("width", layout.width, 595.28, 0.01);
        assert_eq!(layout.columns, 1);
        assert_eq!(layout.size, 10.0);
        assert_eq!(layout.font.as_deref(), Some("TeX Gyre Termes"));
        near("text width", layout.width - layout.margins.left - layout.margins.right, 384.0 * PT, 0.02);
        let class = layout.latex_class.clone().expect("the class is kept");
        assert_eq!(class.name, "jfm");
        assert!(class.options.is_empty());
        assert_eq!(
            class.preamble,
            "\\usepackage{graphicx}\n\\usepackage{epstopdf, epsfig}\n\\newtheorem{lemma}{Lemma}\n\
             \\newcommand{\\RomanNumeralCaps}[1]{\\MakeUppercase{\\romannumeral #1}}"
        );
        let exported = to_latex(&layout);
        assert!(exported.starts_with("% decker: layout = JFM\n\\documentclass{jfm}\n"));
        assert!(!exported.contains("geometry") && !exported.contains("\\title"));
    }

    #[test]
    fn import_of_an_elsarticle_template() {
        let source = r"\documentclass[preprint,12pt,review]{elsarticle}
%% Use the option review to obtain double line spacing
%% \documentclass[preprint,review,12pt]{elsarticle}
\usepackage{amssymb}
\usepackage{lineno}
\journal{Nuclear Physics B}
\begin{document}
\begin{frontmatter}
\title{Title}
";
        let (layout, notes) = import(source);
        assert_eq!(layout.name, "Elsevier article");
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!(layout.size, 12.0);
        assert_eq!(layout.columns, 1);
        near("text width", layout.width - layout.margins.left - layout.margins.right, 390.0 * PT, 0.02);
        near("leading", layout.leading, 1.5 * 14.5 * PT / 12.0 - CAP, 0.001);
        let class = layout.latex_class.clone().expect("the class is kept");
        assert_eq!(class.options, ["preprint", "12pt", "review"]);
        assert_eq!(class.preamble, "\\usepackage{amssymb}\n\\usepackage{lineno}\n\\journal{Nuclear Physics B}");

        let (two, _) = import("\\documentclass[5p,times]{elsarticle}\\begin{document}");
        assert_eq!(two.columns, 2);
        assert_eq!(two.size, 10.0);
        assert_eq!(two.font.as_deref(), Some("TeX Gyre Termes"));
        near("gutter", two.gutter, 18.0 * PT, 0.01);
    }

    #[test]
    fn import_of_a_technical_report() {
        let source = r"\documentclass[12pt, a4paper]{scrreprt}
\usepackage[margin=25mm, bindingoffset=5mm]{geometry}
\usepackage{setspace}
\usepackage[parfill]{parskip}
\usepackage[sfdefault]{roboto}
\usepackage{booktabs, siunitx}
\onehalfspacing
\raggedright
\setcounter{secnumdepth}{0}
\setkomafont{section}{\normalfont\rmfamily\LARGE}
\renewcommand*{\familydefault}{\sfdefault}
\def\reportnumber{TR-2024-17}
\newcommand{\institute}[1]{\def\@institute{#1}\raggedleft\pagestyle{empty}}
\begin{document}
";
        let (layout, notes) = import(source);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(layout.name, "A4 scrreprt");
        near("left", layout.margins.left, 30.0 * MM, 0.01);
        near("right", layout.margins.right, 25.0 * MM, 0.01);
        near("top", layout.margins.top, 25.0 * MM, 0.01);
        assert_eq!(layout.font.as_deref(), Some("Roboto"));
        assert_eq!(layout.size, 12.0);
        near("leading", layout.leading, 1.241 * 14.5 * PT / 12.0 - CAP, 0.001);
        assert_eq!(layout.indent, 0.0);
        assert!(!layout.justify);
        assert!(!layout.heading_numbers);
        // The body of a definition is not read as settings.
        assert!(layout.page_numbers);
        near("section", layout.heading_sizes[0], 20.74 * PT, 0.01);
        assert_eq!(layout.heading_font, None);
        assert_eq!(layout.latex_class.as_ref().map(|c| c.name.as_str()), Some("scrreprt"));
        let exported = to_latex(&layout);
        assert!(exported.contains("\\documentclass[12pt,a4paper,parskip=half]{scrreprt}\n"));
        assert!(exported.contains("\\usepackage[sfdefault]{roboto}\n"));
        same_look(&import(&exported).0, &layout);
    }

    #[test]
    fn other_classes() {
        let (ieee, _) = import("\\documentclass[conference]{IEEEtran}\n\\IEEEoverridecommandlockouts\n");
        assert_eq!((ieee.name.as_str(), ieee.columns, ieee.width), ("IEEE", 2, 612.0));
        assert_eq!(ieee.latex_class.as_ref().unwrap().preamble, "\\IEEEoverridecommandlockouts");
        let (aps, _) = import("\\documentclass[aps,prl,reprint,amsmath]{revtex4-2}");
        assert_eq!((aps.name.as_str(), aps.columns, aps.size), ("REVTeX", 2, 10.0));
        let (preprint, _) = import("\\documentclass[aps,preprint]{revtex4-1}");
        assert_eq!((preprint.columns, preprint.size), (1, 12.0));
        let (springer, _) = import("\\documentclass[twocolumn]{svjour3}\\usepackage{mathptmx}");
        assert_eq!((springer.columns, springer.font.as_deref()), (2, Some("TeX Gyre Termes")));
        let (aa, _) = import("\\documentclass{aa}");
        assert_eq!((aa.name.as_str(), aa.columns), ("A&A", 2));
        near("text width", aa.width - aa.margins.left - aa.margins.right, 184.0 * MM, 0.5);
        let (mnras, _) = import("\\documentclass[fleqn,usenatbib]{mnras}");
        assert_eq!((mnras.name.as_str(), mnras.columns, mnras.size), ("MNRAS", 2, 9.0));
        near("left", mnras.margins.left, 42.0, 0.5);
        near("height", mnras.height, 276.0 * MM, 0.5);

        // A class nobody knows is read as an article, and kept.
        let (thesis, notes) = import(
            "\\documentclass[11pt,a4paper,twocolumn]{labreport}\n\\usepackage[margin=2cm]{geometry}\n\\title{T}\n",
        );
        assert_eq!(thesis.name, "A4 labreport");
        assert_eq!((thesis.columns, thesis.size), (2, 11.0));
        near("left", thesis.margins.left, 20.0 * MM, 0.01);
        let class = thesis.latex_class.clone().unwrap();
        assert_eq!(class.options, ["11pt", "a4paper", "twocolumn"]);
        assert_eq!(class.preamble, "\\usepackage[margin=2cm]{geometry}");
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("labreport"));

        // KOMA-Script's own page: A4, 11 pt, the page cut in ten.
        let (koma, notes) = import("\\documentclass{scrartcl}");
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!(koma.size, 11.0);
        near("text width", koma.width - koma.margins.left - koma.margins.right, 147.0 * MM, 0.02);
        near("top", koma.margins.top, 29.7 * MM, 0.02);
    }

    #[test]
    fn a_preamble_alone_and_what_is_not_latex() {
        let (layout, notes) =
            import("\\usepackage[a4paper,margin=3cm]{geometry}\n\\usepackage{lmodern}\n\\linespread{1.1}\n");
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("documentclass"));
        near("left", layout.margins.left, 30.0 * MM, 0.01);
        near("width", layout.width, 595.28, 0.01);
        assert_eq!(layout.font.as_deref(), Some("New Computer Modern"));
        near("leading", layout.leading, 1.1 * 1.2 * PT - CAP, 0.001);
        assert!(from_latex("").is_err());
        assert!(from_latex("Just a text, 100% plain.").is_err());
    }

    #[test]
    fn the_reader_tolerates() {
        // Comments in the middle of arguments, \% and braces in braces,
        // a class commented out, a document that stops short.
        let source = "%\\documentclass[12pt]{book}\n\\documentclass[ a4paper , % the paper\n  11pt ]%\n  {article} % 100\\% sure\n\
                      \\usepackage[ left = {3cm} , % inner\n right=2cm,\n top={ 2cm }, bottom=2cm ]{geometry}\n\
                      \\newcommand{\\rate}[1]{{#1}\\%\\linespread{3}}\n\\setlength{\\parindent}{ 0pt }\n\
                      \\setlength{\\parskip}{6pt plus 2pt minus 1pt}\n\\fontsize{10}{12\n";
        let (layout, notes) = import(source);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(layout.size, 11.0);
        assert_eq!(layout.name, "A4 article");
        near("left", layout.margins.left, 30.0 * MM, 0.01);
        near("top", layout.margins.top, 20.0 * MM, 0.01);
        near("leading", layout.leading, 13.6 * PT / 11.0 - CAP, 0.001);
        assert_eq!(layout.indent, 0.0);
        for source in [
            "\\",
            "\\documentclass",
            "\\documentclass[",
            "\\usepackage[margin=",
            "\\title{{{",
            "\\setlength{\\parindent",
        ] {
            assert!(from_latex(source).is_ok(), "{source}");
        }
        let (unicode, _) = import("\\documentclass{article}\\title{Écoulements à 20 °C}\\usepackage{parskip}");
        assert_eq!(unicode.indent, 0.0);
    }

    #[test]
    fn fonts_go_both_ways() {
        for entry in FONTS {
            let layout = Layout { font: Some(entry.name.into()), ..Layout::default() };
            let (back, notes) = import(&to_latex(&layout));
            assert_eq!(back.font.as_deref(), Some(entry.name), "{notes:?}");
            assert!(notes.is_empty(), "{}: {notes:?}", entry.name);
            for alias in entry.aliases {
                assert!(alias.chars().all(|c| !c.is_uppercase()), "{alias} is not in lower case");
                assert_eq!(font_entry(alias).map(|f| f.name), Some(entry.name));
            }
        }
        // fontspec names the font itself.
        let (named, _) =
            import("\\documentclass{article}\\usepackage{fontspec}\\setmainfont[Ligatures=TeX]{Minion Pro}");
        assert_eq!(named.font.as_deref(), Some("Minion Pro"));
        let (sans, _) = import("\\documentclass{article}\\renewcommand\\familydefault{\\sfdefault}");
        assert_eq!(sans.font.as_deref(), Some("New Computer Modern Sans"));
        let (times, _) = import("\\documentclass{article}\\renewcommand{\\rmdefault}{ptm}");
        assert_eq!(times.font.as_deref(), Some("TeX Gyre Termes"));
    }

    /// Compiles each exported preamble with a small body, when pdfLaTeX is
    /// installed. A class or a package the installation lacks skips the
    /// layout.
    #[test]
    fn running_heads_go_both_ways() {
        let layout = Layout {
            header: Running {
                left: "{title}".into(),
                center: "50% & more_or-less -- {x}".into(),
                right: "{section}".into(),
            },
            footer: Running { left: "{authors}".into(), center: String::new(), right: "{page} / {pages}".into() },
            page_numbers: false,
            heading_above: 30.0,
            heading_below: 4.0,
            ..Layout::default()
        };
        let source = to_latex(&layout);
        for line in [
            "\\usepackage{fancyhdr}",
            "\\usepackage{lastpage}",
            "\\fancyhead[L]{\\deckertitle{}}",
            "\\fancyhead[C]{50\\% \\& more\\_or-less -{}- \\{x\\}}",
            "\\fancyhead[R]{\\leftmark{}}",
            "\\fancyfoot[R]{\\thepage{} / \\pageref{LastPage}}",
            "% decker: page-numbers = no",
            "% decker: heading-above = 30",
        ] {
            assert!(source.lines().any(|l| l == line), "{line} is not in:\n{source}");
        }
        assert!(source.contains("headsep=") && source.contains("footskip="));
        let (back, notes) = import(&source);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!((&back.header, &back.footer), (&layout.header, &layout.footer));
        assert_eq!((back.page_numbers, back.heading_above, back.heading_below), (false, 30.0, 4.0));
        assert_eq!(to_latex(&back), source);

        // A header alone keeps the page numbers, in the footer.
        let numbered =
            Layout { header: Running { right: "{title}".into(), ..Running::default() }, ..Layout::default() };
        let source = to_latex(&numbered);
        assert!(source.contains("\\fancyfoot[C]{\\thepage{}}\n"), "{source}");
        let (back, _) = import(&source);
        assert!(back.page_numbers && back.footer.is_empty());
        assert_eq!(back.header, numbered.header);
    }

    #[test]
    fn headers_written_by_hand_are_read() {
        let source = r"\documentclass[twoside]{article}
\usepackage{fancyhdr}
\pagestyle{fancy}
\fancyhf{}
\fancyhead[LE,RO]{\small\thepage}
\fancyhead[RE]{\textit{Not kept: even pages}}
\fancyhead[LO]{\textsc{Annual Report} --- \nouppercase{\leftmark}}
\fancyfoot[C]{Page~\thepage\ of \pageref*{LastPage}}
\rfoot{\today}
\begin{document}
";
        let (layout, notes) = import(source);
        assert_eq!(
            layout.header,
            Running { left: "Annual Report — {section}".into(), center: String::new(), right: "{page}".into() }
        );
        assert_eq!(layout.footer.center, "Page {page} of {pages}");
        assert_eq!(layout.footer.right, "");
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("running head or foot"), "{notes:?}");

        let (old, notes) = import(
            "\\documentclass{article}\\usepackage{fancyhdr}\\pagestyle{fancy}\\lhead{Draft}\\chead{}\\cfoot{\\thepage}",
        );
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(old.header.left, "Draft");
        assert!(old.footer.is_empty() && old.page_numbers);
    }

    #[test]
    fn exports_compile_with_pdflatex() {
        use std::process::Command;
        if Command::new("pdflatex").arg("--version").output().is_err() {
            eprintln!("pdflatex is not installed: the compilation of the exports is skipped");
            return;
        }
        let folder = std::env::temp_dir().join(format!("decker-latex-layout-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut layouts = varied();
        layouts.push(jfm());
        // The built-in layouts, for their running heads.
        layouts.extend(deck_core::paper::presets().into_iter().filter(|l| l.latex_class.is_none()));
        let mut compiled = 0;
        for (i, layout) in layouts.iter().enumerate() {
            let source = format!(
                "{}\\begin{{document}}\n\\section{{One}}\nSome text.\n\n\\subsection{{Two}}\nMore text, \
                 $a^2 + b^2 = c^2$.\n\n\\subsubsection{{Three}}\nThe end.\n\\end{{document}}\n",
                to_latex(layout)
            );
            let name = format!("layout{i}");
            std::fs::write(folder.join(format!("{name}.tex")), &source).unwrap();
            let run = Command::new("pdflatex")
                .args(["-interaction=nonstopmode", "-halt-on-error", &format!("{name}.tex")])
                .current_dir(&folder)
                .output()
                .unwrap();
            let log = String::from_utf8_lossy(&run.stdout);
            if !run.status.success() && log.contains("not found") {
                let missing = log.lines().find(|l| l.contains("not found")).unwrap_or_default();
                eprintln!("{}: skipped, {missing}", layout.name);
                continue;
            }
            assert!(run.status.success(), "{} does not compile:\n{source}\n{log}", layout.name);
            // The sizes asked for are the sizes set.
            assert!(!log.contains("Size substitutions"), "{}: sizes were replaced:\n{source}\n{log}", layout.name);
            assert!(!log.contains("headheight is too small"), "{}: no room for the header:\n{log}", layout.name);
            compiled += 1;
        }
        eprintln!("{compiled} of {} exported preambles compiled with pdflatex", layouts.len());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
