//! Formulas in words, for people who listen to a PDF.
//!
//! A screen reader cannot read the drawing of a formula: the file must say it in words, and
//! PDF/UA refuses one that does not. The words are made here from the formula as Typst
//! understood it, so a notation is said as it is printed, and a formula of a Typst project
//! counts too. They say everything the formula shows, in its order, with the ends of a long
//! fraction or root told ("end fraction"): `x^2/2` is "x squared over 2".
//!
//! The words are in the language of the text around the formula (`words.rs`). In a language
//! decker has no words for, the formula is written on one line with its signs, which screen
//! readers name themselves.
//!
//! *Written for Typst 0.14. What to check at an upgrade: the elements of `typst::math` and the
//! names of their fields; `EquationElem::{alt, locale}`; how `typst-pdf` finds the element (in
//! the tags of the frames, `tags/tree/build.rs`).*

mod in_pages;
mod words;

use typst::foundations::{Content, SequenceElem, StyleChain, StyledElem, SymbolElem};
use typst::math::{
    AccentElem, AttachElem, BinomElem, CancelElem, CasesElem, ClassElem, EquationElem, FracElem, LimitsElem, LrElem,
    MatElem, MidElem, OpElem, OverbraceElem, OverbracketElem, OverlineElem, OverparenElem, OvershellElem, PrimesElem,
    RootElem, ScriptsElem, StretchElem, UnderbraceElem, UnderbracketElem, UnderlineElem, UnderparenElem,
    UndershellElem, VecElem,
};
use typst::text::TextElem;

pub(crate) use in_pages::describe;
pub use in_pages::say_formula;
use words::Words;

/// The words of a formula, in a language (`en`, `fr`); never empty, so that a file can always
/// be made.
fn spoken(formula: &Content, language: &str) -> String {
    let words = words::of(language);
    let said = Speaker { words }.say(formula);
    if said.is_empty() {
        words.empty.to_string()
    } else {
        said
    }
}

/// Turns the pieces of a formula into words.
#[derive(Clone, Copy)]
struct Speaker {
    /// The words of the language.
    words: &'static Words,
}

impl Speaker {
    /// The words of a piece of a formula.
    fn say(self, piece: &Content) -> String {
        if let Some(sequence) = piece.to_packed::<SequenceElem>() {
            return joined(sequence.children.iter().map(|child| self.say(child)));
        }
        if let Some(styled) = piece.to_packed::<StyledElem>() {
            return self.say(&styled.child);
        }
        if let Some(symbol) = piece.to_packed::<SymbolElem>() {
            return joined(symbol.text.chars().map(|sign| self.sign(sign)));
        }
        if let Some(text) = piece.to_packed::<TextElem>() {
            return self.text(&text.text);
        }
        self.scripts(piece)
            .or_else(|| self.stacked(piece))
            .or_else(|| self.table(piece))
            .unwrap_or_else(|| self.around(piece))
    }

    /// Letters set as text: a number or a word stays as it is, a sign alone is named.
    fn text(self, text: &str) -> String {
        let mut signs = text.chars();
        match (signs.next(), signs.next()) {
            (Some(sign), None) => self.sign(sign),
            _ => text.trim().to_string(),
        }
    }

    /// One sign.
    fn sign(self, sign: char) -> String {
        if sign.is_whitespace() || sign.is_control() {
            return String::new();
        }
        let named = self.words.sign(sign);
        // An integral or a sum alone is of what follows it, as one with limits.
        if is_big(sign) {
            joined([named, self.words.of.to_string()])
        } else {
            named
        }
    }

    /// What has something above or below: an exponent, an index, the limits of a sum, an accent.
    fn scripts(self, piece: &Content) -> Option<String> {
        let words = self.words;
        if let Some(primes) = piece.to_packed::<PrimesElem>() {
            return Some(joined((0..primes.count).map(|_| words.prime.to_string())));
        }
        if let Some(accent) = piece.to_packed::<AccentElem>() {
            return Some(joined([self.say(&accent.base), words.accent(accent.accent.0)]));
        }
        let attached = piece.to_packed::<AttachElem>()?;
        // Every field but the base may be left out; Typst reads one through the styles in force.
        let of = |field: Option<Content>| field.map(|content| self.say(&content)).filter(|said| !said.is_empty());
        let plain = StyleChain::default();
        let (above, below) = (attached.t.get_cloned(plain), of(attached.b.get_cloned(plain)));
        if let Some(base) = operator(&attached.base) {
            return Some(self.limits(&base, below, of(above)));
        }
        let before = [attached.bl.get_cloned(plain), attached.tl.get_cloned(plain)];
        let [index_before, power_before] = before.map(of);
        let powers = [attached.tr.get_cloned(plain), above];
        Some(joined([
            index_before.map(|said| words.index.fill(&said, "")).unwrap_or_default(),
            power_before.map(|said| words.power.fill(&said, "")).unwrap_or_default(),
            self.say(&attached.base),
            of(attached.br.get_cloned(plain)).or(below).map(|said| words.index.fill(&said, "")).unwrap_or_default(),
            joined(powers.into_iter().flatten().map(|power| self.power(&power))),
        ]))
    }

    /// An exponent: "squared", "prime", "to the power n".
    fn power(self, power: &Content) -> String {
        if power.is::<PrimesElem>() {
            return self.say(power);
        }
        match self.say(power).as_str() {
            "" => String::new(),
            "2" => self.words.squared.to_string(),
            "3" => self.words.cubed.to_string(),
            // `f^*`, `A^dagger`: "f star", since it is no power.
            said if matches!(power.plain_text().as_str(), "*" | "∗" | "⋆" | "†" | "⊤" | "⊥" | "′") => {
                said.to_string()
            }
            said => self.words.power.fill(said, ""),
        }
    }

    /// A sum, an integral or a limit, with what stands under and over it.
    fn limits(self, base: &Base, below: Option<String>, above: Option<String>) -> String {
        let words = self.words;
        let name = match base {
            Base::Big(sign) => words.sign(*sign),
            Base::Named(name) => words.operator(name),
        };
        let range = match (below, above) {
            (Some(from), Some(to)) => words.range.fill(&from, &to),
            (Some(place), None) if matches!(base, Base::Named(name) if name.starts_with("lim")) => {
                words.toward.fill(&place, "")
            }
            (Some(over), None) => words.domain.fill(&over, ""),
            (None, Some(to)) => words.power.fill(&to, ""),
            (None, None) => String::new(),
        };
        joined([name, range, words.of.to_string()])
    }

    /// What is one thing on top of another, or under a sign: a fraction, a root, a bar.
    fn stacked(self, piece: &Content) -> Option<String> {
        let words = self.words;
        if let Some(fraction) = piece.to_packed::<FracElem>() {
            return Some(words.fraction.fill(&self.say(&fraction.num), &self.say(&fraction.denom)));
        }
        if let Some(binomial) = piece.to_packed::<BinomElem>() {
            let lower = list(binomial.lower.iter().map(|lower| self.say(lower)), ", ");
            return Some(words.binomial.fill(&self.say(&binomial.upper), &lower));
        }
        if let Some(root) = piece.to_packed::<RootElem>() {
            let inside = self.say(&root.radicand);
            let index = root.index.get_cloned(StyleChain::default()).map(|index| self.say(&index)).unwrap_or_default();
            return Some(match index.as_str() {
                "" | "2" => words.root.fill(&inside, ""),
                "3" => words.cube_root.fill(&inside, ""),
                index => words.nth_root.fill(&inside, index),
            });
        }
        let line = piece.to_packed::<OverlineElem>().map(|line| (&line.body, '\u{304}'));
        let line = line.or_else(|| piece.to_packed::<UnderlineElem>().map(|line| (&line.body, '\u{332}')));
        line.map(|(body, bar)| joined([self.say(body), words.accent(bar)]))
    }

    /// A matrix, a vector, the cases of a definition.
    fn table(self, piece: &Content) -> Option<String> {
        let words = self.words;
        if let Some(matrix) = piece.to_packed::<MatElem>() {
            let rows = matrix.rows.iter().map(|row| list(row.iter().map(|cell| self.say(cell)), ", "));
            return Some(words.matrix.fill(&list(rows, "; "), ""));
        }
        if let Some(vector) = piece.to_packed::<VecElem>() {
            return Some(words.vector.fill(&list(vector.children.iter().map(|one| self.say(one)), ", "), ""));
        }
        let cases = piece.to_packed::<CasesElem>()?;
        Some(words.cases.fill(&list(cases.children.iter().map(|one| self.say(one)), "; "), ""))
    }

    /// What only draws something around its content: its content is said. What is said of a
    /// brace comes after what the brace is over. A thing that is not of a formula says its text.
    fn around(self, piece: &Content) -> String {
        if let Some(pair) = piece.to_packed::<LrElem>() {
            return self.between(&pair.body);
        }
        if let Some(operator) = piece.to_packed::<OpElem>() {
            return self.words.operator(&operator.text.plain_text());
        }
        if let Some(body) = body_of(piece) {
            // What the template's `decimal` makes: the pieces of `0,5` are one number.
            let is_number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
            let whole = piece.is::<ClassElem>().then(|| body.plain_text());
            if let Some(number) = whole.filter(|text| text.split(',').count() == 2 && text.split(',').all(is_number)) {
                return number.to_string();
            }
            return self.say(body);
        }
        match annotated(piece) {
            Some((body, note)) => {
                let note = note.map(|note| self.say(&note)).unwrap_or_default();
                if note.is_empty() {
                    self.say(body)
                } else {
                    format!("{}, {note},", self.say(body))
                }
            }
            None => self.text(&piece.plain_text()),
        }
    }

    /// What stands between a pair of signs that grow with it. Two bars are an absolute value or
    /// a norm; other signs are said where they are.
    fn between(self, body: &Content) -> String {
        let signs = |sign: &Content| {
            sign.to_packed::<SymbolElem>()
                .map(|sign| sign.text.to_string())
                .or_else(|| sign.to_packed::<TextElem>().map(|sign| sign.text.to_string()))
        };
        if let Some(sequence) = body.to_packed::<SequenceElem>() {
            if let [first, inside @ .., last] = sequence.children.as_slice() {
                let inside = || joined(inside.iter().map(|one| self.say(one)));
                match (signs(first).as_deref(), signs(last).as_deref()) {
                    (Some("|"), Some("|")) => return self.words.absolute.fill(&inside(), ""),
                    (Some("‖"), Some("‖")) => return self.words.norm.fill(&inside(), ""),
                    _ => {}
                }
            }
        }
        self.say(body)
    }
}

/// What limits are written on.
enum Base {
    /// A sign: ∑, ∫.
    Big(char),
    /// A word: lim, max.
    Named(String),
}

/// The sign or the word limits are written on; `None` for what takes exponents instead.
fn operator(base: &Content) -> Option<Base> {
    if let Some(operator) = base.to_packed::<OpElem>() {
        let limits = operator.limits.get(StyleChain::default());
        return limits.then(|| Base::Named(operator.text.plain_text().to_string()));
    }
    if let Some(limits) = base.to_packed::<LimitsElem>() {
        return operator(&limits.body);
    }
    if let Some(scripts) = base.to_packed::<ScriptsElem>() {
        return operator(&scripts.body);
    }
    let mut signs = base.to_packed::<SymbolElem>()?.text.chars();
    let sign = signs.next().filter(|sign| is_big(*sign))?;
    signs.next().is_none().then_some(Base::Big(sign))
}

/// Whether a sign is said with what it is of: the sum of, the integral of.
fn is_big(sign: char) -> bool {
    // Products and sums; integrals; the large forms of union, intersection and the like.
    matches!(sign, '∏'..='∑' | '∫'..='∳' | '⋀'..='⋃' | '⨀'..='⨆' | '⨌')
}

/// The content of an element that only changes how it is drawn, or of a formula inside the
/// formula: a notation of the document is one.
fn body_of(piece: &Content) -> Option<&Content> {
    /// The body of an element when it is of this kind.
    macro_rules! body {
        ($($kind:ty),*) => { $( if let Some(element) = piece.to_packed::<$kind>() { return Some(&element.body); } )* };
    }
    body!(MidElem, CancelElem, ClassElem, ScriptsElem, LimitsElem, StretchElem, EquationElem);
    None
}

/// The content of a brace over or under something, and what is written on it.
fn annotated(piece: &Content) -> Option<(&Content, Option<Content>)> {
    /// The body and the annotation of an element when it is of this kind.
    macro_rules! brace {
        ($($kind:ty),*) => { $( if let Some(element) = piece.to_packed::<$kind>() {
            return Some((&element.body, element.annotation.get_cloned(StyleChain::default())));
        } )* };
    }
    brace!(UnderbraceElem, OverbraceElem, UnderbracketElem, OverbracketElem);
    brace!(UnderparenElem, OverparenElem, UndershellElem, OvershellElem);
    None
}

/// Words after each other, without the empty ones. No space comes before a comma, nor before the
/// `^`, `_` or `²` of a formula written with its signs.
fn joined(pieces: impl IntoIterator<Item = String>) -> String {
    let mut said = String::new();
    for piece in pieces.into_iter().filter(|piece| !piece.is_empty()) {
        if !said.is_empty() && !piece.starts_with([',', ';', '^', '_', '²', '³', '′']) {
            said.push(' ');
        }
        said.push_str(&piece);
    }
    said
}

/// The items of a list, with what is between two.
fn list(items: impl Iterator<Item = String>, between: &str) -> String {
    items.collect::<Vec<_>>().join(between)
}

#[cfg(test)]
mod tests;
