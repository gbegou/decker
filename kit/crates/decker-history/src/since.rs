//! The versions from an earlier one to the present, with which was made from which: who made each change.

use std::collections::HashMap;

use git2::Oid;

use crate::versions::{version_of, HistoryError, Version, VersionId, Versions};

/// The most versions that are looked at. Beyond, the changes of the oldest are taken for those of the next.
const MOST: usize = 300;

/// A version on the way from an earlier one to the present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The version.
    pub version: Version,
    /// Those it was made from, by their rank in the list: two when changes were received. Empty for one that is older
    /// than the versions asked for.
    pub parents: Vec<usize>,
}

impl Versions {
    /// The versions since an earlier one, each after those it was made from. The earlier one comes first, with no
    /// parents; so do the versions before it that a co-author started from.
    ///
    /// ```
    /// use decker_history::{Signer, Versions};
    ///
    /// let place = tempfile::tempdir()?;
    /// let signer = Signer { name: "Ana".into(), email: String::new() };
    /// let versions = Versions::start(place.path())?;
    /// for words in ["One.", "One, two.", "One, two, three."] {
    ///     std::fs::write(place.path().join("document.md"), words)?;
    ///     versions.save(words, &signer)?;
    /// }
    /// let first = versions.list()?.pop().unwrap();
    /// let since = versions.since(&first.id)?;
    /// assert_eq!(since.iter().map(|step| step.parents.clone()).collect::<Vec<_>>(), [vec![], vec![0], vec![1]]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`HistoryError::NoVersion`] when there is no such version; [`HistoryError::Git`] when the history cannot be
    /// read.
    pub fn since(&self, earlier: &VersionId) -> Result<Vec<Step>, HistoryError> {
        let start = self.commit(earlier)?.id();
        let mut walk = self.repository.revwalk()?;
        walk.push(self.latest()?)?;
        walk.hide(start)?;
        walk.set_sorting(git2::Sort::TOPOLOGICAL)?;
        let mut newer: Vec<Oid> = walk.take(MOST).collect::<Result<_, _>>()?;
        newer.reverse();

        let mut ranks: HashMap<Oid, usize> = HashMap::new();
        let mut steps = Vec::new();
        self.add(start, Vec::new(), &mut steps, &mut ranks)?;
        for id in newer {
            let mut parents = Vec::new();
            for parent in self.repository.find_commit(id)?.parent_ids() {
                let rank = match ranks.get(&parent) {
                    Some(rank) => *rank,
                    None => self.add(parent, Vec::new(), &mut steps, &mut ranks)?,
                };
                parents.push(rank);
            }
            self.add(id, parents, &mut steps, &mut ranks)?;
        }
        Ok(steps)
    }

    /// Adds a version to the list, and gives its rank.
    fn add(
        &self,
        id: Oid,
        parents: Vec<usize>,
        steps: &mut Vec<Step>,
        ranks: &mut HashMap<Oid, usize>,
    ) -> Result<usize, HistoryError> {
        steps.push(Step { version: version_of(&self.repository.find_commit(id)?), parents });
        ranks.insert(id, steps.len() - 1);
        Ok(steps.len() - 1)
    }
}
