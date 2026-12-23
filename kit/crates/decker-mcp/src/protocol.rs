//! The Model Context Protocol, in its two forms.
//!
//! Since its revision of 2026-07-28 the protocol keeps no state: each request says in its
//! `_meta` which revision it speaks, which program sends it and what that program can do.
//! Before, a program first said this once, in a handshake (`initialize`), and most programs
//! still do. Both are served: a request that carries the revision is of the new form, and the
//! handshake sets the old one for the requests without it.
//!
//! Here are the forms of the messages. The order of things is in `server.rs`.

use serde_json::{json, Map, Value};

use crate::consent::{fit_name, Question};
use crate::outcome::Outcome;
use crate::rpc::{Failure, INVALID_PARAMS};
use crate::tools::{Tool, INSTRUCTIONS};

/// The revision without a handshake.
const CURRENT: &str = "2026-07-28";

/// The revisions with a handshake, the latest first.
const EARLIER: [&str; 2] = ["2025-11-25", "2025-06-18"];

/// The error for a revision this server does not speak.
const UNSUPPORTED_REVISION: i64 = -32022;

/// How long a program may keep the list of tools, in milliseconds: a day. It never changes
/// while a server runs.
const KEPT: u64 = 86_400_000;

/// The names of the fields of `_meta`.
const REVISION: &str = "io.modelcontextprotocol/protocolVersion";
/// See [`REVISION`].
const CLIENT: &str = "io.modelcontextprotocol/clientInfo";
/// See [`REVISION`].
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
/// See [`REVISION`].
const SERVER: &str = "io.modelcontextprotocol/serverInfo";
/// See [`REVISION`].
const SUBSCRIPTION: &str = "io.modelcontextprotocol/subscriptionId";

/// Which form of the protocol a request is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// Every request says all it needs.
    Alone,
    /// The program shook hands first.
    Handshake,
}

/// The program at the other end, as a request or the handshake describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// Which form it speaks.
    pub form: Form,
    /// Its name, as the person sees it in the Edit menu.
    pub name: String,
    /// Whether it can put a question to the person.
    pub asks: bool,
}

/// What this server is.
fn server_info() -> Value {
    json!({"name": "decker", "title": "decker", "version": env!("CARGO_PKG_VERSION")})
}

/// What this server can do. Its lists do not change, so there is no news of them.
fn capabilities() -> Value {
    json!({"tools": {}, "prompts": {}})
}

/// The name of a program from what it says of itself.
fn name_of(info: Option<&Value>) -> String {
    let field = |name: &str| info?.get(name)?.as_str().filter(|text| !text.trim().is_empty());
    fit_name(field("title").or_else(|| field("name")).unwrap_or_default())
}

/// Whether a program can ask the person to fill in a form. An empty description of the
/// ability means just that; one that names only addresses to visit does not.
fn asks(capabilities: Option<&Value>) -> bool {
    let Some(ability) = capabilities.and_then(|all| all.get("elicitation")) else { return false };
    ability.get("form").is_some() || ability.as_object().is_some_and(Map::is_empty)
}

/// The program of a request that says all it needs; `None` for a request of the other form.
///
/// # Errors
///
/// The error to answer when the revision is not one spoken here, or something is missing.
pub fn program_of(params: &Value) -> Result<Option<Program>, Failure> {
    let Some(meta) = params.get("_meta") else { return Ok(None) };
    let Some(revision) = meta.get(REVISION) else { return Ok(None) };
    if revision != CURRENT {
        let data = json!({"supported": supported(), "requested": revision});
        let message = format!("This revision of the protocol is not spoken here: {revision}.");
        return Err(Failure { code: UNSUPPORTED_REVISION, message, data: Some(data) });
    }
    let Some(capabilities) = meta.get(CAPABILITIES).filter(|value| value.is_object()) else {
        return Err(Failure::new(INVALID_PARAMS, format!("`_meta` must have `{CAPABILITIES}`.")));
    };
    Ok(Some(Program { form: Form::Alone, name: name_of(meta.get(CLIENT)), asks: asks(Some(capabilities)) }))
}

/// Every revision spoken.
fn supported() -> Vec<&'static str> {
    std::iter::once(CURRENT).chain(EARLIER).collect()
}

/// The answer to `server/discover`.
pub fn discovered() -> Value {
    complete(json!({
        // Those served without a handshake: the others are found by shaking hands.
        "supportedVersions": [CURRENT],
        "capabilities": capabilities(),
        "instructions": INSTRUCTIONS,
        "ttlMs": KEPT,
        "cacheScope": "public",
    }))
}

/// The program that shakes hands, and the answer to it.
///
/// # Errors
///
/// The error to answer when what it says of itself is missing.
pub fn shake(params: &Value) -> Result<(Program, Value), Failure> {
    let Some(asked) = params.get("protocolVersion").and_then(Value::as_str) else {
        return Err(Failure::new(INVALID_PARAMS, "`protocolVersion` is missing."));
    };
    // A revision that is not spoken is answered with one that is: the program then decides
    // whether to go on.
    let revision = EARLIER.into_iter().find(|known| *known == asked).unwrap_or(EARLIER[0]);
    let program = Program {
        form: Form::Handshake,
        name: name_of(params.get("clientInfo")),
        asks: asks(params.get("capabilities")),
    };
    let answer = json!({
        "protocolVersion": revision,
        "capabilities": capabilities(),
        "serverInfo": server_info(),
        "instructions": INSTRUCTIONS,
    });
    Ok((program, answer))
}

/// Marks a result as whole and says who gives it, as the form without a handshake wants.
fn complete(mut result: Value) -> Value {
    if let Some(fields) = result.as_object_mut() {
        fields.insert("resultType".into(), "complete".into());
        fields.insert("_meta".into(), json!({ SERVER: server_info() }));
    }
    result
}

/// A result in a form.
pub fn in_form(form: Form, result: Value) -> Value {
    match form {
        Form::Alone => complete(result),
        Form::Handshake => result,
    }
}

/// The answer to `tools/list`. It comes in one piece: there are few tools.
pub fn listed(form: Form, tools: &[Tool]) -> Value {
    kept(form, json!({"tools": tools.iter().map(Tool::listed).collect::<Vec<Value>>()}))
}

/// A list that a program may keep, in a form.
pub fn kept(form: Form, mut result: Value) -> Value {
    if form == Form::Alone {
        result["ttlMs"] = KEPT.into();
        result["cacheScope"] = "public".into();
    }
    in_form(form, result)
}

/// What a tool answered, as the answer to `tools/call`.
pub fn called(form: Form, outcome: &Outcome) -> Value {
    let mut content = Vec::new();
    if let Some(picture) = &outcome.picture {
        content.push(json!({"type": "image", "data": picture, "mimeType": "image/png"}));
    }
    // Data is given as text too, for the programs that pass only text on.
    let text = outcome.data.as_ref().map_or_else(|| outcome.text.clone(), Value::to_string);
    if !text.is_empty() || content.is_empty() {
        content.push(json!({"type": "text", "text": text}));
    }
    let mut result = json!({"content": content, "isError": outcome.refused});
    if let Some(data) = &outcome.data {
        result["structuredContent"] = data.clone();
    }
    in_form(form, result)
}

/// The words of the two ways to say yes.
const ONCE: &str = "Yes, this time";
/// See [`ONCE`].
const WHILE_RUNNING: &str = "Yes, until this program ends";

/// A question for the person, as the program is asked to put it.
pub fn asked(question: &Question) -> Value {
    json!({
        "mode": "form",
        "message": question.sentence,
        "requestedSchema": {
            "type": "object",
            "properties": {"allow": {"type": "string", "title": "Allow it?", "enum": [ONCE, WHILE_RUNNING]}},
            "required": ["allow"],
        },
    })
}

/// The answer to `tools/call` that asks the person first: the program calls again with the
/// answer and with `ticket`.
pub fn input_required(question: &Question, ticket: &str) -> Value {
    let mut result = complete(json!({
        "inputRequests": {"permission": {"method": "elicitation/create", "params": asked(question)}},
        "requestState": ticket,
    }));
    result["resultType"] = "input_required".into();
    result
}

/// What the person said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// Yes, this time.
    Once,
    /// Yes, for as long as the server runs.
    WhileRunning,
    /// No, or nothing.
    No,
}

/// Reads the answer to a question. Whatever is not plainly a yes is a no.
pub fn said(answer: Option<&Value>) -> Said {
    let Some(answer) = answer.filter(|answer| answer["action"] == "accept") else { return Said::No };
    match answer["content"]["allow"].as_str() {
        Some(ONCE) => Said::Once,
        Some(WHILE_RUNNING) => Said::WhileRunning,
        _ => Said::No,
    }
}

/// The news that a subscription is taken: to nothing, since nothing here changes.
pub fn subscribed(id: &Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "notifications/subscriptions/acknowledged",
        "params": {"_meta": {SUBSCRIPTION: id}, "notifications": {}},
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parameters of a request that says all it needs.
    fn params(revision: &str, capabilities: &Value) -> Value {
        json!({"_meta": {REVISION: revision, CAPABILITIES: capabilities, CLIENT: {"name": "helper"}}})
    }

    #[test]
    fn a_request_says_who_sends_it() {
        let program = program_of(&params(CURRENT, &json!({"elicitation": {}}))).expect("read").expect("a program");
        assert_eq!(program, Program { form: Form::Alone, name: "helper".into(), asks: true });
        let program = program_of(&params(CURRENT, &json!({"elicitation": {"url": {}}}))).expect("read");
        assert!(!program.expect("a program").asks);
        assert_eq!(program_of(&json!({})), Ok(None));
    }

    #[test]
    fn another_revision_is_refused_with_those_spoken() {
        let failure = program_of(&params("1900-01-01", &json!({}))).expect_err("refused");
        assert_eq!(failure.code, UNSUPPORTED_REVISION);
        assert_eq!(failure.data.expect("details")["supported"][0], CURRENT);
        let without = json!({"_meta": {REVISION: CURRENT}});
        assert_eq!(program_of(&without).expect_err("refused").code, INVALID_PARAMS);
    }

    #[test]
    fn only_a_plain_yes_is_a_yes() {
        assert_eq!(said(Some(&json!({"action": "accept", "content": {"allow": ONCE}}))), Said::Once);
        assert_eq!(said(Some(&json!({"action": "decline", "content": {"allow": ONCE}}))), Said::No);
        assert_eq!(said(Some(&json!({"action": "accept"}))), Said::No);
        assert_eq!(said(Some(&json!({"action": "accept", "content": {"allow": true}}))), Said::No);
        assert_eq!(said(None), Said::No);
    }
}
