//! The order of the list of symbols and of the list of acronyms.

use std::borrow::Cow;

use decker_layout::ListOrder;
use decker_science::NotationSet;

use crate::document::Document;

impl Document {
    /// The notations with their entries in the order the layout asks for its lists: as the notations window lists
    /// them, in alphabetical order, or as the text first uses them.
    ///
    /// A `Cow` is either a reference to the set, when nothing moves, or a set of its own.
    pub fn in_list_order<'s>(&self, set: &'s NotationSet) -> Cow<'s, NotationSet> {
        match self.layout.symbols.order {
            ListOrder::Listed => Cow::Borrowed(set),
            ListOrder::Alphabetical => Cow::Owned(set.alphabetical(set.language_at(None, &self.meta.language))),
            ListOrder::FirstUse => Cow::Owned(set.ordered_as(&self.names_by_first_use(set))),
        }
    }

    /// The names of the notations and the acronyms that the text uses, each once, as it first uses them.
    pub fn names_by_first_use(&self, set: &NotationSet) -> Vec<String> {
        let known: std::collections::HashSet<&str> = {
            let notations = set.notations.iter().map(|one| one.name.as_str());
            notations.chain(set.acronyms.iter().map(|one| one.name.as_str())).collect()
        };
        let mut names: Vec<String> = Vec::new();
        for one in self.notation_uses(&|name| known.contains(name)) {
            if !names.contains(&one.name) {
                names.push(one.name);
            }
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn the_layout_says_the_order_of_the_symbols() {
        let set = NotationSet::from_toml(
            "[notations.speed]\nsymbol = 'u'\n[notations.area]\nsymbol = 'A'\n[notations.depth]\nsymbol = 'h'\n",
        )
        .unwrap();
        let mut document = crate::format::read("With $depth$ and\n\n$$ speed area $$\n", &BTreeSet::new()).unwrap();
        let mut names = |order| {
            document.layout.symbols.order = order;
            document.in_list_order(&set).notations.iter().map(|one| one.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(ListOrder::Listed), ["speed", "area", "depth"]);
        assert_eq!(names(ListOrder::Alphabetical), ["area", "depth", "speed"]);
        assert_eq!(names(ListOrder::FirstUse), ["depth", "speed", "area"]);
    }
}
