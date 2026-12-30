//! Files made badly, or made to harm: every importer must end, soon, with a document or an
//! error. Never a panic, never a hang, never a file written outside the folder it was given.
//!
//! A person opens files from anywhere (a co-author, a journal, a web page), and an assistant
//! connected through `decker mcp` may be led to open one. A crash of an importer would take
//! the open documents of the same program with it.
//!
//! A stack overflow cannot be caught: it ends the whole test program with "has overflowed its
//! stack", which is a failure too. Each case runs on a thread of its own, with the stack a
//! thread has by default (2 MB), as in the apps.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

use decker_convert::{from_docx, from_latex, from_pandoc, from_pptx, from_typst, html};
use decker_doc::{Asked, Printed};
use decker_slides::SlidesPdf;

/// The readers as `cargo fuzz` calls them, with what damages their files.
#[path = "../../../fuzz/src/lib.rs"]
mod fuzz;

use fuzz::{mangled, parts, scrambled_xml, Dice};

/// How long a small hostile file may take. Generous: what is caught is what never ends, or
/// takes minutes, not what is a little slow on a busy machine.
const PATIENCE: Duration = Duration::from_secs(60);

/// Runs some work on a thread of its own. It must end in time and without a panic.
fn ends<T: Send + 'static>(what: &str, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (done, came) = channel();
    let thread = std::thread::Builder::new().name(what.to_string()).spawn(move || {
        let _ = done.send(work());
    });
    thread.expect("a thread");
    match came.recv_timeout(PATIENCE) {
        Ok(result) => result,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("{what}: still not done after {PATIENCE:?}"),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => panic!("{what}: it panicked"),
    }
}

/// The samples of the typesetter: a document and a presentation with every kind of thing.
fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples")
}

/// The sample document as a Word file, written by our own exporter.
fn word_file() -> Vec<u8> {
    let text = std::fs::read_to_string(samples().join("everything.md")).expect("the sample is there");
    let document = decker_doc::format::read(&text, &Default::default()).expect("a document");
    decker_convert::docx::write(&Printed::of(&document), &samples()).expect("written").bytes
}

/// The sample presentation as a PowerPoint file, written by our own exporter.
fn powerpoint_file() -> Vec<u8> {
    let folder = samples().join("talk");
    let text = std::fs::read_to_string(folder.join("presentation.toml")).expect("the sample is there");
    let presentation = decker_slides::format::read(&text, &Default::default()).expect("a presentation");
    decker_convert::pptx::write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        &folder,
    )
    .expect("written")
    .bytes
}

/// An Office file made of these parts.
fn office(parts: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in parts {
        zip.start_file(name.as_str(), options).expect("started");
        zip.write_all(content).expect("written");
    }
    zip.finish().expect("finished").into_inner()
}

/// A Word file whose body is this XML.
fn word_with_body(body: &str) -> Vec<u8> {
    let text = format!(
        "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><w:body>{body}</w:body></w:document>"
    );
    office(&[("word/document.xml".to_string(), text.into_bytes())])
}

/// A reader of a text, and its name.
type Named<Reader> = (&'static str, Reader);

/// A reader of an Office file: whether it could be read.
type OfficeReader = fn(&[u8]) -> bool;

/// Every reader of a text, on one text, whatever language it is written in. When one is slow
/// it is named, for whoever looks for what makes this test slow.
fn read_as_everything(source: &str) {
    let readers: [Named<fn(&str)>; 7] = [
        ("LaTeX", |source| drop(from_latex::read(source, "x.tex"))),
        ("macros", |source| drop(from_latex::read_macros(source))),
        ("pandoc", |source| drop(from_pandoc::read(source, "x.md"))),
        ("Typst", |source| drop(from_typst::read(source, "x.typ"))),
        ("HTML", |source| drop(html::read_blocks(source))),
        ("document", |source| drop(decker_doc::format::read(source, &Default::default()))),
        ("slides", |source| drop(decker_slides::format::read(source, &Default::default()))),
    ];
    for (name, read) in readers {
        let start = std::time::Instant::now();
        read(source);
        if start.elapsed() > Duration::from_secs(1) {
            eprintln!("{name} took {:?}", start.elapsed());
        }
    }
}

#[test]
fn formulas_lists_and_braces_nested_without_end_are_read() {
    // Each reader used to fill its stack before this.
    let deep = 2_500;
    let pairs = [
        ("braces", "{", "}"),
        ("brackets", "[", "]"),
        ("parentheses", "$(", ")$"),
        ("fractions", "\\frac{", "}"),
        ("formula in a formula", "$\\text{", "}$"),
        ("bold", "\\textbf{", "}"),
        ("environments", "\\begin{itemize}\\item ", "\\end{itemize}"),
        ("quotes", "> ", ""),
        ("notes", "^[", "]"),
        ("footnotes", "\\footnote{", "}"),
        ("typst content", "#[", "]"),
        ("typst calls", "#text(", ")"),
        ("typst groups", "$(((", ")))$"),
        ("divisions", "::: {.a}\n", ":::\n"),
        ("pictures", "![", "](a.png)"),
        ("emphasis", "*a **b ", "** *"),
        ("html", "<div>", "</div>"),
        ("html lists", "<ul><li>", "</li></ul>"),
        ("html styles", "<b><i>", "</i></b>"),
        ("html tables", "<table><tr><td>", "</td></tr></table>"),
    ];
    for (what, open, close) in pairs {
        for wrap in ["", "$"] {
            let source = format!("{wrap}{}x{}{wrap}\n", open.repeat(deep), close.repeat(deep));
            eprintln!("nested {what} {wrap}");
            ends(what, move || read_as_everything(&source));
        }
    }
}

#[test]
fn brackets_opened_by_thousands_take_a_time_that_grows_with_their_number() {
    // Gone through once for each bracket, these would take minutes.
    let many = 100_000;
    let texts = ["[", "[x](", "^[", "[a] [", "@a [", "![", "[x]{", "*a ", "~a ", "^a ", "**a *", "$a ", "`a ", "a\\["]
        .map(|one| format!("{}\n", one.repeat(many)));
    for text in texts {
        let what = text[..10].to_string();
        let start = std::time::Instant::now();
        ends(&what, move || drop(decker_text::markdown::read(&text, &Default::default())));
        println!("{what}: {:?}", start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(20), "{what}: {:?}", start.elapsed());
    }
}

#[test]
fn a_text_cut_or_scrambled_anywhere_is_read_without_a_crash() {
    let text = std::fs::read_to_string(samples().join("everything.md")).expect("the sample is there");
    let document = decker_doc::format::read(&text, &Default::default()).expect("a document");
    let latex = decker_convert::latex::write(&Printed::of(&document)).tex;
    let pandoc = decker_convert::pandoc::write(&Printed::of(&document)).markdown;
    let page = html::write_blocks(&document.blocks().iter().map(|block| block.kind.clone()).collect::<Vec<_>>());
    let talk = std::fs::read_to_string(samples().join("talk/presentation.toml")).expect("the sample is there");
    let typst = "#set page(width: 10cm)\n= Tides <a>\nThe *sea* $x^2 + sum_(i=0)^n a_i$ @a #figure(image(\"a.png\"), \
                 caption: [A _tank_])\n#table(columns: 2, [a], [b])\n- one\n  + two\n```c\nint a;\n```\n#let f(x) = x + 1\n";
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for (what, source) in
        [("LaTeX", latex), ("pandoc", pandoc), ("HTML", page), ("talk", talk), ("Typst", typst.into())]
    {
        assert!(source.len() > 100, "{what}: {source}");
        // A piece of the source each time, so that many are tried in a short time.
        for round in 0..60 {
            let from = dice.under(source.len().saturating_sub(1_500));
            let piece = &source.as_bytes()[from..(from + 1_500).min(source.len())];
            let source = String::from_utf8_lossy(&mangled(piece, &mut dice)).into_owned();
            let shown = source.clone();
            let ended = std::panic::catch_unwind(|| ends(what, move || read_as_everything(&source)));
            assert!(ended.is_ok(), "{what}, round {round}, on:\n{shown}");
        }
    }
}

#[test]
fn an_office_file_cut_or_scrambled_anywhere_is_read_or_refused_without_a_crash() {
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    let readers: [Named<OfficeReader>; 2] =
        [("Word", |bytes| from_docx::read(bytes).is_ok()), ("PowerPoint", |bytes| from_pptx::read(bytes).is_ok())];
    for ((what, read), file) in readers.into_iter().zip([word_file(), powerpoint_file()]) {
        assert!(read(&file), "{what}: the whole file is read");
        for at in 0..20 {
            let cut = file[..file.len() * at / 20].to_vec();
            assert!(!ends(what, move || read(&cut)), "{what}: a file cut at {at}/20 is refused");
        }
        let whole = parts(&file);
        let xml: Vec<usize> = (0..whole.len()).filter(|rank| whole[*rank].0.ends_with(".xml")).collect();
        for _ in 0..150 {
            // One part scrambled in a sound archive: what the archive's sums cannot see.
            let mut parts = whole.clone();
            let rank = xml[dice.under(xml.len())];
            parts[rank].1 = scrambled_xml(&parts[rank].1, &mut dice);
            let bytes = office(&parts);
            ends(what, move || read(&bytes));
        }
        for gone in 0..whole.len() {
            let mut parts = whole.clone();
            parts.remove(gone);
            let bytes = office(&parts);
            ends(what, move || read(&bytes));
        }
    }
}

#[test]
fn a_word_file_nested_without_end_is_read() {
    let deep = 3_000;
    let pairs = [
        ("tables", "<w:tbl><w:tr><w:tc>", "</w:tc></w:tr></w:tbl>"),
        ("content controls", "<w:sdt><w:sdtContent>", "</w:sdtContent></w:sdt>"),
        ("insertions", "<w:ins>", "</w:ins>"),
        ("fractions", "<w:p><m:oMath>", "</m:oMath></w:p>"),
    ];
    for (what, open, close) in pairs {
        let body = format!("{}<w:p><w:r><w:t>x</w:t></w:r></w:p>{}", open.repeat(deep), close.repeat(deep));
        let file = word_with_body(&body);
        ends(what, move || drop(from_docx::read(&file)));
    }
    let math = format!(
        "<w:p><m:oMath>{}<m:r><m:t>x</m:t></m:r>{}</m:oMath></w:p>",
        "<m:rad><m:e>".repeat(deep),
        "</m:e></m:rad>".repeat(deep)
    );
    let file = word_with_body(&math);
    ends("roots", move || drop(from_docx::read(&file)));
}

#[test]
fn a_small_archive_that_unpacks_into_a_huge_one_is_refused() {
    // Two gigabytes of spaces, in two megabytes.
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let spaces = vec![b' '; 1 << 20];
    for name in ["word/document.xml", "word/styles.xml"] {
        zip.start_file(name, options).expect("started");
        for _ in 0..600 {
            zip.write_all(&spaces).expect("written");
        }
    }
    let bomb = zip.finish().expect("finished").into_inner();
    let refused = from_docx::read(&bomb).expect_err("refused").to_string();
    assert!(refused.contains("too large once unpacked"), "{refused}");
}

/// A PowerPoint file whose first slide holds this XML among its shapes.
fn slide_with(shapes: &str) -> Vec<u8> {
    let mut parts = parts(&powerpoint_file());
    let slide = parts.iter_mut().find(|(name, _)| name == "ppt/slides/slide1.xml").expect("a slide");
    let text = String::from_utf8(slide.1.clone()).expect("text");
    slide.1 = text.replacen("</p:spTree>", &format!("{shapes}</p:spTree>"), 1).into_bytes();
    office(&parts)
}

#[test]
fn an_office_file_as_deep_as_is_taken_fills_no_stack_and_a_deeper_one_is_refused() {
    let word = [
        ("<w:tbl><w:tr><w:tc>", "</w:tc></w:tr></w:tbl>"),
        ("<w:sdt><w:sdtContent>", "</w:sdtContent></w:sdt>"),
        ("<w:p><w:r><w:t>x</w:t></w:r><w:ins>", "</w:ins></w:p>"),
        ("<m:oMath><m:rad><m:e>", "</m:e></m:rad></m:oMath>"),
        ("<w:p><w:r><w:pict><v:group xmlns:v=\"urn:schemas-microsoft-com:vml\">", "</v:group></w:pict></w:r></w:p>"),
    ];
    let slides =
        [("<p:grpSp><p:nvGrpSpPr/><p:grpSpPr/>", "</p:grpSp>"), ("<p:sp><p:txBody><a:p>", "</a:p></p:txBody></p:sp>")];
    /// A reader, what makes a file of it with some XML inside, and what goes in itself.
    type Nested<'a> = (OfficeReader, fn(&str) -> Vec<u8>, &'a [(&'a str, &'a str)]);
    let readers: [Nested; 2] = [
        (|bytes| from_docx::read(bytes).is_ok(), word_with_body, &word),
        (|bytes| from_pptx::read(bytes).is_ok(), slide_with, &slides),
    ];
    for (read, file, pairs) in readers {
        for (open, close) in pairs {
            // Ten levels are left to what is around.
            let levels = 990 / open.matches("><").count().clamp(1, 3);
            let made = |levels: usize| file(&format!("{}{}", open.repeat(levels), close.repeat(levels)));
            let (taken, refused) = (made(levels / 2), made(levels * 40));
            ends(open, move || read(&taken));
            assert!(!ends(open, move || read(&refused)), "{open}");
        }
    }
    let wide = word_with_body(&format!("<w:p {}/>", "a=''".repeat(300_000)));
    ends("attributes", move || drop(from_docx::read(&wide)));
}

#[test]
fn a_table_that_says_it_is_huge_is_not_made_so() {
    // One row of many columns, and many rows of one: filled, a table of thousands of millions of cells.
    let (wide, high) = (20_000, 100_000);
    let word = format!(
        "<w:tbl><w:tr><w:tc><w:tcPr><w:gridSpan w:val=\"4294967296\"/></w:tcPr><w:p/></w:tc></w:tr><w:tr>{}</w:tr>{}</w:tbl>",
        "<w:tc><w:p/></w:tc>".repeat(wide),
        "<w:tr><w:tc><w:p/></w:tc></w:tr>".repeat(high / 10)
    );
    let word = word_with_body(&word);
    ends("Word", move || drop(from_docx::read(&word)));
    let page = format!("<table><tr>{}</tr>{}</table>", "<td>a".repeat(wide), "<tr><td>b".repeat(high));
    ends("HTML", move || drop(html::read_blocks(&page)));
    let latex = format!(
        "\\begin{{tabular}}{{l}}\\multicolumn{{99999999999}}{{c}}{{a}}\\\\ {}\\\\ {}\\end{{tabular}}",
        "a & ".repeat(wide),
        "b \\\\ ".repeat(high)
    );
    ends("LaTeX", move || drop(from_latex::read(&latex, "x.tex")));
    ends("Typst", || {
        drop(from_typst::read("#table(columns: 999999999999, [a], table.cell(colspan: 99999999)[b])", "x.typ"))
    });
    let markdown = format!(
        "|{}\n|{}\n{}\n\n: T {{spans=\"0,0,99999999999,99999999999\"}}\n",
        "a|".repeat(wide),
        "-|".repeat(wide),
        "|b|\n".repeat(high)
    );
    ends("Markdown", move || read_as_everything(&markdown));
    let slides =
        "[[slide]]\n[[slide.table]]\nrows = [[\"a\"]]\nmerges = [[0, 0, 18446744073709551, 9223372036854775807]]\n";
    ends("slides", || drop(decker_slides::format::read(slides, &Default::default())));
}

#[test]
fn macros_and_entities_that_grow_without_end_are_stopped() {
    let mut macros = String::from("\\newcommand{\\a}{x}\n");
    for (one, two) in ('a'..'y').zip('b'..='y') {
        macros.push_str(&format!("\\newcommand{{\\{two}}}{{\\{one}\\{one}\\{one}\\{one}}}\n"));
    }
    macros.push_str("\\begin{document}\\y and $\\y$\\end{document}");
    ends("macros that grow", move || read_as_everything(&macros));
    ends("a macro that calls itself", || {
        read_as_everything("\\def\\a{\\a b}\\begin{document}\\a $\\a$\\end{document}")
    });
    let mut entities = String::from("<!DOCTYPE a [<!ENTITY a0 \"xxxxxxxxxx\">");
    for rank in 1..12 {
        entities.push_str(&format!("<!ENTITY a{rank} \"{}\">", format!("&a{};", rank - 1).repeat(10)));
    }
    entities.push_str("]><w:document xmlns:w=\"x\">&a11;</w:document>");
    let file = office(&[("word/document.xml".to_string(), entities.into_bytes())]);
    ends("entities that grow", move || drop(from_docx::read(&file)));
}

/// A LaTeX paper in a folder of its own, with its files, imported into another.
fn imported(folder: &Path, main: &str) -> (Result<decker_convert::Imported, decker_convert::ConvertError>, String) {
    std::fs::create_dir_all(folder.join("paper")).expect("a folder");
    std::fs::write(folder.join("paper/main.tex"), main).expect("written");
    let to = folder.join("new");
    let result = from_latex::import(&folder.join("paper/main.tex"), &to);
    (result, std::fs::read_to_string(to.join("document.md")).unwrap_or_default())
}

#[test]
fn a_file_that_puts_itself_in_twice_ends() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().to_path_buf();
    let main = "\\begin{document}Hello \\input{main} \\input{main} there.\\end{document}";
    let (result, _) = ends("a file in itself", move || imported(&path, main));
    let said = result.expect("imported").diagnostics;
    assert!(said.iter().any(|one| one.message.contains("too large together")), "{said:?}");
}

#[test]
fn a_paper_does_not_bring_other_files_of_the_computer_into_the_document() {
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("id_rsa"), "SECRET KEY").expect("written");
    let whole = folder.path().join("id_rsa");
    let main = format!(
        "\\begin{{document}}Words.\\input{{../id_rsa}}\\input{{{}}}\\input{{/dev/zero}}\
         \\includegraphics{{../id_rsa}}\\bibliography{{../id_rsa}}\\end{{document}}",
        whole.display()
    );
    let (result, text) = imported(folder.path(), &main);
    result.expect("imported");
    assert!(text.contains("Words."), "{text}");
    let mut left = vec![folder.path().join("new")];
    while let Some(path) = left.pop() {
        if path.is_dir() {
            left.extend(std::fs::read_dir(&path).expect("listed").flatten().map(|entry| entry.path()));
        } else {
            let content = std::fs::read(&path).expect("read");
            assert!(!String::from_utf8_lossy(&content).contains("SECRET"), "{}", path.display());
        }
    }
}

#[test]
#[cfg(unix)]
fn links_and_whole_paths_lead_to_no_file_of_the_person() {
    use std::os::unix::fs::symlink;
    let place = tempfile::tempdir().expect("a folder");
    // Deep enough, for the private file not to be in a folder just above.
    let (home, deep) = (place.path(), place.path().join("a/b/c"));
    std::fs::create_dir_all(deep.join("paper")).expect("a folder");
    std::fs::write(home.join("private.pdf"), "SECRET").expect("written");
    std::fs::write(home.join("id_rsa"), "SECRET").expect("written");
    std::fs::write(deep.join("near.pdf"), "near").expect("written");
    for (name, to) in
        [("far.pdf", home.join("private.pdf")), ("key.pdf", home.join("id_rsa")), ("near.pdf", deep.join("near.pdf"))]
    {
        symlink(to, deep.join("paper").join(name)).expect("a link");
    }
    let whole = home.join("private.pdf").display().to_string();
    let names = ["far.pdf", "key.pdf", "near.pdf", whole.as_str(), "//server/share/a.pdf"];
    let figures =
        names.map(|name| format!("\\begin{{figure}}\\includegraphics{{{name}}}\\caption{{A.}}\\end{{figure}}"));
    let (result, text) = imported(&deep, &format!("\\begin{{document}}{}\\end{{document}}", figures.concat()));
    let said: String = result.expect("imported").diagnostics.iter().map(|one| format!("{}\n", one.message)).collect();
    assert!(said.contains("by its whole path"), "{said}");
    assert!(deep.join("new/near.pdf").is_file(), "{text}");
    assert!(!deep.join("new/far.pdf").exists() && !deep.join("new/key.pdf").exists(), "{said}");

    // And a document that has such a link sends its file to nobody.
    let own = deep.join("own");
    std::fs::create_dir_all(own.join("latex")).expect("a folder");
    for link in ["far.png", "refs.bib", "latex/journal.cls"] {
        symlink(home.join("id_rsa"), own.join(link)).expect("a link");
    }
    let text = "---\nbibliography: refs.bib\n---\n\n![A.](far.png){#fig:a}\n\nAs @fig:a.\n";
    let document = decker_doc::format::read(text, &Default::default()).expect("a document");
    let out = deep.join("out");
    decker_convert::latex::export(&Printed::of(&document), &own, &out).expect("exported");
    decker_convert::pandoc::export(&Printed::of(&document), &own, &deep.join("pandoc")).expect("exported");
    let word = decker_convert::docx::write(&Printed::of(&document), &own).expect("written").bytes;
    let mut files: Vec<(String, Vec<u8>)> = parts(&word);
    let mut left = vec![out, deep.join("pandoc")];
    while let Some(path) = left.pop() {
        if path.is_dir() {
            left.extend(std::fs::read_dir(&path).expect("listed").flatten().map(|entry| entry.path()));
        } else {
            files.push((path.display().to_string(), std::fs::read(&path).expect("read")));
        }
    }
    for (name, content) in files {
        assert!(!content.windows(6).any(|piece| piece == b"SECRET"), "{name}");
    }
}

#[test]
fn a_figure_from_the_folder_above_comes_with_the_paper() {
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::create_dir_all(folder.path().join("figs")).expect("a folder");
    std::fs::create_dir_all(folder.path().join("other")).expect("a folder");
    std::fs::write(folder.path().join("figs/tank.png"), "one").expect("written");
    std::fs::write(folder.path().join("other/tank.png"), "two").expect("written");
    let main = "\\begin{document}\\begin{figure}\\includegraphics{../figs/tank}\\caption{A}\\end{figure}\
                \\begin{figure}\\includegraphics{../other/tank.png}\\caption{B}\\end{figure}\\end{document}";
    let (result, text) = imported(folder.path(), main);
    result.expect("imported");
    assert!(text.contains("](pictures/tank.png)") && text.contains("](pictures/tank-2.png)"), "{text}");
    let read = |name: &str| std::fs::read_to_string(folder.path().join("new/pictures").join(name)).expect("copied");
    assert_eq!((read("tank.png").as_str(), read("tank-2.png").as_str()), ("one", "two"));
}

#[test]
fn every_file_kept_from_the_fuzzing_is_read_or_refused() {
    let seeds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds");
    for (name, read) in fuzz::READERS {
        let files = std::fs::read_dir(seeds.join(name)).unwrap_or_else(|_| panic!("{name} has a folder of seeds"));
        let mut count = 0;
        for file in files.flatten() {
            let what = format!("{name}/{}", file.file_name().to_string_lossy());
            let bytes = std::fs::read(file.path()).expect("read");
            let start = std::time::Instant::now();
            ends(&what, move || read(&bytes));
            assert!(start.elapsed() < Duration::from_secs(30), "{what} took {:?}", start.elapsed());
            count += 1;
        }
        assert!(count > 0, "{name} has no seed");
    }
}
