//! Citation styles: the ones offered by name, and CSL files.
//!
//! A style says how a citation and the list of references are printed: `[1]`, or
//! `(Knuth, 1984)`. Typst bundles the usual ones under a name ([`STYLES`]) and reads any
//! other from a CSL file (Citation Style Language, an XML format; the Zotero style
//! repository has thousands). The exports that do not read CSL (LaTeX, Word) need the
//! named style a file is closest to: [`csl_nearest`].
//!
//! The XML is not parsed: the two things needed, the title and the format of citations,
//! are found by searching the text, which is enough for files written by the CSL tools.

use std::path::Path;

/// The citation styles offered, as (Typst's name, how it is shown in a menu).
pub const STYLES: [(&str, &str); 8] = [
    ("ieee", "IEEE: [1]"),
    ("apa", "APA: (Author, 2020)"),
    ("chicago-author-date", "Chicago author–date"),
    ("chicago-notes", "Chicago notes"),
    ("mla", "MLA"),
    ("harvard-cite-them-right", "Harvard"),
    ("american-physics-society", "APS: [1]"),
    ("nature", "Nature: superscript"),
];

/// The style used when none is said, and when a CSL file cannot be read.
pub const DEFAULT_STYLE: &str = "ieee";

/// Whether a style is a citation style of one's own: the name of a CSL file
/// (`journal-of-fluid-mechanics.csl`) and not one of [`STYLES`].
///
/// ```
/// use decker_science::csl::is_csl_file;
///
/// assert!(is_csl_file("journal-of-fluid-mechanics.csl"));
/// assert!(!is_csl_file("apa"));
/// ```
pub fn is_csl_file(style: &str) -> bool {
    style.to_ascii_lowercase().ends_with(".csl")
}

/// The style of [`STYLES`] a CSL file is closest to, by the format of its citations
/// (`<category citation-format="author-date"/>`): what the exports that do not read CSL
/// cite with.
///
/// ```
/// use decker_science::csl::csl_nearest;
///
/// assert_eq!(csl_nearest(r#"<category citation-format="author-date"/>"#), "chicago-author-date");
/// assert_eq!(csl_nearest(r#"<category citation-format="numeric"/>"#), "ieee");
/// ```
pub fn csl_nearest(xml: &str) -> &'static str {
    // The value is what stands between the quotes after `citation-format=`, whichever
    // kind of quote the file uses.
    let format = xml.split("citation-format=").nth(1).and_then(|rest| {
        let quote = rest.chars().next()?;
        rest[quote.len_utf8()..].split(quote).next()
    });
    match format {
        Some("author-date" | "author") => "chicago-author-date",
        Some("note") => "chicago-notes",
        _ => DEFAULT_STYLE,
    }
}

/// The title of a CSL file (`<title>…</title>` of its `<info>`).
///
/// ```
/// use decker_science::csl::csl_title;
///
/// let title = csl_title("<style><info><title>Fluids &amp; Waves</title></info></style>");
/// assert_eq!(title.as_deref(), Some("Fluids & Waves"));
/// ```
pub fn csl_title(xml: &str) -> Option<String> {
    let start = xml.find("<title>")? + "<title>".len();
    let end = start + xml[start..].find("</title>")?;
    let title = xml[start..end].trim().replace("&amp;", "&");
    (!title.is_empty()).then_some(title)
}

/// The style of [`STYLES`] that stands for `style`: itself, or for a CSL file of `folder`
/// the nearest one ([`DEFAULT_STYLE`] when the file cannot be read).
pub fn nearest_style(style: &str, folder: &Path) -> String {
    if !is_csl_file(style) {
        return style.to_string();
    }
    // `map_or` on a `Result`: the fallback for an error, the closure for a success.
    std::fs::read_to_string(folder.join(style)).map_or(DEFAULT_STYLE, |xml| csl_nearest(&xml)).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csl_files_are_read_for_their_kind_and_title() {
        let jfm = "<style><info><title>Journal of Fluid Mechanics &amp; Co</title><category citation-format=\"author-date\"/></info></style>";
        assert!(is_csl_file("jfm.CSL") && !is_csl_file("apa"));
        assert_eq!(csl_nearest(jfm), "chicago-author-date");
        assert_eq!(csl_nearest("<category citation-format='numeric'/>"), "ieee");
        assert_eq!(csl_nearest("<category citation-format=\"note\"/>"), "chicago-notes");
        assert_eq!(csl_title(jfm).as_deref(), Some("Journal of Fluid Mechanics & Co"));
        assert_eq!(nearest_style("mla", std::path::Path::new("/nowhere")), "mla");
        assert_eq!(nearest_style("x.csl", std::path::Path::new("/nowhere")), "ieee");
    }

    #[test]
    fn a_csl_file_cut_short_or_empty_is_the_default_style_without_a_title() {
        for xml in ["", "citation-format=", "citation-format=é", "<title>", "<title>  </title>"] {
            assert_eq!(csl_nearest(xml), DEFAULT_STYLE, "{xml}");
            assert_eq!(csl_title(xml), None, "{xml}");
        }
    }

    #[test]
    fn a_csl_file_of_a_folder_is_read_for_its_nearest_style() {
        let folder = std::env::temp_dir().join(format!("decker-science-csl-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("notes.csl"), "<category citation-format=\"note\"/>").unwrap();
        assert_eq!(nearest_style("notes.csl", &folder), "chicago-notes");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
