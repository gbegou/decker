//! One message of the protocol: a line of JSON, as JSON-RPC 2.0 writes it.
//!
//! A line is a request (it has an id and wants an answer), a notification (it has none), or
//! the answer to something this server asked. Anything else is answered with an error that
//! says what is wrong with it.

use serde_json::{json, Value};

/// The text is not JSON.
pub const PARSE_ERROR: i64 = -32700;
/// The JSON is not a message.
pub const INVALID_REQUEST: i64 = -32600;
/// The method is not one of this server.
pub const METHOD_NOT_FOUND: i64 = -32601;
/// The parameters are not those of the method.
pub const INVALID_PARAMS: i64 = -32602;

/// What a line holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Something to answer.
    Request {
        /// What the answer must repeat: a string or a whole number.
        id: Value,
        /// What is asked.
        method: String,
        /// With what.
        params: Value,
    },
    /// Something to know.
    Notification {
        /// What happened.
        method: String,
        /// The details.
        params: Value,
    },
    /// The answer to a question of this server.
    Response {
        /// The id of the question.
        id: Value,
        /// The answer; `None` when the program could not ask.
        result: Option<Value>,
    },
}

/// Why something cannot be answered: the code and the words of an error.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    /// The number JSON-RPC gives this kind of failure: [`INVALID_PARAMS`] and the like.
    pub code: i64,
    /// What is wrong, in words.
    pub message: String,
    /// Details for the program.
    pub data: Option<Value>,
}

impl Failure {
    /// A failure without details.
    pub fn new(code: i64, message: impl Into<String>) -> Failure {
        Failure { code, message: message.into(), data: None }
    }
}

/// Reads a line. An error comes with the id it answers, when there is one to read.
pub fn read(line: &[u8]) -> Result<Message, (Option<Value>, Failure)> {
    let value: Value = serde_json::from_slice(line)
        .map_err(|error| (None, Failure::new(PARSE_ERROR, format!("This is not JSON: {error}."))))?;
    let Value::Object(mut fields) = value else {
        let what =
            if value.is_array() { "Several messages in one line are not taken" } else { "This is not a message" };
        return Err((None, Failure::new(INVALID_REQUEST, format!("{what}: write one JSON object to a line."))));
    };
    let id = fields.remove("id");
    // A whole number or a string; `null` is no id.
    let good = |id: &Value| id.is_string() || id.is_i64() || id.is_u64();
    if id.as_ref().is_some_and(|id| !good(id)) {
        return Err((None, Failure::new(INVALID_REQUEST, "The id must be a string or a whole number.")));
    }
    if fields.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err((id, Failure::new(INVALID_REQUEST, "The field `jsonrpc` must be \"2.0\".")));
    }
    let params = fields.remove("params").unwrap_or_else(|| json!({}));
    match (fields.remove("method"), id) {
        (Some(Value::String(method)), Some(id)) => Ok(Message::Request { id, method, params }),
        (Some(Value::String(method)), None) => Ok(Message::Notification { method, params }),
        (None, Some(id)) if fields.contains_key("result") || fields.contains_key("error") => {
            Ok(Message::Response { id, result: fields.remove("result") })
        }
        (_, id) => Err((id, Failure::new(INVALID_REQUEST, "The message has no method."))),
    }
}

/// An answer.
pub fn answer(id: &Value, result: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// An error in the place of an answer. Without an id it is about a line that could not be
/// read.
pub fn failure(id: Option<&Value>, failure: &Failure) -> Value {
    let mut error = json!({"code": failure.code, "message": failure.message});
    if let Some(data) = &failure.data {
        error["data"] = data.clone();
    }
    json!({"jsonrpc": "2.0", "id": id, "error": error})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The code a line is refused with.
    fn refused(line: &str) -> i64 {
        read(line.as_bytes()).expect_err(line).1.code
    }

    #[test]
    fn lines_are_told_apart() {
        let read = |line: &str| read(line.as_bytes()).expect(line);
        assert!(matches!(read(r#"{"jsonrpc":"2.0","id":1,"method":"a"}"#), Message::Request { .. }));
        assert!(matches!(read(r#"{"jsonrpc":"2.0","method":"a","params":{}}"#), Message::Notification { .. }));
        assert!(matches!(read(r#"{"jsonrpc":"2.0","id":"x","result":{}}"#), Message::Response { result: Some(_), .. }));
        assert!(matches!(read(r#"{"jsonrpc":"2.0","id":"x","error":{}}"#), Message::Response { result: None, .. }));
    }

    #[test]
    fn what_is_not_a_message_is_refused_with_its_code() {
        assert_eq!(refused("{"), PARSE_ERROR);
        assert_eq!(refused("[]"), INVALID_REQUEST);
        assert_eq!(refused(r#"{"jsonrpc":"2.0","id":null,"method":"a"}"#), INVALID_REQUEST);
        assert_eq!(refused(r#"{"jsonrpc":"2.0","id":1.5,"method":"a"}"#), INVALID_REQUEST);
        assert_eq!(refused(r#"{"id":1,"method":"a"}"#), INVALID_REQUEST);
        assert_eq!(refused(r#"{"jsonrpc":"2.0","id":1}"#), INVALID_REQUEST);
    }
}
