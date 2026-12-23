//! The times: one way measured, and all of them by turns.

use std::collections::BTreeMap;
use std::ops::Range;
use std::process::Command;

use decker_doc::Document;

use crate::edits::{chapters, document, edited, files, place, thesis, Edit};
use crate::trial::{Took, Trial, Way};
use crate::world::Bench;
use crate::Asked;

/// How many times an edit is made.
const TIMES: usize = 3;

/// How many times each way is measured, by turns.
const TURNS: usize = 3;

/// The places where edits are made, with their names.
pub const PLACES: [&str; 3] = ["start", "middle", "end"];

/// Opens the document asked for.
pub fn open(way: Way, asked: &Asked) -> Result<Trial, String> {
    let long = thesis(asked.pages);
    let (mut files, options) = files(long);
    files.push(("decker.typ".into(), decker_typeset::template().as_bytes().to_vec()));
    files.push(("fixed.typ".into(), crate::numbers::template()?.into_bytes()));
    let mut document = document(long, asked.chapter, asked.by_chapter)?;
    asked.extras.iter().for_each(|extra| extra.add(&mut document));
    Trial::open(Bench::new(files), options, way, asked.remember, document)
}

/// The stretch of blocks edited at each place, and the rank of its chapter.
pub fn stretches(document: &Document) -> Vec<(&'static str, usize, Range<usize>)> {
    let found = chapters(document);
    let ranks = [usize::from(found.len() > 2), found.len() / 2, found.len() - 1];
    PLACES.iter().zip(ranks).map(|(name, rank)| (*name, rank, found[rank].clone())).collect()
}

/// The memory the program takes, in megabytes (Linux; 0 elsewhere).
fn memory() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"));
    line.and_then(|line| line.split_whitespace().next()?.parse::<f64>().ok()).map_or(0.0, |size| size / 1024.0)
}

/// The value in the middle of some.
fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(f64::NAN)
}

/// The columns `run` prints after the place and the edit.
const COLUMNS: [&str; 12] = [
    "settled",
    "live",
    "write",
    "eval",
    "first",
    "again",
    "check",
    "layouts",
    "prints",
    "whole after",
    "entering",
    "MB",
];

/// Measures one way, a line for each place and edit.
pub fn run(way: Way, asked: &Asked) -> Result<(), String> {
    let mut trial = open(way, asked)?;
    let phases = trial.whole.phases;
    println!(
        "open\tfirst build\t{}\t0\t0\t{}\t{}\t{}\t{}\t{}\t0\t0\t0\t{}",
        phases.total(),
        phases.eval,
        phases.first,
        phases.again,
        phases.check,
        phases.rounds,
        memory()
    );
    println!("size\tpages\t{}", trial.whole.document.pages.len());
    let mut rank = 0;
    for (name, chapter, blocks) in stretches(&trial.document) {
        if !asked.place.is_empty() && asked.place != name {
            continue;
        }
        let at = place(&trial.document, &blocks).ok_or("no paragraph")?;
        for (edit_name, edit) in Edit::ALL {
            let entering = if way.alone() { trial.enter(chapter)?.total } else { 0.0 };
            let mut done: Vec<Took> = Vec::new();
            for _ in 0..TIMES {
                rank += 1;
                trial.beside(asked.beside, rank)?;
                let next = edited(&trial.document, at, edit, rank);
                done.push(trial.settle(next)?);
            }
            // Pages that are settled need no whole build after them.
            let after =
                if matches!(way, Way::Whole | Way::Counted | Way::Parts) { 0.0 } else { trial.build_whole()?.total };
            let of = |value: fn(&Took) -> f64| median(done.iter().map(value).collect());
            let values = [
                of(|took| took.total),
                of(|took| if took.live > 0.0 { took.live } else { took.total }),
                of(|took| took.write),
                of(|took| took.typst.eval),
                of(|took| took.typst.first),
                of(|took| took.typst.again),
                of(|took| took.typst.check),
                of(|took| took.typst.rounds as f64),
                of(|took| took.prints),
                after,
                entering,
                memory(),
            ];
            println!("{name}\t{edit_name}\t{}", values.map(|value| format!("{value:.1}")).join("\t"));
        }
    }
    Ok(())
}

/// Measures every way at every place by turns, each time in a new program so that none finds what
/// another left in Typst's memory, and prints the medians.
pub fn turns(asked: &Asked) -> Result<(), Box<dyn std::error::Error>> {
    let program = std::env::current_exe()?;
    let mut found: BTreeMap<(usize, usize, String), Vec<Vec<f64>>> = BTreeMap::new();
    let turns = (0..TURNS).flat_map(|_| PLACES.iter().enumerate());
    for (place, place_name) in turns {
        for (rank, (name, _)) in asked.ways.iter().enumerate() {
            let place_name = format!("place={place_name}");
            let out = Command::new(&program).arg("run").args(&asked.words).args([&place_name, *name]).output()?;
            if !out.status.success() {
                return Err(format!("{name}: {}", String::from_utf8_lossy(&out.stderr)).into());
            }
            for (line_rank, line) in String::from_utf8(out.stdout)?.lines().enumerate() {
                let mut cells = line.split('\t');
                let head = format!("{} | {}", cells.next().unwrap_or_default(), cells.next().unwrap_or_default());
                let values = cells.filter_map(|cell| cell.parse().ok()).collect();
                // The opening is the same whatever the place.
                let line_rank = if head.starts_with("open") || head.starts_with("size") {
                    line_rank
                } else {
                    line_rank + 100 * place
                };
                found.entry((rank, line_rank, head)).or_default().push(values);
            }
        }
    }
    println!("| Way | Place | Edit | {} |", COLUMNS.join(" | "));
    println!("|{}", "---|".repeat(COLUMNS.len() + 3));
    for ((way, _, head), values) in found {
        let columns = values.first().map_or(0, Vec::len);
        let of = |at: usize| median(values.iter().filter_map(|line| line.get(at).copied()).collect());
        let cells: Vec<String> = (0..columns).map(|at| format!("{:.0}", of(at))).collect();
        println!("| {} | {head} | {} |", asked.ways[way].0, cells.join(" | "));
    }
    Ok(())
}
