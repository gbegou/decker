//! Tries a piece of Typst with decker's engine: its fonts, its template, its closed world.
//!
//! ```text
//! cargo run -p decker-typeset --example typst -- file.typ [out.pdf]
//! ```
//!
//! It prints what Typst says (errors with their place, warnings, the number of pages) and
//! writes the PDF when a second path is given. Useful when working on the template
//! (`template/decker.typ`): the file can `#import "decker.typ"`.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::path::Path;
use std::process::ExitCode;

use decker_typeset::{Engine, Files};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: typst file.typ [out.pdf]");
        return ExitCode::FAILURE;
    };
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("{path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    // The files the source reads are looked for next to it.
    let folder = Path::new(path).parent().unwrap_or(Path::new("."));
    match Engine::new().compile(&source, &Files::folder(folder)) {
        Ok(compiled) => {
            for warning in &compiled.warnings {
                println!("warning: {}", warning.message);
            }
            println!("{} page(s)", compiled.page_count());
            if let Some(out) = args.get(1) {
                match compiled.pdf("", None).map(|pdf| std::fs::write(out, pdf)) {
                    Ok(Ok(())) => println!("written to {out}"),
                    Ok(Err(error)) => eprintln!("{out}: {error}"),
                    Err(error) => eprintln!("{error}"),
                }
            }
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for error in &errors.0 {
                let place = error.source.as_ref().map(|range| source[range.clone()].to_string());
                eprintln!("error: {} {}", error.message, place.map(|text| format!("at `{text}`")).unwrap_or_default());
                for hint in &error.hints {
                    eprintln!("  hint: {hint}");
                }
            }
            ExitCode::FAILURE
        }
    }
}
