//! Long documents made up for measuring: a thesis nobody wrote.
//!
//! decker must stay quick on what its users write: hundreds of pages with formulas, figures
//! and citations. No real thesis can be kept in the repository, so one is made up, always
//! the same for the same request ([`Long::document`]). The benchmark (`decker-session`,
//! example `speed`), the tests of the time budgets and those of the window use it.
//!
//! The words are drawn from a short list by a small generator of numbers, so that each
//! paragraph is different (Typst remembers what it has laid out: equal paragraphs would cost
//! nothing and measure nothing).

use std::fmt::Write as _;

mod book;

/// What fills the pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filling {
    /// Paragraphs and headings, with a reference to a section now and then.
    Plain,
    /// Some 35 formulas and as many references on a page, a few of them numbered equations.
    Formulas,
    /// Two figures, a table and references to them on a page.
    Figures,
    /// Some 15 citations on a page, from a bibliography of 500 entries.
    Citations,
    /// Formulas and acronyms written with the names of a notations file.
    Notations,
    /// A bit of each, with footnotes, a table of contents and a list of entries: a thesis.
    Thesis,
    /// The same thesis, each section of level 1 a chapter that starts a page.
    Chapters,
    /// [`Filling::Thesis`] with one block of Typst, a drawing, in its middle.
    ThesisOwn,
    /// [`Filling::Chapters`] with the same block.
    ChaptersOwn,
    /// [`Filling::Chapters`] with a block that asks the document for its headings.
    ChaptersAsk,
    /// A thesis of ten long chapters, with its own layout, lists and an index (`long/book.rs`).
    Book,
    /// The same, each chapter in a file of its own.
    BookInFiles,
}

impl Filling {
    /// The fillings the tests go through, with the name each has on a command line: those that are one text,
    /// without [`Filling::BookInFiles`], and not the theses with Typst of their own, which differ by a block.
    pub const ALL: [(&'static str, Filling); 8] = [
        ("plain", Filling::Plain),
        ("formulas", Filling::Formulas),
        ("figures", Filling::Figures),
        ("citations", Filling::Citations),
        ("notations", Filling::Notations),
        ("thesis", Filling::Thesis),
        ("chapters", Filling::Chapters),
        ("book", Filling::Book),
    ];

    /// The filling of a name.
    pub fn named(name: &str) -> Option<Filling> {
        let mut every = Filling::ALL.into_iter().chain([
            ("book-files", Filling::BookInFiles),
            ("thesis-own", Filling::ThesisOwn),
            ("chapters-own", Filling::ChaptersOwn),
            ("chapters-ask", Filling::ChaptersAsk),
        ]);
        every.find(|(known, _)| *known == name).map(|(_, filling)| filling)
    }
}

/// A document to make up.
#[derive(Debug, Clone, Copy)]
pub struct Long {
    /// What fills its pages.
    pub filling: Filling,
    /// About how many pages it has.
    pub pages: usize,
}

/// How many entries the bibliography has.
const ENTRIES: usize = 500;

/// The words the text is made of.
const WORDS: &str = "wave tank depth speed shallow long measure surface water length slope bottom period small \
     theory linear energy flux mean crest trough probe signal record sample steep break shoal current wind gauge \
     laboratory amplitude spectrum group phase velocity pressure density stress layer friction viscous turbulent \
     boundary model error estimate value table figure result section method";

/// Typst code as people write it: a drawing with a loop.
const DRAWING: &str = "```{=typst}\n#align(center, stack(dir: ltr, spacing: 4pt, ..range(12).map(i => \
     rect(width: 8pt, height: 2pt * (i + 1), fill: blue))))\n```\n\n";

/// Typst code that reads the document it is in.
const ASKS: &str = "```{=typst}\n#context [There are #query(heading).len() headings.]\n```\n\n";

/// The generator of numbers: the same numbers at every run (a linear congruential generator).
pub(crate) struct Dice(pub(crate) u64);

impl Dice {
    /// The next number, below `most`.
    pub(crate) fn roll(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        // The high digits are the well-mixed ones.
        usize::try_from(self.0 >> 40).unwrap_or(0) % most
    }

    /// A sentence of some words; `extra` is put in the middle of it.
    pub(crate) fn sentence(&mut self, words: usize, extra: &str) -> String {
        let pool: Vec<&str> = WORDS.split_whitespace().collect();
        let mut out = String::from("The");
        for at in 0..words {
            let _ = write!(out, " {}", pool[self.roll(pool.len())]);
            if at == words / 2 && !extra.is_empty() {
                let _ = write!(out, " {extra}");
            }
        }
        out.push_str(".\n");
        out
    }
}

impl Long {
    /// Whether it is a thesis, with chapters or without.
    fn is_thesis(&self) -> bool {
        self.filling == Filling::Thesis || self.filling == Filling::ThesisOwn || self.has_chapters()
    }

    /// Whether it is a thesis with chapters.
    fn has_chapters(&self) -> bool {
        matches!(self.filling, Filling::Chapters | Filling::ChaptersOwn | Filling::ChaptersAsk)
    }

    /// The block of Typst in the middle of it, if it has one.
    fn own(&self) -> &'static str {
        match self.filling {
            Filling::ThesisOwn | Filling::ChaptersOwn => DRAWING,
            Filling::ChaptersAsk => ASKS,
            _ => "",
        }
    }

    /// The text of the document (`document.md`).
    pub fn document(&self) -> String {
        if matches!(self.filling, Filling::Book | Filling::BookInFiles) {
            return book::document(self.pages, self.filling == Filling::BookInFiles);
        }
        let mut dice = Dice(7);
        let mut text = String::from("+++\ntitle = \"Waves in a tank\"\n");
        if self.filling == Filling::Citations || self.is_thesis() {
            text.push_str("bibliography = [\"works.bib\"]\n");
        }
        text.push_str("\n[[authors]]\nname = \"Ana Le Gall\"\n");
        if self.has_chapters() {
            text.push_str("\n[layout.headings]\nchapters = true\n");
        }
        text.push_str("+++\n\n");
        if self.is_thesis() {
            text.push_str("::: {.contents}\n:::\n\n");
        }
        for page in 0..self.pages {
            if page % 4 == 0 {
                let _ = write!(text, "# The {} number {page} {{#sec:s{page}}}\n\n", ["wave", "tank"][dice.roll(2)]);
            } else if page % 2 == 0 {
                let _ = write!(text, "## A part of it {{#sec:s{page}}}\n\n");
            }
            self.page(page, &mut dice, &mut text);
            if page == self.pages / 2 {
                text.push_str(self.own());
            }
        }
        if self.filling == Filling::Citations || self.is_thesis() {
            text.push_str("::: {.bibliography}\n:::\n");
        }
        text
    }

    /// About a page of the document.
    fn page(&self, page: usize, dice: &mut Dice, text: &mut String) {
        match self.filling {
            Filling::Plain => paragraphs(5, 8, dice, text, |dice| match dice.roll(12) {
                0 => section(page, dice),
                _ => String::new(),
            }),
            Filling::Formulas => {
                paragraphs(3, 9, dice, text, |dice| formula(page, dice));
                equations(page, 3, text);
                paragraphs(1, 6, dice, text, |dice| formula(page, dice));
            }
            Filling::Figures => {
                paragraphs(1, 5, dice, text, |dice| format!("(@fig:f{} and @tab:t{})", dice.roll(page + 1), page));
                let _ = write!(text, "![The tank number {page}.](tank.svg){{#fig:f{page} width=\"40%\"}}\n\n");
                table(page, dice, text);
                paragraphs(1, 5, dice, text, |_| format!("of @tab:t{page}"));
            }
            Filling::Citations => paragraphs(4, 7, dice, text, |dice| match dice.roll(2) {
                0 => format!("[@work{}]", dice.roll(ENTRIES)),
                _ => String::new(),
            }),
            Filling::Notations => paragraphs(4, 8, dice, text, |dice| match dice.roll(4) {
                0 => "in @cfd".to_string(),
                _ => format!("$velocity_{} = norm(position) / time$", dice.roll(9)),
            }),
            // The book writes its own pages.
            Filling::Book | Filling::BookInFiles => {}
            Filling::Thesis | Filling::Chapters | Filling::ThesisOwn | Filling::ChaptersOwn | Filling::ChaptersAsk => {
                paragraphs(2, 7, dice, text, |dice| match dice.roll(5) {
                    0 => format!("[@work{}]", dice.roll(ENTRIES)),
                    1 => section(page, dice),
                    2 => format!("holds^[A note on page {page}, {}.]", dice.roll(1000)),
                    _ => formula(page, dice),
                });
                equations(page, 1, text);
                match page % 6 {
                    1 => {
                        let _ = write!(text, "![The tank number {page}.](tank.svg){{#fig:f{page} width=\"40%\"}}\n\n");
                    }
                    4 => table(page, dice, text),
                    _ => paragraphs(1, 7, dice, text, |_| format!("in @eq:e{page}-0")),
                }
            }
        }
    }

    /// The other files of the document's folder, by name.
    pub fn files(&self) -> Vec<(String, String)> {
        let files = match self.filling {
            Filling::Plain | Filling::Formulas => Vec::new(),
            Filling::Figures => vec![("tank.svg", tank(0))],
            Filling::Citations => vec![("works.bib", entries())],
            Filling::Notations => vec![("notations.toml", NOTATIONS.to_string())],
            Filling::Thesis | Filling::Chapters | Filling::ThesisOwn | Filling::ChaptersOwn | Filling::ChaptersAsk => {
                vec![("tank.svg", tank(0)), ("works.bib", entries())]
            }
            Filling::Book | Filling::BookInFiles => vec![("works.bib", entries())],
        };
        let mut files: Vec<(String, String)> = files.into_iter().map(|(name, text)| (name.to_string(), text)).collect();
        if matches!(self.filling, Filling::Book | Filling::BookInFiles) {
            files.extend(book::files(self.pages, self.filling == Filling::BookInFiles));
        }
        files
    }

    /// Writes the document and its files in a folder, which must exist.
    ///
    /// # Errors
    ///
    /// When a file cannot be written.
    pub fn write_to(&self, folder: &std::path::Path) -> std::io::Result<()> {
        std::fs::write(folder.join("document.md"), self.document())?;
        self.files().iter().try_for_each(|(name, text)| {
            let path = folder.join(name);
            path.parent().map_or(Ok(()), std::fs::create_dir_all)?;
            std::fs::write(path, text)
        })
    }
}

/// Some paragraphs of some sentences; `extra` gives what each sentence has in it.
fn paragraphs(
    count: usize,
    sentences: usize,
    dice: &mut Dice,
    text: &mut String,
    mut extra: impl FnMut(&mut Dice) -> String,
) {
    for _ in 0..count {
        for _ in 0..sentences {
            let words = 8 + dice.roll(8);
            let extra = extra(dice);
            text.push_str(&dice.sentence(words, &extra));
        }
        text.push('\n');
    }
}

/// A reference to a section already written.
fn section(page: usize, dice: &mut Dice) -> String {
    format!("(see @sec:s{})", dice.roll(page / 2 + 1) * 2)
}

/// A formula and a reference to an equation of a page before.
fn formula(page: usize, dice: &mut Dice) -> String {
    let from = page.saturating_sub(dice.roll(20));
    format!("$c_{} = sqrt(g h_{} / k^2)$ by @eq:e{from}-0", dice.roll(90), dice.roll(9))
}

/// Numbered equations.
fn equations(page: usize, count: usize, text: &mut String) {
    for rank in 0..count {
        let _ = write!(
            text,
            "$$\nintegral_0^h u^2 dif z = sum_(n=1)^{} (g / k_n) tanh(k_n h) + {rank}\n$$ {{#eq:e{page}-{rank}}}\n\n",
            page + 2
        );
    }
}

/// A table of measurements.
fn table(page: usize, dice: &mut Dice, text: &mut String) {
    text.push_str("| Run | Depth | Speed | Error |\n|:--|--:|--:|:-:|\n");
    for run in 1..7 {
        let _ = writeln!(text, "| {run} | 0.{} | 1.{} | {} % |", dice.roll(99), dice.roll(99), dice.roll(9));
    }
    let _ = write!(text, "\n: The runs of day {page}. {{#tab:t{page}}}\n\n");
}

/// A drawing with some detail, as a plotting program writes them; each `kind` has another curve.
pub(crate) fn tank(kind: u32) -> String {
    let mut path = String::from("M0 50");
    for x in 0..400_u32 {
        let _ = write!(path, " L{x} {}", 50 + (x * x + kind * x) % 37);
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 400 200\"><rect width=\"400\" height=\"200\" \
         fill=\"#eef\"/><path d=\"{path}\" stroke=\"#024\" fill=\"none\"/></svg>"
    )
}

/// The bibliography.
fn entries() -> String {
    let mut out = String::new();
    for rank in 0..ENTRIES {
        let _ = write!(
            out,
            "@article{{work{rank},\n  author = {{Moreau, Ana and Okoro, Ben and Writer{rank}, Carl}},\n  title = {{Waves \
             of the kind number {rank}}},\n  journal = {{Journal of Tanks}},\n  year = {{{}}},\n  volume = {{{}}},\n  \
             pages = {{{rank}--{}}}\n}}\n\n",
            1950 + rank % 70,
            rank % 40 + 1,
            rank + 12
        );
    }
    out
}

/// The notations.
const NOTATIONS: &str = "version = 1\nlanguages = [\"en\"]\n\n[styles.vect]\ntemplate = 'bold(#1)'\n\n\
[notations.velocity]\nstyle = 'vect'\nsymbol = 'u'\ndescription = 'Velocity'\nunits = 'm/s'\n\n\
[notations.position]\nstyle = 'vect'\nsymbol = 'x'\ndescription = 'Position'\nunits = 'm'\n\n\
[notations.time]\nsymbol = 't'\ndescription = 'Time'\nunits = 's'\n\n\
[notations.norm]\nsymbol = 'lr(|| #1 ||)'\ndescription = 'Norm'\n\n\
[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n";
