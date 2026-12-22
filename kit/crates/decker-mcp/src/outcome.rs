//! What a tool answers.
//!
//! An assistant reads the answer as text, looks at a picture, or takes data apart: an
//! [`Outcome`] can hold each. When a tool cannot do what was asked it stops ([`Stop`]):
//! either for good, with a sentence that says why and what to do instead, or until the
//! person has answered a question.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::consent::Question;

/// What a tool gives back.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Outcome {
    /// What the assistant reads. Empty when `data` says it all.
    pub text: String,
    /// The same as data, for a tool whose answer has a fixed shape.
    pub data: Option<Value>,
    /// A picture, PNG in base64.
    pub picture: Option<String>,
    /// Whether the tool refused: the text says why.
    pub refused: bool,
}

impl Outcome {
    /// An answer in words.
    pub fn text(text: impl Into<String>) -> Outcome {
        Outcome { text: text.into(), ..Outcome::default() }
    }

    /// An answer as data. Data that cannot be written as JSON (which no type of this crate
    /// is) gives an empty answer.
    pub fn data(data: &impl Serialize) -> Outcome {
        Outcome { data: serde_json::to_value(data).ok(), ..Outcome::default() }
    }

    /// A picture with a word about it.
    pub fn picture(png: &[u8], text: String) -> Outcome {
        use base64::Engine as _;
        let picture = base64::engine::general_purpose::STANDARD.encode(png);
        Outcome { text, picture: Some(picture), ..Outcome::default() }
    }

    /// A refusal, in words.
    pub fn refusal(why: impl Into<String>) -> Outcome {
        Outcome { text: why.into(), refused: true, ..Outcome::default() }
    }
}

/// Why a tool did not do what it was asked.
#[derive(Debug, Clone, PartialEq)]
pub enum Stop {
    /// It cannot, and why. The sentence is for the assistant, which may try something else.
    Refused(String),
    /// The person must be asked first.
    Ask(Question),
}

// Lets `?` turn a sentence, which most functions give as their error, into a refusal.
impl From<String> for Stop {
    fn from(why: String) -> Stop {
        Stop::Refused(why)
    }
}

/// What a tool returns.
pub type Answer = Result<Outcome, Stop>;

/// A refusal in words, for `return Err(refuse("…"))`.
pub fn refuse(why: impl Into<String>) -> Stop {
    Stop::Refused(why.into())
}
