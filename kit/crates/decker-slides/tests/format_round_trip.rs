//! Random presentations written to `presentation.toml` and read back: the file must give
//! the same presentation, and writing it again the same bytes.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

mod common;

use std::collections::BTreeSet;

use decker_slides::format::{read, write};
use proptest::prelude::*;

proptest! {
    #[test]
    fn a_presentation_written_and_read_is_the_same(presentation in common::presentation()) {
        let written = write(&presentation).unwrap();
        let back = read(&written, &BTreeSet::new()).unwrap();
        // Ids are given again on reading, in the order of the file, which is the order
        // the generated presentations have.
        prop_assert_eq!(&back, &presentation, "read back from:\n{}", written);
        prop_assert_eq!(write(&back).unwrap(), written);
    }
}
