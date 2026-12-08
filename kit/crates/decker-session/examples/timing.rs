//! How long an edit takes on a long document.
//!
//! ```text
//! cargo run --release -p decker-session --example timing -- 40
//! ```
//!
//! Builds a document of the given number of sections (about half a page each), opens
//! it, and types a few letters in the middle, timing what the session does after each.
//! The figures to watch are those after the first run: that is what a person feels at
//! every key.

use std::fmt::Write as _;
use std::time::Instant;

use decker_doc::edit::Command;
use decker_doc::Position;
use decker_session::{OpenDocument, DOCUMENT_FILE};
use decker_text::Text;
use decker_typeset::Engine;

/// A document of `sections` sections: a heading, three paragraphs with a formula and a
/// reference, an equation.
fn sample(sections: usize) -> String {
    let mut text = String::from("+++\ntitle = \"Waves in a tank\"\n+++\n\n");
    for section in 1..=sections {
        // Writing into a `String` cannot fail; `let _` says the result is not needed.
        let _ = write!(text, "# Section {section} {{#sec:s{section}}}\n\n");
        for _ in 0..3 {
            text.push_str(
                "Waves of small amplitude travel at a speed $c = sqrt(g h)$ that depends on the depth alone.\n\
                 This holds while the wavelength is long before the depth, as in a shallow tank.\n\
                 Shorter waves are slower to feel the bottom, and their speed depends on their length.\n",
            );
            let _ = write!(text, "See @sec:s{section} for where this is measured.\n\n");
        }
        let _ = write!(text, "$$\nc^2 = g / k tanh(k h)\n$$ {{#eq:e{section}}}\n\n");
    }
    text
}

/// Runs something and prints how long it took.
fn timed<T>(what: &str, run: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = run();
    println!("{what:<34}{:>8.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    result
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let sections = std::env::args().nth(1).and_then(|given| given.parse().ok()).unwrap_or(40);
    let place = std::env::temp_dir().join(format!("decker-timing-{}", std::process::id()));
    std::fs::create_dir_all(&place)?;
    std::fs::write(place.join(DOCUMENT_FILE), sample(sections))?;

    let engine = timed("engine (fonts)", Engine::new);
    let (mut open, _) = timed("open", || OpenDocument::open(&place, "timing"))?;
    let first = timed("first refresh", || open.refresh(&engine));
    println!("  {} pages, {} words", first.page_count, first.counts.words);

    // A paragraph in the middle of the document.
    let middle = open.document().blocks()[open.document().blocks().len() / 2 + 1].id;
    for (at, letter) in "deep".chars().enumerate() {
        let at = Position::body(middle, at);
        open.run(Command::Insert { at: at.clone(), text: Text::plain(&letter.to_string()) }, Some(at))?;
        let delta = timed("refresh after a letter", || open.refresh(&engine));
        println!("  {} page(s) drawn again", delta.pages.len());
    }
    // The same work, piece by piece, to see where the time goes.
    println!("of which:");
    let options = open.companions().options(&open.document().meta.language);
    let files = open.companions().files(open.folder());
    let written = timed("  writing the Typst source", || decker_typeset::write(open.document(), &options));
    let compiled = timed("  Typst (nothing changed)", || engine.compile(&written.source, &files))?;
    timed("  reading where everything is", || decker_typeset::Geometry::read(&compiled, &written));
    timed("  fingerprints of the pages", || {
        (0..compiled.page_count()).filter_map(|page| compiled.page_fingerprint(page)).count()
    });
    timed("  one page as SVG", || compiled.svg(0));
    timed("  counting words", || decker_session::count(open.document()));
    timed("save", || open.save())?;
    std::fs::remove_dir_all(&place)?;
    Ok(())
}
