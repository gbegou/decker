//! `decker info`: what a document or a presentation holds, without typesetting it.
//!
//! ```text
//! $ decker info talk
//! Why the sea rises
//! Ana Lopes
//! 960 x 540 points, 4 slides, 4 clicks
//!    1  Why the sea rises       Title slide
//!    2  The moon pulls          Title and text, 2 clicks, shown in talk
//!    -  More on the moon        Title and text, draft
//! Layouts: Title slide, Title and text (theme Deep)
//! Editions: talk, handout, short (Short version), all
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;

use decker_doc::{BlockKind, Edition, Metadata};
use decker_session::{count, is_presentation, OpenDocument};
use decker_slides::{Presentation, Slide, DRAFT};
use decker_words::{tell, told};

use crate::place::Named;
use crate::presentation;
use crate::report::counted;

/// The arguments of `decker info`.
#[derive(clap::Args)]
pub struct Arguments {
    /// Document or presentation: a `.dkw` or `.dks` file, or a folder
    document: PathBuf,
}

/// Runs the command.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let named = Named::of(&arguments.document)?;
    if is_presentation(named.folder()) {
        let open = presentation::open(named.folder())?;
        heading(&open.presentation().meta);
        slides(open.presentation());
        editions(&open.presentation().editions());
        return Ok(());
    }
    let (open, _) = OpenDocument::open(named.folder(), "").map_err(|error| error.to_string())?;
    let document = open.document();
    heading(&document.meta);
    println!(
        "{}, {}",
        counted(count(document).words, "{count} word", "{count} words"),
        counted(document.blocks().len(), "{count} block", "{count} blocks")
    );
    let files: BTreeMap<usize, &str> =
        document.chapter_files().iter().map(|chapter| (chapter.blocks.start, chapter.file)).collect();
    for (rank, block) in document.blocks().iter().enumerate() {
        if let BlockKind::Heading(heading) = &block.kind {
            // Two spaces for each level: the outline. A chapter kept in a file is followed by its name.
            let file = files.get(&rank).map(|file| format!("  ({file})")).unwrap_or_default();
            println!("{}{}{file}", "  ".repeat(usize::from(heading.level)), heading.text.to_words_kept());
        }
    }
    editions(&document.editions());
    Ok(())
}

/// Prints the title and the authors, those there are.
fn heading(meta: &Metadata) {
    let title = meta.title.to_words();
    let authors: Vec<&str> = meta.authors.iter().map(|author| author.name.as_str()).collect();
    for line in [title, authors.join(", ")].iter().filter(|line| !line.is_empty()) {
        println!("{line}");
    }
}

/// Prints the editions that `--edition` can name, each with its title when that is another word.
fn editions(editions: &[Edition]) {
    let said = |edition: &Edition| match edition.name.as_str() {
        "" => edition.id.clone(),
        name => format!("{} ({name})", edition.id),
    };
    let said: Vec<String> = editions.iter().filter(|edition| !edition.id.is_empty()).map(said).collect();
    if !said.is_empty() {
        tell!("Editions: {}", said.join(", "));
    }
}

/// Prints the slides, one to a line, then the layouts with their themes.
fn slides(presentation: &Presentation) {
    let size = presentation.settings.size;
    let clicks: u32 = presentation.slides().iter().map(Slide::last_step).sum();
    println!(
        "{}, {}, {}",
        told(&format!("{} x {} points", size.width, size.height)),
        counted(presentation.slides().len(), "{count} slide", "{count} slides"),
        counted(clicks as usize, "{count} click", "{count} clicks")
    );
    // The number the audience sees, as the list of slides in Stage has it: that of the talk, else that of the handout.
    let shown = presentation.shown();
    for (slide, number) in presentation.slides().iter().zip(&shown.numbers) {
        let number = number.talk.as_deref().or(number.handout.as_deref()).unwrap_or("-");
        // `{:>4}` pads on the left to four characters, `{:<40}` on the right to forty.
        println!("{:>4}  {:<40}  {}", number, slide.title(), details(slide));
    }
    let layouts: Vec<String> = presentation
        .layouts()
        .iter()
        .map(|layout| match &layout.theme {
            Some(theme) => told(&format!("{} (theme {theme})", layout.name)),
            None => layout.name.clone(),
        })
        .collect();
    if !layouts.is_empty() {
        tell!("Layouts: {}", layouts.join(", "));
    }
}

/// What there is to say of a slide beside its title: its layout, its clicks, where it shows.
fn details(slide: &Slide) -> String {
    let mut said: Vec<String> = slide.attrs.layout.iter().cloned().collect();
    if slide.last_step() > 0 {
        said.push(counted(slide.last_step() as usize, "{count} click", "{count} clicks"));
    }
    match slide.attrs.only.as_slice() {
        [] => {}
        [draft] if draft == DRAFT => said.push("draft".to_string()),
        tags => said.push(told(&format!("shown in {}", tags.join(", ")))),
    }
    said.join(", ")
}
