//! The commands that work from the files: the same tools as the MCP server.

use muesli_core::Preferences;
use muesli_tools::{audit, Tools};
use serde_json::{json, Map, Value};

use crate::args::{Command, MetaAction, ScreenshotAction, VocabularyAction};
use crate::{Context, Io};

pub const OFF: &str = "AI assistant access is switched off in Muesli. Turn it on in Muesli > Settings > AI Assistants.";

pub fn run(context: &Context, io: &mut Io, command: Command) -> i32 {
    if !Preferences::load(&context.paths).mcp_enabled {
        return io.fail(OFF);
    }
    let tools = Tools::new(context.paths.clone(), context.trash.clone());
    let (tool, args) = match &command {
        Command::List { since, limit, state } => {
            let mut a = Map::new();
            if let Some(since) = since {
                a.insert("since".into(), json!(since));
            }
            a.insert("limit".into(), json!((*limit).clamp(1, 100)));
            if let Some(state) = state {
                a.insert("state".into(), json!(state.as_str()));
            }
            ("list_transcripts", a)
        }
        Command::Get { id, from_seconds, to_seconds } => return get(&tools, io, id, *from_seconds, *to_seconds),
        Command::Screenshot { action: Some(ScreenshotAction::Get { id, file, index, max_size }) } => {
            return screenshot(&tools, io, id, file, *index, *max_size);
        }
        Command::Rename { id, title } => ("rename_transcript", obj([("id", json!(id)), ("title", json!(title))])),
        Command::Attendees { id, names } => ("set_attendees", obj([("id", json!(id)), ("attendees", json!(names))])),
        Command::Meta { action: MetaAction::Set { id, key, value } } => {
            ("set_metadata", obj([("id", json!(id)), ("key", json!(key)), ("value", json!(value))]))
        }
        Command::Meta { action: MetaAction::Remove { id, key } } => ("remove_metadata", obj([("id", json!(id)), ("key", json!(key))])),
        Command::Speaker { id, old, new } => ("rename_speaker", obj([("id", json!(id)), ("from", json!(old)), ("to", json!(new))])),
        Command::Vocabulary { action: None } => ("get_vocabulary", Map::new()),
        Command::Vocabulary { action: Some(VocabularyAction::Add { terms }) } => ("update_vocabulary", obj([("add", json!(terms))])),
        Command::Vocabulary { action: Some(VocabularyAction::Remove { terms }) } => ("update_vocabulary", obj([("remove", json!(terms))])),
        Command::Delete { id } => ("delete_transcript", obj([("id", json!(id))])),
        _ => return io.fail("Unknown command."),
    };
    if Tools::MANAGE_NAMES.contains(&tool) {
        audit::record_from(&context.paths, Some("cli"), tool, args.get("id").and_then(Value::as_str));
    }
    match tools.call(tool, &args) {
        Ok(text) => {
            if io.json {
                io.say(&text);
            } else {
                io.say(&render(tool, &text, context));
            }
            0
        }
        Err(e) => io.fail(&e.message),
    }
}

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Map<String, Value> {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn state_word(state: &str) -> &str {
    if state == "recording" {
        "transcribing"
    } else {
        state
    }
}

/// A tool's JSON as plain lines.
fn render(tool: &str, text: &str, context: &Context) -> String {
    let value = parse(text);
    let summary = |m: &Value| {
        format!(
            "{}  {}  {}  {}",
            m["id"].as_str().unwrap_or(""),
            local(m["startedAt"].as_str().unwrap_or("")),
            state_word(m["state"].as_str().unwrap_or("")),
            m["title"].as_str().unwrap_or("")
        )
    };
    match tool {
        "list_transcripts" => {
            let rows: Vec<String> = value["transcripts"].as_array().map(|a| a.iter().map(summary).collect()).unwrap_or_default();
            if rows.is_empty() {
                "No transcripts.".into()
            } else {
                rows.join("\n")
            }
        }
        "rename_transcript" => format!("Renamed to “{}”.", value["title"].as_str().unwrap_or("")),
        "set_attendees" => {
            let names: Vec<&str> = value["attendees"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            if names.is_empty() {
                "Attendees cleared.".into()
            } else {
                format!("Attendees: {}.", names.join(", "))
            }
        }
        "set_metadata" | "remove_metadata" => {
            let items: Vec<String> = value["metadata"]
                .as_array()
                .map(|a| a.iter().map(|i| format!("{}: {}", i["key"].as_str().unwrap_or(""), i["value"].as_str().unwrap_or(""))).collect())
                .unwrap_or_default();
            if items.is_empty() {
                "No metadata.".into()
            } else {
                items.join("\n")
            }
        }
        "rename_speaker" => "Speaker renamed.".into(),
        "get_vocabulary" | "update_vocabulary" => {
            let terms: Vec<&str> = value["terms"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            terms.join("\n")
        }
        "delete_transcript" => format!("Moved “{}” to the {}.", value["title"].as_str().unwrap_or(""), context.trash.name()),
        _ => text.to_string(),
    }
}

/// An ISO 8601 UTC time as local `YYYY-MM-DD HH:MM`.
fn local(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso)
        .map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|_| iso.to_string())
}

/// A whole transcript: the tool pages long ones, so ask until it is complete.
fn get(tools: &Tools, io: &mut Io, id: &str, from: Option<f64>, to: Option<f64>) -> i32 {
    let mut from = from.unwrap_or(0.0);
    let mut pages = 0;
    let mut merged: Option<Value> = None;
    let mut markdown = String::new();
    loop {
        let mut args = obj([("id", json!(id)), ("format", json!(if io.json { "json" } else { "markdown" }))]);
        if from > 0.0 {
            args.insert("fromSeconds".into(), json!(from));
        }
        if let Some(to) = to {
            args.insert("toSeconds".into(), json!(to));
        }
        let text = match tools.call("get_transcript", &args) {
            Ok(text) => text,
            Err(e) => return io.fail(&e.message),
        };
        pages += 1;
        let next = if io.json {
            let page = parse(&text);
            let next = page["truncated"].as_bool().unwrap_or(false).then(|| page["nextFromSeconds"].as_f64()).flatten();
            match merged.as_mut() {
                None => merged = Some(page),
                Some(all) => {
                    for key in ["segments", "screenshots"] {
                        if let (Some(into), Some(more)) = (all[key].as_array_mut(), page[key].as_array()) {
                            into.extend(more.iter().cloned());
                        }
                    }
                }
            }
            next
        } else {
            let (body, next) = split_marker(&text);
            if pages == 1 {
                markdown = body.to_string();
            } else {
                markdown += body.split_once("## Transcript\n\n").map_or(body, |(_, rest)| rest);
            }
            next
        };
        match next {
            Some(n) if n > from && pages < 1000 => from = n,
            _ => break,
        }
    }
    if io.json {
        let mut all = merged.unwrap_or(Value::Null);
        if let Some(o) = all.as_object_mut() {
            o.insert("truncated".into(), json!(false));
            o.remove("nextFromSeconds");
        }
        io.say(&all.to_string());
    } else {
        let _ = write!(io.out, "{markdown}");
    }
    0
}

/// Page text without its trailing `[truncated: … fromSeconds=N]` line, and N.
fn split_marker(text: &str) -> (&str, Option<f64>) {
    const MARK: &str = "[truncated: call get_transcript again with fromSeconds=";
    match text.rfind(MARK) {
        Some(at) => {
            let rest = &text[at + MARK.len()..];
            (&text[..at], rest.split(']').next().and_then(|n| n.parse().ok()))
        }
        None => (text, None),
    }
}

fn screenshot(tools: &Tools, io: &mut Io, id: &str, file: &str, index: u32, max_size: Option<u32>) -> i32 {
    let mut args = obj([("id", json!(id)), ("index", json!(index))]);
    if let Some(max) = max_size {
        args.insert("maxSize".into(), json!(max));
    }
    let content = match tools.call_content("get_screenshot", &args) {
        Ok(content) => content,
        Err(e) => return io.fail(&e.message),
    };
    use base64::Engine as _;
    let bytes = content.first().and_then(|c| c["data"].as_str()).and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok());
    let Some(bytes) = bytes else { return io.fail("The screenshot could not be read.") };
    if let Err(e) = std::fs::write(file, bytes) {
        return io.fail(&format!("Could not write {file}: {e}"));
    }
    let info = content.get(1).and_then(|c| c["text"].as_str()).unwrap_or("{}");
    if io.json {
        io.say(info);
    } else {
        let text = parse(info)["text"].as_str().unwrap_or("").to_string();
        io.say(&format!("Saved {file}"));
        if !text.is_empty() {
            io.say(&format!("Text on it:\n{text}"));
        }
    }
    0
}
