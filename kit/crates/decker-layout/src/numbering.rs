//! Numbering: how the number of a section, a list item or a note is written.
//!
//! A numbering is given as a pattern, the way Typst writes them: the numerals of each
//! level (`1`, `a`, `A`, `i`, `I`, `*`) with what is printed around them. `1.1` numbers
//! sections 1, 1.1, 1.1.1; `1.1.` adds a last full stop; `(1)(a)` gives (1) and (1)(a).

/// A way to write a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Numeral {
    /// 1, 2, 3.
    Arabic,
    /// a, b, c… z, aa, ab.
    LowerLetter,
    /// A, B, C.
    UpperLetter,
    /// i, ii, iii, iv.
    LowerRoman,
    /// I, II, III, IV.
    UpperRoman,
    /// *, †, ‡, §, ¶, ‖, then each doubled.
    Symbol,
}

/// The signs of [`Numeral::Symbol`], in order.
const SYMBOLS: [char; 6] = ['*', '†', '‡', '§', '¶', '‖'];

impl Numeral {
    /// The numeral a character of a pattern stands for; `None` for a character that is
    /// printed as it is.
    pub fn from_char(c: char) -> Option<Numeral> {
        match c {
            '1' => Some(Numeral::Arabic),
            'a' => Some(Numeral::LowerLetter),
            'A' => Some(Numeral::UpperLetter),
            'i' => Some(Numeral::LowerRoman),
            'I' => Some(Numeral::UpperRoman),
            '*' => Some(Numeral::Symbol),
            _ => None,
        }
    }

    /// The character that stands for the numeral in a pattern.
    pub fn to_char(self) -> char {
        match self {
            Numeral::Arabic => '1',
            Numeral::LowerLetter => 'a',
            Numeral::UpperLetter => 'A',
            Numeral::LowerRoman => 'i',
            Numeral::UpperRoman => 'I',
            Numeral::Symbol => '*',
        }
    }

    /// Writes a number. Zero, which letters and Roman numerals cannot say, is written 0.
    pub fn write(self, number: usize) -> String {
        if number == 0 {
            return String::from("0");
        }
        match self {
            Numeral::Arabic => number.to_string(),
            Numeral::LowerLetter => letters(number).to_lowercase(),
            Numeral::UpperLetter => letters(number),
            Numeral::LowerRoman => roman(number).to_lowercase(),
            Numeral::UpperRoman => roman(number),
            Numeral::Symbol => {
                let sign = SYMBOLS[(number - 1) % SYMBOLS.len()];
                // After the last sign they come again, doubled, then tripled.
                std::iter::repeat_n(sign, (number - 1) / SYMBOLS.len() + 1).collect()
            }
        }
    }
}

/// A number in capital letters: A, B… Z, AA, AB…
fn letters(number: usize) -> String {
    let mut left = number;
    let mut reversed = Vec::new();
    while left > 0 {
        left -= 1;
        // `left % 26` is below 26, so it fits in the `u8` that a letter is counted with.
        reversed.push(char::from(b'A' + u8::try_from(left % 26).unwrap_or(0)));
        left /= 26;
    }
    reversed.iter().rev().collect()
}

/// A number in capital Roman numerals: 4 is IV. From 4000 on, which they cannot say, the
/// number is written in figures.
pub fn roman(number: usize) -> String {
    if number == 0 || number >= 4000 {
        return number.to_string();
    }
    /// The values Roman numerals are made of, largest first.
    const PARTS: [(usize, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut left = number;
    let mut written = String::new();
    for (value, letters) in PARTS {
        while left >= value {
            written.push_str(letters);
            left -= value;
        }
    }
    written
}

/// A numbering pattern, taken apart.
///
/// ```
/// use decker_layout::Pattern;
///
/// let sections = Pattern::parse("1.1.");
/// assert_eq!(sections.format(&[2]), "2.");
/// assert_eq!(sections.format(&[2, 3, 1]), "2.3.1.");
///
/// let items = Pattern::parse("(1)(a)");
/// assert_eq!(items.label(0, 3), "(3)");
/// assert_eq!(items.label(1, 3), "(c)");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// For each level, what is printed before its number and how the number is written.
    /// Levels deeper than the pattern has are written like its last.
    pub levels: Vec<(String, Numeral)>,
    /// What is printed after the last number.
    pub suffix: String,
}

/// `Display` is the trait behind `to_string()`: a pattern is written back as it is read,
/// which is also how Typst writes its own numbering patterns.
impl std::fmt::Display for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (before, numeral) in &self.levels {
            write!(f, "{before}{}", numeral.to_char())?;
        }
        write!(f, "{}", self.suffix)
    }
}

impl Pattern {
    /// Takes a pattern apart. A pattern with no numeral in it is read as `1.`.
    pub fn parse(pattern: &str) -> Pattern {
        let mut levels = Vec::new();
        let mut before = String::new();
        for c in pattern.trim().chars() {
            match Numeral::from_char(c) {
                // `take` gives the text gathered so far and leaves an empty one.
                Some(numeral) => levels.push((std::mem::take(&mut before), numeral)),
                None => before.push(c),
            }
        }
        if levels.is_empty() {
            return Pattern { levels: vec![(String::new(), Numeral::Arabic)], suffix: String::from(".") };
        }
        Pattern { levels, suffix: before }
    }

    /// The level of the pattern used for a depth, from 0: the last one for depths the
    /// pattern does not have.
    fn level(&self, depth: usize) -> Option<&(String, Numeral)> {
        self.levels.get(depth).or(self.levels.last())
    }

    /// Writes the numbers of nested levels together: 2, 3, 1 as `2.3.1`.
    pub fn format(&self, numbers: &[usize]) -> String {
        let mut written = String::new();
        for (depth, number) in numbers.iter().enumerate() {
            if let Some((before, numeral)) = self.level(depth) {
                written.push_str(before);
                written.push_str(&numeral.write(*number));
            }
        }
        written + &self.suffix
    }

    /// The pattern of a level, from 0, for a number printed without those above it: `A.` for the
    /// second of `I.A.1.`. What the pattern prints after the numeral goes with it.
    ///
    /// ```
    /// use decker_layout::Pattern;
    ///
    /// let ieee = Pattern::parse("I.A.1)a)");
    /// let own: Vec<String> = (0..4).map(|level| ieee.own(level).format(&[2])).collect();
    /// assert_eq!(own, ["II.", "B.", "2)", "b)"]);
    /// ```
    #[must_use]
    pub fn own(&self, depth: usize) -> Pattern {
        let first = self.levels.first().map(|(before, _)| before.clone()).unwrap_or_default();
        let before = if depth == 0 { first } else { String::new() };
        let numeral = self.level(depth).map_or(Numeral::Arabic, |(_, numeral)| *numeral);
        let suffix = self.levels.get(depth + 1).map_or(&self.suffix, |(after, _)| after).clone();
        Pattern { levels: vec![(before, numeral)], suffix }
    }

    /// How the appendices are numbered, whatever the sections are: A, A.1, A.1.1.
    #[must_use]
    pub fn of_appendices() -> Pattern {
        Pattern::parse("A.1")
    }

    /// Writes the number of one item at a depth, from 0, by itself: what labels an item
    /// of a nested list. It has what the pattern prints before its first number and after
    /// its last.
    pub fn label(&self, depth: usize, number: usize) -> String {
        let before = self.levels.first().map(|(before, _)| before.as_str()).unwrap_or_default();
        let numeral = self.level(depth).map_or(Numeral::Arabic, |(_, numeral)| *numeral);
        format!("{before}{}{}", numeral.write(number), self.suffix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_is_written_back_as_it_is_read() {
        for pattern in ["1.1", "(a)", "A.1.", "Section I-1:", "1."] {
            assert_eq!(Pattern::parse(pattern).to_string(), pattern);
        }
    }

    #[test]
    fn numbers_in_roman_numerals() {
        let all: Vec<String> = [1, 4, 9, 14, 40, 1994].into_iter().map(roman).collect();
        assert_eq!(all, ["I", "IV", "IX", "XIV", "XL", "MCMXCIV"]);
        assert_eq!(roman(4000), "4000");
    }

    #[test]
    fn each_numeral_writes_numbers_its_way() {
        let write = |c: char, n: usize| Numeral::from_char(c).map(|numeral| numeral.write(n));
        assert_eq!(write('1', 12).as_deref(), Some("12"));
        assert_eq!(write('a', 3).as_deref(), Some("c"));
        assert_eq!(write('A', 27).as_deref(), Some("AA"));
        assert_eq!(write('i', 4).as_deref(), Some("iv"));
        assert_eq!(write('I', 9).as_deref(), Some("IX"));
        assert_eq!(write('*', 2).as_deref(), Some("†"));
        assert_eq!(write('*', 7).as_deref(), Some("**"));
        assert_eq!(write('a', 0).as_deref(), Some("0"));
        assert_eq!(write('x', 1), None);
    }

    #[test]
    fn a_pattern_numbers_nested_levels() {
        assert_eq!(Pattern::parse("1.1").format(&[2, 3]), "2.3");
        assert_eq!(Pattern::parse("1.1").format(&[2, 3, 4]), "2.3.4", "deeper levels go on like the last");
        assert_eq!(Pattern::parse("I.A.1").format(&[2, 3, 4]), "II.C.4");
        assert_eq!(Pattern::parse("A.1").format(&[1]), "A");
        assert_eq!(Pattern::parse("").format(&[3]), "3.");
    }

    #[test]
    fn a_pattern_labels_the_items_of_nested_lists() {
        let labels = |pattern: &str| {
            let pattern = Pattern::parse(pattern);
            [pattern.label(0, 2), pattern.label(1, 2), pattern.label(2, 2), pattern.label(3, 2)]
        };
        assert_eq!(labels("1."), ["2.", "2.", "2.", "2."]);
        assert_eq!(labels("1.a.i."), ["2.", "b.", "ii.", "ii."]);
        assert_eq!(labels("(1)(a)(i)"), ["(2)", "(b)", "(ii)", "(ii)"]);
    }
}
