//! The lists: the nomenclature and the list of acronyms, as sections with sorted entries.
//!
//! A list has the entries without a group first, then one section per group, and inside
//! it one per subgroup. This file builds that tree once; the Typst and LaTeX writers print
//! it, and [`NotationSet::list`] gives it to a writer that lays the list out itself.

use super::model::{Acronym, Group, Notation, NotationSet, Translated};

/// An entry of a list.
// `Copy` on top of `Clone`: the value is two words (which variant, and a reference), so it
// is copied freely instead of being moved.
#[derive(Clone, Copy)]
pub(super) enum Listed<'a> {
    /// A notation.
    Notation(&'a Notation),
    /// An acronym or an abbreviation.
    Acronym(&'a Acronym),
}

impl Listed<'_> {
    /// What orders the entry in its section: its `sort` text when it has one, else its
    /// name, in lower case; then its name, to tell apart two entries sorted alike.
    pub(super) fn sort_key(&self) -> (String, String) {
        let (sort, name) = match self {
            Listed::Notation(notation) => (&notation.sort, &notation.name),
            Listed::Acronym(acronym) => (&acronym.sort, &acronym.name),
        };
        (if sort.is_empty() { name } else { sort }.to_lowercase(), name.clone())
    }
}

/// A section of a list: a group (none for the entries without one), its entries sorted,
/// its subsections.
pub(super) struct Section<'a> {
    /// The group; `None` for the section of the entries that have none.
    pub(super) group: Option<&'a Group>,
    /// The entries of the group itself, sorted.
    pub(super) entries: Vec<Listed<'a>>,
    /// The sections of its subgroups that have entries.
    pub(super) subsections: Vec<Section<'a>>,
}

impl Section<'_> {
    /// The key of the group, empty for the section without a group.
    pub(super) fn key(&self) -> &str {
        self.group.map_or("", |group| group.key.as_str())
    }
}

/// A section of a list of notations or acronyms (see [`NotationSet::list`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListSection {
    /// 0 for a group (and for the entries without a group), 1 for its subgroups…
    pub depth: usize,
    /// The group's title; `None` for the entries without a group.
    pub title: Option<Translated>,
    /// The notations of the section, sorted; empty in a list of acronyms.
    pub notations: Vec<Notation>,
    /// The acronyms of the section, sorted; empty in a list of notations.
    pub acronyms: Vec<Acronym>,
}

impl NotationSet {
    /// The entries (notations, acronyms, or both) as a tree of sections: those without a
    /// group first, then each group with its subsections; sections without entries are
    /// left out.
    pub(super) fn sections(&self, notations: bool, acronyms: bool) -> Vec<Section<'_>> {
        let mut out = vec![];
        // `extend` with an `Option` adds its value when there is one.
        out.extend(self.section(None, notations, acronyms));
        for root in self.groups.iter().filter(|group| !group.key.contains('.')) {
            out.extend(self.section(Some(root), notations, acronyms));
        }
        out
    }

    /// The section of one group (`None`: of the entries without a group); `None` when
    /// neither it nor its subsections have entries.
    ///
    /// The `'a` ties the section to the set it borrows from: the group given and the
    /// entries found live as long as the set does.
    fn section<'a>(&'a self, group: Option<&'a Group>, notations: bool, acronyms: bool) -> Option<Section<'a>> {
        let key = group.map_or("", |g| g.key.as_str());
        let mut entries: Vec<Listed<'a>> = vec![];
        if notations {
            entries.extend(self.notations.iter().filter(|n| n.group == key).map(Listed::Notation));
        }
        if acronyms {
            entries.extend(self.acronyms.iter().filter(|a| a.group == key).map(Listed::Acronym));
        }
        // The sort is "stable": entries with equal keys stay in the order of the file.
        entries.sort_by_key(Listed::sort_key);
        let mut subsections = vec![];
        if let Some(parent) = group {
            let prefix = format!("{}.", parent.key);
            // A direct child: the parent's key, a dot, and one more level.
            let is_child = |g: &&Group| g.key.strip_prefix(&prefix).is_some_and(|rest| !rest.contains('.'));
            for child in self.groups.iter().filter(is_child) {
                subsections.extend(self.section(Some(child), notations, acronyms));
            }
        }
        (!entries.is_empty() || !subsections.is_empty()).then_some(Section { group, entries, subsections })
    }

    /// The list of the notations (`notations` true) or of the acronyms (false), as its
    /// sections in reading order, for a writer that lays it out itself: the entries
    /// without a group first, then each group (depth 0) and its subgroups (depth 1 and
    /// further), each sorted.
    ///
    /// ```
    /// use decker_science::NotationSet;
    ///
    /// let set = NotationSet::from_toml(
    ///     "[groups.greek]\ntitle = 'Greek letters'\n\
    ///      [notations.viscosity]\ngroup = 'greek'\nsymbol = 'nu'\n\
    ///      [notations.density]\ngroup = 'greek'\nsymbol = 'rho'\n",
    /// )?;
    /// let list = set.list(true);
    /// assert_eq!(list.len(), 1);
    /// let names: Vec<&str> = list[0].notations.iter().map(|n| n.name.as_str()).collect();
    /// assert_eq!(names, ["density", "viscosity"]);
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    pub fn list(&self, notations: bool) -> Vec<ListSection> {
        let mut out = vec![];
        for section in self.sections(notations, !notations) {
            flatten(&section, 0, &mut out);
        }
        out
    }
}

/// Adds `section` to `out`, then its subsections one level deeper.
fn flatten(section: &Section<'_>, depth: usize, out: &mut Vec<ListSection>) {
    let (mut notations, mut acronyms) = (vec![], vec![]);
    for entry in &section.entries {
        match entry {
            // `(*notation).clone()` copies the notation itself: without the `*`, `clone`
            // would copy the reference.
            Listed::Notation(notation) => notations.push((*notation).clone()),
            Listed::Acronym(acronym) => acronyms.push((*acronym).clone()),
        }
    }
    out.push(ListSection { depth, title: section.group.map(|group| group.title.clone()), notations, acronyms });
    for sub in &section.subsections {
        flatten(sub, depth + 1, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_has_the_entries_without_a_group_then_each_group_and_its_subgroups() {
        let set = NotationSet::from_toml(
            "[groups.sym]\ntitle = 'Symbols'\n[groups.sym.greek]\ntitle = 'Greek'\n[groups.empty]\ntitle = 'Empty'\n\
             [notations.nu]\ngroup = 'sym.greek'\nsymbol = 'nu'\n\
             [notations.width]\ngroup = 'sym'\nsymbol = 'b'\n\
             [notations.Depth]\ngroup = 'sym'\nsymbol = 'h'\n\
             [notations.area]\ngroup = 'sym'\nsort = 'zz'\nsymbol = 'A'\n\
             [notations.norm]\nsymbol = 'n'\n\
             [acronyms.cfd]\ngroup = 'sym'\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n",
        )
        .unwrap();
        let shape = |notations: bool| -> Vec<(usize, Option<String>, Vec<String>)> {
            let sections = set.list(notations).into_iter();
            let title = |title: Option<Translated>| title.map(|t| t.0[0].1.typst.clone());
            sections
                .map(|section| {
                    let notations = section.notations.iter().map(|n| n.name.clone());
                    let names = notations.chain(section.acronyms.iter().map(|a| a.name.clone())).collect();
                    (section.depth, title(section.title), names)
                })
                .collect()
        };
        let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(
            shape(true),
            [
                (0, None, names(&["norm"])),
                // Sorted without regard to case, and by `sort` where there is one.
                (0, Some("Symbols".into()), names(&["Depth", "width", "area"])),
                (1, Some("Greek".into()), names(&["nu"])),
            ],
            "a group without entries is left out"
        );
        assert_eq!(shape(false), [(0, Some("Symbols".into()), names(&["cfd"]))]);
    }
}
