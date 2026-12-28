//! The order of the entries in the lists.
//!
//! A list prints its entries as the file has them, which is as the notations window shows them. A document
//! may ask for another order: these methods give the set with its entries moved.

use super::model::NotationSet;

/// The Greek letters by their names in Typst, in the order of their alphabet.
const GREEK: [&str; 24] = [
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa", "lambda", "mu", "nu", "xi",
    "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi", "psi", "omega",
];

/// What a letter is sorted by: its alphabet (0 for signs and figures, 1 for Latin, 2 for Greek), its place there, and
/// whether it is small: a capital comes before the small letter.
type Place = (u8, u32, bool);

/// Where a symbol, written in Typst, is in an alphabetical list: Latin letters come before the Greek ones. The
/// functions around a letter don't count: `dot(m)` is with `m`.
fn places(symbol: &str) -> Vec<Place> {
    let mut places = Vec::new();
    let mut rest = symbol;
    while let Some(first) = rest.chars().next() {
        if !first.is_alphabetic() {
            if first.is_ascii_digit() {
                places.push((0, u32::from(first), false));
            }
            rest = &rest[first.len_utf8()..];
            continue;
        }
        let end = rest.find(|c: char| !c.is_alphabetic()).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        rest = after;
        let lower = word.to_lowercase();
        if let Some(place) = GREEK.iter().position(|name| *name == lower) {
            places.push((2, place as u32, !first.is_uppercase()));
        } else if !(after.starts_with('(') && word.chars().count() > 1) {
            places.extend(word.chars().map(of_letter));
        }
    }
    places
}

/// See [`Place`].
fn of_letter(letter: char) -> Place {
    /// The letters of Greek in Unicode, with the final sigma left out.
    const LETTERS: &str = "αβγδεζηθικλμνξοπρστυφχψω";
    let small = letter.to_lowercase().next().unwrap_or(letter);
    match LETTERS.chars().position(|one| one == small) {
        Some(place) => (2, place as u32, letter == small),
        None => (1, u32::from(small), letter == small),
    }
}

impl NotationSet {
    /// The set with its notations in the order of their symbols, and its acronyms in that of their short forms, in
    /// `language`. An entry that has a `sort` text goes where this text would.
    ///
    /// ```
    /// use decker_science::NotationSet;
    ///
    /// let set = NotationSet::from_toml(
    ///     "[notations.density]\nsymbol = 'rho'\n[notations.velocity]\nsymbol = 'bold(u)'\n[notations.area]\nsymbol = 'A'\n",
    /// )?;
    /// let names: Vec<String> = set.alphabetical("en").notations.into_iter().map(|one| one.name).collect();
    /// assert_eq!(names, ["area", "velocity", "density"]);
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    #[must_use]
    pub fn alphabetical(&self, language: &str) -> NotationSet {
        let mut set = self.clone();
        // The sort is "stable": entries with equal keys stay in the order of the file.
        set.notations.sort_by_cached_key(|one| {
            let symbol = self.text_in(&one.symbol, language).map_or("", |found| found.typst.as_str());
            places(if one.sort.is_empty() { symbol } else { &one.sort })
        });
        set.acronyms.sort_by_cached_key(|one| {
            let short = self.text_in(&one.short, language).map_or("", |found| found.typst.as_str());
            if one.sort.is_empty() { short } else { &one.sort }.to_lowercase()
        });
        set
    }

    /// The set with the entries of these names first, in this order. The others follow, in the order of the file.
    #[must_use]
    pub fn ordered_as(&self, names: &[String]) -> NotationSet {
        let mut set = self.clone();
        let place = |name: &str| names.iter().position(|one| one == name).unwrap_or(names.len());
        set.notations.sort_by_cached_key(|one| place(&one.name));
        set.acronyms.sort_by_cached_key(|one| place(&one.name));
        set
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_are_sorted_as_letters_whatever_is_around_them() {
        let mut symbols = ["rho_\"s\"", "dot(m)", "T_\"f\"", "Delta p", "macron(u)", "T", "α", "c_p", "k"];
        symbols.sort_by_key(|symbol| places(symbol));
        assert_eq!(symbols, ["c_p", "k", "dot(m)", "T", "T_\"f\"", "macron(u)", "α", "Delta p", "rho_\"s\""]);
    }

    #[test]
    fn a_set_follows_names_or_letters() {
        let set = NotationSet::from_toml(
            "[notations.first]\nsymbol = 'z'\n[notations.second]\nsymbol = 'a'\n\
             [notations.third]\nsymbol = 'q'\nsort = 'b'\n\
             [acronyms.rans]\nshort = 'RANS'\nlong = 'r'\n[acronyms.dns]\nshort = 'DNS'\nlong = 'd'\n",
        )
        .unwrap();
        let names = |set: &NotationSet| -> Vec<String> {
            let notations = set.notations.iter().map(|one| one.name.clone());
            notations.chain(set.acronyms.iter().map(|one| one.name.clone())).collect()
        };
        assert_eq!(names(&set), ["first", "second", "third", "rans", "dns"]);
        assert_eq!(names(&set.alphabetical("en")), ["second", "third", "first", "dns", "rans"]);
        let used = ["third".to_string(), "dns".to_string()];
        assert_eq!(names(&set.ordered_as(&used)), ["third", "first", "second", "dns", "rans"]);
    }
}
