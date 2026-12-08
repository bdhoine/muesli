//! The `muesli` command (REQUIREMENTS section 3d). Listing, reading and managing call the same
//! tools as the MCP server (`muesli-tools`) on the files, so they work with the app closed;
//! status, following, start, stop, import and screenshot ask the running app over the local
//! channel (ADR 0017). Exit codes: 0 success, 1 refused or failed, 2 usage error.

mod args;
mod channel;
mod tools;

use std::io::Write;
use std::sync::Arc;

use clap::{CommandFactory, Parser};
use muesli_core::ports::Trash;
use muesli_core::Paths;

use args::{Cli, Command};

/// Where the command finds things: the support folder, the channel, the Trash.
pub struct Context {
    pub paths: Paths,
    /// The channel the app listens on (`Paths::control_channel`).
    pub channel: String,
    pub trash: Arc<dyn Trash>,
}

/// What a command prints and how it ends. `out` is the result, `err` the messages.
pub(crate) struct Io<'a> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub json: bool,
}

impl Io<'_> {
    pub fn say(&mut self, text: &str) {
        let _ = writeln!(self.out, "{text}");
    }

    pub fn note(&mut self, text: &str) {
        let _ = writeln!(self.err, "{text}");
    }

    /// A failure: the sentence on stderr, exit 1.
    pub fn fail(&mut self, text: &str) -> i32 {
        self.note(text);
        1
    }
}

/// Runs the command line `args` (the program name first) and returns the exit code.
pub fn run(args: &[String], context: &Context, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            let usage = e.use_stderr();
            let _ = if usage { write!(err, "{e}") } else { write!(out, "{e}") };
            return if usage { 2 } else { 0 };
        }
    };
    let mut io = Io { out, err, json: cli.json };
    match cli.command {
        Command::Completions { shell } => {
            let shell = match shell {
                args::Shell::Zsh => clap_complete::Shell::Zsh,
                args::Shell::Bash => clap_complete::Shell::Bash,
                args::Shell::Fish => clap_complete::Shell::Fish,
                args::Shell::Powershell => clap_complete::Shell::PowerShell,
            };
            clap_complete::generate(shell, &mut Cli::command(), "muesli", io.out);
            0
        }
        Command::Doctor => channel::doctor(context, &mut io),
        Command::Status => channel::status(context, &mut io),
        Command::Follow { once } => channel::follow(context, &mut io, once),
        Command::Start { title, follow } => channel::start(context, &mut io, title, follow),
        Command::Stop => channel::stop(context, &mut io),
        Command::Pause => channel::simple(context, &mut io, muesli_core::control::Command::Pause),
        Command::Resume => channel::simple(context, &mut io, muesli_core::control::Command::Resume),
        Command::Import { files, follow } => channel::import(context, &mut io, files, follow),
        Command::Screenshot { action: None } => channel::screenshot(context, &mut io),
        other => tools::run(context, &mut io, other),
    }
}
