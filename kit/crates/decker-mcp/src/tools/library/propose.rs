//! Proposing: an entry, values of fields, a summary, keywords, a notation. The person takes or
//! leaves each in the window of the library.
//!
//! Nothing here writes in a library: proposals are kept in a file of the settings folder
//! ([`Proposals`]), which the window reads. One is checked before it is kept, so that the person is
//! not shown what cannot be taken: the entry it changes exists, the keys a summary cites are in the
//! library, a new entry has a title and is not there already. The answer names the new keywords that are nearly one the library
//! has, which an assistant should then use.

use std::collections::BTreeMap;

use decker_host::completed_notations;
use decker_science::bib::{count_keywords, fold, normal_form, BibField, BibSource, Known};
use decker_session::{
    EntryEdit, EntryKind, FieldProposal, LibraryKind, NotationChange, OpenLibrary, ProposalKind, Proposals, Spelled,
    Words,
};
use schemars::JsonSchema;
use serde::Deserialize;

use super::read::{entries, entry};
use super::{opened, settings};
use crate::access;
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{refuse, Answer, Outcome, Stop};
use crate::tools::{Effect, Tool};

/// The longest value of a field, in characters: a summary of a few pages.
const LONGEST: usize = 20_000;

/// An entry, or changes of one.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Entry {
    /// A library file; the person's own when left out.
    #[serde(default)]
    library: Option<String>,
    /// The key of the entry to change. Without it: a new entry.
    #[serde(default)]
    key: Option<String>,
    /// The type, when it is new or wrong: `article`, `book`, `inproceedings`…
    #[serde(default, rename = "type")]
    kind: Option<String>,
    /// Another key for the entry. Leave it out: the person has a pattern for their keys.
    #[serde(default)]
    new_key: Option<String>,
    /// Values of BibTeX fields by name (`author`, `title`, `journal`, `year`, `doi`…), as BibTeX
    /// writes them: `Roe, Anna and Poe, Bo`. Only what you read in the paper or in a record: never
    /// guess.
    #[serde(default)]
    fields: BTreeMap<String, String>,
    /// The person's own summary of the paper, a few paragraphs of Markdown: emphasis, lists,
    /// formulas in Typst math between dollar signs, `[@key]` for another entry of the library.
    #[serde(default)]
    summary: Option<String>,
    /// All the keywords the entry would have, from those of the library (`research_profile`).
    #[serde(default)]
    keywords: Option<Vec<String>>,
    /// The path of a PDF to attach.
    #[serde(default)]
    paper: Option<String>,
    /// One sentence for the person: where the values come from.
    #[serde(default)]
    why: String,
}

/// A notation or an acronym.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Notation {
    /// A library file; the person's own when left out.
    #[serde(default)]
    library: Option<String>,
    /// The name of the notation to change. Without it: a new one.
    #[serde(default)]
    old: Option<String>,
    /// The name it is used by: `velocity`.
    name: String,
    /// A notation: its symbol, in Typst math (`bold(u)`).
    #[serde(default)]
    symbol: Option<String>,
    /// A notation: what it stands for.
    #[serde(default)]
    description: Option<String>,
    /// A notation: its unit (`m/s`).
    #[serde(default)]
    units: Option<String>,
    /// An acronym: its short form.
    #[serde(default)]
    short: Option<String>,
    /// An acronym: its long form.
    #[serde(default)]
    long: Option<String>,
    /// The key of its group.
    #[serde(default)]
    group: Option<String>,
    /// One sentence for the person: why.
    #[serde(default)]
    why: String,
}

/// The tools of this file.
pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "propose_entry",
            "Propose library entry",
            Effect::Changes,
            "Proposes an entry for the person's bibliography library, or values, a summary, keywords for one that is \
             there. Nothing is written: the person sees each value beside what is there now and takes it or not. \
             Several calls about one entry add up. It is refused when the library has the entry already.",
            propose,
        ),
        Tool::new(
            "propose_notation",
            "Propose notation",
            Effect::Changes,
            "Proposes a notation or an acronym for the person's notation library, or another content for one that is \
             there. Nothing is written until the person takes it.",
            propose_notation,
        ),
    ]
}

/// The keys a text cites as `[@key]`, `@key`.
fn cited(text: &str) -> Vec<String> {
    let part = |c: char| c.is_alphanumeric() || "_-:./+".contains(c);
    let starts = text.match_indices('@').filter(|(at, _)| {
        // `name@example.org` is an address.
        !text[..*at].chars().next_back().is_some_and(char::is_alphanumeric)
    });
    let key = |(at, _): (usize, &str)| {
        let key: String = text[at + 1..].chars().take_while(|c| part(*c)).collect();
        key.trim_end_matches(['.', ':', '/', '-']).to_string()
    };
    starts.map(key).filter(|key| !key.is_empty()).collect()
}

/// The values proposed, field by field, checked.
fn values(asked: &Entry, source: &BibSource) -> Result<Vec<FieldProposal>, Stop> {
    let mut fields = Vec::new();
    let mut add = |name: &str, value: &str| -> Result<(), Stop> {
        let (name, value) = (name.trim().to_lowercase(), value.trim());
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_+".contains(c)) {
            return Err(refuse(format!("`{name}` is not the name of a BibTeX field.")));
        }
        if value.chars().count() > LONGEST {
            return Err(refuse(format!("The value of `{name}` is longer than {LONGEST} characters.")));
        }
        let mut depth = 0i64;
        let paired = value.chars().all(|c| {
            depth += i64::from(c == '{') - i64::from(c == '}');
            depth >= 0
        });
        if !paired || depth != 0 {
            return Err(refuse(format!("The braces of `{name}` do not pair up.")));
        }
        fields.push(FieldProposal { name, now: String::new(), value: value.to_string() });
        Ok(())
    };
    for (name, value) in &asked.fields {
        if ["file", "comment", "keywords"].contains(&name.trim().to_lowercase().as_str()) {
            return Err(refuse("Use `paper`, `summary` and `keywords` for these, not `fields`."));
        }
        add(name, value)?;
    }
    if let Some(summary) = &asked.summary {
        let unknown: Vec<String> = cited(summary).into_iter().filter(|key| source.entry(key).is_none()).collect();
        if !unknown.is_empty() {
            return Err(refuse(format!(
                "The summary cites entries the library does not have: {}. Name these papers in words.",
                unknown.join(", ")
            )));
        }
        add("comment", summary)?;
    }
    if let Some(keywords) = &asked.keywords {
        add("keywords", &keywords.join(&source.keyword_separator()))?;
    }
    Ok(fields)
}

/// The keywords the library does not have, each with the one it has that is nearly the same.
fn new_keywords(asked: &Entry, source: &BibSource) -> String {
    let known: Vec<String> = count_keywords(source.entries()).into_iter().map(|(keyword, _)| keyword).collect();
    let said = |keyword: &String| {
        if known.contains(keyword) {
            return None;
        }
        let like = known.iter().find(|one| normal_form(one) == normal_form(keyword) || fold(one) == fold(keyword));
        Some(like.map_or_else(|| keyword.clone(), |like| format!("{keyword} (the library has “{like}”)")))
    };
    let new: Vec<String> = asked.keywords.iter().flatten().filter_map(said).collect();
    if new.is_empty() {
        String::new()
    } else {
        format!(" Keywords new to the library: {}.", new.join(", "))
    }
}

/// Refuses a new entry for an entry the library has.
fn refuse_known(source: &BibSource, fields: &[FieldProposal]) -> Result<(), Stop> {
    let field = |one: &FieldProposal| BibField { name: one.name.clone(), value: one.value.clone(), raw: false };
    let entry = decker_science::bib::BibEntry { fields: fields.iter().map(field).collect(), ..Default::default() };
    match Known::of(source).same_as(&entry, None) {
        Some((key, _)) => {
            Err(refuse(format!("The library has this entry already: @{key}. Propose changes with `key`.")))
        }
        None => Ok(()),
    }
}

/// Proposes an entry.
fn propose(desk: &Desk, caller: &Caller, asked: Entry) -> Answer {
    let library = opened(desk, caller, asked.library.as_deref(), LibraryKind::Bibliography)?;
    let source = entries(&library)?;
    let key = asked.key.as_deref().map(|key| entry(source, key).map(|entry| entry.key.clone())).transpose()?;
    let mut fields = values(&asked, source)?;
    if let Some(written) = &asked.paper {
        let path = access::resolve(caller, written)?;
        access::permit(caller, &path, "attach")?;
        fields.push(attached(&library, key.as_deref(), &path)?);
    }
    if key.is_none() {
        refuse_known(source, &fields)?;
        if !fields.iter().any(|field| field.name == "title") {
            return Err(refuse("A new entry needs at least a title."));
        }
    }
    if fields.is_empty() && asked.kind.is_none() && asked.new_key.is_none() {
        return Err(refuse("Nothing is proposed: give `fields`, `summary`, `keywords` or `paper`."));
    }
    let news = new_keywords(&asked, source);
    let kind = asked.kind.map(|kind| kind.trim().to_lowercase());
    let what = ProposalKind::Entry { key: key.clone(), new_key: asked.new_key, kind, fields };
    Proposals::of(&settings(desk), library.path()).add(&caller.name, &asked.why, what)?;
    let about = key.map_or_else(|| "a new entry".to_string(), |key| format!("@{key}"));
    Ok(Outcome::text(format!(
        "Proposed for {about}. It waits in the person's library window (decker Library), where they take or leave each \
         value.{news}"
    )))
}

/// The value of `file` with one more PDF.
fn attached(library: &OpenLibrary, key: Option<&str>, path: &std::path::Path) -> Result<FieldProposal, Stop> {
    // Read once, to refuse what is no PDF now and not when the person opens it.
    decker_session::read_paper(path, 1, 1)?;
    let value = library.with_file(key, path);
    Ok(FieldProposal { name: "file".to_string(), now: String::new(), value })
}

/// Proposes a notation.
fn propose_notation(desk: &Desk, caller: &Caller, asked: Notation) -> Answer {
    let library = opened(desk, caller, asked.library.as_deref(), LibraryKind::Notations)?;
    let view = library.notations_view();
    let language = view.languages.first().cloned().unwrap_or_else(|| "en".to_string());
    let existing = |name: &str| view.rows.iter().find(|row| row.entry.name == name).map(|row| row.entry.clone());
    let mut entry = match &asked.old {
        Some(old) => existing(old).ok_or_else(|| refuse(format!("There is no notation `{old}`.")))?,
        None if existing(&asked.name).is_some() => {
            return Err(refuse(format!("There is a notation `{}` already: change it with `old`.", asked.name)));
        }
        None => EntryEdit {
            kind: if asked.short.is_some() { EntryKind::Acronym } else { EntryKind::Notation },
            name: String::new(),
            group: String::new(),
            style: String::new(),
            sort: String::new(),
            keywords: vec![],
            arguments: 0,
            symbol: vec![],
            description: vec![],
            units: vec![],
            short: vec![],
            long: vec![],
        },
    };
    entry.name.clone_from(&asked.name);
    if let Some(group) = asked.group {
        entry.group = group;
    }
    let words = |text: String| Words { language: language.clone(), text };
    let put = |list: &mut Vec<Words>, text: Option<String>| {
        if let Some(text) = text {
            list.retain(|one| one.language != language);
            list.insert(0, words(text));
        }
    };
    put(&mut entry.description, asked.description);
    put(&mut entry.units, asked.units);
    put(&mut entry.short, asked.short);
    put(&mut entry.long, asked.long);
    if let Some(symbol) = asked.symbol {
        entry.symbol = vec![Spelled { language: language.clone(), typst: symbol, latex: String::new() }];
    }
    let put = NotationChange::Put { old: asked.old, entry: Box::new(entry), was: None };
    let NotationChange::Put { old, entry, .. } = completed_notations(put)? else {
        return Err(refuse("Not a notation."));
    };
    let what = ProposalKind::Notation { old, entry };
    Proposals::of(&settings(desk), library.path()).add(&caller.name, &asked.why, what)?;
    Ok(Outcome::text(format!("Proposed: {}. It waits in the person's notation library window.", asked.name)))
}

#[cfg(test)]
mod tests {
    use super::cited;

    #[test]
    fn citations_are_found_in_a_summary_and_addresses_are_not() {
        assert_eq!(cited("As [@roe2001, p. 3] and @poe:2; ask a@b.org."), ["roe2001", "poe:2"]);
    }
}
