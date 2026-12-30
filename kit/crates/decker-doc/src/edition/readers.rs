//! Who reads something: the rules of this folder (see its top) as a type, and the one function that applies them to the
//! blocks of a document.

use std::collections::BTreeMap;

use crate::block::{Block, BlockAttrs, BlockId, BlockKind, Theorem};

/// Who reads something: a list of conditions, the outermost first, which an edition must **all** meet. A condition is
/// some tags, and showing **any** of them meets it. Without conditions, everybody reads it.
///
/// The `'a` says that the tags are borrowed from the thing they are on, so that asking costs no copy of them.
///
/// ```
/// use decker_doc::Readers;
///
/// let (long, internal) = (vec!["long".to_string(), "full".to_string()], vec!["internal".to_string()]);
/// let readers = Readers::default().and(&internal).and(&long);
/// assert!(readers.are_of(&["full".into(), "internal".into()]));
/// assert!(!readers.are_of(&["full".into(), "long".into()]));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Readers<'a>(Vec<Vec<&'a str>>);

impl<'a> Readers<'a> {
    /// With one more condition, inside the others. No tag is no condition.
    #[must_use]
    pub fn and(mut self, any: &'a [String]) -> Readers<'a> {
        if !any.is_empty() {
            self.0.push(any.iter().map(String::as_str).collect());
        }
        self
    }

    /// The conditions, the outermost first; each has a tag or more.
    pub fn conditions(&self) -> impl Iterator<Item = &[&'a str]> {
        self.0.iter().map(Vec::as_slice)
    }

    /// All the tags it is about.
    pub fn tags(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.0.iter().flatten().copied()
    }

    /// Whether they are those of an edition that shows these tags.
    pub fn are_of(&self, shows: &[String]) -> bool {
        self.unmet(shows).is_none()
    }

    /// Whether everybody reads it.
    pub fn are_all(&self) -> bool {
        self.0.is_empty()
    }

    /// The outermost condition that an edition showing these tags does not meet: why it leaves the thing out.
    fn unmet(&self, shows: &[String]) -> Option<&[&'a str]> {
        self.conditions().find(|any| !any.iter().any(|tag| shows.iter().any(|shown| shown == tag)))
    }
}

/// Why an edition leaves something out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// It is a solution, or in one.
    Solution,
    /// The tags it has, or those of what it is in.
    Tags,
}

/// The blocks among these that an edition that shows the tags `shows` leaves out, with all they hold, and why.
///
/// ```
/// use decker_doc::{format::read, hidden_from, Why};
///
/// let text = "1. Question.\n\n    ::: {.solution}\n    One.\n\n    Two.\n    :::\n\n    More.\n";
/// let document = read(text, &Default::default())?;
/// let hidden = hidden_from(document.blocks(), &[]);
/// assert_eq!(hidden.into_values().collect::<Vec<_>>(), [Why::Solution, Why::Solution]);
/// assert_eq!(hidden_from(document.blocks(), &["solution".into()]).len(), 0);
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn hidden_from<'a>(blocks: impl IntoIterator<Item = &'a Block>, shows: &[String]) -> BTreeMap<BlockId, Why> {
    // How deep the block left out that is being read is, and why it is: all that is deeper goes with it.
    let mut open: Option<(u8, Why)> = None;
    let mut hidden = BTreeMap::new();
    for block in blocks {
        let depth = block.attrs.depth();
        if open.is_none_or(|(open, _)| depth <= open) {
            let why = |unmet: &[&str]| if unmet == [Theorem::SOLUTION] { Why::Solution } else { Why::Tags };
            open = block.readers().unmet(shows).map(|unmet| (depth, why(unmet)));
        }
        hidden.extend(open.map(|(_, why)| (block.id, why)));
    }
    hidden
}

impl BlockKind {
    /// Whether it is a solution: `::: {.solution}`.
    pub fn is_solution(&self) -> bool {
        matches!(self, BlockKind::Theorem(theorem) if theorem.kind == Theorem::SOLUTION)
    }
}

impl Block {
    /// Who reads it by what it says itself. The conditions of the blocks it is in, deeper than it is not, come on top.
    pub fn readers(&self) -> Readers<'_> {
        let mut readers = Readers::default();
        for any in &self.attrs.around {
            readers = readers.and(any);
        }
        if self.kind.is_solution() {
            readers.0.push(vec![Theorem::SOLUTION]);
        }
        readers.and(&self.attrs.only)
    }
}

impl BlockAttrs {
    /// Puts it in one more `::: {only="…"}`, around those it is in.
    pub(crate) fn put_in(&mut self, outer: &[String]) {
        let layers = [outer.to_vec()].into_iter().chain(std::mem::take(&mut self.around));
        let layers = layers.chain([std::mem::take(&mut self.only)]).collect();
        self.set_layers(layers);
    }

    /// Takes it out of the outermost one, which it gives; none for a block without tags.
    pub(crate) fn take_out(&mut self) -> Vec<String> {
        if self.around.is_empty() {
            std::mem::take(&mut self.only)
        } else {
            self.around.remove(0)
        }
    }

    /// Changes its own tags. Without any, it has those of what it was in.
    pub fn set_only(&mut self, only: Vec<String>) {
        let mut layers = std::mem::take(&mut self.around);
        layers.push(only);
        self.set_layers(layers);
    }

    /// Gives a tag another name. A block written in two parts that have the same one then has it twice, which is once.
    pub(crate) fn rename_tag(&mut self, from: &str, to: &str) {
        let mut layers = std::mem::take(&mut self.around);
        layers.push(std::mem::take(&mut self.only));
        layers.iter_mut().for_each(|layer| *layer = crate::renamed_tag(layer, from, to));
        self.set_layers(layers);
    }

    /// Leaves out the tags that are not among these.
    pub(super) fn keep_tags(&mut self, shown: &[String]) {
        let mut layers = std::mem::take(&mut self.around);
        layers.push(std::mem::take(&mut self.only));
        layers.iter_mut().for_each(|layer| layer.retain(|tag| shown.contains(tag)));
        self.set_layers(layers);
    }

    /// Its tags, and nothing else that it has.
    #[must_use]
    pub fn tags_alone(&self) -> BlockAttrs {
        BlockAttrs::default().with_tags_of(self)
    }

    /// The same with the tags of another.
    #[must_use]
    pub fn with_tags_of(self, other: &BlockAttrs) -> BlockAttrs {
        BlockAttrs { only: other.only.clone(), around: other.around.clone(), ..self }
    }

    /// Whether it has the same tags as another, in the same order.
    pub fn has_tags_of(&self, other: &BlockAttrs) -> bool {
        (&self.only, &self.around) == (&other.only, &other.around)
    }

    /// Takes these tags, the innermost its own. A condition without tags says nothing, nor does one said twice.
    fn set_layers(&mut self, layers: Vec<Vec<String>>) {
        let mut kept: Vec<Vec<String>> = Vec::new();
        for layer in layers {
            let is_said = |one: &Vec<String>| one.len() == layer.len() && one.iter().all(|tag| layer.contains(tag));
            if !layer.is_empty() && !kept.iter().any(is_said) {
                kept.push(layer);
            }
        }
        self.only = kept.pop().unwrap_or_default();
        self.around = kept;
    }
}
