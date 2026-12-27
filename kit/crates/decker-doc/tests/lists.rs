//! Lists are read as pandoc reads them, however a person indents them.
//!
//! The cases are in `kit/tests/outside/lists.txt`, which `lists.py` beside it also gives to pandoc.

use std::collections::BTreeSet;

use decker_doc::format::{read, write};
use decker_doc::{Block, BlockKind, Document};

/// Reads the text of a document without a header.
fn document(source: &str) -> Document {
    read(source, &BTreeSet::new()).expect("read")
}

/// The number, or the bullet, of each block that is an item.
fn signs(blocks: &[Block]) -> Vec<String> {
    let mut last: Vec<u32> = Vec::new();
    let mut signs = Vec::new();
    for block in blocks {
        let BlockKind::ListItem(item) = &block.kind else {
            // What is under an item does not end its list.
            if !block.attrs.continues {
                last.clear();
            }
            signs.push(String::new());
            continue;
        };
        last.resize(usize::from(item.level) + 1, 0);
        let number = last.last_mut().expect("a level");
        *number = if item.ordered { item.start.unwrap_or(*number + 1) } else { 0 };
        signs.push(if item.ordered { format!("{number}.") } else { "-".to_string() });
    }
    signs
}

/// A line for each block, as in `lists.txt`.
fn outline(document: &Document) -> String {
    let mut level = 0;
    let mut lines = Vec::new();
    for (block, sign) in document.blocks().iter().zip(signs(document.blocks())) {
        let words = match &block.kind {
            BlockKind::ListItem(item) => {
                level = item.level;
                item.text.to_plain()
            }
            BlockKind::Paragraph(paragraph) => paragraph.text.to_plain(),
            BlockKind::Heading(heading) => heading.text.to_plain(),
            BlockKind::Equation(equation) => equation.source.clone(),
            BlockKind::Code(code) => format!("code {}", code.source.replace('\n', "/")),
            BlockKind::Quote(_) => "quotation".to_string(),
            BlockKind::Table(_) => "table".to_string(),
            other => panic!("{other:?}"),
        };
        let before = match (&block.kind, block.attrs.continues) {
            (BlockKind::ListItem(_), _) => format!("{level} {sign} "),
            (_, true) => format!("{level} + "),
            (_, false) => String::new(),
        };
        lines.push(format!("{before}{words}").trim_end().to_string());
    }
    lines.join("\n")
}

#[test]
fn lists_are_what_pandoc_says_they_are() {
    let file = include_str!("../../../tests/outside/lists.txt").replace("\r\n", "\n");
    let mut count = 0;
    for case in file.split("\n=== ").skip(1) {
        let (name, rest) = case.split_once('\n').expect("a name");
        let (source, expected) = rest.split_once("\n---\n").expect("a line between");
        let document = document(source);
        assert_eq!(outline(&document), expected.trim_end(), "{name}");
        // Written in decker's own way, the list is the same.
        let written = write(&document).expect("written");
        assert_eq!(outline(&self::document(&written)), expected.trim_end(), "{name}, written as:\n{written}");
        count += 1;
    }
    assert!(count > 20, "only {count} cases");
}

#[test]
fn what_follows_a_nested_list_stays_in_the_list() {
    // For pandoc it is under the first item: the flat list of a document has no place for that.
    let document = document("1. a\n    - b\n\n    c\n2. d\n");
    assert_eq!(outline(&document), "0 1. a\n1 - b\n1 + c\n0 2. d");
}

#[test]
fn an_item_with_a_label_is_one_of_its_list() {
    let document = document("1. a\n\n   more\n\n::: {#step:cool}\n2. b\n:::\n\n3. c\n");
    assert_eq!(outline(&document), "0 1. a\n0 + more\n0 2. b\n0 3. c");
}

#[test]
fn items_nested_under_a_number_of_three_digits_stay_nested() {
    let source = "100. a\n    - b\n101. c\n";
    assert_eq!(outline(&document(source)), "0 100. a\n1 - b\n0 101. c");
    assert_eq!(write(&document(source)).expect("written"), source);
}
