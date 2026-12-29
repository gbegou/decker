//! A chapter that is open alone: `chapters/tank.md`, in a window of its own.
//!
//! The document of the session is then the chapter, with the title block and the layout of the
//! whole. The other chapters are read too and kept aside ([`Alone`]): the numbers go on from them,
//! and their labels can be referred to. Of all the files, only that of the chapter is written.
//!
//! What is of the whole document is changed in its own window: the title block, the layout, the
//! files of the chapters, a label that another chapter refers to. The commands for those are
//! refused, with a sentence that says so.
//!
//! The files are always read together and then cut: whether `@tank` is a reference or a citation
//! depends on the labels of every chapter.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use decker_doc::edit::{Command, EditError, Editor, LabelError, Stamp};
use decker_doc::format::{blocks_of_chapter, comments_of_chapter, Texts};
use decker_doc::{Block, BlockId, BlockKind, Comment, CutOut, Document, Operation};
use decker_typeset::ChapterAlone;

use super::{OpenDocument, Outside, SourceError};
use crate::companions::Companions;
use crate::folder::{Folder, FolderError};
use crate::history::History;
use crate::on_disk::{main_name, Changed, OnDisk};
use crate::others::Others;
use crate::places::Places;

/// What a refusal calls the captions and the credits of the pictures (see [`EditError::InMain`]).
const PICTURES: &str = "the credits of the pictures";

/// What a chapter open alone has around it.
#[derive(Debug)]
pub(super) struct Alone {
    /// Its file, from the folder of the document, as the document names it.
    file: String,
    /// The blocks before it. Their ids are those of nothing in the chapter.
    before: Vec<Block>,
    /// Those after it.
    after: Vec<Block>,
    /// On which pages the last build of the whole had everything.
    places: Option<Places>,
}

/// A chapter just read: itself, and what is around it.
pub(super) struct Read {
    /// The chapter.
    pub document: Document,
    /// What is around it.
    pub alone: Alone,
    /// What the files hold.
    pub disk: OnDisk,
}

impl Alone {
    /// The blocks around it.
    pub fn others(&self) -> Others<'_> {
        Others { before: &self.before, after: &self.after }
    }

    /// The path of the file of the chapter.
    fn path(&self, folder: &Folder) -> PathBuf {
        folder.path().join(&self.file)
    }
}

/// Cuts a chapter out of its document, just read from `disk`. `ours` is the text of the chapter,
/// when it is not that of its file.
fn cut(
    folder: &Folder,
    whole: &Document,
    mut disk: OnDisk,
    file: &str,
    ours: Option<&str>,
) -> Result<Read, FolderError> {
    let path = folder.path().join(file).display().to_string();
    if let Some(fault) = disk.fault(file) {
        return Err(FolderError::ChapterUnread { path, fault: fault.clone() });
    }
    let cut = |text: &str| whole.cut_out(file, Some(blocks_of_chapter(text)));
    let text = ours.or(disk.raw(file)).map(|text| (text, cut(text)));
    let Some((text, Some(CutOut { mut chapter, before, after }))) = text else {
        return Err(FolderError::NotAChapter { path, main: folder.file().display().to_string() });
    };
    // A comment of the file whose passage is gone is known by what it says: its number is another.
    let lost = |comment: &&Comment| {
        let is_of =
            |own: &Comment| own.note == comment.note && own.replies.iter().all(|reply| comment.replies.contains(reply));
        comments_of_chapter(text).iter().any(is_of) && chapter.comments.iter().all(|known| known.id != comment.id)
    };
    let lost: Vec<Comment> = whole.comments.iter().filter(lost).cloned().collect();
    chapter.comments.extend(lost);
    // It is one chapter: its numbers are right at each key.
    chapter.meta.numbers_on_demand = false;
    disk.only(file);
    let alone = Alone { file: file.to_string(), before, after, places: Places::read(folder) };
    Ok(Read { document: chapter, alone, disk })
}

/// Reads the document of a folder, and cuts out the chapter whose file is `file`.
pub(super) fn read(folder: &Folder, companions: &Companions, file: &str) -> Result<Read, FolderError> {
    let (text, disk) = OnDisk::read(folder)?;
    let whole = folder.parse(&text, &companions.acronyms())?;
    // As the document names it: on some disks `Tank.md` is `tank.md`.
    let key = decker_doc::same_file_key(file);
    let named = whole.chapter_files().into_iter().map(|chapter| chapter.file.to_string());
    let file = named.into_iter().find(|name| decker_doc::same_file_key(name) == key).unwrap_or_else(|| file.into());
    let mut read = cut(folder, &whole, disk, &file, None)?;
    read.disk.says(folder, &read.document, true, None);
    Ok(read)
}

impl OpenDocument {
    /// The file of the chapter that is open alone, from the folder of the document; `None` when the
    /// document is open whole.
    pub fn chapter_alone(&self) -> Option<&str> {
        self.alone.as_ref().map(|alone| alone.file.as_str())
    }

    /// The file that the text is saved in: that of the chapter, when it is open alone.
    pub fn file(&self) -> PathBuf {
        self.alone.as_ref().map_or_else(|| self.folder.file().to_path_buf(), |alone| alone.path(&self.folder))
    }

    /// The blocks of the other chapters, around one that is open alone.
    pub(crate) fn others(&self) -> Others<'_> {
        self.alone.as_ref().map_or_else(Others::default, Alone::others)
    }

    /// What the typesetter is told of the rest of the document.
    pub(super) fn alone_for_pages(&self) -> Option<Arc<ChapterAlone>> {
        let alone = self.alone.as_ref()?;
        let places = alone.places.clone().map(|places| places.for_chapter(&alone.file)).unwrap_or_default();
        Some(Arc::new(ChapterAlone::new(&alone.before, &self.document, &alone.after, places)))
    }

    /// The same for a file made of `document`, the open one with its solutions left out or not. What the other
    /// chapters say in theirs is left out too.
    pub(super) fn alone_in_file(&self, document: &Document) -> Option<Arc<ChapterAlone>> {
        let alone = self.alone.as_ref()?;
        let whole = self.whole_in_file(document);
        if !whole.hides_solutions() {
            return self.alone_for_pages();
        }
        let printed = |blocks: &[Block]| document.excerpt(blocks).as_printed().blocks().to_vec();
        let places = alone.places.clone().map(|places| places.for_chapter(&alone.file)).unwrap_or_default();
        let (before, after) = (printed(&alone.before), printed(&alone.after));
        let mut told = ChapterAlone::new(&before, &document.as_printed(), &after, places);
        told.left_out = whole.entries_left_out();
        Some(Arc::new(told))
    }

    /// The whole document around `document`, which is the open chapter as a file has it.
    pub(super) fn whole_in_file<'a>(&self, document: &'a Document) -> Cow<'a, Document> {
        if self.alone.is_none() {
            return Cow::Borrowed(document);
        }
        let blocks: Vec<Block> = self.others().with(document).cloned().collect();
        Cow::Owned(document.excerpt(&blocks))
    }

    /// The text of the file of the chapter, with its name and that of the file of the document.
    pub(crate) fn names_of_files(&self) -> Option<(&str, String)> {
        self.alone.as_ref().map(|alone| (alone.file.as_str(), main_name(&self.folder)))
    }

    /// Keeps on which pages the chapters start, for who opens one alone; to be called when the pages
    /// show the document. Only what is saved counts: the chapters are read from their files.
    pub(crate) fn keep_places(&self) {
        if self.alone.is_some() || self.is_modified() || self.has_old_numbers() || !self.is_settled() {
            return;
        }
        if self.document.chapter_files().is_empty() {
            return Places::forget(&self.folder);
        }
        let (Some(compiled), Some(geometry)) = (self.view.compiled(), self.view.geometry()) else { return };
        if let Some(places) = Places::of(&self.document, compiled, geometry) {
            places.keep(&self.folder);
        }
    }

    /// The whole document, with this chapter as it is here, saved or not, and the others as they are in
    /// their files: what is exported from the window of a chapter. Nothing of it is ever saved.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the document cannot be read, or no longer has the chapter.
    pub fn whole(&self) -> Result<OpenDocument, FolderError> {
        let mut whole = OpenDocument::open(self.folder.file(), &self.author)?.0;
        if let Some(file) = self.chapter_alone() {
            let (text, _) = self.read_with(file, Some(&self.text()?))?;
            whole.replace(self.folder.parse(&text, &self.companions.acronyms())?);
        }
        Ok(whole)
    }

    /// Refuses a command that changes what is of the whole document, in a chapter open alone.
    pub(super) fn refuse_alone(&self, command: &Command) -> Result<(), EditError> {
        if self.alone.is_none() {
            return Ok(());
        }
        let what = match command {
            Command::SetMetadata(_) | Command::ProposeMetadata(_) => "the title block",
            Command::ReplaceInTitleBlock { .. } => "the title block",
            Command::SetPictureInfo(_) => PICTURES,
            // Its words would go to the picture, which the file of the document keeps.
            Command::ShowPictureCaption { block, picture, shown: false } if !self.caption_kept(*block, *picture) => {
                PICTURES
            }
            Command::SetLayout(_) => "the layout",
            Command::SetTracking(_) => "whether changes are tracked",
            Command::SetNumbersOnDemand(_) => "when the numbers are updated",
            Command::KeepInFiles { .. } | Command::KeepInMain { .. } | Command::RenameChapterFile { .. } => {
                "the files of the chapters"
            }
            Command::SetLabel { block, picture, label } => {
                return self.refuse_label(*block, *picture, label.as_deref())
            }
            _ => return Ok(()),
        };
        Err(EditError::InMain(what))
    }

    /// Whether the picture of a figure has a caption of its own, beside the words under the figure.
    fn caption_kept(&self, block: BlockId, rank: usize) -> bool {
        let Some(BlockKind::Figure(figure)) = self.document.block(block).map(|found| &found.kind) else { return false };
        let info = figure.pictures.get(rank).and_then(|picture| self.document.meta.picture(&picture.source));
        info.is_some_and(|info| !info.caption.is_empty())
    }

    /// Refuses a label that another chapter has, and the change of one that another refers to: its
    /// references cannot follow from here.
    pub(super) fn refuse_label(
        &self,
        block: BlockId,
        picture: Option<usize>,
        label: Option<&str>,
    ) -> Result<(), EditError> {
        let Some(found) = self.document.block(block) else { return Ok(()) };
        let old = match (picture, &found.kind) {
            (Some(rank), BlockKind::Figure(figure)) => figure.pictures.get(rank).and_then(|one| one.label.as_deref()),
            _ => found.attrs.label.as_deref(),
        };
        if old == label {
            return Ok(());
        }
        self.refuse_label_among_others(label)?;
        match old {
            Some(old) if self.others().refer_to(old) => Err(LabelError::Referred { label: old.to_string() }.into()),
            _ => Ok(()),
        }
    }

    /// Refuses a label that another chapter has.
    pub(super) fn refuse_label_among_others(&self, label: Option<&str>) -> Result<(), EditError> {
        match label.filter(|label| self.others().labels().contains(*label)) {
            Some(label) => Err(LabelError::Elsewhere { label: label.to_string() }.into()),
            None => Ok(()),
        }
    }

    /// The text of the whole document from its files read again, with `ours` as that of the chapter,
    /// or its file when it is `None`; and what the files hold.
    fn read_with(&self, file: &str, ours: Option<&str>) -> Result<(String, OnDisk), FolderError> {
        let texts = Texts {
            main: String::new(),
            chapters: ours.map(|text| (file.to_string(), text.to_string())).into_iter().collect(),
        };
        let given = texts.chapters.iter().map(|(name, _)| name.clone()).collect();
        // A copy: when the files cannot be read, what was known of them is still true.
        let mut disk = self.disk.clone();
        let Some(text) = disk.read_around(&self.folder, &texts, &given)? else {
            let (path, main) = (self.file().display().to_string(), self.folder.file().display().to_string());
            return Err(FolderError::NotAChapter { path, main });
        };
        Ok((text, disk))
    }

    /// The files read again and the chapter cut out, `ours` being as in [`OpenDocument::read_with`].
    fn read_alone(&self, file: &str, ours: Option<&str>) -> Result<Read, FolderError> {
        let (text, disk) = self.read_with(file, ours)?;
        let whole = self.folder.parse(&text, &self.companions.acronyms())?;
        let mut read = cut(&self.folder, &whole, disk, file, ours)?;
        let from_file = if ours.is_some() { Default::default() } else { [file.to_string()].into() };
        read.disk.says(&self.folder, &read.document, true, Some(&from_file));
        Ok(read)
    }

    /// Takes a chapter just read, with what is around it, without a step to undo.
    fn take_alone(&mut self, read: Read) -> Result<(), SourceError> {
        let was_saved = !self.is_modified();
        let change = Editor::new(&mut self.document, Stamp::default()).rewrite(&read.document)?;
        let of_whole = |one: &Operation| {
            matches!(
                one,
                Operation::SetMetadata { .. }
                    | Operation::SetLayout { .. }
                    | Operation::SetProposals { .. }
                    | Operation::SetDifferences { .. }
            )
        };
        if !change.undo.operations.iter().all(of_whole) {
            self.history = History::default();
        }
        if !change.undo.operations.is_empty() {
            self.changed(None);
            self.mend_selection();
        }
        self.take_around(read.alone, read.disk);
        if was_saved {
            self.saving.was_read(self.revision);
        }
        Ok(())
    }

    /// Takes what is around the chapter, and what the files hold.
    fn take_around(&mut self, alone: Alone, disk: OnDisk) {
        self.alone = Some(alone);
        self.disk = disk;
        // The numbers may be others though no word of the chapter changed.
        self.files_changed();
    }

    /// Reads again what someone else changed, when no work is lost by it. `quiet` are the files.
    /// Says whether it could be read: the document may not name the chapter any more.
    pub(super) fn read_quiet_alone(&mut self, file: &str, quiet: &Changed) -> Result<(), SourceError> {
        let ours = if quiet.chapters.contains(file) { None } else { Some(self.text()?) };
        let read = self.read_alone(file, ours.as_deref())?;
        self.take_alone(read)
    }

    /// What to tell the window when files were read again in the look for changes: only what is in
    /// the chapter is news to who writes it.
    pub(super) fn news_alone(&self, quiet: &Changed) -> Option<Outside> {
        let file = self.chapter_alone()?;
        Some(if quiet.chapters.contains(file) { Outside::Reloaded } else { Outside::Companions })
    }

    /// Reads the pages of the last build again: the window of the whole document may have written
    /// them.
    pub(super) fn read_places(&mut self) {
        let Some(alone) = &mut self.alone else { return };
        let places = Places::read(&self.folder);
        if places != alone.places {
            alone.places = places;
            self.files_changed();
        }
    }

    /// Does the work of [`OpenDocument::reload`] for a chapter open alone.
    pub(super) fn reload_alone(&mut self, file: &str) -> Result<(), FolderError> {
        let mut companions = Companions::of(&self.folder);
        let read = read(&self.folder, &companions, file)?;
        companions.read_bibliography(&self.folder, &read.document.meta.bibliography);
        self.companions = companions;
        self.spelling.read_lists();
        self.replace(read.document);
        self.take_around(read.alone, read.disk);
        self.saving.was_read(self.revision);
        self.mark_seen(true);
        Ok(())
    }

    /// Does the work of [`OpenDocument::use_recovery`] for a chapter open alone.
    pub(super) fn use_recovery_alone(&mut self, file: &str, text: &str) -> Result<(), FolderError> {
        let read = self.read_alone(file, Some(text))?;
        self.replace(read.document);
        self.take_around(read.alone, read.disk);
        if !self.saving.taken(self.revision, text, |_| false)?.is_empty() {
            self.others_changed(&[file.to_string()]);
        }
        Ok(())
    }

    /// The chapter that a text of its file describes, for [`OpenDocument::set_source`]. What is
    /// around it is read again too.
    pub(super) fn wanted_alone(&mut self, file: &str, text: &str) -> Result<Document, FolderError> {
        let read = self.read_alone(file, Some(text))?;
        self.take_around(read.alone, read.disk);
        Ok(read.document)
    }
}
