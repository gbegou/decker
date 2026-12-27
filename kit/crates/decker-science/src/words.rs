//! The few words decker writes in the language of the document: the titles of the slides and lists
//! it makes (references, credits, outline), and the word "slide" before a number.
//!
//! Typst knows the others ("Figure", "Contents") and prints them itself. These are here, below the
//! crates that print, so that the pages, Word and LaTeX say the same.

/// The part of a language code that names the language: `pt` of `pt-BR` or `pt_BR`.
fn language_of(code: &str) -> &str {
    code.split(['-', '_']).next().unwrap_or("")
}

/// The title of the list of what is cited, in a language: what papers title that section, and
/// what a new bibliography slide is titled. English for a language not listed here.
///
/// ```
/// use decker_science::words::references_word;
///
/// assert_eq!(references_word("fr-CH"), "Références");
/// assert_eq!(references_word("en"), "References");
/// ```
pub fn references_word(language: &str) -> &'static str {
    match language_of(language) {
        "fr" => "Références",
        "de" => "Literatur",
        "es" => "Referencias",
        "pt" => "Referências",
        "it" => "Riferimenti bibliografici",
        "nl" => "Referenties",
        "sv" => "Referenser",
        "da" => "Referencer",
        "nb" | "no" => "Referanser",
        "nn" => "Referansar",
        "pl" => "Literatura",
        "ru" => "Список литературы",
        _ => "References",
    }
}

/// The title of a slide that lists the credits of the pictures, in a language. English for a
/// language not listed here.
///
/// ```
/// use decker_science::words::credits_word;
///
/// assert_eq!(credits_word("de-AT"), "Bildnachweis");
/// assert_eq!(credits_word("en"), "Picture credits");
/// ```
pub fn credits_word(language: &str) -> &'static str {
    match language_of(language) {
        "fr" => "Crédits des illustrations",
        "de" => "Bildnachweis",
        "es" => "Créditos de las imágenes",
        "pt" => "Créditos das imagens",
        "it" => "Crediti delle immagini",
        "nl" => "Beeldverantwoording",
        "sv" => "Bildkällor",
        "da" => "Billedkilder",
        "nb" | "nn" | "no" => "Bildekreditering",
        "pl" => "Źródła ilustracji",
        "ru" => "Источники иллюстраций",
        _ => "Picture credits",
    }
}

/// The word before the number of a slide, in a language: *Slide 3*. English for a language not
/// listed here.
///
/// ```
/// use decker_science::words::slide_word;
///
/// assert_eq!(slide_word("fr"), "Diapositive");
/// assert_eq!(slide_word("nl"), "Dia");
/// ```
pub fn slide_word(language: &str) -> &'static str {
    match language_of(language) {
        "fr" => "Diapositive",
        "de" => "Folie",
        "es" | "it" => "Diapositiva",
        "nl" => "Dia",
        "sv" => "Bild",
        "nb" | "nn" | "no" => "Lysbilde",
        "pl" => "Slajd",
        "ru" => "Слайд",
        _ => "Slide",
    }
}

/// The title of a slide that lists the sections of a talk, in a language. English for a
/// language not listed here.
///
/// ```
/// use decker_science::words::outline_word;
///
/// assert_eq!(outline_word("fr"), "Plan");
/// assert_eq!(outline_word("en-GB"), "Outline");
/// ```
pub fn outline_word(language: &str) -> &'static str {
    match language_of(language) {
        "fr" => "Plan",
        "de" => "Gliederung",
        "es" => "Índice",
        "pt" => "Sumário",
        "it" => "Indice",
        "nl" => "Overzicht",
        "sv" => "Översikt",
        "da" => "Oversigt",
        "nb" | "nn" | "no" => "Oversikt",
        "pl" => "Plan",
        "ru" => "План",
        _ => "Outline",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_region_of_a_language_code_does_not_change_the_word() {
        assert_eq!(slide_word("de-CH"), slide_word("de"));
        assert_eq!(references_word(""), references_word("en"));
        assert_eq!((references_word("de_AT"), outline_word("es-MX")), ("Literatur", "Índice"));
    }
}
