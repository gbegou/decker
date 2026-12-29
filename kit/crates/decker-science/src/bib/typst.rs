//! A bibliography for Typst, from one written for LaTeX.
//!
//! The library Typst reads BibTeX with knows accents and little else: a title with `$\alpha$`,
//! `\emph{Re}` or `H\textsubscript{2}O` is printed with its commands. So Typst is given a copy where the
//! formulas are Typst's and the commands are gone ([`BibSource::for_typst`]). The person's own file is not
//! touched, and an entry without commands is copied letter for letter.
//!
//! A title holds small formulas: letters, indices, an exponent, a relation. Those are written here; what
//! is not known in a formula is written as its name, upright.

use std::collections::BTreeSet;

use super::plain::{accented, sign, LETTERS, NAMES};
use super::source::Piece;
use super::{BibEntry, BibSource};

/// The fields that hold an address, a name of a file or a number: they have no commands.
const AS_THEY_ARE: [&str; 14] = [
    "url", "doi", "file", "eprint", "date", "urldate", "year", "month", "crossref", "xdata", "keywords", "isbn",
    "issn", "langid",
];

/// The commands that only say how their words look: the words stay, between braces, which keep their
/// capitals.
const LOOKS: [&str; 17] = [
    "emph",
    "textit",
    "textbf",
    "textsc",
    "textrm",
    "textsf",
    "texttt",
    "textup",
    "textsl",
    "textnormal",
    "mbox",
    "text",
    "uppercase",
    "underline",
    "enquote",
    "url",
    "path",
];

/// The commands that change what follows them, and print nothing.
const SWITCHES: [&str; 14] = [
    "it",
    "bf",
    "em",
    "sc",
    "rm",
    "sf",
    "tt",
    "sl",
    "itshape",
    "bfseries",
    "scshape",
    "relax",
    "protect",
    "displaystyle",
];

/// The letters of a formula in a look Typst has a function for.
const FACES: [(&str, &str); 12] = [
    ("mathbf", "bold"),
    ("boldsymbol", "bold"),
    ("bm", "bold"),
    ("vec", "arrow"),
    ("mathcal", "cal"),
    ("mathbb", "bb"),
    ("mathfrak", "frak"),
    ("hat", "hat"),
    ("tilde", "tilde"),
    ("bar", "macron"),
    ("overline", "overline"),
    ("sqrt", "sqrt"),
];

/// The commands of a formula that set words upright.
const UPRIGHT: [&str; 5] = ["mathrm", "text", "textrm", "mathsf", "operatorname"];

impl BibSource {
    /// Makes the file one Typst prints well: commands of LaTeX as the characters they stand for, formulas as
    /// Typst's.
    ///
    /// `seen` holds the keys of the files before this one. An entry whose key is taken already is left out:
    /// Typst refuses a key given twice, and decker cites the first. The keys left out are given back.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    ///
    /// use decker_science::bib::BibSource;
    ///
    /// let mut file = BibSource::parse("@misc{a, title = {The $\\alpha_2$ of H\\textsubscript{2}O}}\n");
    /// file.for_typst(&mut BTreeSet::new());
    /// assert_eq!(file.entry("a").expect("there").get("title"), Some("The $α_(2)$ of H$\"\"_\"2\"$O"));
    /// ```
    pub fn for_typst(&mut self, seen: &mut BTreeSet<String>) -> Vec<String> {
        let mut doubles = Vec::new();
        self.pieces.retain(|piece| match piece {
            Piece::Entry { read, .. } if !read.entry.key.is_empty() && !seen.insert(read.entry.key.clone()) => {
                doubles.push(read.entry.key.clone());
                false
            }
            _ => true,
        });
        let changed: Vec<BibEntry> = self.entries().filter_map(without_commands).collect();
        for entry in changed {
            let key = entry.key.clone();
            // The key and the braces were read from this file: they can be written in it.
            let _ = self.put(Some(&key), entry);
        }
        doubles
    }

    /// The volumes Typst leaves out of the list, each with the key of its entry: it reads only a number
    /// (`12`, `XII`) from BibTeX, not `B269` nor `12--13`, and says nothing.
    pub fn volumes_not_printed(&self) -> Vec<(String, String)> {
        let volume = |entry: &BibEntry| entry.get("volume").map(super::plain).filter(|volume| !is_number(volume));
        self.entries().filter_map(|entry| Some((entry.key.clone(), volume(entry)?))).collect()
    }
}

/// Whether Typst reads a value as a number: digits, or a Roman numeral. An empty one is not missed.
fn is_number(value: &str) -> bool {
    let value = value.trim();
    value.chars().all(|c| c.is_ascii_digit()) || value.chars().all(|c| "IVXLCDM".contains(c.to_ascii_uppercase()))
}

/// Gives a thesis or a report its university or institute as its publisher. The citation styles print the
/// publisher, and Typst reads neither `school` nor `institution` as one: a thesis would be listed as
/// "Doctoral dissertation, 2018" and no more.
fn publisher_of_a_thesis(entry: &mut BibEntry) {
    // `type = {phdthesis}` is a word of BibLaTeX, printed as it is.
    if entry.get("type").is_some_and(|kind| ["phdthesis", "mathesis"].contains(&kind.trim())) {
        if let Some(thesis) = entry.thesis() {
            entry.set("type", &thesis);
        }
    }
    let has_one = ["phdthesis", "mastersthesis", "thesis", "techreport", "report"].contains(&entry.kind.as_str());
    if !has_one || entry.get("publisher").is_some() {
        return;
    }
    let of = |name: &str| entry.fields.iter().find(|field| field.name == name && !field.value.trim().is_empty());
    if let Some(mut publisher) = of("school").or_else(|| of("institution")).cloned() {
        publisher.name = String::from("publisher");
        entry.fields.push(publisher);
    }
}

/// A list of people whose particles stay with their names: "van Ingen, J." is `{van Ingen}, J.` Typst takes
/// a particle for a word to drop, and cites "Ingen (1956)".
fn with_particles(people: &str) -> String {
    let person = |person: &str| {
        let starts_low = |word: &str| word.chars().next().is_some_and(char::is_lowercase);
        if person.contains(['{', '\\']) || person.trim() == "others" {
            return person.to_string();
        }
        match person.split_once(',') {
            Some((family, given)) if starts_low(family.trim()) => format!("{{{}}},{given}", family.trim()),
            Some(_) => person.to_string(),
            // "Jan van der Berg": the family name starts at the particle.
            None => {
                let words: Vec<&str> = person.split_whitespace().collect();
                match words.iter().position(|word| starts_low(word)).filter(|at| *at > 0 && at + 1 < words.len()) {
                    Some(at) => format!("{{{}}}, {}", words[at..].join(" "), words[..at].join(" ")),
                    None => person.to_string(),
                }
            }
        }
    };
    people.split(" and ").map(person).collect::<Vec<_>>().join(" and ")
}

/// The entry with its values rewritten; `None` when nothing in it changes.
fn without_commands(entry: &BibEntry) -> Option<BibEntry> {
    let mut out = entry.clone();
    publisher_of_a_thesis(&mut out);
    for field in out.fields.iter_mut().filter(|field| !field.raw && !AS_THEY_ARE.contains(&field.name.as_str())) {
        if field.value.contains(['\\', '$', '~', '`']) {
            field.value = words(&field.value);
        }
        if matches!(field.name.as_str(), "author" | "editor") {
            field.value = with_particles(&field.value);
        }
        // Pages in several pieces (`1--5, 8`) are read as numbers and printed without their commas,
        // "1–58". A comma between braces makes them words, printed as they are.
        if field.name == "pages" && field.value.contains(',') && !field.value.contains('{') {
            field.value = field.value.replace(',', "{,}");
        }
    }
    (out != *entry).then_some(out)
}

/// A value being read, character by character.
struct Reader<'v> {
    /// The characters.
    chars: &'v [char],
    /// The place of the next one.
    at: usize,
}

impl Reader<'_> {
    /// The next character, taken.
    fn next(&mut self) -> Option<char> {
        let found = self.chars.get(self.at).copied();
        self.at += usize::from(found.is_some());
        found
    }

    /// The next character, left.
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    /// Takes the next character when it is `wanted`.
    fn take(&mut self, wanted: char) -> bool {
        let is_there = self.peek() == Some(wanted);
        self.at += usize::from(is_there);
        is_there
    }

    /// The name of the command after a backslash: letters, or one other character.
    fn name(&mut self) -> String {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
        }
        self.at += usize::from(self.at == start && self.peek().is_some());
        self.chars[start..self.at].iter().collect()
    }

    /// What is between the braces that come next, or the next character alone; `None` at the end.
    fn argument(&mut self) -> Option<Vec<char>> {
        while self.peek() == Some(' ') {
            self.at += 1;
        }
        if !self.take('{') {
            // The argument of a command may be a command: `^\circ`.
            let start = self.at;
            if self.next()? == '\\' {
                self.name();
            }
            return Some(self.chars[start..self.at].to_vec());
        }
        let (start, mut depth) = (self.at, 1);
        while depth > 0 {
            match self.next()? {
                '\\' => self.at += 1,
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
        self.chars.get(start..self.at - 1).map(<[char]>::to_vec)
    }

    /// The characters up to a `$` that is not a price, which is taken; `None` when there is none.
    fn up_to_dollar(&mut self) -> Option<Vec<char>> {
        let start = self.at;
        while let Some(c) = self.next() {
            match c {
                '\\' => self.at += 1,
                '$' => return self.chars.get(start..self.at - 1).map(<[char]>::to_vec),
                _ => {}
            }
        }
        self.at = start;
        None
    }
}

/// A value of BibTeX without commands. The braces stay: they keep capitals.
fn words(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let mut reader = Reader { chars: &chars, at: 0 };
    let mut out = String::new();
    while let Some(c) = reader.next() {
        match c {
            '\\' => word_command(&mut reader, &mut out),
            '$' => match reader.up_to_dollar() {
                Some(inside) => formula(&inside, &mut out),
                None => out.push_str("\\$"),
            },
            '~' => out.push('\u{a0}'),
            '`' => out.push(if reader.take('`') { '“' } else { '‘' }),
            '\'' if reader.take('\'') => out.push('”'),
            _ => out.push(c),
        }
    }
    out
}

/// Writes a formula between dollars, when it holds something.
fn formula(inside: &[char], out: &mut String) {
    let written = math(inside).split_whitespace().collect::<Vec<_>>().join(" ");
    if !written.is_empty() {
        out.push_str(&format!("${written}$"));
    }
}

/// Writes what a command outside a formula stands for.
fn word_command(reader: &mut Reader<'_>, out: &mut String) {
    let name = reader.name();
    if let Some((letter, end)) = accented(&name, reader.chars, reader.at) {
        reader.at = end;
        out.push_str(&letter);
        return;
    }
    match name.as_str() {
        // The library reads these, and they would mean something without their backslash.
        "&" | "%" | "$" | "#" | "_" | "{" | "}" => out.push_str(&format!("\\{name}")),
        "," | ";" | ":" => out.push('\u{2009}'),
        "-" | "/" | "@" | "!" | "" => {}
        "\\" | " " | "\n" => out.push(' '),
        "ldots" | "dots" | "textellipsis" => out.push('…'),
        "textsubscript" | "textsuperscript" => {
            let sign = if name == "textsubscript" { '_' } else { '^' };
            let words = upright(&reader.argument().unwrap_or_default());
            out.push_str(&format!("$\"\"{sign}{words}$"));
        }
        "ensuremath" => formula(&reader.argument().unwrap_or_default(), out),
        "href" => {
            reader.argument();
            braced(reader, out);
        }
        "SI" | "qty" => {
            braced(reader, out);
            out.push('\u{a0}');
            braced(reader, out);
        }
        name if LOOKS.contains(&name) => braced(reader, out),
        name => {
            let letter = LETTERS.iter().chain(&NAMES).find(|(own, _)| *own == name).map(|(_, letter)| *letter);
            match letter.or_else(|| sign(name)) {
                Some(letter) => out.push_str(letter),
                // Not known: its words are printed by what follows, its name when nothing does.
                None if SWITCHES.contains(&name) || reader.peek() == Some('{') => {}
                None => out.push_str(name.strip_prefix("text").unwrap_or(name)),
            }
            // A space after a command only ends it.
            reader.take(' ');
        }
    }
}

/// Writes the argument that comes next between braces, without its commands.
fn braced(reader: &mut Reader<'_>, out: &mut String) {
    if let Some(inside) = reader.argument() {
        let inside: String = inside.into_iter().collect();
        out.push_str(&format!("{{{}}}", words(&inside)));
    }
}

/// The words of a formula that are upright, as Typst writes them: between quotes.
fn upright(inside: &[char]) -> String {
    let inside: String = inside.iter().filter(|c| !matches!(c, '"' | '$')).collect();
    let plain = super::plain(&inside);
    format!("\"{}\"", plain.replace(['\\', '"'], ""))
}

/// A formula of LaTeX as one of Typst.
fn math(inside: &[char]) -> String {
    let mut reader = Reader { chars: inside, at: 0 };
    let mut out = String::new();
    while let Some(c) = reader.next() {
        match c {
            '\\' => math_command(&mut reader, &mut out),
            '^' | '_' => {
                let argument = math(&reader.argument().unwrap_or_default());
                // Nothing before it: an index of nothing, as in `$^3$He`.
                if out.trim_end().is_empty() {
                    out.push_str("\"\"");
                }
                let base = out.trim_end().len();
                out.truncate(base);
                out.push_str(&format!("{c}({}) ", argument.trim()));
            }
            '{' | '}' | '$' => {}
            '~' => out.push(' '),
            // Letters side by side are a word for Typst: a space parts them. Digits stay together.
            _ if c.is_alphabetic() => out.push_str(&format!("{c} ")),
            '/' | '#' | '&' | '"' | '(' | ')' | '@' | '`' | '*' => out.push_str(&format!("\\{c}")),
            _ => out.push(c),
        }
    }
    out
}

/// Writes what a command of a formula stands for.
fn math_command(reader: &mut Reader<'_>, out: &mut String) {
    let name = reader.name();
    match name.as_str() {
        "," | ";" | ":" | "!" | " " | "" | "quad" | "left" | "right" | "limits" => out.push(' '),
        "&" | "%" | "$" | "#" | "_" => out.push_str(&format!("\"{name}\"")),
        "{" | "}" => out.push_str(&format!("\\{name}")),
        "circ" => out.push_str("° "),
        "ldots" | "dots" | "cdots" => out.push_str("… "),
        "frac" => {
            let (over, under) = (reader.argument().unwrap_or_default(), reader.argument().unwrap_or_default());
            out.push_str(&format!("frac({}, {}) ", math(&over).trim(), math(&under).trim()));
        }
        name if SWITCHES.contains(&name) => out.push(' '),
        name if UPRIGHT.contains(&name) => {
            out.push_str(&upright(&reader.argument().unwrap_or_default()));
            out.push(' ');
        }
        name => match (FACES.iter().find(|(own, _)| *own == name), sign(name)) {
            (Some((_, face)), _) => {
                let argument = math(&reader.argument().unwrap_or_default());
                out.push_str(&format!("{face}({}) ", argument.trim()));
            }
            (None, Some(sign)) => out.push_str(&format!("{sign} ")),
            // A function (`\sin`), or a command that is not known: its name, upright.
            (None, None) => out.push_str(&format!("\"{name}\" ")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_has_no_command_left() {
        let read = |title: &str| words(title);
        assert_eq!(read("On \\textit{E. coli} and {\\em more}"), "On {E. coli} and {more}");
        assert_eq!(read("Dvo\\v{r}\\'ak \\& {\\'E}cole, 50\\,\\%"), "Dvořák \\& {É}cole, 50\u{2009}\\%");
        assert_eq!(read("{\\alpha}-decay by {\\LaTeX} \\ldots"), "{α}-decay by {LaTeX} …");
        assert_eq!(read("``Old'' \\unknown{word}, 3~m, 5\\$"), "“Old” {word}, 3\u{a0}m, 5\\$");
        assert_eq!(read("\\textsuperscript{3}He in CO$_2$"), "$\"\"^\"3\"$He in CO$\"\"_(2)$");
        assert_eq!(read("A price in $ alone"), "A price in \\$ alone");
    }

    #[test]
    fn a_small_formula_is_typst_s() {
        let read = |formula: &str| words(&format!("${formula}$"));
        assert_eq!(read("Re = 10^{-3}"), "$R e = 10^(-3)$");
        assert_eq!(read("\\mathrm{Re} \\approx \\mathbf{u}\\cdot\\nabla"), "$\"Re\" ≈ bold(u) ⋅ ∇$");
        assert_eq!(read("\\frac{a}{b} f(x)/2"), "$frac(a, b) f \\(x \\)\\/2$");
        assert_eq!(read("\\sin \\theta^\\circ"), "$\"sin\" θ^(°)$");
        assert_eq!(read(""), "");
    }

    #[test]
    fn a_thesis_has_its_school_and_a_name_its_particle() {
        let text = "@phdthesis{a, author = {van Ingen, J. L. and Jan de la Tour and Lamb, H.}, school = {Delft}}\n\
                    @techreport{b, institution = {NACA}, publisher = {Other}}\n";
        let mut file = BibSource::parse(text);
        file.for_typst(&mut BTreeSet::new());
        let entry = file.entry("a").expect("there");
        assert_eq!(entry.get("publisher"), Some("Delft"));
        assert_eq!(entry.get("author"), Some("{van Ingen}, J. L. and {de la Tour}, Jan and Lamb, H."));
        assert_eq!(file.entry("b").and_then(|entry| entry.get("publisher")), Some("Other"));
    }

    #[test]
    fn pages_in_pieces_keep_their_commas_and_volumes_that_are_no_number_are_told() {
        let text = "@article{a, pages = {1--5, 8}, volume = {B269}}\n@article{b, pages = {1--5}, volume = {XII}}\n\
                    @article{c, volume = {12--13}}\n@article{d, volume = 7}\n";
        let mut file = BibSource::parse(text);
        file.for_typst(&mut BTreeSet::new());
        assert_eq!(file.entry("a").and_then(|entry| entry.get("pages")), Some("1--5{,} 8"));
        assert_eq!(file.entry("b").and_then(|entry| entry.get("pages")), Some("1--5"));
        let told = file.volumes_not_printed();
        assert_eq!(told.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(), ["a", "c"]);
    }

    #[test]
    fn a_file_without_commands_is_copied_and_a_key_given_twice_names_the_first() {
        let kept = "% Mine\n@article{a, title = {Waves}, year = 1999, url = {http://a.b/~c}}\n";
        let mut file = BibSource::parse(kept);
        assert!(file.for_typst(&mut BTreeSet::new()).is_empty());
        assert_eq!(file.text(), kept);
        let mut file = BibSource::parse("@misc{a, title = {First}}\n@misc{a, title = {Second}}\n@misc{b}\n");
        let mut seen = BTreeSet::from(["b".to_string()]);
        assert_eq!(file.for_typst(&mut seen), ["a", "b"]);
        assert!(file.text().contains("First") && !file.text().contains("Second"));
    }
}
