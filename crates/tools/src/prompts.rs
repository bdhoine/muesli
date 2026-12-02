//! The guidance of `muesli_core::guidance` as MCP prompts (`prompts/list`, `prompts/get`).
//! A prompt carries guidance only: the assistant reads the meeting with the tools itself.

use muesli_core::guidance::{self, Meeting, ID_ARGUMENT, ID_DESCRIPTION, PROMPTS};
use serde_json::{json, Map, Value};

use crate::ToolError;

pub fn definitions() -> Value {
    Value::Array(
        PROMPTS
            .iter()
            .map(|p| {
                json!({
                    "name": p.name,
                    "title": p.title,
                    "description": p.description,
                    "arguments": [{ "name": ID_ARGUMENT, "description": ID_DESCRIPTION, "required": false }],
                })
            })
            .collect(),
    )
}

pub fn is_prompt(name: &str) -> bool {
    guidance::prompt(name).is_some()
}

/// The reply to `prompts/get`.
pub fn get(name: &str, args: &Map<String, Value>) -> Result<Value, ToolError> {
    let prompt = guidance::prompt(name).ok_or_else(|| ToolError::new("Unknown prompt"))?;
    let meeting = match args.get(ID_ARGUMENT) {
        None | Some(Value::Null) => Meeting::Latest,
        Some(Value::String(id)) if id.trim().is_empty() => Meeting::Latest,
        Some(Value::String(id)) => Meeting::Id(id.trim()),
        Some(_) => return Err(ToolError::new("id must be a string")),
    };
    Ok(json!({
        "description": prompt.description,
        "messages": [{ "role": "user", "content": { "type": "text", "text": prompt.text(meeting) } }],
    }))
}
