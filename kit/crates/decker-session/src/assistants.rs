//! What a window is told of the assistants that work on its document.
//!
//! An assistant (a program that runs a language model, the person's choice) works on a
//! document that is open in a window through the tools of `decker mcp`. The person must see
//! that it is there, what it last did, and be able to answer what it asks and to stop it. The
//! host tells the window with a push that carries the whole [`AssistantState`] each time it
//! changes, so that a window need not put news together.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How it stands with an assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub enum AssistantStanding {
    /// It is connected and waits for the person.
    Idle,
    /// It is doing something.
    Working,
    /// The person stopped it: what it asks for is refused until they let it back in.
    Stopped,
    /// Its program ended.
    Gone,
}

/// Something only the person can allow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct AssistantQuestion {
    /// The number of the question, which the answer repeats.
    pub number: u32,
    /// The question, as a sentence.
    pub sentence: String,
}

/// An assistant that works on a document, as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct AssistantState {
    /// What tells it from another: a word its program chose.
    pub id: String,
    /// The name of its program.
    pub name: String,
    /// How it stands with it.
    pub standing: AssistantStanding,
    /// What it last did on this document, in a few words; empty before.
    pub last: String,
    /// What it waits for the person to allow.
    pub question: Option<AssistantQuestion>,
}

/// The answer to a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub enum PersonSaid {
    /// Yes, this time.
    Once,
    /// Yes, for the same thing until the assistant's program ends.
    WhileRunning,
    /// No.
    No,
}
