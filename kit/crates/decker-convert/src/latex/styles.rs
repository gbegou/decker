//! What the layout says of numbers, running heads and captions, as lines of the preamble.
//!
//! They are for a document that names no class: a journal's class decides of all this itself. Only what differs
//! from what `article` or `report` does is written, so that a plain document has a plain preamble:
//!
//! ```text
//! \renewcommand{\thesection}{\arabic{section}}          the number, as a reference says it
//! \renewcommand{\@seccntformat}[1]{Problem …}           the number, as the heading prints it
//! \renewcommand{\labelenumi}{(\theenumi)}               the number of a point of a list
//! \fancyhead[L]{…}                                      the running heads
//! ```
//!
//! The commands are those of LaTeX itself, and `fancyhdr` for the heads. What none of them says (a watermark,
//! notes at the end) is a warning.

use std::fmt::Write as _;

use decker_doc::{BlockKind, Diagnostic, Place};
use decker_layout::{HeadPiece, Numeral, Pattern, ResolvedHeads};

use super::{escape, Writer};

/// The counters of the headings, from the first level of a document that has chapters.
const HEADINGS: [&str; 6] = ["chapter", "section", "subsection", "subsubsection", "paragraph", "subparagraph"];

/// The counters of numbered lists in one another: LaTeX has no more.
const LISTS: [&str; 4] = ["enumi", "enumii", "enumiii", "enumiv"];

impl Writer<'_> {
    /// The lines of the preamble that say the layout's numbers, heads and captions, and the packages they need.
    pub(super) fn styles(&mut self) -> String {
        let mut out = self.heading_numbers();
        out.push_str(&self.list_numbers());
        out.push_str(&self.counters());
        out.push_str(&self.names());
        out.push_str(&self.heads());
        self.unsaid();
        out
    }

    /// The counters of the headings the document has, the first level first.
    fn heading_counters(&self) -> &'static [&'static str] {
        let first = usize::from(!self.layout.headings.chapters);
        let levels = self.document.blocks().iter().filter_map(|block| match &block.kind {
            BlockKind::Heading(heading) if heading.numbered => Some(usize::from(heading.level.max(1))),
            _ => None,
        });
        let last = first + levels.max().unwrap_or(0);
        &HEADINGS[first..last.min(HEADINGS.len())]
    }

    /// How the headings are numbered.
    fn heading_numbers(&self) -> String {
        let (headings, counters) = (&self.layout.headings, self.heading_counters());
        let Some(pattern) = &headings.numbering else {
            // Below the depth of every heading: none is numbered.
            return String::from("\\setcounter{secnumdepth}{-2}\n");
        };
        let mut out = String::new();
        // `report` stops at the subsection, `article` one level further.
        let depth = if headings.chapters { 3 } else { 4 };
        if HEADINGS.iter().position(|name| Some(name) == counters.last()).is_some_and(|last| last >= depth) {
            out.push_str("\\setcounter{secnumdepth}{5}\n");
        }
        let usual = Pattern::parse("1.1");
        let plain = (0..HEADINGS.len()).all(|level| reference_part(pattern, level) == reference_part(&usual, level));
        if !plain {
            for (level, counter) in counters.iter().enumerate() {
                let above = level.checked_sub(1).map(|level| format!("\\the{}", counters[level])).unwrap_or_default();
                let (joint, numeral) = reference_part(pattern, level);
                let _ = writeln!(
                    out,
                    "\\renewcommand{{\\the{counter}}}{{{above}{}{}}}",
                    escape(joint),
                    count(numeral, counter)
                );
            }
        }
        let before = pattern.levels.first().map(|(before, _)| before.as_str()).unwrap_or_default();
        let printed = if headings.own_number_only {
            for (level, counter) in counters.iter().enumerate() {
                let _ = writeln!(out, "\\newcommand{{\\own{counter}}}{{{}}}", printed(&pattern.own(level), counter));
            }
            String::from("\\csname own#1\\endcsname")
        } else if before.is_empty() && pattern.suffix.is_empty() {
            String::new()
        } else {
            format!("{}\\csname the#1\\endcsname{}", escape(before), escape(&pattern.suffix))
        };
        if !printed.is_empty() {
            let _ = writeln!(out, "\\makeatletter\n\\renewcommand{{\\@seccntformat}}[1]{{{printed}\\quad}}");
        }
        out.push_str(&self.appendix_numbers(counters, plain, !printed.is_empty()));
        if !printed.is_empty() {
            out.push_str("\\makeatother\n");
        }
        out
    }

    /// The appendices are numbered A, A.1 whatever the sections are. `plain`: so are the sections, but for the
    /// letter; `printed`: a heading prints more than its number, which `\makeatletter` was written for.
    fn appendix_numbers(&self, counters: &[&str], plain: bool, printed: bool) -> String {
        let is_appendix =
            |block: &decker_doc::Block| matches!(&block.kind, BlockKind::Heading(heading) if heading.appendix);
        if (plain && !printed) || !self.document.blocks().iter().any(is_appendix) {
            return String::new();
        }
        let mut again = String::new();
        if !plain {
            for pair in counters.windows(2) {
                let _ = write!(again, "%\n  \\renewcommand{{\\the{1}}}{{\\the{0}.\\arabic{{{1}}}}}", pair[0], pair[1]);
            }
        }
        if printed {
            let suffix = escape(&self.layout.headings.appendices.suffix);
            let _ =
                write!(again, "%\n  \\renewcommand{{\\@seccntformat}}[1]{{\\csname the#1\\endcsname{suffix}\\quad}}");
        }
        let line = format!("\\g@addto@macro\\appendix{{{again}}}\n");
        if printed {
            line
        } else {
            format!("\\makeatletter\n{line}\\makeatother\n")
        }
    }

    /// How the points of numbered lists are numbered, for as many lists in one another as the document has.
    fn list_numbers(&self) -> String {
        let points = self.document.blocks().iter().filter_map(|block| match &block.kind {
            BlockKind::ListItem(item) if item.ordered => Some(usize::from(item.level) + 1),
            _ => None,
        });
        let deepest = points.max().unwrap_or(0);
        let pattern = &self.layout.list_numbering;
        let before = pattern.levels.first().map(|(before, _)| before.as_str()).unwrap_or_default();
        let mut out = String::new();
        for (level, counter) in LISTS.iter().enumerate().take(deepest) {
            let numeral = pattern.own(level).levels.first().map_or(Numeral::Arabic, |(_, numeral)| *numeral);
            // What `article` does by itself: 1. (a) i. A.
            let usual = [("", '1', "."), ("(", 'a', ")"), ("", 'i', "."), ("", 'A', ".")][level];
            if (before, numeral.to_char(), pattern.suffix.as_str()) == usual {
                continue;
            }
            let _ = writeln!(out, "\\renewcommand{{\\the{counter}}}{{{}}}", count(numeral, counter));
            let (before, after) = (escape(before), escape(&pattern.suffix));
            let _ = writeln!(out, "\\renewcommand{{\\label{counter}}}{{{before}\\the{counter}{after}}}");
        }
        out
    }

    /// Whether formulas, figures and tables are numbered through the document or in each section, and how notes and
    /// tables are.
    fn counters(&self) -> String {
        let (numbers, chapters) = (&self.layout.numbering, self.layout.headings.chapters);
        let first = if chapters { "chapter" } else { "section" };
        let mut out = String::new();
        let figures = numbers.figures_by_section;
        for (counter, by_section) in
            [("equation", numbers.equations_by_section), ("figure", figures), ("table", figures)]
        {
            // `report` numbers them in each chapter by itself.
            if by_section != chapters {
                let command = if by_section { "counterwithin" } else { "counterwithout" };
                let _ = writeln!(out, "\\{command}{{{counter}}}{{{first}}}");
            }
        }
        if chapters && self.listings {
            out.push_str("\\lstset{numberbychapter=false}\n");
        }
        if numbers.roman_tables {
            let section = if figures { format!("\\the{first}.") } else { String::new() };
            let _ = writeln!(out, "\\renewcommand{{\\thetable}}{{{section}\\Roman{{table}}}}");
        }
        if self.layout.notes.numeral != Numeral::Arabic {
            let mark = count(self.layout.notes.numeral, "footnote");
            let _ = writeln!(out, "\\renewcommand{{\\thefootnote}}{{{mark}}}");
        }
        out
    }

    /// The words captions, headings and references say, where they are not those of the language. `babel` says its own
    /// when the document begins: these come after.
    fn names(&self) -> String {
        let (captions, words) = (&self.layout.captions, self.layout.words);
        let mut lines = String::new();
        for (name, own, usual) in
            [("figure", &captions.figure, &words.figure), ("table", &captions.table, &words.table)]
        {
            if own != usual {
                let own = escape(own);
                let _ = write!(lines, "\\def\\{name}name{{{own}}}\\def\\{name}autorefname{{{own}}}");
            }
        }
        let headings = &self.layout.headings;
        if let Some(word) = headings.numbering.as_ref().and_then(Pattern::word) {
            let word = escape(word);
            if headings.chapters {
                let _ = write!(lines, "\\def\\chaptername{{{word}}}\\let\\@chapapp\\chaptername");
            }
            for counter in self.heading_counters() {
                let _ = write!(lines, "\\def\\{counter}autorefname{{{word}}}");
            }
        }
        if lines.is_empty() {
            return lines;
        }
        let line = format!("\\AtBeginDocument{{{lines}}}\n");
        if line.contains('@') {
            format!("\\makeatletter\n{line}\\makeatother\n")
        } else {
            line
        }
    }

    /// The running heads and feet; nothing for the number of the page alone, in the center of the foot, which is what
    /// LaTeX does.
    fn heads(&mut self) -> String {
        let layout = &self.layout;
        let (two_sided, italic) = (layout.page.two_sided, layout.header_italic);
        let (header, footer) = (layout.header.clone(), layout.footer.clone());
        let left_header = if two_sided { layout.left_header.clone() } else { ResolvedHeads::default() };
        let no_header = header.is_empty() && left_header.is_empty();
        if no_header && footer.left.is_empty() && footer.right.is_empty() && footer.center == [HeadPiece::Page] {
            return String::new();
        }
        let rule = if layout.header_rule && !no_header { "0.4pt" } else { "0pt" };
        let mut first = String::new();
        if !no_header && !layout.header_on_first {
            first.push_str("\\fancyhead{}\\renewcommand{\\headrulewidth}{0pt}");
        }
        self.packages.insert("fancyhdr");
        let mut out = format!("\\pagestyle{{fancy}}\n\\fancyhf{{}}\n\\renewcommand{{\\headrulewidth}}{{{rule}}}\n");
        if self.heads_say_headings() {
            out.push_str(&self.heading_marks());
        }
        let look = if italic { "\\small\\itshape" } else { "\\small" };
        // On the pages at the left of the open book, what is at the outer edge of the foot stays there.
        let left_footer = footer.mirrored();
        let sides = if two_sided {
            vec![("O", &header, &footer), ("E", &left_header, &left_footer)]
        } else {
            vec![("", &header, &footer)]
        };
        for (command, look, is_head) in [("fancyhead", look, true), ("fancyfoot", "\\small", false)] {
            for (side, head, foot) in &sides {
                let heads = if is_head { head } else { foot };
                for (place, pieces) in [("L", &heads.left), ("C", &heads.center), ("R", &heads.right)] {
                    if !pieces.is_empty() {
                        let _ = writeln!(out, "\\{command}[{place}{side}]{{{look} {}}}", self.pieces(pieces));
                    }
                }
            }
        }
        // The page of the title and those where a chapter starts have the style `plain`.
        let _ = writeln!(out, "\\fancypagestyle{{plain}}{{{first}}}\n\\AtBeginDocument{{\\thispagestyle{{plain}}}}");
        out
    }

    /// The commands that tell the running heads which headings a page is in. LaTeX's own marks hold two texts; one
    /// mark holds here the titles of three levels, each alone and with its number.
    ///
    /// `\headingmark{level}{number}{title}` notes a heading, for the levels under it too: a page before the first
    /// section of a chapter says the title of the chapter. `\headingtitle{3}` prints one of the six.
    fn heading_marks(&self) -> String {
        let headings = &self.layout.headings;
        let mut out = String::from(
            "\\makeatletter\n\\let\\headingpick\\relax\n\\gdef\\h@one{{}{}}\\gdef\\h@two{{}{}}\\gdef\\h@three{{}{}}\n\
             \\newcommand{\\headingmark}[3]{%\n  \\ifnum#1<2 \\gdef\\h@one{{#3}{#2#3}}\\fi\n  \
             \\ifnum#1<3 \\gdef\\h@two{{#3}{#2#3}}\\fi\n  \\gdef\\h@three{{#3}{#2#3}}%\n  \
             \\markboth{\\headingpick\\h@one\\h@two\\h@three}{}}\n\
             \\newcommand{\\headingtitle}[1]{{\\def\\headingpick##1##2##3##4##5##6{%\n  \
             \\ifcase#1\\or##1\\or##2\\or##3\\or##4\\or##5\\or##6\\fi}\\leftmark}}\n",
        );
        let pattern = headings.numbering.as_ref();
        let before = pattern.and_then(|pattern| pattern.levels.first()).map(|(before, _)| escape(before));
        if let Some(before) = before.as_ref().filter(|before| !before.is_empty() && !headings.chapters) {
            // The appendices are "A", whatever word the sections have.
            let _ = writeln!(
                out,
                "\\newcommand{{\\headingword}}{{{before}}}\n\\g@addto@macro\\appendix{{\\def\\headingword{{}}}}"
            );
        }
        for (level, counter) in HEADINGS[usize::from(!headings.chapters)..].iter().take(3).enumerate() {
            let number = match &before {
                None => String::new(),
                // The word is that of the appendices after `\appendix`.
                Some(_) if *counter == "chapter" => String::from("\\@chapapp\\ \\thechapter. "),
                Some(before) if before.is_empty() || headings.chapters => format!("\\the{counter}. "),
                Some(_) => format!("\\headingword\\the{counter}. "),
            };
            let level = level + 1;
            let _ = writeln!(out, "\\renewcommand{{\\{counter}mark}}[1]{{\\headingmark{{{level}}}{{{number}}}{{#1}}}}");
        }
        out.push_str("\\makeatother\n");
        out
    }

    /// One of the three texts of a head.
    fn pieces(&mut self, pieces: &[HeadPiece]) -> String {
        let meta = &self.document.meta;
        let mut out = String::new();
        for piece in pieces {
            match piece {
                HeadPiece::Words(words) => out.push_str(&escape(words)),
                HeadPiece::Title => out.push_str(&escape(&crate::words::words(&meta.title))),
                HeadPiece::Authors => {
                    let names: Vec<String> = meta.printed_authors().map(|author| escape(&author.name)).collect();
                    out.push_str(&names.join(", "));
                }
                HeadPiece::Date => out.push_str(&escape(&meta.date)),
                HeadPiece::Heading { level, numbered } => {
                    let place = 2 * usize::from((*level).clamp(1, 3)) - usize::from(!numbered);
                    let _ = write!(out, "\\headingtitle{{{place}}}");
                }
                HeadPiece::Page => out.push_str("\\thepage{}"),
                HeadPiece::Pages => {
                    self.packages.insert("lastpage");
                    out.push_str("\\pageref*{LastPage}");
                }
            }
        }
        out
    }

    /// Whether a running head says the title of a heading: one without a number then has to tell it.
    pub(super) fn heads_say_headings(&self) -> bool {
        let layout = &self.layout;
        let says = |heads: &ResolvedHeads| {
            let is_title = |piece: &HeadPiece| matches!(piece, HeadPiece::Heading { .. });
            [&heads.left, &heads.center, &heads.right].into_iter().flatten().any(is_title)
        };
        layout.latex_class.name.is_empty()
            && [&layout.header, &layout.left_header, &layout.footer].into_iter().any(says)
    }

    /// Says what of the layout is left out.
    fn unsaid(&mut self) {
        let mut left = Vec::new();
        if !self.layout.page.watermark.is_empty() {
            left.push("the watermark");
        }
        if self.layout.notes.endnotes {
            left.push("notes printed at the end, which are at the foot of the pages");
        }
        if !left.is_empty() {
            let message = format!("The LaTeX export leaves out {}.", left.join(", and "));
            let hint = "Everything else in the document is written.";
            self.diagnostics.push(Diagnostic::warning("latex.layout", Place::Document, message).with_hint(hint));
        }
    }
}

/// What a level adds to the number of a heading: what joins it to the level above, and its numeral.
fn reference_part(pattern: &Pattern, level: usize) -> (&str, Numeral) {
    let own = pattern.levels.get(level);
    let joint = if level == 0 { "" } else { own.map_or_else(|| pattern.joint(), |(before, _)| before) };
    (joint, own.or(pattern.levels.last()).map_or(Numeral::Arabic, |(_, numeral)| *numeral))
}

/// The number of a counter with what the pattern prints around it.
fn printed(pattern: &Pattern, counter: &str) -> String {
    let (before, numeral) = pattern.levels.first().map_or(("", Numeral::Arabic), |(before, own)| (before, *own));
    format!("{}{}{}", escape(before), count(numeral, counter), escape(&pattern.suffix))
}

/// The value of a counter in a numeral.
fn count(numeral: Numeral, counter: &str) -> String {
    let command = match numeral {
        Numeral::Arabic => "arabic",
        Numeral::LowerLetter => "alph",
        Numeral::UpperLetter => "Alph",
        Numeral::LowerRoman => "roman",
        Numeral::UpperRoman => "Roman",
        Numeral::Symbol => "fnsymbol",
    };
    format!("\\{command}{{{counter}}}")
}
