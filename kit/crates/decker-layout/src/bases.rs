//! The base layouts: the named layouts a document starts from.
//!
//! The first, "A4 article", is the defaults of `model.rs`. Each of the others is a file
//! under `layouts/` that says what it changes. To add one, add its file and one line to
//! [`FILES`].
//!
//! A base that is published is not changed any more: documents store what differs from
//! it. To improve one, add a file with the same name and the next `base_version`, and
//! keep the old one.

use std::sync::OnceLock;

use crate::model::Layout;

/// The files of the bases, in the order they are offered.
const FILES: [&str; 23] = [
    include_str!("../layouts/us-letter-article.toml"),
    include_str!("../layouts/two-column-article.toml"),
    include_str!("../layouts/technical-report.toml"),
    include_str!("../layouts/thesis.toml"),
    include_str!("../layouts/thesis-2.toml"),
    include_str!("../layouts/book.toml"),
    include_str!("../layouts/letter.toml"),
    include_str!("../layouts/jfm.toml"),
    include_str!("../layouts/elsevier-article.toml"),
    include_str!("../layouts/elsevier-1p.toml"),
    include_str!("../layouts/elsevier-3p.toml"),
    include_str!("../layouts/elsevier-5p.toml"),
    include_str!("../layouts/ieee-journal.toml"),
    include_str!("../layouts/aps-revtex.toml"),
    include_str!("../layouts/springer-lncs.toml"),
    include_str!("../layouts/springer-journal.toml"),
    include_str!("../layouts/mnras.toml"),
    include_str!("../layouts/aa.toml"),
    include_str!("../layouts/acm.toml"),
    include_str!("../layouts/acm-small.toml"),
    include_str!("../layouts/ams-article.toml"),
    include_str!("../layouts/aas-journal.toml"),
    include_str!("../layouts/aas-preprint.toml"),
];

/// The base layouts, the default one first. They are read once.
pub fn bases() -> &'static [Layout] {
    static BASES: OnceLock<Vec<Layout>> = OnceLock::new();
    BASES.get_or_init(|| {
        let mut bases = vec![Layout::default()];
        // A file that cannot be read is left out; a test makes sure none is.
        bases.extend(FILES.iter().filter_map(|file| toml::from_str::<Layout>(file).ok()));
        bases
    })
}

/// The base with a name and a version.
pub fn base(name: &str, version: u32) -> Option<&'static Layout> {
    bases().iter().find(|base| base.base == name && base.base_version == version)
}

/// The newest version of the base with a name: what a new document starts from.
///
/// ```
/// let jfm = decker_layout::newest_base("JFM").expect("decker has this base");
/// assert_eq!(jfm.output.latex_class.name, "jfm");
/// ```
pub fn newest_base(name: &str) -> Option<&'static Layout> {
    bases().iter().filter(|base| base.base == name).max_by_key(|base| base.base_version)
}

/// The bases to choose from: each name once, in its newest version.
pub fn offered() -> impl Iterator<Item = &'static Layout> {
    let is_newest = |base: &&Layout| newest_base(&base.base).is_some_and(|newest| std::ptr::eq(newest, *base));
    bases().iter().filter(is_newest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DEFAULT_BASE;

    #[test]
    fn every_file_is_a_base_and_the_first_is_the_default() {
        for file in FILES {
            let layout: Layout = toml::from_str(file).unwrap_or_else(|error| panic!("{error}\nin:\n{file}"));
            assert_ne!(layout.base, DEFAULT_BASE, "a file names its base:\n{file}");
        }
        let names: Vec<&str> = offered().map(|base| base.base.as_str()).collect();
        assert_eq!(
            names,
            [
                "A4 article",
                "US Letter article",
                "Two-column article",
                "Technical report",
                "Thesis",
                "Book",
                "Letter",
                "JFM",
                "Elsevier article",
                "Elsevier 1p",
                "Elsevier 3p",
                "Elsevier 5p",
                "IEEE journal",
                "APS (REVTeX)",
                "Springer LNCS",
                "Springer journal",
                "MNRAS",
                "A&A",
                "ACM",
                "ACM small",
                "AMS article",
                "AAS journal",
                "AAS preprint"
            ]
        );
        assert_eq!(bases()[0], Layout::default());
    }

    #[test]
    fn a_base_keeps_its_old_version_for_the_documents_that_have_it() {
        assert!(base("Thesis", 1).is_some());
        let thesis: Vec<u32> = offered().filter(|base| base.base == "Thesis").map(|base| base.base_version).collect();
        assert_eq!(thesis, [2]);
    }

    #[test]
    fn a_new_paper_cites_as_the_journal_does_like_one_imported_from_its_class() {
        for base in bases().iter().filter(|base| !base.output.latex_class.name.is_empty()) {
            let journal = base.output.latex_class.journal();
            assert_eq!(base.citations.style, journal.bibliography.style, "{}", base.base);
        }
    }

    #[test]
    fn a_base_is_found_by_its_name_and_version() {
        assert!(base("JFM", 1).is_some() && base("JFM", 2).is_none() && base("Nature", 1).is_none());
        let classes: Vec<&str> =
            bases().iter().map(|base| base.output.latex_class.name.as_str()).filter(|name| !name.is_empty()).collect();
        assert_eq!(
            classes,
            [
                "jfm",
                "elsarticle",
                "elsarticle",
                "elsarticle",
                "elsarticle",
                "IEEEtran",
                "revtex4-2",
                "llncs",
                "svjour3",
                "mnras",
                "aa",
                "acmart",
                "acmart",
                "amsart",
                "aastex631",
                "aastex631"
            ]
        );
    }
}
