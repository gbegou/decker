//! Converter between decker's native format and PPTX / SVG.
//!
//! ```text
//! deck-convert import talk.pptx -o talk.deck     # PPTX → native folder
//! deck-convert export talk.deck -o talk.pptx     # native folder → PPTX
//! deck-convert render talk.deck -o svg/          # one SVG per slide
//! deck-convert info talk.deck                    # slide titles and counts
//! deck-convert paper-latex report/ -o latex/     # a written document → LaTeX (--compile: and its PDF)
//! deck-convert paper-pdf report/ -o report.pdf  # a written document → PDF
//! deck-convert paper-docx report/ -o report.docx # a written document → Word
//! deck-convert paper-typst report/ -o typst/     # a written document → a Typst project
//! deck-convert paper-pandoc report/ -o md/       # a written document → Markdown for pandoc
//! deck-convert paper-import article.tex -o report/ # a LaTeX document → a written document
//! deck-convert paper-layout thesis.tex --into report/   # a LaTeX layout → a document
//! ```

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};

use deck_convert::pptx;
use deck_core::{native, svg, transfer, Element};

#[derive(Parser)]
#[command(version, about = "Convert decker decks and written documents: PowerPoint, PDF, Typst, LaTeX, SVG")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Import a .pptx into a deck folder.
    Import {
        pptx: PathBuf,
        /// Output deck folder (default: the pptx name with a .deck suffix).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Export a deck folder to .pptx.
    Export {
        deck: PathBuf,
        /// Output file (default: the deck name with a .pptx suffix).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Render each slide of a deck folder to an SVG file.
    Render {
        deck: PathBuf,
        /// Output directory (default: `<deck>/svg`).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Export a deck folder to PDF, with bookmarks for sections and slides
    /// (needs the `typst` feature).
    Pdf {
        deck: PathBuf,
        /// Output file (default: the deck name with a .pdf suffix).
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// One page per build step instead of one per slide.
        #[arg(long)]
        steps: bool,
        /// The handout instead: one A4 page per slide with its notes below.
        #[arg(long, conflicts_with = "steps")]
        notes: bool,
    },
    /// Write a deck as a Typst project: a folder with `main.typ` (one page
    /// per slide), its images, fonts, notations and bibliography.
    Typst {
        deck: PathBuf,
        /// Output folder (default: the deck name with a -typst suffix).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Check a notation file (`.toml`) and, with `-o`, write it for Typst
    /// (`.typ`: `#import "notations.typ": *`) or LaTeX (`.tex`:
    /// `\input{notations}`), by the extension.
    Notations {
        file: PathBuf,
        /// The file to write: `.typ` or `.tex`.
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// LaTeX: the lists go to glossaries-extra instead of nomencl and acro.
        #[arg(long)]
        glossaries: bool,
        /// LaTeX: the defining command (newcommand, renewcommand, providecommand…).
        #[arg(long, default_value = "newcommand")]
        definition: String,
        /// The language of descriptions and acronyms (default: the file's first).
        #[arg(long, default_value = "")]
        language: String,
        /// Only the entries with this tag (repeatable) and the untagged ones.
        #[arg(long)]
        tag: Vec<String>,
    },
    /// Import the commands, nomenclature entries and acronyms of a LaTeX
    /// file (a preamble, a package, a document) into a notation file.
    NotationsImport {
        tex: PathBuf,
        /// The notation file to write (default: `--into`, else notations.toml next to the LaTeX file).
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// An existing notation file to add to.
        #[arg(long)]
        into: Option<PathBuf>,
        /// A command of one argument to import as a style (repeatable): `--style vect`.
        #[arg(long)]
        style: Vec<String>,
        /// The group of the imported notations, and of the acronyms.
        #[arg(long, default_value = "")]
        group: String,
        /// The group the imported acronyms go to.
        #[arg(long, default_value = "")]
        acronym_group: String,
        /// The language of the LaTeX file's descriptions.
        #[arg(long, default_value = "")]
        language: String,
    },
    /// Pack a deck folder into a single `.deckz` file, to send it.
    Pack {
        deck: PathBuf,
        /// Output file (default: the deck name with a .deckz suffix).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Unpack a `.deckz` file into a deck folder.
    Unpack {
        archive: PathBuf,
        /// Output folder (default: the archive name with a .deck suffix).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Write a written document (a folder with `paper.md`) as a LaTeX
    /// project: `main.tex` with the class of its layout, its bibliography,
    /// notations and figures.
    PaperLatex {
        paper: PathBuf,
        /// Output folder (default: the document's name with a -latex suffix).
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Typeset the project with the LaTeX installed here (pdflatex, the
        /// bibliography, again until the references settle): `main.pdf`.
        #[arg(long)]
        compile: bool,
    },
    /// Write a written document (a folder with `paper.md`) as a Typst
    /// project: `main.typ` and the files it reads, to compile with Typst.
    PaperTypst {
        paper: PathBuf,
        /// Output folder (default: the document's name with a -typst suffix).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Write a written document (a folder with `paper.md`) as Markdown for
    /// pandoc: LaTeX formulas, `@key` citations, pandoc-crossref labels,
    /// the pictures and the bibliography beside it.
    PaperPandoc {
        paper: PathBuf,
        /// Output folder (default: the document's name with a -pandoc suffix).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Read a LaTeX document (its `.tex` file, with the files it inputs)
    /// a Word document (`.docx`), pandoc Markdown (`.md`) or a Typst
    /// document (`.typ`) into a written document: text,
    /// formulas (converted to Typst), figures, tables, title block,
    /// bibliography. The commands of a LaTeX document's formulas become
    /// notations, its class and preamble the layout; a Word document's
    /// page, font and language are the layout.
    PaperImport {
        /// The main `.tex` file, or the `.docx` file.
        tex: PathBuf,
        /// The folder of the new document (default: the file's name).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Write a written document (a folder with `paper.md`) as a Word
    /// file: styles, numbered headings, editable equations, references
    /// that follow their targets, figures, tables and the list of works cited.
    PaperDocx {
        paper: PathBuf,
        /// Output file (default: the folder's name with a .docx extension).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Typeset a written document (a folder with `paper.md`) as a PDF.
    PaperPdf {
        paper: PathBuf,
        /// Output file (default: the folder's name with a .pdf extension).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Read the layout of a written document from a built-in layout's
    /// name, a LaTeX file (`.tex`: its class and preamble), a Typst
    /// template (`.typ`), a Word document or template (`.docx`, `.dotx`)
    /// or a document folder, and write it as LaTeX (`-o x.tex`), as a
    /// Typst template (`-o x.typ`), as a Word template (`-o x.dotx`) or
    /// into a document (`--into folder`). Without a source, lists the
    /// built-in layouts.
    PaperLayout {
        /// A built-in layout's name, a `.tex`, `.typ`, `.docx` or `.dotx` file, or a document folder.
        source: Option<String>,
        /// The file to write: `.tex` (a LaTeX preamble), `.typ` (a Typst
        /// template), `.dotx` or `.docx` (a Word template).
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// The document folder whose layout is replaced.
        #[arg(long)]
        into: Option<PathBuf>,
    },
    /// Print a summary of a deck folder.
    Info { deck: PathBuf },
    /// List the layouts of a deck folder, with their placeholders.
    Layouts { deck: PathBuf },
    /// Copy slides from one deck folder into another, with their images
    /// and layouts.
    Copy {
        /// Source deck folder.
        from: PathBuf,
        /// Slides to copy, 1-based: `3`, `2,5`, `4-7`, or `all`.
        slides: String,
        /// Destination deck folder.
        into: PathBuf,
        /// Insert before this 1-based position (default: at the end).
        #[arg(long)]
        at: Option<usize>,
    },
}

/// A written document's folder: the document and the engine that typesets it.
#[cfg(feature = "typst")]
fn paper_engine(paper: &std::path::Path) -> Result<(deck_core::paper::Paper, deck_typst::Engine)> {
    let file = paper.join(deck_core::paper::PAPER_FILE);
    let text = std::fs::read_to_string(&file).with_context(|| file.display().to_string())?;
    let document =
        deck_core::paper::markdown::from_markdown(&text).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?;
    let notations = deck_convert::paper_latex::read_notations(&document, paper)
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .map(|(set, language)| set.to_typst_files(&language));
    Ok((document, deck_typst::Engine::for_deck_with(paper, notations)))
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Import { pptx, out } => {
            let out = out.unwrap_or_else(|| pptx.with_extension("deck"));
            if out.exists() {
                bail!("{} already exists", out.display());
            }
            let (deck, report) = pptx::import(&pptx, &out)?;
            for w in &report.warnings {
                eprintln!("warning: {w}");
            }
            println!("{}: {} slides written to {}", pptx.display(), deck.slides.len(), out.display());
        }
        Command::Export { deck, out } => {
            let out = out.unwrap_or_else(|| deck.with_extension("pptx"));
            let d = native::load(&deck)?;
            #[cfg(feature = "typst")]
            let warnings = pptx::export_with(&d, &deck, &out, &deck_typst::Engine::for_deck(&deck))?;
            #[cfg(not(feature = "typst"))]
            let warnings = pptx::export(&d, &deck, &out)?;
            for w in warnings {
                eprintln!("warning: {w}");
            }
            println!("{}: {} slides written to {}", deck.display(), d.slides.len(), out.display());
        }
        Command::Render { deck, out } => {
            let out = out.unwrap_or_else(|| deck.join("svg"));
            let d = native::load(&deck)?;
            std::fs::create_dir_all(&out).with_context(|| format!("creating {}", out.display()))?;
            #[cfg(feature = "typst")]
            let math: Box<dyn deck_core::MathRenderer> = Box::new(deck_typst::Engine::for_deck(&deck));
            #[cfg(not(feature = "typst"))]
            let math: Box<dyn deck_core::MathRenderer> = Box::new(deck_core::NoMath);
            for (i, slide) in d.slides.iter().enumerate() {
                let path = out.join(format!("slide{}.svg", i + 1));
                let mut text = svg::render_step_still(&d, slide, slide.last_step(), &*math);
                // Image hrefs are deck-relative; make them relative to the SVG.
                if let Ok(rel) = pathdiff(&deck, &out) {
                    text = text.replace(r#"xlink:href="assets/"#, &format!(r#"xlink:href="{rel}/assets/"#));
                }
                std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
            }
            println!("{} slides rendered to {}", d.slides.len(), out.display());
        }
        Command::NotationsImport { tex, out, into, style, group, acronym_group, language } => {
            let mut set = match &into {
                Some(path) => deck_core::notations::NotationSet::from_toml(&std::fs::read_to_string(path)?)
                    .map_err(|e| anyhow::anyhow!("{e}"))?,
                None => Default::default(),
            };
            let options = deck_convert::latex_notations::ImportOptions {
                language,
                styles: style,
                group,
                acronym_group,
                only: None,
            };
            let text = std::fs::read_to_string(&tex)?;
            #[allow(unused_mut)]
            let mut result = deck_convert::latex_notations::import_latex(&text, &mut set, &options)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            #[cfg(feature = "typst")]
            {
                let engine = deck_typst::Engine::for_deck_with(std::path::Path::new(""), Some(set.to_typst_files("")));
                let preamble = format!("#import \"/{}\": *", deck_core::notations::NOTATIONS_MODULE);
                deck_convert::latex_notations::review_typst(&set, &mut result, &|source| {
                    engine.render_math(&preamble, source, 12.0, deck_core::Color::BLACK).is_ok()
                });
            }
            let out = out.or(into).unwrap_or_else(|| tex.with_file_name("notations.toml"));
            std::fs::write(&out, set.to_toml())?;
            println!("{} imported into {}: {}", result.imported.len(), out.display(), result.imported.join(", "));
            for r in &result.review {
                println!("to review: {r}");
            }
            for s in &result.skipped {
                println!("skipped: {s}");
            }
        }
        Command::Notations { file, out, glossaries, definition, language, tag } => {
            let text = std::fs::read_to_string(&file)?;
            let set = deck_core::notations::NotationSet::from_toml(&text).map_err(|e| match e {
                deck_core::notations::NotationError::Invalid(problems) => anyhow::anyhow!("{}", problems.join("\n")),
                other => anyhow::anyhow!("{other}"),
            })?;
            let used = set.subset(&tag);
            println!(
                "{}: {} notations, {} acronyms and abbreviations, {} styles, in {}",
                file.display(),
                used.notations.len(),
                used.acronyms.len(),
                used.styles.len(),
                used.languages.join(", ")
            );
            if let Some(out) = out {
                let latex = matches!(out.extension().and_then(|e| e.to_str()), Some("tex" | "sty"));
                let text = if latex {
                    let target = if glossaries {
                        deck_core::notations::LatexTarget::Glossaries
                    } else {
                        deck_core::notations::LatexTarget::NomenclAcro
                    };
                    used.to_latex(&language, target, &definition).map_err(|e| anyhow::anyhow!("{e}"))?
                } else {
                    // With prefixed names, the files the module imports go next to it.
                    let mut files = used.to_typst_files(&language).into_iter();
                    let main = files.next().map(|(_, text)| text).unwrap_or_default();
                    for (name, text) in files {
                        std::fs::write(out.with_file_name(&name), text)?;
                        println!("written to {}", out.with_file_name(&name).display());
                    }
                    main
                };
                std::fs::write(&out, text)?;
                println!("written to {}", out.display());
            }
        }
        Command::Typst { deck, out } => {
            #[cfg(not(feature = "typst"))]
            {
                let _ = (deck, out);
                bail!("Typst export needs deck-convert built with the typst feature: cargo build -p deck-convert --features typst");
            }
            #[cfg(feature = "typst")]
            {
                let stem = deck.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "deck".into());
                let out = out.unwrap_or_else(|| deck.with_file_name(format!("{stem}-typst")));
                let d = native::load(&deck)?;
                let report = deck_typst::Engine::for_deck(&deck)
                    .export_typst(&d, &deck, &out)
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                for w in &report.warnings {
                    eprintln!("warning: {w}");
                }
                println!(
                    "{} files written to {} (typst compile --font-path fonts main.typ)",
                    report.files.len(),
                    out.display()
                );
            }
        }
        Command::Pdf { deck, out, steps, notes } => {
            #[cfg(not(feature = "typst"))]
            {
                let _ = (deck, out, steps, notes);
                bail!("PDF export needs deck-convert built with the typst feature: cargo build -p deck-convert --features typst");
            }
            #[cfg(feature = "typst")]
            {
                let out = out.unwrap_or_else(|| deck.with_extension("pdf"));
                let d = native::load(&deck)?;
                let engine = deck_typst::Engine::for_deck(&deck);
                let assets: std::collections::HashMap<String, String> = std::collections::HashMap::new();
                let _ = &assets;
                if notes {
                    engine.export_notes_pdf(
                        &d,
                        |i| {
                            inline_for_pdf(
                                &svg::render_step_still(&d, &d.slides[i], d.slides[i].last_step(), &engine),
                                &deck,
                            )
                        },
                        &out,
                    )?;
                    println!("{}: {} handout pages written to {}", deck.display(), d.slides.len(), out.display());
                    return Ok(());
                }
                let pages = deck_core::transfer::pages(&d, steps);
                engine.export_pdf_pages(
                    &d,
                    &pages,
                    |i, step| inline_for_pdf(&svg::render_step_still(&d, &d.slides[i], step, &engine), &deck),
                    &out,
                )?;
                println!("{}: {} pages written to {}", deck.display(), pages.len(), out.display());
            }
        }
        Command::Pack { deck, out } => {
            let out = out.unwrap_or_else(|| deck.with_extension(deck_convert::archive::EXTENSION));
            let n = deck_convert::archive::pack(&deck, &out)?;
            println!("{}: {n} files packed into {}", deck.display(), out.display());
        }
        Command::Unpack { archive, out } => {
            let out = out.unwrap_or_else(|| archive.with_extension("deck"));
            let n = deck_convert::archive::unpack(&archive, &out)?;
            println!("{}: {n} files unpacked into {}", archive.display(), out.display());
        }
        Command::PaperLatex { paper, out, compile } => {
            let stem = paper.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "paper".into());
            let out = out.unwrap_or_else(|| paper.with_file_name(format!("{stem}-latex")));
            let file = paper.join(deck_core::paper::PAPER_FILE);
            let text = std::fs::read_to_string(&file).with_context(|| file.display().to_string())?;
            let document = deck_core::paper::markdown::from_markdown(&text)
                .map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?;
            let report =
                deck_convert::paper_latex::export_latex(&document, &paper, &out).map_err(|e| anyhow::anyhow!("{e}"))?;
            for w in &report.warnings {
                eprintln!("warning: {w}");
            }
            println!("{} files written to {} (pdflatex main, bibtex main)", report.files.len(), out.display());
            if compile {
                use deck_convert::{latex_run, paper_latex::MAIN_FILE};
                let tex = std::fs::read_to_string(out.join(MAIN_FILE))?;
                let Some(program) = latex_run::program_for(&tex) else {
                    bail!("no LaTeX program (pdflatex, lualatex, xelatex) is installed");
                };
                let run = latex_run::compile(&out, MAIN_FILE, program).map_err(|e| anyhow::anyhow!("{e}"))?;
                for w in &run.warnings {
                    eprintln!("warning: {w}");
                }
                for e in &run.errors {
                    eprintln!("error: {e}");
                }
                match &run.pdf {
                    Some(pdf) if run.errors.is_empty() => {
                        println!("{} ({}, {} runs, {:.1} s)", pdf.display(), run.program, run.runs, run.seconds)
                    }
                    _ => bail!("{program} did not typeset the document: see {}", out.join("main.log").display()),
                }
            }
        }
        Command::PaperImport { tex, out } => {
            let out = out.unwrap_or_else(|| tex.with_extension(""));
            let extension = tex.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let (blocks, files, warnings) = if extension == "docx" {
                let import =
                    deck_convert::paper_from_docx::import_document(&tex, &out).map_err(|e| anyhow::anyhow!("{e}"))?;
                (import.paper.blocks.len(), import.files.len(), import.warnings)
            } else if extension == "typ" {
                let import =
                    deck_convert::paper_from_typst::import_document(&tex, &out).map_err(|e| anyhow::anyhow!("{e}"))?;
                (import.paper.blocks.len(), import.files.len() + import.written.len(), import.warnings)
            } else if matches!(extension.as_str(), "md" | "markdown") {
                let import =
                    deck_convert::paper_from_pandoc::import_document(&tex, &out).map_err(|e| anyhow::anyhow!("{e}"))?;
                (import.paper.blocks.len(), import.files.len() + import.written.len(), import.warnings)
            } else {
                let import =
                    deck_convert::paper_from_latex::import_document(&tex, &out).map_err(|e| anyhow::anyhow!("{e}"))?;
                (import.paper.blocks.len(), import.files.len() + import.written.len(), import.warnings)
            };
            for w in &warnings {
                eprintln!("warning: {w}");
            }
            println!("{}: {blocks} blocks, {files} files copied, written to {}", tex.display(), out.display());
        }
        Command::PaperDocx { paper, out } => {
            let out = out.unwrap_or_else(|| paper.with_extension("docx"));
            let file = paper.join(deck_core::paper::PAPER_FILE);
            let text = std::fs::read_to_string(&file).with_context(|| file.display().to_string())?;
            let document = deck_core::paper::markdown::from_markdown(&text)
                .map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?;
            let report =
                deck_convert::paper_docx::export_docx(&document, &paper, &out).map_err(|e| anyhow::anyhow!("{e}"))?;
            for w in &report.warnings {
                eprintln!("warning: {w}");
            }
            println!("written to {}", out.display());
        }
        Command::PaperPandoc { paper, out } => {
            let stem = paper.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "paper".into());
            let out = out.unwrap_or_else(|| paper.with_file_name(format!("{stem}-pandoc")));
            let file = paper.join(deck_core::paper::PAPER_FILE);
            let text = std::fs::read_to_string(&file).with_context(|| file.display().to_string())?;
            let document = deck_core::paper::markdown::from_markdown(&text)
                .map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?;
            let report = deck_convert::paper_pandoc::export_pandoc(&document, &paper, &out)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            for w in &report.warnings {
                eprintln!("warning: {w}");
            }
            println!(
                "{} files written to {} (pandoc {} --citeproc --mathjax -s -o paper.html)",
                report.files.len(),
                out.display(),
                deck_convert::paper_pandoc::MAIN_FILE
            );
        }
        Command::PaperTypst { paper, out } => {
            #[cfg(feature = "typst")]
            {
                let (document, engine) = paper_engine(&paper)?;
                let stem =
                    paper.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "paper".into());
                let out = out.unwrap_or_else(|| paper.with_file_name(format!("{stem}-typst")));
                let files = engine.export_paper_project(&document, &out).map_err(|e| anyhow::anyhow!("{e}"))?;
                println!("{} files written to {} (typst compile main.typ)", files.len(), out.display());
            }
            #[cfg(not(feature = "typst"))]
            {
                let _ = (paper, out);
                anyhow::bail!("this build has no Typst engine: rebuild with --features typst");
            }
        }
        Command::PaperPdf { paper, out } => {
            #[cfg(feature = "typst")]
            {
                let (document, engine) = paper_engine(&paper)?;
                let pages = engine.typeset_paper(&document).map_err(|e| anyhow::anyhow!("{e}"))?;
                for e in &pages.errors {
                    eprintln!("warning: a block does not typeset: {}", e.message);
                }
                let out = out.unwrap_or_else(|| paper.with_extension("pdf"));
                std::fs::write(&out, engine.paper_pdf(&document).map_err(|e| anyhow::anyhow!("{e}"))?)?;
                println!("{} pages written to {}", pages.pages.len(), out.display());
            }
            #[cfg(not(feature = "typst"))]
            {
                let _ = (paper, out);
                anyhow::bail!("this build has no Typst engine: rebuild with --features typst");
            }
        }
        Command::PaperLayout { source, out, into } => {
            use deck_core::paper::{markdown, presets, PAPER_FILE};
            let Some(source) = source else {
                for l in presets() {
                    let class = l.latex_class.as_ref().map(|c| format!(", LaTeX class {}", c.name)).unwrap_or_default();
                    println!(
                        "{}: {:.0} x {:.0} pt, {} pt, {} column(s){class}",
                        l.name, l.width, l.height, l.size, l.columns
                    );
                }
                return Ok(());
            };
            let read_paper = |folder: &std::path::Path| -> Result<deck_core::paper::Paper> {
                let file = folder.join(PAPER_FILE);
                let text = std::fs::read_to_string(&file).with_context(|| file.display().to_string())?;
                markdown::from_markdown(&text).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))
            };
            let path = PathBuf::from(&source);
            let (layout, notes) =
                if let Some(preset) = presets().into_iter().find(|l| l.name.eq_ignore_ascii_case(&source)) {
                    (preset, vec![])
                } else if path.is_dir() {
                    (read_paper(&path)?.layout, vec![])
                } else {
                    deck_convert::layout_file::layout_from_file(&path).map_err(|e| anyhow::anyhow!("{e}"))?
                };
            for note in &notes {
                eprintln!("note: {note}");
            }
            println!(
                "{}: {:.1} x {:.1} pt, margins {:.1} {:.1} {:.1} {:.1} (top right bottom left), {} pt, {} column(s)",
                if layout.name.is_empty() { "layout" } else { &layout.name },
                layout.width,
                layout.height,
                layout.margins.top,
                layout.margins.right,
                layout.margins.bottom,
                layout.margins.left,
                layout.size,
                layout.columns
            );
            let word = out
                .as_ref()
                .and_then(|o| o.extension())
                .is_some_and(|e| e.eq_ignore_ascii_case("docx") || e.eq_ignore_ascii_case("dotx"));
            if let Some(out) = out.as_ref().filter(|_| word) {
                // A Word template: the layout's styles, page, heads and feet.
                let paper = deck_core::paper::Paper { layout: layout.clone(), ..Default::default() };
                let dir = std::env::temp_dir();
                deck_convert::paper_docx::export_docx(&paper, &dir, out).map_err(|e| anyhow::anyhow!("{e}"))?;
                println!("written to {}", out.display());
            } else if let Some(out) = out {
                let text = match out.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() {
                    Some("typ") => {
                        #[cfg(feature = "typst")]
                        {
                            deck_typst::paper::layout::to_template(&layout)
                        }
                        #[cfg(not(feature = "typst"))]
                        anyhow::bail!("writing a Typst template needs a build with the typst feature");
                    }
                    _ => deck_convert::latex_layout::to_latex(&layout),
                };
                std::fs::write(&out, text)?;
                println!("written to {}", out.display());
            }
            if let Some(folder) = into {
                let mut document = read_paper(&folder)?;
                document.layout = layout;
                std::fs::write(folder.join(PAPER_FILE), markdown::to_markdown(&document))?;
                println!("layout of {} replaced", folder.display());
            }
        }
        Command::Info { deck } => {
            let d = native::load(&deck)?;
            println!("{} ({} x {} pt, {} slides)", d.title, d.width, d.height, d.slides.len());
            for (i, s) in d.slides.iter().enumerate() {
                let title = s
                    .elements
                    .iter()
                    .find_map(|e| match e {
                        Element::Text(t) if !t.text().trim().is_empty() => {
                            Some(t.text().lines().next().unwrap_or("").to_string())
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                let notes = if s.notes.is_empty() { "" } else { " [notes]" };
                if let Some(sec) = &s.section {
                    println!("     ── {sec}");
                }
                if let Some(sub) = &s.subsection {
                    println!("        ── {sub}");
                }
                let steps = if s.last_step() == 0 { String::new() } else { format!(", {} steps", s.last_step()) };
                let layout = s.layout.as_deref().map(|l| format!(" [{l}]")).unwrap_or_default();
                println!("{:3}  {:<40} {} elements{steps}{notes}{layout}", i + 1, title, s.elements.len());
            }
        }
        Command::Layouts { deck } => {
            let d = native::load(&deck)?;
            if d.layouts.is_empty() && d.themes.is_empty() {
                println!("no layouts");
            }
            let show = |l: &deck_core::Layout, indent: &str| {
                let used = d.slides.iter().filter(|s| s.layout.as_deref() == Some(l.name.as_str())).count();
                println!("{indent}{} ({} own elements, used by {used} slides)", l.name, l.elements.len());
                let overrides = l.overrides();
                if !overrides.is_empty() {
                    println!("{indent}    overrides: {}", overrides.join("; "));
                }
                for p in &l.placeholders {
                    println!(
                        "{indent}    {:<12} at {},{} {}x{}",
                        p.name,
                        p.rect.x.round(),
                        p.rect.y.round(),
                        p.rect.w.round(),
                        p.rect.h.round()
                    );
                }
            };
            for t in &d.themes {
                // A theme is a layout too: slides may use it directly.
                let used = d.slides.iter().filter(|s| s.layout.as_deref() == Some(t.name.as_str())).count();
                println!("theme {} ({} shared elements, used as a layout by {used} slides)", t.name, t.elements.len());
                for (_, p) in t.slots() {
                    println!(
                        "    {:<12} at {},{} {}x{}",
                        p.name,
                        p.rect.x.round(),
                        p.rect.y.round(),
                        p.rect.w.round(),
                        p.rect.h.round()
                    );
                }
                for l in d.layouts_of_theme(&t.name) {
                    show(l, "  ");
                }
            }
            for l in d.layouts.iter().filter(|l| l.parent.as_deref().is_none_or(|p| d.theme_set(p).is_none())) {
                show(l, "");
            }
        }
        Command::Copy { from, slides, into, at } => {
            let src = native::load(&from)?;
            let mut dst = native::load(&into)?;
            let indices = parse_slides(&slides, src.slides.len())?;
            let at = at.map(|a| a.saturating_sub(1)).unwrap_or(dst.slides.len());
            let n = transfer::copy_slides(&src, &from, &indices, &mut dst, &into, at)?;
            native::save(&dst, &into)?;
            println!("{n} slides copied into {} ({} slides now)", into.display(), dst.slides.len());
        }
    }
    Ok(())
}

/// `3`, `2,5`, `4-7`, `all` → 0-based indices, in the order given.
fn parse_slides(spec: &str, count: usize) -> Result<Vec<usize>> {
    if spec == "all" {
        return Ok((0..count).collect());
    }
    let mut out = vec![];
    for part in spec.split(',') {
        let part = part.trim();
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.trim().parse::<usize>()?, b.trim().parse::<usize>()?),
            None => {
                let n = part.parse::<usize>()?;
                (n, n)
            }
        };
        if a == 0 || b < a || b > count {
            bail!("slide range {part} is outside 1..={count}");
        }
        out.extend((a - 1)..b);
    }
    Ok(out)
}

/// Images as data URIs, so that the PDF engine does not read the disk.
#[cfg(feature = "typst")]
fn inline_for_pdf(svg: &str, dir: &std::path::Path) -> String {
    let marker = r#"xlink:href="assets/"#;
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(i) = rest.find(marker) {
        out.push_str(&rest[..i]);
        let after = &rest[i + r#"xlink:href=""#.len()..];
        let Some(end) = after.find('"') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let src = &after[..end];
        let path = dir.join(src);
        let mime = match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("png") => "image/png",
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("gif") => "image/gif",
            Some("svg") => "image/svg+xml",
            Some("webp") => "image/webp",
            _ => "application/octet-stream",
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                use base64::Engine as _;
                out.push_str(&format!(
                    r#"xlink:href="data:{mime};base64,{}""#,
                    base64::engine::general_purpose::STANDARD.encode(bytes)
                ));
            }
            Err(_) => out.push_str(&rest[i..i + r#"xlink:href=""#.len() + end + 1]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// A relative path from `to` up to `from`'s directory, with `..` segments.
fn pathdiff(from: &std::path::Path, to: &std::path::Path) -> Result<String> {
    let from = from.canonicalize()?;
    let to = to.canonicalize()?;
    let mut ups = 0;
    let mut base = to.as_path();
    while !from.starts_with(base) {
        base = base.parent().context("no common ancestor")?;
        ups += 1;
    }
    let rest = from.strip_prefix(base)?;
    let mut parts: Vec<String> = std::iter::repeat_n("..".to_string(), ups).collect();
    parts.extend(rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    Ok(if parts.is_empty() { ".".into() } else { parts.join("/") })
}
