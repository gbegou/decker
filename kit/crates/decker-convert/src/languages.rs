//! The names other programs give to the languages decker has a tag for.
//!
//! A language is a BCP 47 tag in decker (`en-GB`, `fr`, `pt-BR`). The formats it converts
//! to and from each name languages their own way: `babel` says `british`, `polyglossia`
//! says `english` with `variant=british`, Word says `en-GB`. This file is the one table
//! that knows all of them, so that a language is added in one place and every converter
//! follows. The converters never spell a language name themselves.
//!
//! What happens with a language the table does not know, said once here so that the
//! converters can point to it:
//!
//! - **to a format that has a list of languages** (`babel`): the name is missing
//!   ([`babel`] gives `None`), the text is written as it is, and the export says so in
//!   what could not be written;
//! - **to a format that takes any tag** (Word, PowerPoint, Typst, pandoc): the tag is
//!   written as it is, tidied (`FR-ca` becomes `fr-CA`);
//! - **from a format**: a name the table does not know is not a language decker can
//!   use: the text keeps the language around it, and the import says so.
//!
//! A region that is the usual one of its language is not kept when reading Word, which
//! always writes one (`fr-FR` is read as `fr`): the two mean the same, and the
//! shorter tag is what a person types.

/// The tag that means "no language": the text is neither checked nor hyphenated.
pub(crate) const NO_PROOFING: &str = "zxx";

/// One language, or one region of it, with the names the formats know it by. `polyglossia`
/// names are only read: decker writes `babel`, which works with the engines it targets.
struct Row {
    /// The decker tag: the language (`fr`), or the language and region (`en-GB`).
    tag: &'static str,
    /// The name `babel` loads: `\usepackage[british]{babel}`.
    babel: &'static str,
    /// The name `polyglossia` loads: `\setdefaultlanguage[variant=british]{english}`.
    polyglossia: &'static str,
    /// The `variant` option of `polyglossia`; empty for none.
    variant: &'static str,
    /// The tag Word writes, with its region (`fr-FR`). For a row with a region of its own
    /// it is the tag itself.
    word: &'static str,
    /// Other names `babel` reads for the same language, which are only read.
    aliases: &'static [&'static str],
}

/// The languages decker knows names for. A row for the language alone comes before the
/// rows of its regions; a language alone stands for the usual region of its language,
/// the one Typst takes when no region is given.
const ROWS: &[Row] = &[
    row("en", "english", "english", "", "en-US", &[]),
    row("en-US", "american", "english", "american", "en-US", &["USenglish"]),
    row("en-GB", "british", "english", "british", "en-GB", &["UKenglish"]),
    row("en-AU", "australian", "english", "australian", "en-AU", &[]),
    row("en-CA", "canadian", "english", "", "en-CA", &[]),
    row("en-NZ", "newzealand", "english", "newzealand", "en-NZ", &[]),
    row("fr", "french", "french", "", "fr-FR", &["francais", "frenchb"]),
    row("fr-CA", "canadien", "french", "", "fr-CA", &[]),
    row("de", "ngerman", "german", "", "de-DE", &["german", "germanb"]),
    row("de-AT", "naustrian", "german", "austrian", "de-AT", &["austrian"]),
    row("de-CH", "nswissgerman", "german", "swiss", "de-CH", &["swissgerman"]),
    row("es", "spanish", "spanish", "", "es-ES", &[]),
    row("it", "italian", "italian", "", "it-IT", &[]),
    row("pt", "portuguese", "portuguese", "", "pt-PT", &["portuges"]),
    row("pt-BR", "brazilian", "portuguese", "brazilian", "pt-BR", &["brazil"]),
    row("nl", "dutch", "dutch", "", "nl-NL", &[]),
    row("sv", "swedish", "swedish", "", "sv-SE", &[]),
    row("da", "danish", "danish", "", "da-DK", &[]),
    row("nb", "norsk", "norwegian", "bokmal", "nb-NO", &["norwegian"]),
    row("nn", "nynorsk", "norwegian", "nynorsk", "nn-NO", &[]),
    row("fi", "finnish", "finnish", "", "fi-FI", &[]),
    row("pl", "polish", "polish", "", "pl-PL", &[]),
    row("cs", "czech", "czech", "", "cs-CZ", &[]),
    row("sk", "slovak", "slovak", "", "sk-SK", &[]),
    row("sl", "slovene", "slovenian", "", "sl-SI", &["slovenian"]),
    row("hr", "croatian", "croatian", "", "hr-HR", &[]),
    row("hu", "hungarian", "hungarian", "", "hu-HU", &[]),
    row("ro", "romanian", "romanian", "", "ro-RO", &[]),
    row("ca", "catalan", "catalan", "", "ca-ES", &[]),
    row("tr", "turkish", "turkish", "", "tr-TR", &[]),
    row("la", "latin", "latin", "", "la", &[]),
];

/// Builds a row; a function so that the table above reads as one line a language.
const fn row(
    tag: &'static str,
    babel: &'static str,
    polyglossia: &'static str,
    variant: &'static str,
    word: &'static str,
    aliases: &'static [&'static str],
) -> Row {
    Row { tag, babel, polyglossia, variant, word, aliases }
}

/// A tag cut into its parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tag {
    /// The language: two or three lowercase letters.
    pub language: String,
    /// The script (`Latn`), when the tag has one.
    pub script: Option<String>,
    /// The region: two capitals or three digits, when the tag has one.
    pub region: Option<String>,
}

impl Tag {
    /// The tag written again with the case BCP 47 wants: `fr-CA`, `sr-Latn-RS`.
    pub fn text(&self) -> String {
        let mut out = self.language.clone();
        for part in [&self.script, &self.region].into_iter().flatten() {
            out.push('-');
            out.push_str(part);
        }
        out
    }
}

/// Cuts a tag into language, script and region. `None` when it does not start with a
/// language (two or three letters), which includes the empty tag.
pub(crate) fn parse(tag: &str) -> Option<Tag> {
    let mut parts = tag.trim().split(['-', '_']);
    let language = parts.next().unwrap_or_default().to_ascii_lowercase();
    if !(2..=3).contains(&language.len()) || !language.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let (mut script, mut region) = (None, None);
    for part in parts {
        let letters = part.chars().all(|c| c.is_ascii_alphabetic());
        if part.len() == 4 && letters && script.is_none() && region.is_none() {
            let (first, rest) = part.split_at(1);
            script = Some(format!("{}{}", first.to_ascii_uppercase(), rest.to_ascii_lowercase()));
        } else if (part.len() == 2 && letters) || (part.len() == 3 && part.chars().all(|c| c.is_ascii_digit())) {
            region = Some(part.to_ascii_uppercase());
            break;
        }
    }
    Some(Tag { language, script, region })
}

/// The tag tidied (`FR_ca` is `fr-CA`); a text that is not a tag is given back as it is.
pub(crate) fn tidy(tag: &str) -> String {
    parse(tag).map_or_else(|| tag.trim().to_string(), |parsed| parsed.text())
}

/// The row for a tag: the one of its language and region, else the one of its language
/// alone. `None` when the table has no such language.
fn find(tag: &str) -> Option<&'static Row> {
    let parsed = parse(tag)?;
    let exact = parsed.region.as_ref().map(|region| format!("{}-{region}", parsed.language));
    exact
        .and_then(|exact| ROWS.iter().find(|row| row.tag == exact))
        .or_else(|| ROWS.iter().find(|row| row.tag == parsed.language))
}

/// The name `babel` knows a tag by; `None` for a language it has no name for in the table
/// (and for the empty tag, which stands for English: see [`babel_or_english`]).
pub(crate) fn babel(tag: &str) -> Option<&'static str> {
    find(tag).map(|row| row.babel)
}

/// The name of `babel` for a tag, English when the tag is empty: a document that names no
/// language is in English.
pub(crate) fn babel_or_english(tag: &str) -> Option<&'static str> {
    if tag.trim().is_empty() {
        Some("english")
    } else {
        babel(tag)
    }
}

/// The tag Word, PowerPoint and the other programs of Office write for a language, with
/// its region (`fr` is `fr-FR`). `None` for the tag "no proofing" and for a text that is
/// not a tag. A language the table does not know is written as it is, tidied.
pub(crate) fn office(tag: &str) -> Option<String> {
    let parsed = parse(tag)?;
    if parsed.language == NO_PROOFING {
        return None;
    }
    if parsed.region.is_some() {
        return Some(parsed.text());
    }
    match find(&parsed.language) {
        Some(row) => Some(row.word.to_string()),
        None => Some(parsed.text()),
    }
}

/// The decker tag of a tag read from Word or PowerPoint: tidied, and without the region
/// when it is the usual one of the language (`fr-FR` is `fr`, `fr-CA` stays). `None` for
/// what is no language: Word's `x-none` and the empty text. `zxx` is kept.
pub(crate) fn from_office(tag: &str) -> Option<String> {
    let parsed = parse(tag)?;
    let usual = parsed.region.is_some()
        && parsed.script.is_none()
        && find(&parsed.language).is_some_and(|row| row.word.eq_ignore_ascii_case(&parsed.text()));
    Some(if usual { parsed.language } else { parsed.text() })
}

/// The decker tag of a name `babel` reads (`british`, `francais`); `None` for a name the
/// table does not know. The names are compared without regard to capitals. A row's own
/// name wins over another row's alias.
pub(crate) fn from_babel(name: &str) -> Option<String> {
    let name = name.trim();
    let own = ROWS.iter().find(|row| row.babel.eq_ignore_ascii_case(name));
    let other = || ROWS.iter().find(|row| row.aliases.iter().any(|alias| alias.eq_ignore_ascii_case(name)));
    own.or_else(other).map(|row| row.tag.to_string())
}

/// The names `polyglossia` knows languages by, each once: for the commands `\textfrench`
/// and the environments `french` it makes from them.
pub(crate) fn polyglossia_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = ROWS.iter().map(|row| row.polyglossia).collect();
    names.dedup();
    names.sort_unstable();
    names.dedup();
    names
}

/// The decker tag of a language `polyglossia` names, with its `variant` option (empty for
/// none): `("english", "british")` is `en-GB`. `None` for a language not in the table.
pub(crate) fn from_polyglossia(name: &str, variant: &str) -> Option<String> {
    let (name, variant) = (name.trim().to_ascii_lowercase(), polyglossia_variant(variant.trim()));
    let rows = || ROWS.iter().filter(|row| row.polyglossia == name);
    rows()
        .find(|row| !variant.is_empty() && row.variant == variant)
        .or_else(|| rows().find(|row| row.variant.is_empty() && !row.tag.contains('-')))
        .or_else(|| rows().next())
        .map(|row| row.tag.to_string())
}

/// The variant `polyglossia` calls by another name: `usmax` is `american`.
fn polyglossia_variant(variant: &str) -> String {
    match variant.to_ascii_lowercase().as_str() {
        "usmax" => String::from("american"),
        "ukenglish" => String::from("british"),
        other => other.to_string(),
    }
}

/// Whether two tags are the same language for a reader: equal once tidied, or one is the
/// other with the usual region of its language (`en` and `en-US`). An empty tag stands
/// for English.
pub(crate) fn same(first: &str, second: &str) -> bool {
    let plain = |tag: &str| {
        let tag = if tag.trim().is_empty() { "en" } else { tag };
        from_office(tag).unwrap_or_else(|| tidy(tag))
    };
    plain(first) == plain(second)
}

#[cfg(test)]
mod tests;
