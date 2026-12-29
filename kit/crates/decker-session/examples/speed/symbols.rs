//! The documents with notations in their formulas, and the list of them: what the links from the symbols to
//! that list take. The rest of the text is the same.

use std::path::Path;

use decker_corpus::long::Long;

/// The notations that take the place of letters.
const NOTATIONS: &str = "version = 1\n\
    [notations.gravity]\nsymbol = 'g'\ndescription = 'Gravity'\nunits = 'm/s^2'\n\
    [notations.depth]\nsymbol = 'h'\ndescription = 'Depth'\nunits = 'm'\n\
    [notations.speed]\nsymbol = 'u'\ndescription = 'Speed'\nunits = 'm/s'\n\
    [notations.number]\nsymbol = 'k'\ndescription = 'Wave number'\nunits = 'm^-1'\n";

/// Writes a document in a folder, its formulas with notations.
pub(super) fn write_to(long: &Long, folder: &Path, links: bool) -> std::io::Result<()> {
    long.write_to(folder)?;
    std::fs::write(folder.join("notations.toml"), NOTATIONS)?;
    let mut text = long.document();
    for (letters, names) in [
        ("sqrt(g h_", "sqrt(gravity depth_"),
        ("/ k^2)", "/ number^2)"),
        ("_0^h u^2", "_0^depth speed^2"),
        ("(g / k_n) tanh(k_n h)", "(gravity / number_n) tanh(number_n depth)"),
    ] {
        text = text.replace(letters, names);
    }
    let list = "\n+++\n\n::: {.symbols}\n:::\n";
    let layout = if links { "\n[layout.symbols]\nlinks = true" } else { "" };
    std::fs::write(folder.join("document.md"), text.replacen("\n+++\n", &format!("{layout}{list}"), 1))
}
