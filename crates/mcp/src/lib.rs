//! Minimal Model Context Protocol server for Muesli: JSON-RPC 2.0 over stdio.

pub mod doctor;
pub mod server;

pub use muesli_tools::{audit, prompts, tools, ToolError, Tools};
pub use server::Server;

pub use muesli_core::trash_name;
