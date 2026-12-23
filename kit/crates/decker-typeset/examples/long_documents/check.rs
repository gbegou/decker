//! The pages: those of each way compared with those of the whole build.

use crate::compare::{compare, Compared};
use crate::edits::{edited, place, Edit};
use crate::run::{open, stretches};
use crate::trial::Way;
use crate::Asked;

/// Prints how two stretches of pages compare.
fn print(head: &str, found: &Compared) {
    let Compared { same, moved, other, farthest, first } = found;
    println!(
        "| {head} | {same} | {moved} | {farthest:.2} | {other} | {} |",
        match first {
            Some((page, ours, theirs)) => format!("page {page}: `{ours}`, whole `{theirs}`"),
            None => String::new(),
        }
    );
}

/// Edits a document at each place and compares what each way shows with the whole build, and what
/// the other pages showed with what they should show.
pub fn check(asked: &Asked) -> Result<(), String> {
    println!(
        "| Way | Place | Edit | same | moved | farthest, pt | other | the first |\n|---|---|---|---|---|---|---|---|"
    );
    let mut whole = open(Way::Whole, asked)?;
    let start = whole.document.clone();
    for (name, way) in asked.ways.iter().filter(|(_, way)| *way != Way::Whole) {
        let mut trial = open(*way, asked)?;
        for (place_name, chapter, blocks) in stretches(&start) {
            let at = place(&start, &blocks).ok_or("no paragraph")?;
            for (rank, (edit_name, edit)) in Edit::ALL.iter().enumerate() {
                // Each edit is made on the document as it was at the start.
                whole.settle(start.clone())?;
                trial.document = start.clone();
                trial.build_whole()?;
                let next = edited(&start, at, *edit, rank);
                let old = std::mem::take(&mut whole.whole.document.pages);
                whole.settle(next.clone())?;
                let right = &whole.whole.document.pages;
                if way.alone() {
                    trial.enter(chapter)?;
                }
                trial.settle(next)?;
                let head = format!("{name} | {place_name} | {edit_name}");
                match trial.alone() {
                    Some((pages, first)) => {
                        let last = (first + pages.len()).min(right.len());
                        print(&head, &compare(pages, &right[first..last]));
                        if *way == Way::Chapter {
                            let after = first + pages.len();
                            let gained = (right.len() + 1000 - old.len(), 1000);
                            let stale = compare(&old[(after + gained.1 - gained.0).min(old.len())..], &right[after..]);
                            print(&format!("pages after | {place_name} | {edit_name}"), &stale);
                            print(
                                &format!("pages before | {place_name} | {edit_name}"),
                                &compare(&old[..first], &right[..first]),
                            );
                        }
                    }
                    None => print(&head, &compare(&trial.whole.document.pages, right)),
                }
            }
        }
    }
    Ok(())
}
