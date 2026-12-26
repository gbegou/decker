//! decker for assistants: an assistant reads, changes and looks at documents and
//! presentations through a few tools, in whatever program the person runs it.
//!
//! The tools are offered over the Model Context Protocol, which the programs that run
//! assistants speak: the program starts `decker mcp` and talks to it on its standard input
//! and output. decker never knows which model is behind, needs no key, and sends
//! nothing over the network: a tool never looks up a DOI, which is the person's to do.
//! `docs/manual/src/assistant.md` is the page for the person who sets it up;
//! `docs/dev/architecture/programs.md` says how the pieces fit and what an assistant must not be
//! able to do.
//!
//! From the outside in:
//!
//! | Module | What it holds |
//! |---|---|
//! | `server` | the loop on standard input and output, and its threads |
//! | `protocol` | the messages of the protocol, in its two forms (with and without a handshake) |
//! | `prompts` | the requests ready written that a person picks in their program |
//! | `rpc` | one message: a line of JSON |
//! | [`consent`] | what must be asked of the person, and the answers they gave |
//! | [`access`] | which files may be touched |
//! | [`desk`] | the documents that are open, by the path the person gave them |
//! | [`link`] | the connection with the apps that are running |
//! | [`tools`] | the tools: what each is called, takes, does and answers |
//! | [`outcome`] | what a tool answers |
//! | `schema`, `words_of_fields` | the description of the arguments, and the words for the fields of a slide |

pub mod access;
pub mod consent;
pub mod desk;
pub mod link;
pub mod outcome;
mod prompts;
mod protocol;
mod rpc;
mod schema;
mod server;
pub mod tools;
mod words_of_fields;

pub use server::{serve, Setup};
