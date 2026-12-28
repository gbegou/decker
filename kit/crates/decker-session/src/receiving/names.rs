//! The names of the files of theirs that are kept beside ours.

use decker_doc::is_drawing;

/// What a file is a part of: the folder of a drawing, else itself.
pub(super) fn unit(name: &str) -> &str {
    let mut ends = name.match_indices('/').map(|(at, _)| at);
    ends.find(|at| is_drawing(&name[..*at])).map_or(name, |at| &name[..at])
}

/// A name like this one that says whose file it is and that no file has: `figures/tank.png` of Ben is
/// `figures/tank-ben.png`. The copy of a file of a drawing is a drawing of its own.
pub(super) fn beside(name: &str, author: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let whole = unit(name);
    let (folder, file) = whole.rsplit_once('/').map_or(("", whole), |(folder, file)| (folder, file));
    let (stem, ending) = match file.rsplit_once('.') {
        Some((stem, ending)) if !stem.is_empty() => (stem, format!(".{ending}")),
        _ => (file, String::new()),
    };
    // Letters and digits only: the name goes in links of the text, and in the file systems of others.
    let words = author.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
    let who = words.map(str::to_lowercase).collect::<Vec<_>>().join("-");
    let who = if who.is_empty() { "theirs".to_string() } else { who };
    let folder = if folder.is_empty() { String::new() } else { format!("{folder}/") };
    let candidate = |rank: usize| {
        let number = if rank == 1 { String::new() } else { format!("-{rank}") };
        format!("{folder}{stem}-{who}{number}{ending}")
    };
    // There are numbers without end, and only so many files.
    let free = (1..).map(candidate).find(|name| !is_taken(name)).unwrap_or_default();
    free + &name[whole.len()..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_named_after_who_made_it() {
        let named = |name: &str, author: &str, taken: &[&str]| beside(name, author, |one| taken.contains(&one));
        assert_eq!(named("figures/tank.png", "Ben", &[]), "figures/tank-ben.png");
        assert_eq!(named("figures/tank.png", "Ben Ito", &["figures/tank-ben-ito.png"]), "figures/tank-ben-ito-2.png");
        assert_eq!(named("data", "../é", &[]), "data-é");
        assert_eq!(named(".hidden", "", &[]), ".hidden-theirs");
        let drawing = "drawings/pump.drawing/presentation.toml";
        assert_eq!(unit(drawing), "drawings/pump.drawing");
        assert_eq!(named(drawing, "Ben", &[]), "drawings/pump-ben.drawing/presentation.toml");
    }
}
