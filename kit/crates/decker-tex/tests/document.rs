//! Tests of the split of a document into preamble and body, and of `\input`.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_tex::{inline_inputs, read_document, text_of, ProblemKind};

#[test]
fn the_class_and_its_options_are_read() {
    let document = read_document("\\documentclass[twocolumn, 10pt]{aa}\n\\begin{document}\\end{document}");
    let class = document.class.unwrap();
    assert_eq!(class.name, "aa");
    assert_eq!(class.options, ["twocolumn", "10pt"]);
}

#[test]
fn each_package_is_listed_with_its_options() {
    let source = "\\documentclass{article}\n\\usepackage[utf8]{inputenc}\n\\usepackage{amsmath, graphicx}\n\
                  \\begin{document}\\end{document}";
    let document = read_document(source);
    let packages: Vec<_> =
        document.packages.iter().map(|package| (package.name.as_str(), package.options.clone())).collect();
    assert_eq!(packages, [("inputenc", vec!["utf8".to_string()]), ("amsmath", vec![]), ("graphicx", vec![])]);
    assert_eq!(document.packages[1].span.slice(source), "\\usepackage{amsmath, graphicx}");
}

#[test]
fn a_name_with_an_underscore_keeps_it() {
    let document =
        read_document("\\documentclass{my_class}\n\\usepackage{style_2019, b}\n\\begin{document}\\end{document}");
    assert_eq!(document.class.unwrap().name, "my_class");
    let names: Vec<&str> = document.packages.iter().map(|package| package.name.as_str()).collect();
    assert_eq!(names, ["style_2019", "b"]);
}

#[test]
fn the_rest_of_the_preamble_is_a_tree_without_class_packages_and_definitions() {
    let source = "\\documentclass{article}\n\\usepackage{x}\n\\newcommand{\\R}{\\mathbb{R}}\n\\title{On \\R}\n\
                  \\begin{document}\\maketitle\\end{document}";
    let document = read_document(source);
    let commands: Vec<_> = document.preamble.iter().filter_map(|node| node.as_command()).collect();
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].name, "title");
    assert!(document.macros.contains("R"));
    assert!(document.body[0].is_command("maketitle"));
}

#[test]
fn what_follows_end_document_is_not_read() {
    let document = read_document("\\begin{document}Text.\\end{document}\nNotes { unbalanced $");
    assert!(document.problems.is_empty(), "{:?}", document.problems);
    assert_eq!(text_of(&document.body), "Text.");
}

#[test]
fn a_fragment_without_document_is_all_body() {
    let document = read_document("\\section{A} Text.");
    assert!(document.class.is_none());
    assert!(document.preamble.is_empty());
    assert!(document.body[0].is_command("section"));
}

#[test]
fn a_document_without_end_document_reports_it() {
    let document = read_document("\\documentclass{article}\\begin{document}Text.");
    assert_eq!(document.problems[0].kind, ProblemKind::UnclosedEnvironment);
    assert_eq!(text_of(&document.body), "Text.");
}

/// A reader of files from a small fixed list, as a closure.
fn files(name: &str) -> Option<String> {
    match name {
        "intro.tex" => Some("We study \\input{sub_dir/stars}.".into()),
        "sub_dir/stars.tex" => Some("stars % a comment on the last line".into()),
        "loop.tex" => Some("\\input{loop}".into()),
        "table" => Some("a table".into()),
        _ => None,
    }
}

#[test]
fn inputs_are_inlined_recursively() {
    let inlined = inline_inputs("\\section{Intro}\\input{intro}", &files, 8);
    assert!(inlined.problems.is_empty(), "{:?}", inlined.problems);
    assert_eq!(inlined.text, "\\section{Intro}We study stars % a comment on the last line\n.");
    assert_eq!(text_of(&decker_tex::read(&inlined.text).nodes), "IntroWe study stars .");
}

#[test]
fn a_name_without_extension_is_tried_with_tex_then_as_it_is() {
    assert_eq!(inline_inputs("\\include{table}", &files, 2).text, "a table");
    assert_eq!(inline_inputs("\\input intro.tex", &files, 1).problems[0].kind, ProblemKind::InputDepthLimit);
}

#[test]
fn a_missing_file_is_reported_and_its_input_kept() {
    let inlined = inline_inputs("A \\input{nowhere} B", &files, 2);
    assert_eq!(inlined.text, "A \\input{nowhere} B");
    assert_eq!(inlined.problems[0].kind, ProblemKind::MissingFile);
    assert_eq!(inlined.problems[0].span.slice("A \\input{nowhere} B"), "\\input{nowhere}");
}

#[test]
fn a_file_that_inputs_itself_stops_at_the_depth_limit() {
    let inlined = inline_inputs("\\input{loop}", &files, 5);
    assert_eq!(inlined.text, "\\input{loop}");
    assert_eq!(inlined.problems.len(), 1);
    assert_eq!(inlined.problems[0].kind, ProblemKind::InputDepthLimit);
}

#[test]
fn an_input_in_a_comment_or_in_verbatim_is_left_alone() {
    let source = "% \\input{intro}\n\\verb|\\input{intro}|";
    assert_eq!(inline_inputs(source, &files, 2).text, source);
}
