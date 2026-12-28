//! The font of formulas that goes with a font of text.
//!
//! A font of text has no radical, no integral that grows: formulas are set in a font made for them. Several
//! families have one drawn to go with their letters. The table names them; a font that isn't on the
//! computer is passed over when the pages are made, and New Computer Modern, which decker comes with, is used.

/// Families of text, in small letters, and the fonts of formulas that go with them, the best first.
const MATCHES: [(&[&str], &[&str]); 12] = [
    (&["libertinus serif", "linux libertine", "linux libertine o"], &["Libertinus Math"]),
    (&["stix two text"], &["STIX Two Math"]),
    (&["times new roman", "times", "tex gyre termes", "liberation serif", "tinos"], &TIMES),
    (&["palatino", "palatino linotype", "book antiqua", "tex gyre pagella"], &["TeX Gyre Pagella Math", "Asana Math"]),
    (&["bookman", "bookman old style", "tex gyre bonum"], &["TeX Gyre Bonum Math"]),
    (&["century schoolbook", "tex gyre schola"], &["TeX Gyre Schola Math"]),
    (&["dejavu serif", "dejavu sans"], &["TeX Gyre DejaVu Math"]),
    (&["cambria", "caladea"], &["Cambria Math"]),
    (&["garamond", "eb garamond", "cormorant garamond"], &["Garamond-Math"]),
    (&["latin modern roman"], &["Latin Modern Math"]),
    (&["charter", "xcharter"], &["XCharter Math"]),
    (&["fira sans"], &["Fira Math"]),
];

/// Those that go with Times and with the free fonts drawn after it.
const TIMES: [&str; 3] = ["TeX Gyre Termes Math", "STIX Two Math", "XITS Math"];

/// The fonts of formulas to try beside a font of text, in order; none for a font without a match.
///
/// ```
/// use decker_layout::math_fonts_beside;
///
/// assert_eq!(math_fonts_beside("EB Garamond"), ["Garamond-Math"]);
/// assert!(math_fonts_beside("Comic Sans MS").is_empty());
/// ```
pub fn math_fonts_beside(text: &str) -> &'static [&'static str] {
    let name = text.trim().to_lowercase();
    MATCHES.iter().find(|(families, _)| families.contains(&name.as_str())).map_or(&[], |(_, fonts)| *fonts)
}
