//! `decker copy`: slides of a presentation into another, with all they need.
//!
//! ```text
//! $ decker copy other.dks talk.dks --slides 2,5-7
//! talk.dks (4 slides added)
//! ```
//!
//! It is "Reuse slides" of decker Stage at the command line: the pictures, the notations, the
//! entries and the definitions the slides use come along (`decker_session`, `slides/reuse.rs`). The
//! first presentation is only read; the second is saved.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use decker_container::Area;
use decker_host::OtherPresentation;
use decker_session::{slides_of, Carried, OpenPresentation};
use decker_slides::{BroughtFormatting, SlideId};
use decker_words::told;

use crate::place;
use crate::report::counted;

/// The arguments of `decker copy`.
#[derive(clap::Args)]
pub struct Arguments {
    /// Presentation to take slides from: a `.dks`, `.pptx` or `.dkl` (layouts) file, or a folder
    from: PathBuf,
    /// Presentation to add them to: a `.dks` file or a folder
    to: PathBuf,
    /// Slides to copy, as `2,5-7` [default: all]
    #[arg(long)]
    slides: Option<String>,
    /// Insert them after this slide number [default: the last]
    #[arg(long)]
    after: Option<NonZeroUsize>,
    /// Keep the slides' own formatting and layouts, instead of using the layouts with the same names. A slide
    /// with no match keeps its own anyway
    #[arg(long)]
    keep_formatting: bool,
    /// Copy only the layouts and themes, replacing any with the same names
    #[arg(long, conflicts_with_all = ["slides", "after", "keep_formatting"])]
    layouts: bool,
}

/// Runs the command.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let other = OtherPresentation::read(&Area::standard(), &arguments.from)?;
    let (done, carried) = place::change(&arguments.to, |folder| add(arguments, &other.open, folder))?;
    said(&carried).iter().for_each(|line| eprintln!("{}", told(line)));
    println!("{} ({done})", arguments.to.display());
    Ok(())
}

/// Copies what is asked into the presentation in `folder` and saves it. Gives what was done in a few
/// words, and what did not come along.
fn add(arguments: &Arguments, from: &OpenPresentation, folder: &Path) -> Result<(String, Carried), String> {
    // `place::change` made sure that no unsaved work waits.
    let (mut open, _) = OpenPresentation::open(folder, "").map_err(|error| error.to_string())?;
    let done = if arguments.layouts {
        let carried = open.apply_layouts(from).map_err(|error| error.to_string())?;
        let count = from.presentation().layouts().len();
        (counted(count, "{count} layout copied", "{count} layouts copied"), carried)
    } else {
        let count = from.presentation().slides().len();
        let ranks = match &arguments.slides {
            Some(list) => slides_of(list, count)?,
            None => (0..count).collect(),
        };
        let after = arguments.after.map(|number| slide_at(&open, number.get())).transpose()?;
        let formatting = if arguments.keep_formatting { BroughtFormatting::Theirs } else { BroughtFormatting::Ours };
        let carried =
            open.bring_named("Insert slides", from, &ranks, formatting, after).map_err(|error| error.to_string())?;
        (counted(ranks.len(), "{count} slide added", "{count} slides added"), carried)
    };
    open.save().map_err(|error| error.to_string())?;
    Ok(done)
}

/// The slide of a number, counted from 1.
fn slide_at(open: &OpenPresentation, number: usize) -> Result<SlideId, String> {
    let slides = open.presentation().slides();
    let found = slides.get(number - 1).map(|slide| slide.id);
    found.ok_or_else(|| {
        format!(
            "There is no slide {number}: the presentation has {}.",
            counted(slides.len(), "{count} slide", "{count} slides")
        )
    })
}

/// What did not come along as it was, a sentence each.
fn said(carried: &Carried) -> Vec<String> {
    let lists = [
        (&carried.missing, "Files not found beside the slides"),
        (&carried.notations, "Notations with another meaning here, which is used"),
        (&carried.definitions, "Typst definitions to add by hand"),
    ];
    let said = lists.iter().filter(|(names, _)| !names.is_empty());
    let mut said: Vec<String> = said.map(|(names, what)| format!("warning: {what}: {}.", names.join(", "))).collect();
    if carried.kept > 0 {
        said.push(format!(
            "note: {} kept the original formatting, because the presentation has no layout named {}.",
            counted(carried.kept, "{count} slide", "{count} slides"),
            carried.layouts.join(", ")
        ));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use decker_container::{KeptWork, Kind};
    use decker_session::{create_presentation, Outside};

    /// The arguments of a copy of `slides`, after the slide `after`.
    fn asked(from: &Path, to: &Path, slides: Option<&str>, after: Option<usize>) -> Arguments {
        Arguments {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
            slides: slides.map(str::to_string),
            after: after.and_then(NonZeroUsize::new),
            keep_formatting: false,
            layouts: false,
        }
    }

    /// The sample presentation of the typesetter's tests, and a new one as a folder and as a file.
    fn places() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
        let place = tempfile::tempdir().unwrap();
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples/talk");
        let (folder, file) = (place.path().join("talk"), place.path().join("talk.dks"));
        create_presentation(&folder, "Mine", "").unwrap();
        decker_container::pack(&folder, &file, Kind::Presentation).unwrap();
        (place, sample, folder, file)
    }

    /// The titles of the slides of a presentation, a file or a folder.
    fn titles(path: &Path) -> Vec<String> {
        let open = OtherPresentation::read(&Area::standard(), path).unwrap();
        open.open.presentation().slides().iter().map(decker_slides::Slide::title).collect()
    }

    #[test]
    fn slides_go_where_they_are_asked_in_a_folder_and_in_a_file() {
        let (_place, sample, folder, file) = places();
        let theirs = titles(&sample);
        for to in [&folder, &file] {
            run(&asked(&sample, to, None, None)).unwrap();
            assert_eq!(titles(to)[1..], theirs, "all of them, at the end");
            run(&asked(&sample, to, Some("2"), Some(1))).unwrap();
            assert_eq!(titles(to)[1], theirs[1]);
            assert_eq!(titles(to).len(), theirs.len() + 2);
        }
        // The file is free again, and nothing is left to ask about.
        assert!(place::working(&file).is_ok_and(|mut open| open.finish() == decker_container::Finished::Removed));
    }

    #[test]
    fn a_slide_whose_layout_is_not_there_keeps_its_own_and_it_is_said() {
        let (_place, sample, folder, _) = places();
        // One of the two layouts the sample's slides use has another name here.
        let text = std::fs::read_to_string(folder.join("presentation.toml")).unwrap();
        let text = text.replace("\"Title and content\"", "\"My own\"");
        std::fs::write(folder.join("presentation.toml"), text).unwrap();
        let from = OtherPresentation::read(&Area::standard(), &sample).unwrap();
        let theirs = from.open.presentation();
        let (_, carried) = add(&asked(&sample, &folder, None, None), &from.open, &folder).unwrap();
        let mine = OtherPresentation::read(&Area::standard(), &folder).unwrap();
        assert!(mine.open.presentation().layout("Title and content").is_some(), "it came along");
        let uses = |slide: &&decker_slides::Slide| slide.attrs.layout.as_deref() == Some("Title and content");
        assert_eq!(carried.kept, theirs.slides().iter().filter(uses).count());
        let line =
            "note: 2 slides kept the original formatting, because the presentation has no layout named Title and \
                    content.";
        assert_eq!(said(&carried).last().map(String::as_str), Some(line));
    }

    #[test]
    fn a_refusal_leaves_the_file_as_it_was() {
        let (_place, sample, _, file) = places();
        let before = std::fs::read(&file).unwrap();
        let count = titles(&sample).len();
        let no_such = run(&asked(&sample, &file, Some("90"), None)).unwrap_err();
        assert_eq!(no_such, format!("There is no slide 90: the presentation has {count} slides."));
        let after = run(&asked(&sample, &file, None, Some(9))).unwrap_err();
        assert_eq!(after, "There is no slide 9: the presentation has 1 slide.");
        assert_eq!(std::fs::read(&file).unwrap(), before);
        let open = place::working(&file).unwrap();
        assert!(run(&asked(&sample, &file, None, None)).unwrap_err().contains("already open"));
        drop(open);
    }

    #[test]
    fn a_folder_with_unsaved_work_is_left_to_the_person() {
        let (_place, sample, folder, _) = places();
        let kept = || Some(KeptWork::beside(&Area::standard()));
        let (mut app, _) = OpenPresentation::open_keeping(&folder, "Ana", kept()).unwrap();
        let typed = app.text().unwrap().replace("Mine", "Typed and not saved");
        app.use_recovery(&typed).unwrap();
        let before = std::fs::read(folder.join("presentation.toml")).unwrap();
        for to in [folder.clone(), folder.join("presentation.toml")] {
            let why = run(&asked(&sample, &to, None, None)).unwrap_err();
            assert!(why.contains("has unsaved changes"), "{why}");
        }
        assert_eq!(std::fs::read(folder.join("presentation.toml")).unwrap(), before);
        app.save().unwrap();
        run(&asked(&sample, &folder, Some("2"), None)).unwrap();
        // The app has it open with nothing unsaved: it takes the slide in.
        assert_eq!(app.look_outside(), Outside::Reloaded);
        assert_eq!(app.presentation().slides().len(), 2);
    }

    #[test]
    fn the_layouts_alone_can_be_copied() {
        let (_place, sample, folder, _) = places();
        run(&Arguments { layouts: true, ..asked(&sample, &folder, None, None) }).unwrap();
        assert_eq!(titles(&folder).len(), 1);
        let layouts = |path: &Path| {
            let read = OtherPresentation::read(&Area::standard(), path).unwrap();
            let names = read.open.presentation().layouts().iter().map(|layout| layout.name.clone());
            names.collect::<Vec<_>>()
        };
        let mine = layouts(&folder);
        assert!(layouts(&sample).iter().all(|name| mine.contains(name)));
    }
}
