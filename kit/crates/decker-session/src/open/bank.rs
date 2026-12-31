//! Questions picked from another document, a bank: each is copied with its solution, its answer space, and what they
//! use from the folder of the bank (named values, pictures, notations, entries, Typst definitions).
//!
//! Nothing there already is replaced. What has a name taken by something else gets another name, and the questions
//! follow. A notation, though, is one name for one meaning: the document's own is kept, and the person is told
//! ([`BroughtQuestions::notations`]). All of it is one step of undo; the pictures copied stay, as any picture taken
//! into a folder does.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::edit::{Command, Editor, Stamp};
use decker_doc::{Block, BlockId, BlockKind, Document, PaperQuestion, Question, Transaction};
use decker_science::bib::BibSource;
use decker_science::notations::{formula_words, NOTATIONS_FILE};
use decker_science::values::{with_value, Value, Values, EXERCISE_POINTS, POINTS, VALUES_FILE};
use decker_text::InlineKind;
use decker_typeset::DEFINITIONS_FILE;
use serde::Serialize;
use ts_rs::TS;

use super::values::{Changed, Written};
use super::{BibChange, Done, OnClash, OpenDocument, Selection};
use crate::history::FileEdit;
use crate::notations::NotationChange;
use crate::slides::{defined, inside, is_name, take_in};

/// What a person should know once questions were copied. The lists are empty when everything came along.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct BroughtQuestions {
    /// How many questions there are more.
    pub count: usize,
    /// The first block of each.
    pub blocks: Vec<BlockId>,
    /// The values that have another name here, since theirs is the name of another value: theirs, then the new one.
    pub values: Vec<(String, String)>,
    /// The pictures, values and entries that are named and that the bank does not have.
    pub missing: Vec<String>,
    /// The notations both documents have, differently: this document's are used.
    pub notations: Vec<String>,
    /// The Typst definitions that are used, and that could not come since this document has its own.
    pub definitions: Vec<String>,
}

impl OpenDocument {
    /// The questions of the document, with the numbers of its values in their words.
    pub fn questions(&self) -> Vec<Question> {
        let comma = decker_text::language::has_decimal_comma(&self.document.meta.language);
        let mut questions = self.document.questions();
        for question in &mut questions {
            question.text = self.companions.values.in_words(&question.text, comma);
        }
        questions
    }

    /// The questions with their numbers, and what each edition prints of them.
    pub fn paper_questions(&self) -> Vec<PaperQuestion> {
        self.document.paper_questions(&self.editions())
    }

    /// Copies questions of another document, by rank and in the order they are given, after the question or the block
    /// `after`: `None` for the one the selection is in, or the end. One step of undo.
    ///
    /// # Errors
    ///
    /// A sentence. The document and the files are then as they were, but for pictures already copied.
    pub fn bring_questions(
        &mut self,
        from: &OpenDocument,
        ranks: &[usize],
        after: Option<BlockId>,
    ) -> Result<(BroughtQuestions, Done), String> {
        let picked = from.document.with_questions(ranks);
        if picked.blocks().is_empty() {
            return Err("There is no question to insert.".to_string());
        }
        let (after, empty) = self.place_for_questions(after);
        self.bring_in_one_step(from, picked, after, empty, "Insert questions")
    }

    /// Copies the whole text of another document, with what it uses, after the block `after`: `None` for the start.
    /// Only the editions that show one of the tags `only` print it; every edition does when there is no tag. The title
    /// and the layout of the other document are left behind. One step of undo.
    ///
    /// # Errors
    ///
    /// As [`OpenDocument::bring_questions`].
    pub fn bring_document(
        &mut self,
        from: &OpenDocument,
        only: &[String],
        after: Option<BlockId>,
    ) -> Result<(BroughtQuestions, Done), String> {
        let whole = from.document.to_take_in(only);
        if whole.blocks().is_empty() {
            return Err("There is nothing to insert: the document is empty.".to_string());
        }
        let after = after.and_then(|id| self.document.last_beside(id));
        self.bring_in_one_step(from, whole, after, None, "Insert document")
    }

    /// Copies blocks of another document after `after`, in the place of `empty`: all of it is one step of undo of this
    /// name.
    fn bring_in_one_step(
        &mut self,
        from: &OpenDocument,
        picked: Document,
        after: Option<BlockId>,
        empty: Option<BlockId>,
        step: &str,
    ) -> Result<(BroughtQuestions, Done), String> {
        self.typing = None;
        let depth = self.history.depth();
        match self.bring(from, picked, after, empty) {
            Ok(brought) => {
                self.history.join_since(depth, step);
                self.seen = self.stamps();
                let done = self.changed(None);
                Ok((brought, done))
            }
            Err(why) => {
                while self.history.depth() > depth {
                    if !matches!(self.undo(None), Ok(Some(_))) {
                        break;
                    }
                }
                self.history.forget_redo();
                Err(why)
            }
        }
    }

    /// Does what [`OpenDocument::bring_in_one_step`] says, in as many steps as it takes.
    fn bring(
        &mut self,
        from: &OpenDocument,
        mut picked: Document,
        after: Option<BlockId>,
        empty: Option<BlockId>,
    ) -> Result<BroughtQuestions, String> {
        let mut brought = BroughtQuestions { count: picked.questions().len(), ..BroughtQuestions::default() };
        picked.rename_labels(&self.free_labels(&picked));
        self.bring_values(from, &mut picked, &mut brought)?;
        self.bring_pictures(from, &mut picked, &mut brought)?;
        self.bring_notations(from, &picked, &mut brought)?;
        self.bring_entries(from, &mut picked, &mut brought)?;
        self.bring_definitions(from, &picked, &mut brought)?;
        let blocks: Vec<Block> = picked.blocks().to_vec();
        let is_first: Vec<bool> = blocks.iter().map(is_head).collect();
        let (_, new) = self.insert_blocks(after, blocks, "Insert questions").map_err(|error| error.to_string())?;
        if let Some(block) = empty {
            self.run(Command::RemoveBlock { block }, None).map_err(|error| error.to_string())?;
        }
        brought.blocks =
            new.into_iter().zip(is_first).filter_map(|(block, is_first)| is_first.then_some(block)).collect();
        if let Some(first) = brought.blocks.first() {
            self.selection = Selection::caret(decker_doc::Position::body(*first, 0));
        }
        Ok(brought)
    }

    /// The block the questions go after, and the empty paragraph they take the place of.
    fn place_for_questions(&self, after: Option<BlockId>) -> (Option<BlockId>, Option<BlockId>) {
        let selected = match &self.selection {
            Selection::Nothing => None,
            Selection::Block(block) => Some(*block),
            Selection::Text { focus, .. } => Some(focus.block),
        };
        let here = after.or(selected);
        let last = self.document.blocks().last().map(|block| block.id);
        let place = here.and_then(|id| self.document.last_beside(id)).or(last);
        let is_empty = |block: &&Block| {
            block.attrs == decker_doc::BlockAttrs::default()
                && matches!(&block.kind, BlockKind::Paragraph(paragraph) if paragraph.text.is_empty())
        };
        let empty = place.and_then(|id| self.document.block(id)).filter(is_empty).map(|block| block.id);
        (place, empty)
    }

    /// Other names for the labels of `picked` that this document has already.
    fn free_labels(&self, picked: &Document) -> BTreeMap<String, String> {
        let mut taken = self.document.labels();
        taken.extend(self.others().labels());
        let theirs = picked.labels();
        let clashing = theirs.iter().filter(|label| taken.contains(*label));
        let mut names = BTreeMap::new();
        for label in clashing {
            let free = (2..).map(|number| format!("{label}-{number}"));
            let mut free = free.filter(|name| !taken.contains(name) && !theirs.contains(name));
            names.insert(label.clone(), free.next().unwrap_or_default());
        }
        names
    }

    /// Copies the values that the questions use, and those they are computed from.
    fn bring_values(
        &mut self,
        from: &OpenDocument,
        picked: &mut Document,
        brought: &mut BroughtQuestions,
    ) -> Result<(), String> {
        let theirs = &from.companions.values;
        let mut wanted: Vec<String> = picked.value_uses().into_iter().map(|(name, _)| name).collect();
        let mut used: BTreeSet<String> = BTreeSet::new();
        while let Some(name) = wanted.pop() {
            match theirs.get(&name) {
                Some(value) if used.insert(name.clone()) => {
                    wanted.extend(words(&value.compute).filter(|word| theirs.get(word).is_some()));
                }
                Some(_) => {}
                // The points are added up for each document.
                None if name == POINTS || name == EXERCISE_POINTS => {}
                None => brought.missing.push(format!("val.{name}")),
            }
        }
        if used.is_empty() {
            return Ok(());
        }
        let before = self.folder.read_beside(VALUES_FILE).map_err(|error| error.to_string())?;
        let mut text = before.clone().unwrap_or_default();
        let (ours, _) = Values::parse(&text).map_err(|why| format!("Could not read {VALUES_FILE}: {why}."))?;
        let mut coming: Vec<Value> = theirs.list.iter().filter(|value| used.contains(&value.name)).cloned().collect();
        let clashes = |value: &Value| ours.get(&value.name).is_some_and(|own| !is_same(own, value));
        // A result is named again with what it is computed from.
        let names: Vec<String> = coming.iter().filter(|value| clashes(value)).map(|value| value.name.clone()).collect();
        for name in names {
            let is_free = |new: &str| ours.get(new).is_none() && theirs.get(new).is_none();
            let new = ('b'..='z').map(|letter| format!("{name}{letter}")).find(|new| is_free(new));
            let new = new.ok_or_else(|| format!("Too many values are named {name}."))?;
            let rename = Command::RenameValue { from: name.clone(), to: new.clone() };
            Editor::new(picked, Stamp::default()).run(rename).map_err(|error| error.to_string())?;
            for value in &mut coming {
                value.compute = decker_science::values::renamed_in_compute(&value.compute, &name, &new);
                if value.name == name {
                    value.name.clone_from(&new);
                }
            }
            brought.values.push((name, new));
        }
        for value in coming.iter().filter(|value| ours.get(&value.name).is_none()) {
            text = with_value(&text, &value.name, Some(value));
        }
        let files = vec![Written { name: VALUES_FILE.to_string(), before, after: text }];
        self.apply_values(Changed { step: "Insert questions", files, command: None }).map(drop)
    }

    /// Copies the pictures, with what is known of them.
    fn bring_pictures(
        &mut self,
        from: &OpenDocument,
        picked: &mut Document,
        brought: &mut BroughtQuestions,
    ) -> Result<(), String> {
        let known = std::mem::take(&mut picked.meta.pictures);
        let shown: Vec<String> = picked.picture_names().into_iter().map(String::from).collect();
        picked.meta.pictures = known.into_iter().filter(|info| shown.contains(&info.file)).collect();
        let mut names = Vec::new();
        for name in shown.into_iter().filter(|name| !name.is_empty()) {
            match inside(from.folder.path(), &name) {
                Some(found) => {
                    let new = take_in(&self.folder, &found).map_err(|error| error.to_string())?;
                    names.push((name, new));
                }
                None => brought.missing.push(name),
            }
        }
        picked.rename_pictures(&names);
        let mut meta = self.document.meta.clone();
        for info in &picked.meta.pictures {
            if meta.picture(&info.file).is_none() {
                meta.set_picture(info.clone());
            }
        }
        if meta != self.document.meta {
            self.run(Command::SetMetadata(Box::new(meta)), None).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// Copies the notations and the acronyms.
    fn bring_notations(
        &mut self,
        from: &OpenDocument,
        picked: &Document,
        brought: &mut BroughtQuestions,
    ) -> Result<(), String> {
        let Some(theirs) = &from.companions.notations else { return Ok(()) };
        let used = picked.notation_uses(&|name| theirs.has(name));
        let names: BTreeSet<String> = used.into_iter().map(|used| used.name).collect();
        if names.is_empty() {
            return Ok(());
        }
        let text = from.folder.read_beside(NOTATIONS_FILE).map_err(|error| error.to_string())?.unwrap_or_default();
        let change = NotationChange::Take { text, names: names.into_iter().collect(), replace: false, insert: false };
        brought.notations = self.change_notations(change).map_err(|error| error.to_string())?.clashes;
        Ok(())
    }

    /// Copies the entries that are cited.
    fn bring_entries(
        &mut self,
        from: &OpenDocument,
        picked: &mut Document,
        brought: &mut BroughtQuestions,
    ) -> Result<(), String> {
        let cited: BTreeSet<String> = picked.citation_uses().into_iter().map(|used| used.key).collect();
        let entry = |key: &str| from.companions.bibliography.iter().find_map(|file| file.file.entry(key));
        let mut text = BibSource::parse("");
        for key in &cited {
            let Some(found) = entry(key) else {
                brought.missing.push(format!("@{key}"));
                continue;
            };
            // It may take fields from another, which then comes too.
            for one in [Some(found), found.get("crossref").and_then(entry)].into_iter().flatten() {
                if text.entry(&one.key).is_none() {
                    text.put(None, one.clone()).map_err(|error| error.to_string())?;
                }
            }
        }
        if text.entries().next().is_none() {
            return Ok(());
        }
        let change = BibChange::Take { text: text.text(), clash: OnClash::KeepBoth, cite: false };
        let changed = self.change_bibliography(None, change).map_err(|error| error.to_string())?;
        for (from, to) in changed.told_apart {
            let rename = Command::RenameCitations { from, to };
            Editor::new(picked, Stamp::default()).run(rename).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// Copies the Typst definitions when some are used and this document has none.
    fn bring_definitions(
        &mut self,
        from: &OpenDocument,
        picked: &Document,
        brought: &mut BroughtQuestions,
    ) -> Result<(), String> {
        let file = from.companions.definitions.clone().unwrap_or_default();
        let used = typst_words(picked);
        let theirs: BTreeSet<String> = defined(&file).into_iter().filter(|name| used.contains(name)).collect();
        if theirs.is_empty() {
            return Ok(());
        }
        match &self.companions.definitions {
            Some(own) => brought.definitions = theirs.difference(&defined(own)).cloned().collect(),
            None => {
                self.folder.write_beside(DEFINITIONS_FILE, Some(&file)).map_err(|error| error.to_string())?;
                let nothing = Transaction { name: "Insert questions".to_string(), operations: vec![] };
                self.history.did_file(nothing, Selection::Nothing, FileEdit::of_text(DEFINITIONS_FILE, None, file));
                self.companions.read_notations(&self.folder);
            }
        }
        Ok(())
    }
}

/// Whether a block starts a question.
fn is_head(block: &Block) -> bool {
    block.attrs.depth() == 0 && !matches!(&block.kind, BlockKind::ListItem(item) if item.level > 0)
}

/// Whether two values print and compute the same.
fn is_same(one: &Value, other: &Value) -> bool {
    let without_words = |value: &Value| Value { description: String::new(), ..value.clone() };
    without_words(one) == without_words(other)
}

/// The names in a computation.
fn words(compute: &str) -> impl Iterator<Item = String> + '_ {
    compute.split(|sign: char| !sign.is_ascii_alphanumeric()).filter(|word| !word.is_empty()).map(String::from)
}

/// The names that the formulas and the Typst markup of a document use.
fn typst_words(document: &Document) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    let mut note = |source: &str| {
        used.extend(source.split(|letter| !is_name(letter)).map(String::from));
        used.extend(formula_words(source).into_iter().map(|word| word.text));
    };
    for block in document.blocks() {
        match &block.kind {
            BlockKind::Equation(equation) => note(&equation.source),
            BlockKind::Raw(raw) => note(&raw.typst),
            _ => {}
        }
        for part in block.kind.parts() {
            for inline in block.kind.text(&part).into_iter().flat_map(|text| text.inlines()) {
                if let InlineKind::Math(math) = &inline.kind {
                    note(&math.source);
                }
            }
        }
    }
    used
}
