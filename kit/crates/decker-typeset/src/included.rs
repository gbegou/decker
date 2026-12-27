//! The readable source of a document cut in files: one for each chapter the document keeps in one, which
//! the main source includes.
//!
//! What an included file defines or imports is its own in Typst, so each brings the notations and the
//! definitions again. The rules of the main source hold in it.

use std::ops::Range;

use decker_doc::{BlockKind, Document, Listing};
use decker_science::notations::NOTATIONS_MODULE;

use crate::write::{imports, write_readable_placed};
use crate::{Options, DEFINITIONS_FILE, MAIN_FILE, TEMPLATE_FILE};

/// The names, without their ending, no chapter can have: those of the other files of the export.
pub(crate) fn own_names(options: &Options) -> Vec<&str> {
    let mut names = vec![MAIN_FILE, TEMPLATE_FILE, NOTATIONS_MODULE, DEFINITIONS_FILE];
    names.extend(options.notation_files.iter().map(|(name, _)| name.as_str()));
    names.extend(options.template.as_ref().map(|template| template.file.as_str()));
    names.into_iter().map(|name| name.strip_suffix(".typ").unwrap_or(name)).collect()
}

/// The main source of a document, and the name and the text of each of its chapters: `chapters` says
/// which there are, as [`Document::exported_chapters`] gives them.
pub(crate) fn cut(
    document: &Document,
    options: &Options,
    chapters: &[(String, Range<usize>)],
) -> (String, Vec<(String, String)>) {
    let (whole, places) = write_readable_placed(document, options);
    let place_of = |rank: usize| {
        let block = document.blocks().get(rank)?.id;
        places.iter().find(|(id, _)| *id == block).map(|(_, range)| range.clone())
    };
    let (mut main, mut files, mut copied) = (String::new(), Vec::new(), 0);
    for (name, blocks) in chapters {
        let found: Vec<(usize, Range<usize>)> =
            blocks.clone().filter_map(|rank| Some((rank, place_of(rank)?))).collect();
        let Some(start) = found.first().map(|(_, range)| line_start(&whole, range.start)) else { continue };
        let end = found.iter().map(|(_, range)| range.end).max().map_or(start, |end| line_end(&whole, end));
        let up = "../".repeat(name.matches('/').count());
        let mut text = whole[start..end].to_string();
        // From the last to the first, so that the places of those before still hold.
        for (rank, range) in found.iter().rev() {
            if matches!(document.blocks()[*rank].kind, BlockKind::Listing(Listing::Bibliography)) {
                let own = range.start - start..range.end - start;
                let listed = seen_from(&text[own.clone()], &document.meta.bibliography, &up);
                text.replace_range(own, &listed);
            }
        }
        main.push_str(&whole[copied..start]);
        main.push_str(&format!("#include {:?}", format!("{name}.typ")));
        copied = end;
        files.push((format!("{name}.typ"), format!("{}\n{text}\n", start_of_file(options, &up))));
    }
    main.push_str(&whole[copied..]);
    (main, files)
}

/// The imports a chapter starts with; `up` leads from its folder to that of the main source.
fn start_of_file(options: &Options, up: &str) -> String {
    let mut lines = format!("#import \"{up}{TEMPLATE_FILE}\"\n");
    if options.notations.is_some() {
        lines.push_str(&format!("#import \"{up}{NOTATIONS_MODULE}\": *\n"));
    }
    // The template prints the title block: only the main source calls it.
    let without_template = Options { template: None, definitions: options.definitions.clone(), ..Options::default() };
    lines.push_str(&imports(&without_template).replace("#import \"", &format!("#import \"{up}")));
    lines
}

/// The call that lists the bibliography, with the names of its files as a chapter sees them.
fn seen_from(call: &str, files: &[String], up: &str) -> String {
    let mut seen = call.to_string();
    for file in files {
        seen = seen.replacen(&format!("{file:?}"), &format!("{:?}", format!("{up}{file}")), 1);
    }
    seen
}

/// Where the line of a place starts.
fn line_start(text: &str, place: usize) -> usize {
    text[..place].rfind('\n').map_or(0, |end| end + 1)
}

/// Where the line of a place ends, without its end of line.
fn line_end(text: &str, place: usize) -> usize {
    text[place..].find('\n').map_or(text.len(), |end| place + end)
}
