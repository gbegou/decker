//! The few words references print in the language of the document: "page 3", "Notes".

/// The part of a language code that names the language: `pt` of `pt-BR` or `pt_BR`.
fn language_of(code: &str) -> &str {
    code.split(['-', '_']).next().unwrap_or("")
}

/// Whether the supplement of a reference (the text between brackets after it) asks for
/// the page the block is on: `@fig:tank[page]` prints *page 3*.
///
/// ```
/// use decker_science::words::is_page;
///
/// assert!(is_page(" page "));
/// assert!(!is_page("p. 12"));
/// ```
pub fn is_page(supplement: &str) -> bool {
    supplement.trim() == "page"
}

/// The word before the number of a page, in a language: *page 3*. English for a language
/// not listed here.
///
/// ```
/// use decker_science::words::page_word;
///
/// assert_eq!(page_word("de"), "Seite");
/// assert_eq!(page_word("pt-BR"), "página");
/// assert_eq!(page_word("en"), "page");
/// ```
pub fn page_word(language: &str) -> &'static str {
    match language_of(language) {
        "de" => "Seite",
        "es" | "pt" => "página",
        "it" | "nl" => "pagina",
        "sv" => "sida",
        "da" | "nb" | "nn" => "side",
        "pl" => "strona",
        "ru" => "страница",
        _ => "page",
    }
}

/// The title of the endnotes, in a language. English for a language not listed here.
///
/// ```
/// use decker_science::words::notes_word;
///
/// assert_eq!(notes_word("de"), "Anmerkungen");
/// assert_eq!(notes_word("fr"), "Notes");
/// ```
pub fn notes_word(language: &str) -> &'static str {
    match language_of(language) {
        "de" => "Anmerkungen",
        "es" | "pt" => "Notas",
        "it" => "Note",
        "nl" => "Noten",
        "sv" | "da" | "nb" | "nn" => "Noter",
        "pl" => "Przypisy",
        "ru" => "Примечания",
        _ => "Notes",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_region_of_a_language_code_does_not_change_the_word() {
        assert_eq!(page_word("de-CH"), page_word("de"));
        assert_eq!(notes_word("pt_BR"), "Notas");
        assert_eq!((page_word(""), notes_word("")), ("page", "Notes"));
    }
}
