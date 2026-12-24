//! A picture file on a page of its own, for a format that does not take its kind.
//!
//! LaTeX reads no SVG, Word shows no PDF. Typst reads both, so the exports have it put the picture alone on
//! a page of exactly its size, and take that page as a PDF ([`Compiled::pdf`]) or in pixels
//! ([`Compiled::png`]). No other program is needed on the person's computer.

use crate::{Compiled, Engine, Files};

/// Puts a picture (SVG, PDF, WebP… whatever Typst reads) on a transparent page of its own size.
/// `extension` is the ending of its name, which tells its kind.
///
/// ```
/// use decker_typeset::{typeset_picture, Engine};
///
/// let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="9" height="9"/></svg>"##;
/// let page = typeset_picture(&Engine::new(), "svg", svg.to_vec())?;
/// let (width, height) = page.page_size(0).expect("a page");
/// assert_eq!((width / height).round(), 2.0);
/// # Ok::<(), String>(())
/// ```
///
/// # Errors
///
/// What Typst says of a picture it cannot read.
pub fn typeset_picture(engine: &Engine, extension: &str, content: Vec<u8>) -> Result<Compiled, String> {
    // The name is decker's own: that of the file could hold a quote, which would end the string.
    let name = format!("picture.{}", extension.to_lowercase());
    if !extension.chars().all(|character| character.is_ascii_alphanumeric()) {
        return Err(String::from("its kind is not known"));
    }
    let files = Files::none().with(&name, content);
    let source = format!("#set page(width: auto, height: auto, margin: 0pt, fill: none)\n#image(\"{name}\")\n");
    let page = engine.compile(&source, &files).map_err(|error| {
        let said: Vec<&str> = error.0.iter().map(|found| found.message.as_str()).collect();
        said.join("; ")
    })?;
    if page.page_count() == 0 {
        return Err(String::from("it is empty"));
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_typst_cannot_read_is_said() {
        assert!(typeset_picture(&Engine::new(), "svg", b"not a picture".to_vec()).is_err());
        assert!(typeset_picture(&Engine::new(), "s\"vg", Vec::new()).is_err());
    }
}
