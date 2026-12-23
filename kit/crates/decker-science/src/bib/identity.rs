//! When two entries are the same work.
//!
//! The DOI tells; without one the title does, in letters and digits only (two records of a
//! paper differ in capitals, braces and punctuation), as long as the years agree or one is not
//! said. [`Known`] holds these marks for a whole file, so that an import of a thousand entries
//! into a library of ten thousand looks each one up once.

use std::collections::HashMap;

use super::source::BibSource;
use super::{fold, plain, BibEntry, DuplicateReason};

/// A DOI in its plain form: lower case, without `https://doi.org/`.
pub(super) fn normal_doi(doi: &str) -> String {
    let doi = doi.trim().to_lowercase();
    let doi = doi.trim_start_matches("https://").trim_start_matches("http://");
    doi.trim_start_matches("dx.doi.org/").trim_start_matches("doi.org/").trim_start_matches("doi:").trim().to_string()
}

/// A title as letters and digits only, in lower case and without accents: two titles that differ
/// in capitals, spaces, braces or punctuation are the same.
fn normal_title(title: &str) -> String {
    fold(&plain(title)).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The marks of the entries of a file, by which another record of the same work is found.
#[derive(Debug, Default)]
pub struct Known {
    /// The key of the first entry with a DOI.
    dois: HashMap<String, String>,
    /// The keys of the entries with a title, with their year and their DOI.
    titles: HashMap<String, Vec<(String, String, String)>>,
}

impl Known {
    /// The marks of the entries of a file.
    #[must_use]
    pub fn of(source: &BibSource) -> Known {
        let mut known = Known::default();
        for entry in source.entries() {
            known.add(entry);
        }
        known
    }

    /// Adds the marks of an entry.
    pub fn add(&mut self, entry: &BibEntry) {
        let doi = entry.get("doi").map(normal_doi).unwrap_or_default();
        let title = entry.get("title").map(normal_title).unwrap_or_default();
        if !doi.is_empty() {
            self.dois.entry(doi.clone()).or_insert_with(|| entry.key.clone());
        }
        if !title.is_empty() {
            self.titles.entry(title).or_default().push((entry.key.clone(), entry.year(), doi));
        }
    }

    /// The entry that is the same work as this one, other than itself, and how it was found.
    #[must_use]
    pub fn same_as(&self, entry: &BibEntry, itself: Option<&str>) -> Option<(String, DuplicateReason)> {
        let doi = entry.get("doi").map(normal_doi).unwrap_or_default();
        if let Some(key) = self.dois.get(&doi).filter(|key| !doi.is_empty() && Some(key.as_str()) != itself) {
            return Some((key.clone(), DuplicateReason::Doi));
        }
        let title = entry.get("title").map(normal_title).unwrap_or_default();
        let year = entry.year();
        let agree = |a: &str, b: &str| a.is_empty() || b.is_empty() || a == b;
        // Two DOIs that differ are two works, whatever the title ("Introduction").
        let same = |(key, other_year, other_doi): &&(String, String, String)| {
            Some(key.as_str()) != itself && agree(&year, other_year) && agree(&doi, other_doi)
        };
        let (key, ..) = self.titles.get(&title)?.iter().find(same)?;
        let reason = if *key == entry.key { DuplicateReason::Key } else { DuplicateReason::Title };
        Some((key.clone(), reason))
    }
}

/// The groups of entries of a file that are records of the same work, or that share one key:
/// each group has two or more keys, in file order.
#[must_use]
pub fn duplicates(source: &BibSource) -> Vec<Vec<String>> {
    let mut known = Known::default();
    let mut group_of: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<Vec<String>> = Vec::new();
    for entry in source.entries() {
        if let Some((first, _)) = known.same_as(entry, None) {
            let group = *group_of.entry(first.clone()).or_insert_with(|| {
                groups.push(vec![first]);
                groups.len() - 1
            });
            group_of.insert(entry.key.clone(), group);
            groups[group].push(entry.key.clone());
        }
        known.add(entry);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_of_one_work_are_grouped_and_others_are_not() {
        let source = BibSource::parse(
            "@misc{a, title = {Tides {\\'e}t cetera}, year = 2001}\n@misc{b, title = {tides et Cetera!}}\n\
             @misc{c, title = {Introduction}, doi = {10.1000/1}}\n@misc{d, title = {Introduction}, doi = {10.1000/2}}\n\
             @misc{e, title = {Other words}, doi = {https://doi.org/10.1000/1}}\n\
             @misc{f, title = {Annual report}, year = 2001}\n@misc{g, title = {Annual report}, year = 2002}\n",
        );
        let found = duplicates(&source);
        assert_eq!(found, [vec!["a".to_string(), "b".to_string()], vec!["c".to_string(), "e".to_string()]]);
    }

    #[test]
    fn an_entry_is_not_its_own_duplicate() {
        let source = BibSource::parse("@misc{a, title = {T}, doi = {10.1000/1}}");
        let entry = source.entry("a").expect("there");
        assert_eq!(Known::of(&source).same_as(entry, Some("a")), None);
        assert_eq!(Known::of(&source).same_as(entry, None), Some(("a".to_string(), DuplicateReason::Doi)));
    }
}
