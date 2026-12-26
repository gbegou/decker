//! The names of files made by a pattern, for a person who keeps their papers in one folder.
//!
//! The pattern is written as that of the citation keys (`patterns.rs`), in the words of JabRef:
//! `[year]_[auth:ascii]_[title:snake:ascii]` gives `2001_Roe_Approximate_Riemann_solvers`. Two things
//! differ. A key is made of letters and digits, a file may be named in any language: accents stay
//! unless the pattern says `:ascii`. And a name must be good on every system: a library goes from one
//! computer to another, so what Windows refuses is refused everywhere.

use super::patterns::{filled, names_in, spelled, value_of, KEY_PARTS};
use super::{plain, BibEntry};

/// The patterns offered ready made, the default first.
pub const FILE_PATTERNS: [&str; 3] =
    ["[key]", "[year]_[auth:ascii]_[title:snake:ascii]", "[auth] [year] - [title:truncate80]"];

/// The names a pattern may use beside those of a key.
const FILE_PARTS: [&str; 4] = ["key", "title", "journal", "entrytype"];

/// The longest name, in characters, without its ending. Windows refuses a path of more than 260.
const LONGEST: usize = 120;

/// The longest name in bytes: most systems refuse more than 255, and a rank and an ending follow.
const LONGEST_BYTES: usize = 220;

/// The names Windows keeps for itself, whatever follows them after a dot.
const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];

/// The names a pattern of file names may use, for the window that explains them.
pub fn file_parts() -> impl Iterator<Item = &'static str> {
    FILE_PARTS.into_iter().chain(KEY_PARTS)
}

/// Whether a pattern can name files: its brackets close, its names are known, and it says something
/// of the entry.
#[must_use]
pub fn is_file_pattern(pattern: &str) -> bool {
    names_in(pattern)
        .is_some_and(|names| !names.is_empty() && names.iter().all(|name| file_parts().any(|one| one == *name)))
}

/// Whether a pattern can name folders: as [`is_file_pattern`], but it may be empty, or a plain name.
#[must_use]
pub fn is_folder_pattern(pattern: &str) -> bool {
    names_in(pattern).is_some_and(|names| names.iter().all(|name| file_parts().any(|one| one == *name)))
}

/// The words of a text: what is between two signs that are neither letters nor digits. An apostrophe
/// is inside a word, and goes.
fn words(text: &str) -> String {
    let kept = text.chars().filter(|letter| !"'’`".contains(*letter));
    let spaced: String = kept.map(|letter| if letter.is_alphanumeric() { letter } else { ' ' }).collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A text without its formulas, for a name of plain letters.
fn without_formulas(text: &str) -> String {
    // `\$` is a price.
    let text = text.replace("\\$", " ");
    let parts: Vec<&str> = text.split('$').collect();
    // A `$` alone opens nothing.
    if parts.len() % 2 == 0 {
        return text;
    }
    parts.iter().step_by(2).copied().collect::<Vec<_>>().join(" ")
}

/// Cuts a text at a word, to `most` characters at the longest. A single longer word is cut inside.
fn cut(text: &str, most: usize) -> &str {
    let Some((end, _)) = text.char_indices().nth(most) else { return text };
    let short = &text[..end];
    let whole = text[end..].starts_with([' ', '_', '-']);
    let at = if whole { Some(end) } else { short.rfind([' ', '_', '-']).filter(|at| *at > 0) };
    at.map_or(short, |at| &short[..at]).trim_end_matches([' ', '_', '-'])
}

/// What stands where an entry has nothing for a part.
fn stand_in(name: &str, entry: &BibEntry) -> String {
    match name {
        "auth" | "authors" => "anonymous".to_string(),
        "year" | "shortyear" => "undated".to_string(),
        // The key tells it from the other entries that lack a title.
        "title" | "shorttitle" | "veryshorttitle" if !entry.key.is_empty() => entry.key.clone(),
        _ => "unknown".to_string(),
    }
}

/// What one part of a pattern gives, with its changes: `title:snake:ascii`.
fn part(entry: &BibEntry, name: &str, changes: &[&str]) -> String {
    let ascii = changes.contains(&"ascii");
    let field = |name: &str| {
        let text = entry.get(name).unwrap_or("");
        plain(&if ascii { without_formulas(text) } else { text.to_string() })
    };
    let one_word = |text: &str| words(text).replace(' ', "");
    let mut text = match name {
        "key" => entry.key.clone(),
        "title" => field("title"),
        "journal" => entry.container(),
        "entrytype" => entry.kind.clone(),
        // A name is one word, as in a key, but keeps its accents: "van der Berg", "vanderBerg".
        "auth" => one_word(&entry.first_author()),
        other => value_of(entry, other).unwrap_or_default(),
    };
    text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        text = stand_in(name, entry);
    }
    // In one order, whatever that of the pattern: the words are found before their signs go.
    if ascii && name != "key" {
        text = words(&text).split(' ').map(spelled).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    }
    if changes.contains(&"snake") {
        text = words(&text).replace(' ', "_");
    }
    for change in changes {
        text = match *change {
            "lower" => text.to_lowercase(),
            "upper" => text.to_uppercase(),
            _ => text,
        };
    }
    let most = changes.iter().find_map(|change| change.strip_prefix("truncate")?.parse::<usize>().ok());
    most.map_or(text.clone(), |most| cut(&text, most.max(1)).to_string())
}

/// A text as a name that every system takes: without the signs Windows refuses, a dot or a space at an
/// end, or a name that means a device there. Empty when nothing is left.
///
/// ```
/// use decker_science::bib::safe_name;
///
/// assert_eq!(safe_name("Waves: what/why?"), "Waves - what-why");
/// assert_eq!(safe_name("Écoulement d'un canal. "), "Écoulement d'un canal");
/// assert_eq!(safe_name("con.old"), "con_.old");
/// assert_eq!(safe_name("../.."), "");
/// ```
#[must_use]
pub fn safe_name(text: &str) -> String {
    // A colon reads as a dash: "Waves: a review", "Waves - a review".
    let text = text.replace(": ", " - ");
    let refused = |c: char| c.is_control() || "<>:\"/\\|?*".contains(c);
    let dashed: String = text.chars().map(|c| if refused(c) { '-' } else { c }).collect();
    let ends = |c: char| c == '.' || c == '-' || c.is_whitespace();
    let mut name = dashed.trim_matches(ends);
    name = cut(name, LONGEST);
    while name.len() > LONGEST_BYTES {
        name = cut(name, name.chars().count() - 1);
    }
    let name = name.trim_end_matches(ends);
    let (device, rest) = name.split_at(name.find('.').unwrap_or(name.len()));
    let lower = device.trim_end().to_lowercase();
    let numbered = |port: &str| lower.strip_prefix(port).is_some_and(|rank| rank.len() == 1 && rank != "0");
    if RESERVED.contains(&lower.as_str()) || numbered("com") || numbered("lpt") {
        format!("{device}_{rest}")
    } else {
        name.to_string()
    }
}

/// The name a pattern gives a file of an entry, without its ending. What the entry lacks has a word in
/// its place (`undated`, `anonymous`), so that the shape of the name stays.
///
/// ```
/// use decker_science::bib::{file_name_by, BibEntry};
///
/// let mut entry = BibEntry::default();
/// entry.set("author", "Roe, P. L.");
/// entry.set("title", "Approximate Riemann solvers");
/// assert_eq!(file_name_by("[year]_[auth]_[title:snake:ascii]", &entry), "undated_Roe_Approximate_Riemann_solvers");
/// ```
#[must_use]
pub fn file_name_by(pattern: &str, entry: &BibEntry) -> String {
    let name = safe_name(&filled(pattern, |name, changes| part(entry, name, changes)));
    if name.is_empty() {
        "file".to_string()
    } else {
        name
    }
}

/// The folders a pattern gives, one in the other: `[year]`, `[journal]/[year]`.
#[must_use]
pub fn folders_by(pattern: &str, entry: &BibEntry) -> Vec<String> {
    let folders = pattern.split(['/', '\\']).filter(|one| !one.trim().is_empty());
    let named = folders.map(|one| safe_name(&filled(one, |name, changes| part(entry, name, changes))));
    named.filter(|name| !name.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An entry with these fields.
    fn entry(fields: &[(&str, &str)]) -> BibEntry {
        let mut entry = BibEntry { key: "roe2001x".into(), kind: "article".into(), ..BibEntry::default() };
        fields.iter().for_each(|(name, value)| entry.set(name, value));
        entry
    }

    #[test]
    fn the_name_of_a_paper_is_its_year_its_first_author_and_its_title_in_plain_letters() {
        let paper = entry(&[
            ("author", "M{\\\"u}ller-Gro{\\ss}, Zo\\'e and Roe, Anna"),
            ("title", "Lattice-{B}oltzmann methods: l'\\'ecoulement of $\\alpha$ particles {\\&} waves"),
            ("year", "2001"),
        ]);
        assert_eq!(
            file_name_by(FILE_PATTERNS[1], &paper),
            "2001_MullerGross_Lattice_Boltzmann_methods_lecoulement_of_particles_waves"
        );
        assert_eq!(file_name_by("[auth]", &paper), "MüllerGroß");
        assert_eq!(file_name_by("[title:snake:ascii:lower:truncate20]", &paper), "lattice_boltzmann");
        assert_eq!(file_name_by("[title:ascii:snake]", &paper), file_name_by("[title:snake:ascii]", &paper));
        assert_eq!(file_name_by("[title:truncate26]", &paper), "Lattice-Boltzmann methods");
        assert!(file_name_by("[title]", &paper).ends_with("methods - l'écoulement of α particles & waves"));
    }

    #[test]
    fn a_family_name_of_several_words_is_whole() {
        let auth = |author: &str| file_name_by("[auth:ascii]", &entry(&[("author", author)]));
        assert_eq!(auth("van der Berg, Jan"), "vanderBerg");
        assert_eq!(auth("Jan van der Berg"), "vanderBerg");
        assert_eq!(auth("{European Space Agency}"), "EuropeanSpaceAgency");
        assert_eq!(auth("O'Neil, Kate"), "ONeil");
    }

    #[test]
    fn what_is_missing_has_a_word_in_its_place() {
        assert_eq!(file_name_by(FILE_PATTERNS[1], &entry(&[])), "undated_anonymous_roe2001x");
        assert_eq!(file_name_by("[journal]", &entry(&[])), "unknown");
        assert_eq!(
            folders_by("[journal]/[year]", &entry(&[("journal", "J. Nowhere"), ("year", "2001")])),
            ["J. Nowhere", "2001"]
        );
        assert_eq!(folders_by("../[entrytype]", &entry(&[])), ["article"], "never out of the folder");
        assert!(folders_by("", &entry(&[])).is_empty());
    }

    #[test]
    fn a_name_is_good_on_every_system() {
        let bad = "a<b>c:d\"e/f\\g|h?i*j\tk";
        assert_eq!(safe_name(bad), "a-b-c-d-e-f-g-h-i-j-k");
        for (given, safe) in [
            ("NUL", "NUL_"),
            ("com1.x", "com1_.x"),
            ("com0", "com0"),
            ("console", "console"),
            ("...", ""),
            (" a ", "a"),
        ] {
            assert_eq!(safe_name(given), safe, "{given}");
        }
        let long = safe_name(&"mot ".repeat(100));
        assert!(long.chars().count() <= LONGEST && long.ends_with("mot"), "{long}");
        assert!(safe_name(&"流".repeat(300)).len() <= LONGEST_BYTES);
        assert_eq!(safe_name(&"x".repeat(300)).len(), LONGEST);
    }

    #[test]
    fn a_pattern_is_checked_before_it_is_kept() {
        assert!(FILE_PATTERNS.iter().all(|pattern| is_file_pattern(pattern)));
        assert!(!is_file_pattern("") && !is_file_pattern("paper") && !is_file_pattern("[nothing]"));
        assert!(!is_file_pattern("[key"));
        assert!(is_folder_pattern("") && is_folder_pattern("read/[year]") && !is_folder_pattern("[year"));
    }
}
