//! Spell checking of written documents, with Hunspell dictionaries (the
//! `.aff` and `.dic` files of LibreOffice, Firefox and most Linux
//! systems), read by spellbook.
//!
//! The dictionary of a language is looked for in the folders given (the
//! user's own first), then in the system's (Hunspell's, LibreOffice's),
//! then among those bundled: English (US) and French.
//!
//! What is checked: the text of headings, paragraphs, list items,
//! captions and the cells of tables, not formulas, raw markup,
//! references (`@label`), web addresses, words with digits, words in
//! capitals (acronyms) and single letters.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use deck_core::model::Run;
use deck_core::paper::edit::Found;
use deck_core::paper::{BlockKind, Paper};

const EN_AFF: &str = include_str!("../dictionaries/en/en_US.aff");
const EN_DIC: &str = include_str!("../dictionaries/en/en_US.dic");
const FR_AFF: &str = include_str!("../dictionaries/fr/fr.aff");
const FR_DIC: &str = include_str!("../dictionaries/fr/fr.dic");

/// A dictionary of one language, with the words the user added.
pub struct Checker {
    dictionary: spellbook::Dictionary,
    /// Where the dictionary was found: a `.dic` file, or `bundled`.
    pub source: String,
    personal: HashSet<String>,
    known: RefCell<HashMap<String, bool>>,
}

impl Checker {
    /// A checker from the text of a dictionary's two files.
    pub fn new(aff: &str, dic: &str, source: &str) -> Result<Checker, String> {
        let dictionary = spellbook::Dictionary::new(aff, dic).map_err(|e| e.to_string())?;
        Ok(Checker { dictionary, source: source.into(), personal: HashSet::new(), known: RefCell::default() })
    }

    /// The dictionary of `language` (`en`, `en-GB`, `fr`…): the first
    /// found in `dirs`, then in the system's folders, then the bundled
    /// one; `None` when there is none.
    pub fn load(language: &str, dirs: &[PathBuf]) -> Option<Checker> {
        let mut folders = dirs.to_vec();
        folders.extend(system_dirs());
        if let Some((aff, dic)) = dictionary_files(language, &folders) {
            let read = |p: &Path| std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
            if let (Some(a), Some(d)) = (read(&aff), read(&dic)) {
                if let Ok(checker) = Checker::new(&a, &d, &dic.to_string_lossy()) {
                    return Some(checker);
                }
            }
        }
        Checker::bundled(language)
    }

    /// The bundled dictionary of `language`, if there is one.
    pub fn bundled(language: &str) -> Option<Checker> {
        match primary(language).as_str() {
            "en" => Checker::new(EN_AFF, EN_DIC, "bundled").ok(),
            "fr" => Checker::new(FR_AFF, FR_DIC, "bundled").ok(),
            _ => None,
        }
    }

    /// Adds words the dictionary does not have (the user's own).
    pub fn add_words<'a>(&mut self, words: impl IntoIterator<Item = &'a str>) {
        for word in words {
            let word = word.trim();
            if !word.is_empty() {
                self.personal.insert(normalize(word));
            }
        }
        self.known.borrow_mut().clear();
    }

    /// Whether `word` is spelled right.
    pub fn check(&self, word: &str) -> bool {
        let word = normalize(word);
        if let Some(known) = self.known.borrow().get(&word) {
            return *known;
        }
        let right = self.personal.contains(&word)
            || self.personal.contains(&word.to_lowercase())
            || self.dictionary.check(&word)
            // French writes elisions with ’ or ', its dictionary with one of them.
            || (word.contains('\'') && self.dictionary.check(&word.replace('\'', "’")));
        self.known.borrow_mut().insert(word, right);
        right
    }

    /// Words spelled like `word`, the likeliest first (at most `n`).
    pub fn suggest(&self, word: &str, n: usize) -> Vec<String> {
        let mut out = vec![];
        self.dictionary.suggest(&normalize(word), &mut out);
        out.truncate(n);
        out
    }

    /// The words of the document the dictionary does not know, in the
    /// order of the text: offsets in characters of [`deck_core::paper::Block::text`].
    pub fn misspelled(&self, paper: &Paper) -> Vec<Found> {
        let mut out = vec![];
        for block in &paper.blocks {
            let Some((text, checked)) = checked_text(&block.kind) else { continue };
            for (start, end) in words(&text, &checked) {
                let word: String = text[start..end].iter().collect();
                if !self.check(&word) {
                    out.push(Found { block: block.id, start, end });
                }
            }
        }
        out
    }
}

/// The words of `text` to check, as ranges of characters: runs of letters
/// (with the apostrophes and hyphens inside a word: each side of a hyphen
/// is a word) where `checked` holds, minus those to leave alone.
pub fn words(text: &[char], checked: &[bool]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let n = text.len();
    let mut i = 0;
    let apostrophe = |c: char| c == '\'' || c == '’';
    while i < n {
        let c = text[i];
        if !checked[i] {
            i += 1;
            continue;
        }
        // A reference or a citation: `@` and its name.
        if c == '@' {
            i += 1;
            while i < n && (text[i].is_alphanumeric() || ":-_./".contains(text[i])) {
                i += 1;
            }
            continue;
        }
        // The address of a link, `[label](address)`: to its bracket.
        if c == ']' && text.get(i + 1) == Some(&'(') {
            while i < n && text[i] != ')' && !text[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        // A web address, to the next space.
        let rest: String = text[i..n.min(i + 8)].iter().collect();
        if rest.starts_with("http://") || rest.starts_with("https://") || rest.starts_with("www.") {
            while i < n && !text[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        if !c.is_alphabetic() {
            i += 1;
            continue;
        }
        let start = i;
        while i < n
            && checked[i]
            && (text[i].is_alphabetic()
                || (apostrophe(text[i]) && i + 1 < n && text[i + 1].is_alphabetic() && i > start))
        {
            i += 1;
        }
        let end = i;
        // Attached to digits, `@`, `_` or `\`: a name, a unit, a code, not a word.
        let before = start.checked_sub(1).map(|j| text[j]);
        let after = text.get(end).copied();
        let joined = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit() || "@_\\/".contains(c));
        if joined(before)
            || joined(after)
            || (after == Some('.') && text.get(end + 1).is_some_and(|c| c.is_alphanumeric()))
        {
            // `e.g`, `file.txt`, `a.b.c`: skip the whole dotted run.
            while i < n && (text[i].is_alphanumeric() || "._-@/\\".contains(text[i])) {
                i += 1;
            }
            continue;
        }
        let word = &text[start..end];
        let letters = word.iter().filter(|c| c.is_alphabetic()).count();
        let capitals = word.iter().filter(|c| c.is_uppercase()).count();
        if letters < 2 || capitals == letters || capitals > 1 && !word[0].is_uppercase() {
            continue;
        }
        out.push((start, end));
    }
    out
}

/// The text of a block as [`deck_core::paper::Block::text`] has it, with
/// what is to check: not formulas. `None` for blocks of source.
fn checked_text(kind: &BlockKind) -> Option<(Vec<char>, Vec<bool>)> {
    let mut text = vec![];
    let mut checked = vec![];
    let push = |runs: &[Run], text: &mut Vec<char>, checked: &mut Vec<bool>| {
        for run in runs {
            // Deleted by a tracked change: struck, not checked.
            let deleted = run.revision.as_ref().is_some_and(|r| r.kind == deck_core::model::RevisionKind::Deletion);
            for c in run.text.chars() {
                text.push(c);
                checked.push(!run.math && !deleted);
            }
        }
    };
    match kind {
        BlockKind::Heading { runs, .. }
        | BlockKind::ListItem { runs, .. }
        | BlockKind::Theorem { runs, .. }
        | BlockKind::Quote { runs }
        | BlockKind::Styled { runs, .. } => push(runs, &mut text, &mut checked),
        BlockKind::Paragraph(p) => push(&p.runs, &mut text, &mut checked),
        BlockKind::Figure { caption, .. } | BlockKind::Code { caption, .. } => push(caption, &mut text, &mut checked),
        BlockKind::Table { rows, caption, .. } => {
            push(caption, &mut text, &mut checked);
            for row in rows {
                for (c, cell) in row.iter().enumerate() {
                    text.push(if c == 0 { '\n' } else { '\t' });
                    checked.push(false);
                    push(cell, &mut text, &mut checked);
                }
            }
        }
        BlockKind::Equation { .. } | BlockKind::Raw { .. } => return None,
    }
    // Inline formulas, `$…$` in the text (`\$` is a dollar sign).
    let mut inside = false;
    for i in 0..text.len() {
        if text[i] == '$' && (i == 0 || text[i - 1] != '\\') {
            inside = !inside;
            checked[i] = false;
        } else if inside {
            checked[i] = false;
        }
    }
    Some((text, checked))
}

/// The word as dictionaries spell it: straight apostrophes.
fn normalize(word: &str) -> String {
    word.replace('’', "'")
}

/// `en` of `en-GB` or `en_GB`, in small letters.
fn primary(language: &str) -> String {
    language.split(['-', '_']).next().unwrap_or("").to_lowercase()
}

/// The `.aff` and `.dic` files of `language` in `dirs` (or in their
/// folders, as LibreOffice's extensions have them): the language with its
/// region first (`en_GB`), then the language alone (`fr`), then its usual
/// region (`fr_FR`, `en_US`), then any region.
pub fn dictionary_files(language: &str, dirs: &[PathBuf]) -> Option<(PathBuf, PathBuf)> {
    let lang = primary(language);
    if lang.is_empty() {
        return None;
    }
    let region = language.split(['-', '_']).nth(1).map(str::to_uppercase);
    let usual = match lang.as_str() {
        "en" => "US".to_string(),
        "pt" => "BR".to_string(),
        other => other.to_uppercase(),
    };
    let mut wanted: Vec<String> = vec![];
    if let Some(region) = &region {
        wanted.push(format!("{lang}_{region}"));
        wanted.push(format!("{lang}-{region}"));
    }
    wanted.push(lang.clone());
    wanted.push(format!("{lang}_{usual}"));
    let mut files: Vec<PathBuf> = vec![];
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Ok(inner) = std::fs::read_dir(&path) {
                    files.extend(inner.flatten().map(|e| e.path()));
                }
            } else {
                files.push(path);
            }
        }
    }
    let stem = |p: &PathBuf| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dics: Vec<&PathBuf> = files.iter().filter(|p| p.extension().is_some_and(|e| e == "dic")).collect();
    let with_aff = |dic: &PathBuf| {
        let aff = dic.with_extension("aff");
        aff.is_file().then(|| (aff, dic.clone()))
    };
    for name in &wanted {
        if let Some(found) = dics.iter().filter(|d| stem(d).eq_ignore_ascii_case(name)).find_map(|d| with_aff(d)) {
            return Some(found);
        }
    }
    dics.iter()
        .filter(|d| {
            let s = stem(d).to_lowercase();
            s.starts_with(&format!("{lang}_")) || s.starts_with(&format!("{lang}-"))
        })
        .find_map(|d| with_aff(d))
}

/// Where the system keeps Hunspell dictionaries: Hunspell's and
/// LibreOffice's folders.
pub fn system_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    if cfg!(target_os = "windows") {
        for var in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(dir) = std::env::var_os(var) {
                out.push(Path::new(&dir).join("LibreOffice").join("share").join("extensions"));
            }
        }
    } else if cfg!(target_os = "macos") {
        if let Some(home) = std::env::var_os("HOME") {
            out.push(Path::new(&home).join("Library").join("Spelling"));
        }
        out.push("/Library/Spelling".into());
        out.push("/Applications/LibreOffice.app/Contents/Resources/extensions".into());
    } else {
        for dir in [
            "/usr/share/hunspell",
            "/usr/share/myspell",
            "/usr/share/myspell/dicts",
            "/usr/lib/libreoffice/share/extensions",
        ] {
            out.push(dir.into());
        }
    }
    out.retain(|d| d.is_dir());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_core::paper::markdown::from_markdown;

    fn list(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        words(&chars, &vec![true; chars.len()]).iter().map(|(a, b)| chars[*a..*b].iter().collect()).collect()
    }

    #[test]
    fn words_leave_names_numbers_and_acronyms_alone() {
        assert_eq!(
            list("The tank's waves, see @fig:tank and https://x.org/a-b."),
            ["The", "tank's", "waves", "see", "and"]
        );
        assert_eq!(
            list("A 2D flow of H2O, e.g. DNS or LaTeX at 3 cm, x_1 and a\\b."),
            ["flow", "of", "or", "LaTeX", "at", "cm", "and"]
        );
        assert_eq!(list("well-known l’eau"), ["well", "known", "l’eau"]);
        assert_eq!(list("Write [to us](mailto:qwzx@abc.org) now"), ["Write", "to", "us", "now"]);
    }

    #[test]
    fn english_and_french_are_bundled() {
        let english = Checker::bundled("en-GB").unwrap();
        assert!(english.check("waves") && english.check("Waves") && english.check("doesn't"));
        assert!(!english.check("wavse"));
        assert!(english.suggest("wavse", 5).iter().any(|s| s == "waves"), "{:?}", english.suggest("wavse", 5));
        let french = Checker::bundled("fr").unwrap();
        assert!(french.check("vagues") && french.check("l'eau") && french.check("l’eau") && french.check("bassin"));
        assert!(!french.check("vaguse"));
        assert!(Checker::bundled("de").is_none());
    }

    #[test]
    fn the_words_of_a_document() {
        let paper = from_markdown(
            "# Introductoin\n\nWaves in a tnak with $omega = sqrt(g k)$ and @eq:dispersion.\n\n$$ tnak $$\n\n```typst\n#tnak\n```\n\n- a probe evrey metre\n\n![A tnak.](a.png)\n",
        )
        .unwrap();
        let mut checker = Checker::bundled("en").unwrap();
        let wrong = |checker: &Checker| -> Vec<String> {
            checker
                .misspelled(&paper)
                .iter()
                .map(|f| {
                    let block = paper.blocks.iter().find(|b| b.id == f.block).unwrap();
                    block.text().chars().skip(f.start).take(f.end - f.start).collect()
                })
                .collect()
        };
        // "metre" is British: the US dictionary does not know it.
        assert_eq!(wrong(&checker), ["Introductoin", "tnak", "evrey", "metre", "tnak"]);
        checker.add_words(["metre", "tnak"]);
        assert_eq!(wrong(&checker), ["Introductoin", "evrey"]);
    }

    #[test]
    fn deleted_words_are_not_checked() {
        let paper = from_markdown("Waves in a [tnak]{deletion author=Ana} [tank]{insertion author=Ana}.\n").unwrap();
        let checker = Checker::bundled("en").unwrap();
        assert!(checker.misspelled(&paper).is_empty());
    }

    #[test]
    fn dictionaries_are_found_by_language_and_region() {
        let dir = std::env::temp_dir().join(format!("decker-dictionaries-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dict-de")).unwrap();
        for name in ["en_GB", "en_US", "dict-de/de_DE_frami", "pt_PT", "pt_BR"] {
            std::fs::write(dir.join(format!("{name}.aff")), "SET UTF-8\n").unwrap();
            std::fs::write(dir.join(format!("{name}.dic")), "1\nWelt\n").unwrap();
        }
        let found = |language: &str| {
            dictionary_files(language, std::slice::from_ref(&dir))
                .map(|(_, dic)| dic.file_stem().unwrap().to_string_lossy().into_owned())
        };
        assert_eq!(found("en-GB").as_deref(), Some("en_GB"));
        assert_eq!(found("en").as_deref(), Some("en_US"));
        assert_eq!(found("pt").as_deref(), Some("pt_BR"));
        assert_eq!(found("de").as_deref(), Some("de_DE_frami"));
        assert_eq!(found("it"), None);
        let german = Checker::load("de", std::slice::from_ref(&dir)).unwrap();
        assert!(german.check("Welt") && !german.check("Wlet"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
