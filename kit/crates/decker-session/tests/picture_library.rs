//! A library of pictures: what is put in it, what is said of the pictures, and pictures taken from it into a document and
//! a presentation.

use std::path::{Path, PathBuf};

use decker_doc::{BlockKind, Credit, PictureInfo, Position};
use decker_session::{
    create_presentation, Input, LibraryKind, LibraryPicture, OnClash, OpenDocument, OpenLibrary, OpenPresentation,
    PictureField, PictureLibraryChange, PictureTexts, Selection, Settings, Taking,
};
use decker_slides::{Container, ElementKind};
use decker_text::Text;
use decker_typeset::Engine;

/// A picture that Typst reads, of a color.
fn svg(color: &str) -> Vec<u8> {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><rect width=\"40\" height=\"20\" fill=\"{color}\"/></svg>"
    )
    .into_bytes()
}

/// An empty library in a folder of its own.
fn library() -> (OpenLibrary, tempfile::TempDir, PathBuf) {
    let place = tempfile::tempdir().expect("a folder");
    let path = place.path().join("Pictures/pictures.toml");
    OpenLibrary::create(&path, LibraryKind::Pictures).expect("made");
    let mut open = OpenLibrary::open(&path, LibraryKind::Pictures).expect("opened");
    open.use_settings(Settings::at(Some(place.path().join("settings"))));
    (open, place, path)
}

/// What a document says of its picture.
fn known(caption: &str, author: &str) -> LibraryPicture {
    let credit = Credit { author: author.into(), ..Credit::default() };
    let info =
        PictureInfo { file: "figures/tank.svg".into(), caption: Text::plain(caption), credit, ..Default::default() };
    LibraryPicture::of(&info, "A tank.")
}

/// The names of the files beside the library.
fn files(path: &Path) -> Vec<String> {
    let folder = std::fs::read_dir(path.parent().expect("a folder")).expect("read");
    let mut names: Vec<_> = folder.map(|one| one.expect("read").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_picture_is_copied_once_and_learns_what_was_not_known() {
    let (mut open, _place, path) = library();
    let new = open.keep_picture("figures/tank.svg", &svg("red"), known("The tank.", ""), OnClash::Ask).expect("kept");
    assert_eq!((new.file.as_str(), new.how), ("tank.svg", Taking::New));
    // The same bytes, whatever the name: the credit is learned, the caption stays and is named.
    let again = open.keep_picture("other.svg", &svg("red"), known("A tank.", "Ana"), OnClash::Ask).expect("kept");
    assert_eq!(
        (again.file.as_str(), again.how, again.differ.as_slice()),
        ("tank.svg", Taking::Joined, &[PictureField::Caption][..])
    );
    let same = open.keep_picture("other.svg", &svg("red"), known("The tank.", "Ana"), OnClash::Ask).expect("kept");
    assert_eq!((same.how, same.differ.len()), (Taking::Same, 0));
    open.keep_picture("other.svg", &svg("red"), known("A tank.", ""), OnClash::Replace).expect("kept");
    let seen = open.pictures_view().pictures;
    assert_eq!((seen.len(), seen[0].caption.as_str(), seen[0].credit.as_str()), (1, "A tank.", "Ana"));
    // Another picture of the same name gets a number.
    let other = open.keep_picture("tank.svg", &svg("blue"), LibraryPicture::default(), OnClash::Ask).expect("kept");
    assert_eq!(other.file, "tank-2.svg");
    assert_eq!(files(&path), ["pictures.toml", "tank-2.svg", "tank.svg"]);
    assert!(open.keep_picture("notes.txt", b"x", LibraryPicture::default(), OnClash::Ask).is_err());
}

#[test]
fn what_is_said_is_saved_at_once_and_undone_and_a_file_is_never_deleted() {
    let (mut open, _place, path) = library();
    open.keep_picture("tank.svg", &svg("red"), known("The tank.", "Ana"), OnClash::Ask).expect("kept");
    let texts = PictureTexts { keywords: Some(vec!["waves".into()]), ..PictureTexts::default() };
    open.change_pictures(PictureLibraryChange::Set { file: "tank.svg".into(), texts }).expect("changed");
    assert!(std::fs::read_to_string(&path).expect("read").contains("keywords = [\"waves\"]"));
    open.change_pictures(PictureLibraryChange::Remove { files: vec!["tank.svg".into()] }).expect("removed");
    assert!(open.pictures_view().pictures.is_empty());
    assert_eq!(files(&path), ["pictures.toml", "tank.svg"]);
    assert_eq!(open.state().undo.as_deref(), Some("Remove from library"));
    assert!(open.step(true).expect("undone"));
    assert_eq!(open.pictures_view().pictures[0].keywords, ["waves"]);
    // A file taken away by hand is said to be missing, and cannot be given.
    std::fs::remove_file(path.with_file_name("tank.svg")).expect("removed");
    assert!(open.pictures_view().pictures[0].missing);
    assert!(open.given_pictures(&["tank.svg".into()]).is_err());
}

#[test]
fn a_library_cannot_name_a_file_out_of_its_folder() {
    let (_open, place, path) = library();
    std::fs::write(place.path().join("secret.svg"), svg("red")).expect("written");
    std::fs::write(&path, "[[pictures]]\nfile = '../secret.svg'\n").expect("written");
    let open = OpenLibrary::open(&path, LibraryKind::Pictures).expect("opened");
    assert!(open.pictures_view().pictures[0].missing);
    assert_eq!(open.picture_path("../secret.svg"), None);
    assert!(open.given_pictures(&["../secret.svg".into()]).is_err());
}

#[test]
fn only_a_file_of_that_name_is_a_library_of_pictures() {
    let place = tempfile::tempdir().expect("a folder");
    let path = place.path().join("notations.toml");
    std::fs::write(&path, "languages = ['en']\n").expect("written");
    let why = OpenLibrary::open(&path, LibraryKind::Pictures).expect_err("refused");
    assert_eq!(why, "notations.toml is not a picture library. Choose a file named pictures.toml.");
    let settings = Settings::at(Some(place.path().join("settings")));
    settings.set_library(LibraryKind::Pictures, Some(&path)).expect("written");
    assert_eq!(settings.library(LibraryKind::Pictures), Some(path));
}

#[test]
fn a_picture_goes_in_a_document_with_its_words_in_one_step() {
    let (mut open, place, _path) = library();
    open.keep_picture("tank.svg", &svg("red"), known("The tank.", "Ana"), OnClash::Ask).expect("kept");
    let folder = place.path().join("paper");
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::write(folder.join("document.md"), "Words.\n").expect("written");
    let (mut document, _) = OpenDocument::open(&folder, "Ana").expect("opened");
    let first = document.document().blocks()[0].id;
    document.input(Input::Select(Selection::caret(Position::body(first, 6)))).expect("selected");
    let given = open.given_pictures(&["tank.svg".into()]).expect("given");
    document.insert_library_pictures(given.clone()).expect("inserted");
    let BlockKind::Figure(figure) = &document.document().blocks()[1].kind else { panic!("no figure") };
    assert_eq!((figure.pictures[0].source.as_str(), figure.pictures[0].alt.as_str()), ("figures/tank.svg", "A tank."));
    assert_eq!(figure.caption.to_plain(), "The tank.");
    assert_eq!(document.document().meta.credit("figures/tank.svg").expect("known").author, "Ana");
    assert_eq!(std::fs::read(folder.join("figures/tank.svg")).expect("copied"), svg("red"));
    document.undo(None).expect("undone");
    assert_eq!(document.document().blocks().len(), 1);
    assert!(document.document().meta.pictures.is_empty());
    // What the document says of the picture stays, whatever the library says.
    document.redo(None).expect("made again");
    let texts = PictureTexts { credit: Some("Ben".into()), ..PictureTexts::default() };
    open.change_pictures(PictureLibraryChange::Set { file: "tank.svg".into(), texts }).expect("changed");
    document.insert_library_pictures(open.given_pictures(&["tank.svg".into()]).expect("given")).expect("inserted");
    assert_eq!(document.document().meta.credit("figures/tank.svg").expect("known").author, "Ana");
}

#[test]
fn a_picture_goes_on_a_slide_with_its_words_in_one_step() {
    let (mut open, place, _path) = library();
    open.keep_picture("tank.svg", &svg("red"), known("The tank.", "Ana"), OnClash::Ask).expect("kept");
    let folder = place.path().join("talk");
    create_presentation(&folder, "Waves", "Ocean").expect("made");
    let (mut talk, _) = OpenPresentation::open(&folder, "Ana").expect("opened");
    let slide = talk.presentation().slides()[0].id;
    let elements = |talk: &OpenPresentation| talk.presentation().slides()[0].elements.clone();
    talk.select(&decker_slides::edit::Selection::elements(Container::Slide(slide), vec![]));
    let before = elements(&talk).len();
    talk.insert_library_pictures(&Engine::new(), open.given_pictures(&["tank.svg".into()]).expect("given"))
        .expect("put");
    let ElementKind::Picture(picture) = &elements(&talk).last().expect("there").kind.clone() else {
        panic!("no picture")
    };
    assert_eq!((picture.picture.source.as_str(), picture.picture.alt.as_str()), ("figures/tank.svg", "A tank."));
    assert!(picture.picture.caption.is_empty(), "a slide prints no caption unasked");
    assert_eq!(talk.presentation().meta.credit("figures/tank.svg").expect("known").author, "Ana");
    talk.undo().expect("undone");
    assert_eq!(elements(&talk).len(), before);
    assert!(talk.presentation().meta.pictures.is_empty());
}
