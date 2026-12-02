//! The twelve tools of Muesli: five that read (status, list, get a transcript, get a screenshot,
//! get the vocabulary) and seven that manage finished meetings or the vocabulary. The MCP server
//! (`muesli-mcp`) and the `muesli` command call them; nothing is copied between the two, so a
//! tool's reply is the same wherever it is asked (REQUIREMENTS T2). `prompts` serves Muesli's
//! guidance for assistants as MCP prompts (REQUIREMENTS M11).

pub mod audit;
pub mod prompts;
pub mod tools;

pub use tools::{ToolError, Tools};
