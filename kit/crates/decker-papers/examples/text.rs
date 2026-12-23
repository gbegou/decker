//! Prints what decker reads in a PDF: `cargo run -p decker-papers --example text -- paper.pdf`.

/// Prints the description and the text of the pages.
fn main() {
    let path = std::env::args().nth(1).unwrap_or_default();
    match std::fs::read(&path)
        .map_err(|error| error.to_string())
        .and_then(|bytes| decker_papers::pdf::Paper::read(bytes).map_err(|error| error.to_string()))
    {
        Ok(paper) => println!("{:?}\n{}", paper.about(), paper.text(0..paper.pages()).join("\n\n---\n\n")),
        Err(error) => eprintln!("{path}: {error}"),
    }
}
