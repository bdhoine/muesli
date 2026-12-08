//! The commands that ask the running app (ADR 0017): status, follow, start, stop, import,
//! screenshot, and doctor.

use std::io::ErrorKind;

use muesli_core::control::{Command, Reply, Request, PROTOCOL_VERSION};
use muesli_core::store::MeetingStore;
use muesli_core::Preferences;
use serde_json::Value;

use crate::{Context, Io};

pub const NOT_RUNNING: &str = "Muesli is not running. Open it first.";

enum Asked {
    /// The app is not there.
    NotRunning,
    /// Another failure of the channel.
    Failed(String),
    Done,
}

/// Sends a request and gives each reply line to `on_line`.
fn ask(context: &Context, command: Command, on_line: impl FnMut(&str) -> bool) -> Asked {
    let line = serde_json::to_string(&Request::new(command)).unwrap_or_default();
    match muesli_channel::request(&context.channel, &line, on_line) {
        Ok(()) => Asked::Done,
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => Asked::NotRunning,
        Err(e) => Asked::Failed(format!("Could not talk to Muesli: {e}")),
    }
}

/// One request, one reply, with the line as it came (for `--json`). `Err` is the exit code after saying why.
fn raw(command: Command, context: &Context, io: &mut Io) -> Result<(Reply, String), i32> {
    let mut text = String::new();
    let reply = {
        let mut keep = |line: &str| {
            text = line.to_string();
            false
        };
        let line = serde_json::to_string(&Request::new(command)).unwrap_or_default();
        match muesli_channel::request(&context.channel, &line, &mut keep) {
            Ok(()) => {}
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => return Err(io.fail(NOT_RUNNING)),
            Err(e) => return Err(io.fail(&format!("Could not talk to Muesli: {e}"))),
        }
        serde_json::from_str::<Reply>(&text).map_err(|_| io.fail("Muesli sent no answer. Is it an older version? Update the app."))?
    };
    if !reply.ok {
        return Err(io.fail(reply.error.as_deref().unwrap_or("Muesli refused.")));
    }
    Ok((reply, text))
}

pub fn status(context: &Context, io: &mut Io) -> i32 {
    let (reply, text) = match raw(Command::Status, context, io) {
        Ok(r) => r,
        Err(code) => return code,
    };
    if io.json {
        io.say(&text);
        return 0;
    }
    let s = reply.status.unwrap_or(Value::Null);
    let state = s["state"].as_str().unwrap_or("idle");
    let word = match state {
        "recording" => "transcribing",
        "paused" => "transcribing, paused",
        "finalizing" => "saving the transcript",
        "transcribingFile" => "transcribing an audio file",
        "preparing" => "preparing the speech model",
        other => other,
    };
    io.say(&format!("Muesli {}: {word}", s["version"].as_str().unwrap_or("")));
    if let (Some(id), Some(title)) = (reply.id, s["title"].as_str()) {
        io.say(&format!("Meeting: {title} ({id})"));
    }
    if let Some(error) = s["error"].as_str() {
        io.say(&format!("Problem: {error}"));
    }
    0
}

pub fn start(context: &Context, io: &mut Io, title: Option<String>, follow: bool) -> i32 {
    let (reply, text) = match raw(Command::Start { title }, context, io) {
        Ok(r) => r,
        Err(code) => return code,
    };
    if io.json && !follow {
        io.say(&text);
        return 0;
    }
    if let Some(message) = &reply.message {
        io.note(message);
    }
    if !follow {
        io.say(reply.id.as_deref().unwrap_or(""));
        return 0;
    }
    if !io.json {
        io.note(&format!("Transcribing {}. Ctrl+C stops following, not transcribing.", reply.id.as_deref().unwrap_or("")));
    }
    follow_stream(context, io, false, false)
}

pub fn stop(context: &Context, io: &mut Io) -> i32 {
    let (reply, text) = match raw(Command::Stop, context, io) {
        Ok(r) => r,
        Err(code) => return code,
    };
    if io.json {
        io.say(&text);
        return 0;
    }
    if let Some(message) = &reply.message {
        io.note(message);
    }
    if let Some(id) = &reply.id {
        io.say(id);
    }
    if let Some(path) = &reply.path {
        io.say(path);
    }
    0
}

/// A request answered by one sentence (`pause`, `resume`).
pub fn simple(context: &Context, io: &mut Io, command: Command) -> i32 {
    let (reply, text) = match raw(command, context, io) {
        Ok(r) => r,
        Err(code) => return code,
    };
    if io.json {
        io.say(&text);
    } else if let Some(message) = &reply.message {
        io.say(message);
    }
    0
}

pub fn screenshot(context: &Context, io: &mut Io) -> i32 {
    let (reply, text) = match raw(Command::Screenshot, context, io) {
        Ok(r) => r,
        Err(code) => return code,
    };
    if io.json {
        io.say(&text);
    } else {
        io.say(reply.message.as_deref().unwrap_or("Screenshot taken."));
    }
    0
}

pub fn import(context: &Context, io: &mut Io, files: Vec<String>, follow: bool) -> i32 {
    let cwd = std::env::current_dir().unwrap_or_default();
    let paths = files.iter().map(|f| cwd.join(f)).collect(); // an absolute path stays as it is
    let (reply, text) = match raw(Command::Import { paths }, context, io) {
        Ok(r) => r,
        Err(code) => return code,
    };
    if io.json && !follow {
        io.say(&text);
        return 0;
    }
    if !io.json {
        io.note(reply.message.as_deref().unwrap_or("Importing."));
    }
    if follow {
        return follow_stream(context, io, false, true);
    }
    0
}

pub fn follow(context: &Context, io: &mut Io, once: bool) -> i32 {
    follow_stream(context, io, once, false)
}

/// Streams the events until the app ends the stream. Ctrl+C ends this process only.
fn follow_stream(context: &Context, io: &mut Io, once: bool, imports: bool) -> i32 {
    let mut failure = None;
    let result = ask(context, Command::Follow { once, imports }, |line| {
        let value: Value = serde_json::from_str(line).unwrap_or(Value::Null);
        if value.get("event").is_none() {
            // Not an event: the app refused, or says there is nothing to follow.
            match serde_json::from_str::<Reply>(line) {
                Ok(reply) if reply.ok => {
                    if let Some(m) = reply.message {
                        io.note(&m);
                    }
                }
                Ok(reply) => failure = Some(reply.error.unwrap_or_else(|| "Muesli refused.".into())),
                Err(_) => failure = Some("Muesli sent something the muesli command does not understand. Update the app.".into()),
            }
            return false;
        }
        if io.json {
            io.say(line);
        } else if let Some(text) = describe(&value) {
            io.say(&text);
        }
        true
    });
    match result {
        Asked::NotRunning => return io.fail(NOT_RUNNING),
        Asked::Failed(why) => return io.fail(&why),
        Asked::Done => {}
    }
    match failure {
        Some(why) => io.fail(&why),
        None => 0,
    }
}

/// One event as a text line.
fn describe(event: &Value) -> Option<String> {
    let number = |key: &str| event[key].as_f64().unwrap_or(0.0);
    Some(match event["event"].as_str()? {
        "started" => format!("Transcribing: {}", event["title"].as_str().unwrap_or("")),
        "block" => {
            let seconds = number("start").max(0.0) as u64;
            format!(
                "{:02}:{:02} {}: {}",
                seconds / 3600,
                (seconds % 3600) / 60,
                event["speaker"].as_str().unwrap_or(""),
                event["text"].as_str().unwrap_or("")
            )
        }
        "lag" => match event["minutes"].as_u64().unwrap_or(0) {
            0 => "Caught up".to_string(),
            n => format!("Running behind · about {n} min of speech still to transcribe"),
        },
        "screenshot" => "Screenshot taken".to_string(),
        "paused" => "Paused · nothing is heard until you resume".to_string(),
        "resumed" => "Resumed".to_string(),
        "finalizing" => format!("Improving the transcript… {}%", event["percent"].as_u64().unwrap_or(0)),
        "stopped" => match event["path"].as_str() {
            Some(path) => format!("Saved: {path}"),
            None => "Saved".to_string(),
        },
        "import" => format!("{}: {}%", event["file"].as_str().unwrap_or(""), event["percent"].as_u64().unwrap_or(0)),
        _ => return None,
    })
}

/// Checks each link of the chain and says which one is broken.
pub fn doctor(context: &Context, io: &mut Io) -> i32 {
    let mut ok = true;
    let mut rows: Vec<(bool, String, String)> = Vec::new();
    let mut check = |pass: bool, label: &str, detail: &str| {
        ok &= pass;
        rows.push((pass, label.to_string(), detail.to_string()));
    };

    let prefs = Preferences::load(&context.paths);
    let mut status: Option<Value> = None;
    let mut running = false;
    let mut reachable_detail = String::new();
    let mut raw_reply = String::new();
    match ask(context, Command::Status, |line| {
        raw_reply = line.to_string();
        false
    }) {
        Asked::NotRunning => reachable_detail = NOT_RUNNING.into(),
        Asked::Failed(why) => reachable_detail = why,
        Asked::Done => {
            running = true;
            match serde_json::from_str::<Reply>(&raw_reply) {
                Ok(reply) if reply.ok => status = reply.status,
                Ok(reply) if reply.v == PROTOCOL_VERSION => {} // reachable, but the assistants switch is off
                _ => {
                    running = false;
                    reachable_detail = "Muesli answered in a way this command does not understand. Update the app.".into();
                }
            }
        }
    }
    check(running, "Muesli is running and the channel answers", &reachable_detail);
    check(
        prefs.mcp_enabled,
        "AI assistant access is on",
        if prefs.mcp_enabled { "" } else { "turn it on in Muesli > Settings > AI Assistants" },
    );
    check(
        prefs.terminal_control,
        "Terminal control is on",
        if prefs.terminal_control { "" } else { "turn it on in Muesli > Settings > Terminal (start, stop, import and screenshot need it)" },
    );
    let on_path = std::env::var_os("PATH").is_some_and(|p| {
        let name = if cfg!(windows) { "muesli.exe" } else { "muesli" };
        std::env::split_paths(&p).any(|d| d.join(name).is_file())
    });
    let installed = match status.as_ref().map(|s| s["cli"]["state"].as_str()) {
        Some(Some("installed")) => true,
        _ => on_path,
    };
    check(
        installed,
        "The muesli command is installed and on your PATH",
        if installed { "" } else { "use Install in Muesli > Settings > Terminal" },
    );
    match status.as_ref().and_then(|s| s["modelReady"].as_bool()) {
        Some(ready) => check(ready, "The speech model is ready", if ready { "" } else { "Muesli is still downloading it" }),
        None => check(false, "The speech model is ready", "cannot be told (Muesli is not running, or AI assistant access is off)"),
    }
    let meetings = MeetingStore::new(&context.paths).all().len();
    io.json_or(&rows, ok, meetings)
}

impl Io<'_> {
    fn json_or(&mut self, rows: &[(bool, String, String)], ok: bool, meetings: usize) -> i32 {
        if self.json {
            let checks: Vec<Value> =
                rows.iter().map(|(pass, label, detail)| serde_json::json!({ "ok": pass, "check": label, "detail": detail })).collect();
            self.say(&serde_json::json!({ "ok": ok, "checks": checks, "meetings": meetings }).to_string());
        } else {
            for (pass, label, detail) in rows {
                let suffix = if detail.is_empty() { String::new() } else { format!(": {detail}") };
                self.say(&format!("{} {label}{suffix}", if *pass { "ok  " } else { "FAIL" }));
            }
            self.say(&format!("      {meetings} meeting(s) visible"));
        }
        i32::from(!ok)
    }
}
