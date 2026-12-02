//! The ten tools of Muesli: five that read (status, list, get a transcript, get a screenshot, get
//! the vocabulary) and five that manage finished meetings or the vocabulary. The MCP server
//! (`muesli-mcp`) and the `muesli` command call them; nothing is copied between the two, so a
//! tool's reply is the same wherever it is asked (REQUIREMENTS T2).

pub mod audit;
pub mod tools;

pub use tools::{ToolError, Tools};
