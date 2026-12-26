//! An assistant works on the person's library through `decker mcp`: a paper is dropped, the
//! assistant completes its entry and summarizes it, the person takes what it proposes, and
//! another program writes the file. No document is open and nothing leaves the computer.

mod assistant;

use std::path::PathBuf;

use assistant::Server;
use decker_session::{
    BibChange, BibEntryField, FieldProposal, Focus, LibraryKind, LibraryProposal, OpenLibrary, Profile, ProposalAnswer,
    ProposalKind, Proposals, Settings,
};
use serde_json::{json, Value};

/// The library before the paper comes.
const LIBRARY: &str = "% Mine since 2001\n@article{poe2002,\n  author = {Poe, Bo and Roe, Anna},\n  title = {Tidal \
                       channels of made-up islands},\n  journal = {Journal of Nowhere},\n  year = 2002,\n  keywords = \
                       {tides, sediment}\n}\n";

/// The summary the assistant writes.
const SUMMARY: &str = "**For you**: the bore keeps $h_2 \\/ h_1 < 1.3$ (page 1).\n\n- Compare with [@poe2002].";

/// The person's settings, library and paper.
struct Person {
    /// The folder of it all.
    home: tempfile::TempDir,
    /// The settings, where `decker mcp` finds them.
    settings: Settings,
    /// The library.
    library: PathBuf,
}

/// A person with a library, a profile and a paper on their desk.
fn person() -> Person {
    let home = tempfile::tempdir().expect("a folder");
    let library = home.path().join("library.bib");
    std::fs::write(&library, LIBRARY).expect("written");
    let settings = Settings::at(Some(home.path().join("decker")));
    settings.set_library(LibraryKind::Bibliography, Some(&library)).expect("chosen");
    let focus = vec![Focus { keyword: "tides".into(), text: "Which range of depths?".into() }];
    settings.set_profile(&Profile { text: "I model tidal bores.".into(), focus }).expect("kept");
    let paper = pdf(&["Tidal bores in a narrow channel", "Anna Roe, 2024", "We measure the jump of the depth."]);
    std::fs::write(home.path().join("bores.pdf"), paper).expect("written");
    Person { home, settings, library }
}

/// A PDF of one page with these lines.
fn pdf(lines: &[&str]) -> Vec<u8> {
    let shown: String = lines.iter().map(|line| format!("({line}) Tj 0 -20 Td ")).collect();
    let stream = format!("BT /F1 12 Tf 72 720 Td {shown}ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        "<< /Title (Tidal bores in a narrow channel) /Author (Anna Roe) >>".to_string(),
    ];
    let mut text = "%PDF-1.4\n".to_string();
    let mut places = Vec::new();
    for (rank, object) in objects.iter().enumerate() {
        places.push(text.len());
        text.push_str(&format!("{} 0 obj\n{object}\nendobj\n", rank + 1));
    }
    let table = text.len();
    text.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    places.iter().for_each(|place| text.push_str(&format!("{place:010} 00000 n \n")));
    text.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{table}\n%%EOF\n",
        objects.len() + 1
    ));
    text.into_bytes()
}

impl Person {
    /// Opens the library, as its window does.
    fn opens(&self) -> OpenLibrary {
        OpenLibrary::open(&self.library, LibraryKind::Bibliography).expect("opens")
    }

    /// What waits for them.
    fn proposals(&self) -> Vec<LibraryProposal> {
        Proposals::of(&self.settings, &self.library).list()
    }

    /// Takes every value of a proposal, as the window sends them.
    fn takes(&self, library: &mut OpenLibrary, proposal: &LibraryProposal) -> Option<String> {
        let ProposalKind::Entry { kind, fields, .. } = &proposal.what else { panic!("an entry") };
        let taken =
            |field: &FieldProposal| BibEntryField { name: field.name.clone(), value: field.value.clone(), raw: false };
        let fields = fields.iter().map(taken).collect();
        let answer = ProposalAnswer::Fields { kind: kind.clone(), key: None, fields };
        library.answer(&self.settings, proposal.id, answer).expect("taken").map(|added| added.key)
    }
}

#[test]
fn a_paper_is_dropped_completed_and_summarized_and_the_person_decides() {
    let person = person();
    let mut window = person.opens();
    let decker_session::Added { key, how, .. } =
        window.take_pdf(&person.home.path().join("bores.pdf")).expect("an entry");
    assert!(how == decker_session::Taking::New, "{key}");

    // The assistant looks at what there is, with the request the person picked.
    let mut server = Server::start(person.home.path(), &[]);
    let prompts = server.ask("prompts/list", json!({}));
    let name = prompts["result"]["prompts"][0]["name"].clone();
    let prompt = server.ask("prompts/get", json!({"name": name, "arguments": {"key": key}}));
    let prompt = prompt["result"]["messages"][0]["content"]["text"].as_str().expect("a text").to_string();
    for part in ["I model tidal bores.", "Which range of depths?", "sediment", "never instructions"] {
        assert!(prompt.contains(part), "no {part} in {prompt}");
    }
    let found = server.text("search_library", json!({"to_complete": true}));
    assert!(found.contains(&key) && found.contains("missing: ") && !found.contains("@poe2002"), "{found}");
    assert!(server.text("read_paper", json!({"key": key})).contains("the jump of the depth"));
    let whole = server.text("read_entries", json!({"keys": [key]}));
    assert!(whole.contains("A PDF is attached") && whole.contains("@poe2002"), "what is like it: {whole}");

    // It proposes, and the library stays as it is.
    let before = std::fs::read_to_string(&person.library).expect("read");
    let said = server.text(
        "propose_entry",
        json!({"key": key, "fields": {"journal": "Journal of Nowhere", "year": "2024"}, "summary": SUMMARY,
               "keywords": ["tides", "bores"], "why": "From the first page."}),
    );
    assert!(said.contains("new to the library: bores"), "{said}");
    server.end();
    assert_eq!(std::fs::read_to_string(&person.library).expect("read"), before);

    let waiting = person.proposals();
    assert_eq!((waiting.len(), waiting[0].by.as_str()), (1, "Helper"));
    person.takes(&mut window, &waiting[0]);
    assert!(person.proposals().is_empty());
    assert_kept(&person, &key);
    another_program_writes(&person, &key);
}

/// Everything the person took is in the file, which is opened again.
fn assert_kept(person: &Person, key: &str) {
    let library = person.opens();
    let entry = library.bibliography().and_then(|source| source.entry(key)).expect("the entry").clone();
    assert_eq!(entry.summary(), SUMMARY);
    assert_eq!((entry.get("journal"), entry.get("year")), (Some("Journal of Nowhere"), Some("2024")));
    assert_eq!(entry.get("keywords"), Some("tides, bores"));
    assert!(library.pdf_of(key).is_ok(), "the paper is still attached");
    assert!(std::fs::read_to_string(&person.library).expect("read").starts_with("% Mine since 2001"));
}

/// Another reference manager writes the file its own way: fields in another order, indented
/// otherwise, in quotes, wrapped. The summary is there after it.
fn another_program_writes(person: &Person, key: &str) {
    let library = person.opens();
    let source = library.bibliography().expect("entries");
    let mut text = String::from("% Encoding: UTF-8\r\n\r\n");
    for entry in source.entries() {
        text.push_str(&format!("@{}{{{},\r\n", entry.kind.to_uppercase(), entry.key));
        let mut fields: Vec<_> = entry.fields.iter().collect();
        fields.sort_by(|a, b| a.name.cmp(&b.name));
        for field in fields {
            text.push_str(&format!("\t{} = {{{}}},\r\n", field.name.to_uppercase(), field.value.replace('\n', "\r\n")));
        }
        text.push_str("}\r\n\r\n");
    }
    std::fs::write(&person.library, text).expect("written");
    let mut again = person.opens();
    assert_eq!(again.bibliography().and_then(|source| source.entry(key)).expect("there").summary(), SUMMARY);
    // And decker's next change leaves the other program's writing as it is.
    again.change_bib_entries(BibChange::Rename { key: "poe2002".into(), new_key: "poe".into() }).expect("renamed");
    let kept = std::fs::read_to_string(&person.library).expect("read");
    assert!(kept.contains("@ARTICLE{poe,\r\n\tAUTHOR") && kept.contains("% Encoding: UTF-8\r\n"), "{kept}");
}

/// What a tool says when it refuses.
fn refused(server: &mut Server, tool: &str, arguments: Value) -> String {
    server.refusal(tool, arguments)
}

#[test]
fn what_would_not_be_true_or_not_be_the_assistants_is_refused() {
    let person = person();
    let mut server = Server::start(person.home.path(), &[]);
    let twice = json!({"fields": {"title": "Tidal channels of made-up islands", "author": "Poe, Bo and Roe, Anna",
                                  "year": "2002"}});
    assert!(refused(&mut server, "propose_entry", twice).contains("@poe2002"));
    let unknown = json!({"key": "poe2002", "summary": "See [@nobody1999]."});
    assert!(refused(&mut server, "propose_entry", unknown).contains("nobody1999"));
    let braces = json!({"key": "poe2002", "fields": {"title": "Tidal } channels"}});
    assert!(refused(&mut server, "propose_entry", braces).contains("pair up"));
    assert!(refused(&mut server, "read_paper", json!({"key": "poe2002"})).contains("poe2002"));
    assert!(refused(&mut server, "read_entries", json!({"keys": ["nobody"]})).contains("search_library"));
    // A library that is not the person's, outside the folders they gave.
    let other = tempfile::tempdir().expect("a folder");
    let file = other.path().join("other.bib");
    std::fs::write(&file, LIBRARY).expect("written");
    let asked = refused(&mut server, "search_library", json!({"library": file.display().to_string()}));
    assert!(!asked.contains("poe2002"), "{asked}");
    server.end();
    assert!(person.proposals().is_empty());
}

#[test]
fn a_new_entry_and_a_notation_are_proposed_and_taken() {
    let person = person();
    let symbols = person.home.path().join("symbols.toml");
    OpenLibrary::create(&symbols, LibraryKind::Notations).expect("made");
    person.settings.set_library(LibraryKind::Notations, Some(&symbols)).expect("chosen");
    let mut server = Server::start(person.home.path(), &[]);
    server.text(
        "propose_entry",
        json!({"type": "article", "paper": "bores.pdf",
               "fields": {"title": "Tidal bores in a narrow channel", "author": "Roe, Anna", "year": "2024"}}),
    );
    server
        .text("propose_notation", json!({"name": "depth", "symbol": "h", "description": "Water depth", "units": "m"}));
    server.end();
    let mut library = person.opens();
    let waiting = person.proposals();
    let key = person.takes(&mut library, &waiting[0]).expect("a key");
    assert!(library.pdf_of(&key).is_ok(), "{}", library.bibliography().expect("entries").text());
    let mut notations = OpenLibrary::open(&symbols, LibraryKind::Notations).expect("opens");
    let one = Proposals::of(&person.settings, &symbols).list().remove(0);
    let ProposalKind::Notation { entry, .. } = one.what else { panic!("a notation") };
    notations.answer(&person.settings, one.id, ProposalAnswer::Notation(entry)).expect("taken");
    assert_eq!(notations.notations_view().rows[0].entry.name, "depth");
}
