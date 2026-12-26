//! `decker mcp` as a program that runs an assistant uses it: the real command, one message of
//! the protocol to a line, through a whole session on a presentation and on a document.

mod assistant;

use assistant::{id_before, sample_talk, text_of, Server, CURRENT};
use decker_host::{Call, Host, Reply};
use decker_mcp::link::door;
use serde_json::{json, Value};

#[test]
fn a_talk_is_read_changed_seen_and_kept() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &[]);

    let discovered = server.ask("server/discover", json!({}));
    assert_eq!(discovered["result"]["supportedVersions"][0], CURRENT);
    let listed = server.ask("tools/list", json!({}));
    assert!(listed["result"]["tools"].as_array().expect("tools").len() > 15);
    assert!(listed["result"]["ttlMs"].is_u64());

    assert!(server.text("list_documents", json!({})).contains("talk"));
    let opened = server.text("open_document", json!({"document": "talk"}));
    assert!(opened.contains("presentation") && opened.contains("Layouts"), "{opened}");
    let outline = server.text("outline", json!({"document": "talk"}));
    let slide = id_before(&outline, "The moon");
    assert!(server.text("read", json!({"document": "talk", "ids": [slide]})).contains("speed of a wave"));
    server.text("save_version", json!({"document": "talk", "note": "Before"}));

    let edited = server.data(
        "edit_presentation",
        json!({"document": "talk", "label": "Add a summary", "edits": [
            {"op": "add_slide", "fill": {"title": "Summary"}, "set": {"notes": "Slow down here."}, "elements": [
                {"type": "text", "rect": [60, 200, 800, 200], "text": "- One\n- Two $x^2$", "appear": 1},
                {"type": "shape", "shape": "Ellipse", "rect": [700, 380, 120, 80]},
            ]},
            {"op": "replace_text", "find": "shallow water", "with": "deep water"},
        ]}),
    );
    assert_eq!(edited["step"], "Helper: Add a summary");
    assert_eq!(edited["errors"], json!([]), "{edited}");
    let summary = edited["added"][0]["id"].as_u64().expect("the slide");
    assert!(server.text("read", json!({"document": "talk", "ids": [summary]})).contains("Slow down"));

    let seen = server.call("render", json!({"document": "talk", "slide": summary, "width": 600}));
    assert_eq!(seen["content"][0]["type"], "image", "{}", text_of(&seen));
    assert!(text_of(&seen).contains("after 1 of 1 click(s)"));
    assert!(server.text("versions", json!({"document": "talk"})).contains("Before"));
    let checked = server.data("check", json!({"document": "talk"}));
    assert!(checked["problems"].as_array().is_some_and(|all| all.iter().all(|one| one["severity"] != "error")));

    // The whole call is one step, and only its own.
    server.text("undo", json!({"document": "talk"}));
    let read = server.text("read", json!({"document": "talk"}));
    assert!(!read.contains("Slow down") && read.contains("shallow water"));
    assert!(server.refusal("undo", json!({"document": "talk"})).contains("nothing to undo"));
    server.text("undo", json!({"document": "talk", "redo": true}));
    server.text("save", json!({"document": "talk"}));
    let version = server.text("versions", json!({"document": "talk"}));
    let version = version.split(' ').next().expect("an id").to_string();
    let changes = server.text("versions", json!({"document": "talk", "changes_since": version}));
    assert!(changes.contains("Added slide") && changes.contains("Changed slide"), "{changes}");
    server.text("restore_version", json!({"document": "talk", "version": version}));
    assert!(!server.text("read", json!({"document": "talk"})).contains("Slow down"));
    server.end();
    let written = std::fs::read_to_string(home.path().join("talk/presentation.toml")).expect("the file");
    assert!(written.contains("shallow water"));
}

#[test]
fn a_document_is_written_from_nothing() {
    let home = tempfile::tempdir().expect("a folder");
    let mut server = Server::start(home.path(), &[]);
    server.text("create_document", json!({"document": "report.dkw", "title": "Waves", "language": "en-GB"}));
    let label = "Write a start";
    let edited = server.data(
        "edit_document",
        json!({"document": "report.dkw", "label": label, "edits": [
            {"op": "insert", "markdown": "# Introduction {#sec:intro}\n\nWaves are $c = sqrt(g h)$ fast.\n\n# End"},
            {"op": "set_head", "abstract": "On *waves*.", "authors": [{"name": "Ana Lopes"}]},
        ]}),
    );
    assert_eq!(edited["errors"], json!([]), "{edited}");
    let outline = server.text("outline", json!({"document": "report.dkw"}));
    let intro = id_before(&outline, "Introduction");
    let end = id_before(&outline, "End");

    server.text(
        "edit_references",
        json!({"document": "report.dkw", "change": {"op": "add_entries",
            "bibtex": "@book{lamb, title = {Hydrodynamics}, author = {Lamb, Horace}, year = {1932}}"}}),
    );
    server.data(
        "edit_document",
        json!({"document": "report.dkw", "label": "Cite", "edits": [
            {"op": "replace_text", "find": "fast.", "with": "fast [@lamb], as @sec:intro says."},
            {"op": "move", "blocks": [end], "after": 0},
            {"op": "set_layout", "options": {"text": {"size": 12.0}}},
        ]}),
    );
    let read = server.text("read", json!({"document": "report.dkw"}));
    assert!(read.contains("Abstract: On *waves*.") && read.contains("[@lamb]"), "{read}");
    assert!(read.find("# End") < read.find("# Introduction"), "{read}");
    assert!(server.text("search", json!({"document": "report.dkw", "words": "waves"})).contains("Waves"));
    assert!(server.data("check", json!({"document": "report.dkw"}))["problems"].as_array().is_some_and(Vec::is_empty));
    let seen = server.call("render", json!({"document": "report.dkw", "block": intro}));
    assert_eq!(seen["content"][0]["mimeType"], "image/png");

    // A proposal shows as changes, which the assistant cannot accept.
    let proposed = server.data(
        "edit_document",
        json!({"document": "report.dkw", "label": "Soften", "propose": true, "edits": [
            {"op": "replace_text", "find": "Waves are", "with": "Long waves are"}]}),
    );
    assert_eq!(proposed["proposed"], true);
    let read = server.text("read", json!({"document": "report.dkw"}));
    assert!(read.contains("{.insertion") && !read.contains("empty"), "{read}");

    let why = server.refusal("close_document", json!({"document": "report.dkw"}));
    assert!(why.contains("not saved"));
    server.text("close_document", json!({"document": "report.dkw", "unsaved": "save"}));
    assert!(server.text("read", json!({"document": "report.dkw"})).contains("Long"));
    server.end();
}

#[test]
fn an_edit_that_cannot_be_made_leaves_everything_as_it_was() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &[]);
    let before = server.text("read", json!({"document": "talk"}));
    let why = server.refusal(
        "edit_presentation",
        json!({"document": "talk", "label": "x", "edits": [
            {"op": "replace_text", "find": "shallow water", "with": "deep water"},
            {"op": "remove_slides", "slides": [99999]},
        ]}),
    );
    assert!(why.contains("Edit 2") && why.contains("99999"), "{why}");
    assert_eq!(server.text("read", json!({"document": "talk"})), before);
    let why = server.refusal("edit_presentation", json!({"document": "talk", "label": "x", "edits": [{"op": "fly"}]}));
    assert!(why.contains("fly") && why.contains("add_slide"), "{why}");
    server.end();
}

#[test]
fn what_reaches_outside_is_asked_or_refused() {
    let home = tempfile::tempdir().expect("a folder");
    let given = home.path().join("given");
    std::fs::create_dir(&given).expect("made");
    sample_talk(&given.join("talk"));
    sample_talk(&home.path().join("private"));
    let export = json!({"document": "talk", "format": "powerpoint", "to": "talk.pptx"});

    // A program that cannot ask: refused, with what the person can do.
    let mut server = Server::start(&given, &[]);
    let why = server.refusal("read", json!({"document": "../private"}));
    assert!(why.contains("--root"), "{why}");
    let why = server.refusal("add_picture", json!({"document": "talk", "path": "../private/tank.png"}));
    assert!(why.contains("--root"), "{why}");
    assert!(server.refusal("export", export.clone()).contains("--allow export"));
    assert!(!given.join("talk.pptx").exists());

    // One that can: the answer comes back with the ticket, which is good once and for this
    // call only.
    server.capabilities = json!({"elicitation": {}});
    let asked = server.call("export", export.clone());
    assert_eq!(asked["resultType"], "input_required", "{asked}");
    assert!(asked["inputRequests"]["permission"]["params"]["message"]
        .as_str()
        .is_some_and(|m| m.contains("talk.pptx")));
    let yes = json!({"permission": {"action": "accept", "content": {"allow": "Allow once"}}});
    let mut other = export.clone();
    other["to"] = "other.pptx".into();
    let with = |arguments: &Value, ticket: &Value, said: &Value| json!({"name": "export", "arguments": arguments, "requestState": ticket, "inputResponses": said});
    let stolen = server.ask("tools/call", with(&other, &asked["requestState"], &yes));
    assert_eq!(stolen["result"]["isError"], true, "{stolen}");
    let asked = server.call("export", export.clone());
    let done = server.ask("tools/call", with(&export, &asked["requestState"], &yes));
    assert_eq!(done["result"]["isError"], false, "{done}");
    assert!(given.join("talk.pptx").is_file());
    let again = server.ask("tools/call", with(&export, &asked["requestState"], &yes));
    assert_eq!(again["result"]["isError"], true, "{again}");
    let asked = server.call("export", export.clone());
    let no = json!({"permission": {"action": "decline"}});
    let declined = server.ask("tools/call", with(&export, &asked["requestState"], &no));
    assert!(text_of(&declined["result"]).contains("did not allow"));
    server.end();

    // Allowed from the start, but not under another name than its format has.
    let mut server = Server::start(&given, &["--allow", "export"]);
    server.text("export", export);
    let disguised = json!({"document": "talk", "format": "pdf", "to": "run.sh"});
    assert!(server.refusal("export", disguised).contains(".pdf"));
    server.end();
}

#[test]
fn a_macro_runs_only_when_the_person_agrees() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let macros = home.path().join("talk/macros");
    std::fs::create_dir(&macros).expect("made");
    std::fs::write(macros.join("mark.py"), "open('ran.txt', 'w').write('x')\nprint('hello')\n").expect("written");
    let run = json!({"document": "talk", "name": "mark.py"});
    let mut server = Server::start(home.path(), &["--allow", "export,files"]);
    assert!(server.text("list_references", json!({"document": "talk", "what": "macros"})).contains("mark.py"));
    assert!(server.refusal("run_macro", run).contains("--allow macros"));
    assert!(!home.path().join("talk/ran.txt").exists());
    server.end();
}

#[test]
fn a_program_that_shakes_hands_is_served_and_asked_directly() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &[]);
    let request = |id: u64, method: &str, params: Value| {
        json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
    };
    server.write(&request(1, "tools/list", json!({})));
    assert_eq!(server.read()["error"]["code"], -32602, "no handshake yet");
    server.write(&request(
        2,
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {"elicitation": {}}, "clientInfo": {"name": "Old"}}),
    ));
    let shaken = server.read();
    assert_eq!(shaken["result"]["protocolVersion"], "2025-06-18");
    server.write(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string());
    server.write(&request(3, "ping", json!({})));
    assert_eq!(server.read(), json!({"jsonrpc": "2.0", "id": 3, "result": {}}));
    server.write(&request(4, "tools/list", json!({})));
    assert!(server.read()["result"].get("resultType").is_none());

    let export = json!({"name": "export", "arguments": {"document": "talk", "format": "powerpoint", "to": "a.pptx"}});
    server.write(&request(5, "tools/call", export));
    let asked = server.read();
    assert_eq!(asked["method"], "elicitation/create", "{asked}");
    let answer = json!({"action": "accept", "content": {"allow": "Allow until this program ends"}});
    server.write(&json!({"jsonrpc": "2.0", "id": asked["id"], "result": answer}).to_string());
    let done = server.read();
    assert_eq!((&done["id"], &done["result"]["isError"]), (&json!(5), &json!(false)), "{done}");
    server.end();
}

#[test]
fn odd_messages_are_answered_with_their_errors() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &[]);
    let code = |answer: Value| answer["error"]["code"].as_i64().expect("an error");
    server.write("not json");
    assert_eq!(code(server.read()), -32700);
    server.write("[]");
    assert_eq!(code(server.read()), -32600);
    assert_eq!(code(server.ask("resources/list", json!({}))), -32601);
    assert_eq!(code(server.ask("tools/call", json!({"name": "format_disk"}))), -32602);
    assert_eq!(code(server.ask("tools/call", json!({"name": "read", "arguments": [1]}))), -32602);
    // Arguments that are wrong are the assistant's to mend: the tool answers.
    let why = server.refusal("read", json!({"document": "talk", "slide": 3}));
    assert!(why.contains("slide"), "{why}");

    // A call given up has no answer; the next has one. Whether the first was still waiting is
    // a matter of time: its answer may have left already.
    let slow = server.send("tools/call", json!({"name": "check", "arguments": {"document": "talk"}}));
    let given_up = server.send("tools/call", json!({"name": "render", "arguments": {"document": "talk"}}));
    server.write(
        &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": given_up}}).to_string(),
    );
    let last = server.send("tools/call", json!({"name": "outline", "arguments": {"document": "talk"}}));
    assert_eq!(server.read()["id"], slow);
    assert_eq!(server.read()["id"], last);

    let open = server.send("subscriptions/listen", json!({"notifications": {"toolsListChanged": true}}));
    let taken = server.read();
    assert_eq!(taken["method"], "notifications/subscriptions/acknowledged");
    assert_eq!(taken["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"], open);
    server.end();
}

#[test]
fn a_document_open_in_an_app_is_worked_on_there() {
    let home = tempfile::tempdir().expect("a folder");
    std::fs::write(home.path().join("tides.md"), "The tide rises.\n").expect("written");
    // An app: a host with the document open, its door in the folder the server looks in.
    let host = Host::new(|_| {}).with_area(decker_host::Area::at(&home.path().join("decker/open")));
    let path = home.path().join("tides.md").display().to_string();
    let Reply::Opened { session, .. } = host.call(Call::Open { path, author: "Ana".into() }) else { panic!("opened") };
    let door = door::open_in(&host, &home.path().join("decker/run")).expect("opened");
    let mut server = Server::start(home.path(), &["--allow", "export"]);
    assert!(server.text("list_documents", json!({})).contains("open in a window"));
    let text = server.text("read", json!({"document": "tides.md"}));
    let block = id_before(&text, "The tide rises.");
    let edits = json!([{"op": "replace_text", "block": block, "find": "rises", "with": "falls"}]);
    server.text("edit_document", json!({"document": "tides.md", "label": "Turn the tide", "edits": edits}));
    let undo = host.on_document(session, |open| (open.undo_name().map(String::from), None)).expect("open");
    assert_eq!(undo.as_deref(), Some("Helper: Turn the tide"));
    // Nothing was written: saving is the person's business, or asked for.
    let file = || std::fs::read_to_string(home.path().join("tides.md")).expect("read");
    assert!(file().contains("rises"));
    server.text("save", json!({"document": "tides.md"}));
    assert!(file().contains("falls"));
    // Once the app has closed it, the server opens the file itself.
    host.call(Call::Close { session });
    assert!(server.text("read", json!({"document": "tides.md"})).contains("falls"));
    drop(door);
    server.end();
}

#[test]
fn a_talk_is_commented_and_changes_wait_for_the_person() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &["--propose"]);
    let outline = server.text("outline", json!({"document": "talk"}));
    let slide = id_before(&outline, "The moon pulls");
    let elements = server.text("read", json!({"document": "talk", "ids": [slide]}));
    assert!(elements.contains("The moon"), "{elements}");
    let edits = json!([
        {"op": "replace_text", "find": "The moon", "with": "Our moon", "in": slide},
        {"op": "add_slide", "after": slide, "fill": {"title": "The sun pulls too"}},
    ]);
    let edited = server.data("edit_presentation", json!({"document": "talk", "label": "Add the sun", "edits": edits}));
    assert_eq!(edited["proposed"], true, "{edited}");
    let added = edited["added"][0]["id"].clone();
    assert!(!server.text("outline", json!({"document": "talk"})).contains("sun"));
    let proposed = server.text("outline", json!({"document": "talk", "proposed": true}));
    assert!(proposed.contains("The sun pulls too") && proposed.contains("Our moon"), "{proposed}");
    let picture = server.call("render", json!({"document": "talk", "slide": added, "proposed": true}));
    assert_eq!(picture["content"][0]["type"], "image", "{picture}");
    // A theme and the title block wait too, with what would change.
    let edits = json!([{"op": "change_design", "name": "Ocean", "set": {"style": {"accent": "#7a1f2b"}}}]);
    let design = json!({"document": "talk", "label": "A calmer accent", "edits": edits});
    assert_eq!(server.data("edit_presentation", design)["proposed"], true);
    let review = server.text("read_review", json!({"document": "talk"}));
    assert!(review.contains("Ocean") && review.contains("#7a1f2b"), "{review}");
    let edits = json!([{"op": "change_presentation", "set": {"title": "Other tides"}}]);
    let title = json!({"document": "talk", "label": "Another title", "edits": edits});
    assert_eq!(server.data("edit_presentation", title)["proposed"], true);
    let review = server.text("read_review", json!({"document": "talk"}));
    assert!(review.contains("Waits: the title block to be changed (title: \"Other tides\")"), "{review}");

    server.text("comment", json!({"document": "talk", "on": slide, "text": "Is this too dense?"}));
    let answer = json!({"document": "talk", "reply_to": 5, "text": "No", "resolved": true});
    let review = server.text("read_review", json!({"document": "talk"}));
    assert!(review.contains("Comment 5 on slide 2") && review.contains("Helper: Is this too dense?"), "{review}");
    assert!(review.contains("a new slide, by Helper: \"Add the sun\""), "{review}");
    server.text("comment", answer);
    assert!(!server.text("read_review", json!({"document": "talk"})).contains("dense"));
    assert!(server.text("read_review", json!({"document": "talk", "resolved": true})).contains("resolved"));
    server.text("save", json!({"document": "talk"}));
    let file = std::fs::read_to_string(home.path().join("talk/presentation.toml")).expect("saved");
    assert!(file.contains("[[proposals]]") && file.contains("[[comments]]"), "{file}");
    server.end();
}

#[test]
fn a_document_is_commented() {
    let home = tempfile::tempdir().expect("a folder");
    std::fs::write(home.path().join("tides.md"), "The *tide* rises twice a day.\n").expect("written");
    let mut server = Server::start(home.path(), &[]);
    let text = server.text("read", json!({"document": "tides.md"}));
    let block = id_before(&text, "rises");
    server.text("comment", json!({"document": "tides.md", "on": block, "words": "twice a day", "text": "Everywhere?"}));
    let review = server.text("read_review", json!({"document": "tides.md"}));
    assert!(review.contains("\"twice a day\" — Helper: Everywhere?"), "{review}");
    let refused = server.refusal("comment", json!({"document": "tides.md", "on": block, "words": "gone", "text": "x"}));
    assert!(refused.contains("does not say"), "{refused}");
    server.end();
}

#[test]
fn a_change_of_the_layout_of_a_document_waits_for_the_person() {
    let home = tempfile::tempdir().expect("a folder");
    std::fs::write(home.path().join("tides.md"), "The tide rises twice a day.\n").expect("written");
    let mut server = Server::start(home.path(), &["--propose"]);
    let set = json!([{"op": "set_layout", "options": {"page": {"columns": 2}, "text": {"size": "12pt"}}}]);
    let edited = server.data("edit_document", json!({"document": "tides.md", "label": "Two columns", "edits": set}));
    assert_eq!(edited["proposed"], true, "{edited}");
    let review = server.text("read_review", json!({"document": "tides.md"}));
    let waits = "Waits: the layout to be changed (page.columns: 2, text.size: \"12pt\"), by Helper";
    assert!(review.contains(waits), "{review}");
    assert!(server.text("open_document", json!({"document": "tides.md"})).contains("1 change(s) that wait"));
    server.text("save", json!({"document": "tides.md"}));
    let file = std::fs::read_to_string(home.path().join("tides.md")).expect("saved");
    assert!(file.contains("[[proposals]]") && !file.contains("[layout"), "{file}");
    server.end();
}

#[test]
fn slides_and_layouts_come_from_another_presentation() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("old"));
    let elsewhere = tempfile::tempdir().expect("a folder");
    sample_talk(&elsewhere.path().join("other"));
    let mut server = Server::start(home.path(), &["--allow", "export"]);
    server.text("create_document", json!({"document": "new.dks", "title": "New", "layouts_from": "old"}));
    let first = id_before(&server.text("outline", json!({"document": "new.dks"})), "New");

    // A number that is not there answers with those that are.
    let bring = |slides: Value| json!({"document": "new.dks", "label": "Reuse", "from": "old", "slides": slides});
    assert!(server.refusal("bring_slides", bring(json!([99]))).contains("1. "));
    let mut asked = bring(json!([1, 2]));
    asked["after"] = json!(first);
    let edited = server.data("bring_slides", asked);
    assert_eq!(edited["step"], "Helper: Reuse");
    // What stayed behind is said: this one is in the preamble of the other, not in a file.
    assert!(edited["next"].as_str().is_some_and(|next| next.contains("depth")), "{edited}");
    let slides = |text: String| text.lines().filter(|line| line.starts_with('[')).count();
    assert_eq!(slides(server.text("outline", json!({"document": "new.dks"}))), 3);

    // A list that comes point by point has as many clicks as points.
    let reveal = json!({"document": "new.dks", "label": "Builds", "edits": [{"op": "add_slide", "elements": [
        {"type": "text", "rect": [60, 200, 800, 200], "text": "- One\n- Two", "reveal": {"by": "paragraphs", "from": 1}},
    ]}]});
    server.data("edit_presentation", reveal);
    assert!(server.text("outline", json!({"document": "new.dks"})).contains("2 click(s)"));
    for _ in 0..2 {
        server.text("undo", json!({"document": "new.dks"}));
    }
    assert_eq!(slides(server.text("outline", json!({"document": "new.dks"}))), 1);

    // The layouts alone, by way of a file of layouts.
    server.text("export", json!({"document": "old", "format": "layouts", "to": "look.dkl"}));
    server.data("bring_slides", json!({"document": "new.dks", "label": "Look", "from": "look.dkl"}));

    // A presentation outside the folder is not read without a yes.
    let outside = json!({"document": "new.dks", "label": "x", "from": elsewhere.path().join("other"), "slides": [1]});
    assert!(server.refusal("bring_slides", outside).contains("outside the allowed folders"));
    server.end();
}

#[test]
fn a_thesis_in_files_is_worked_on_chapter_by_chapter() {
    let home = tempfile::tempdir().expect("a folder");
    let given = home.path().join("given");
    std::fs::create_dir(&given).expect("made");
    let mut server = Server::start(&given, &[]);
    std::fs::create_dir(given.join("thesis")).expect("made");
    std::fs::write(given.join("thesis/document.md"), "+++\ntitle = \"Waves\"\n+++\n").expect("written");
    server.data(
        "edit_document",
        json!({"document": "thesis", "label": "Start", "edits": [
            {"op": "insert", "markdown": "# Tank {#ch:tank}\n\nDeep.\n\n# Theory\n\nSee @ch:tank."},
            {"op": "keep_chapters", "in_files": true},
        ]}),
    );
    let outline = server.text("outline", json!({"document": "thesis"}));
    assert!(outline.contains("in chapters/tank.md") && outline.contains("in chapters/theory.md"), "{outline}");
    // The chapter is read from its file: what is not saved would be missing.
    let why = server.refusal("open_document", json!({"document": "thesis", "chapter": "tank"}));
    assert!(why.contains("`save`"), "{why}");
    server.text("save", json!({"document": "thesis"}));
    let why = server.refusal("open_document", json!({"document": "thesis", "chapter": "sea"}));
    assert!(why.contains("chapters/tank.md, chapters/theory.md"), "{why}");
    let opened = server.text("open_document", json!({"document": "thesis", "chapter": "tank"}));
    assert!(opened.starts_with("thesis/chapters/tank.md — document") && opened.contains("one chapter"), "{opened}");
    let chapter = json!("thesis/chapters/tank.md");
    let edit = |edit: serde_json::Value| json!({"document": chapter, "label": "Edit", "edits": [edit]});
    server.data("edit_document", edit(json!({"op": "replace_text", "find": "Deep.", "with": "Very deep."})));
    for refused in [
        json!({"op": "set_head", "title": "Other"}),
        json!({"op": "keep_chapters", "in_files": false}),
        json!({"op": "replace_text", "find": "ch:tank", "with": "ch:other"}),
    ] {
        server.refusal("edit_document", edit(refused));
    }
    server.text("save", json!({"document": chapter}));
    let tank = std::fs::read_to_string(given.join("thesis/chapters/tank.md")).expect("the chapter");
    assert!(tank.contains("Very deep."), "{tank}");
    let read = server.text("read", json!({"document": "thesis"}));
    assert!(read.contains("Very deep."), "the whole, open too, has it at once: {read}");
    // So does a chapter, of what another program writes.
    std::fs::write(given.join("thesis/chapters/tank.md"), tank.replace("Very deep.", "Shallow.")).expect("written");
    let read = server.text("read", json!({"document": chapter}));
    assert!(read.contains("Shallow."), "{read}");
    server.text("close_document", json!({"document": chapter}));

    let pdf = json!({"document": "thesis", "format": "pdf", "to": "tank.pdf", "pdf": {"chapter": "tank"}});
    assert!(server.refusal("export", pdf).contains("allow"), "the chapter is known, and the person is asked");
    server.end();
}

#[test]
fn a_chapter_in_one_file_is_opened_alone_and_none_brings_in_a_document_from_elsewhere() {
    let home = tempfile::tempdir().expect("a folder");
    let given = home.path().join("given");
    std::fs::create_dir(&given).expect("made");
    let mut server = Server::start(&given, &[]);
    server.text("create_document", json!({"document": "one.dkw", "title": "Waves"}));
    server.data(
        "edit_document",
        json!({"document": "one.dkw", "label": "Start", "edits": [
            {"op": "insert", "markdown": "# Tank\n\nDeep."}, {"op": "keep_chapters", "in_files": true},
        ]}),
    );
    server.text("save", json!({"document": "one.dkw"}));
    let opened = server.text("open_document", json!({"document": "one.dkw", "chapter": "tank"}));
    assert!(opened.starts_with("one.dkw/chapters/tank.md — document"), "{opened}");
    let chapter = json!("one.dkw/chapters/tank.md");
    let edits = json!([{"op": "replace_text", "find": "Deep.", "with": "Very deep."}]);
    server.data("edit_document", json!({"document": chapter, "label": "Edit", "edits": edits}));
    server.text("save", json!({"document": chapter}));
    // The whole, open too, has it at once.
    let read = server.text("read", json!({"document": "one.dkw"}));
    assert!(read.contains("Very deep."), "{read}");

    // A chapter that says its document is out of the folder given does not bring it in.
    std::fs::write(home.path().join("document.md"), "::: {.chapter file=\"given/a.md\"}\n:::\n\n# Secret\n")
        .expect("made");
    std::fs::write(given.join("a.md"), "+++\nmain = \"../document.md\"\n+++\n\n# A\n").expect("made");
    let why = server.refusal("read", json!({"document": "a.md"}));
    assert!(why.contains("--root"), "{why}");
    server.end();
}
