use std::sync::Arc;

use muesli_cli::Context;
use muesli_core::Paths;
use muesli_platform_common::{SystemPaths, SystemTrash};

fn main() {
    let paths = Paths::from_platform(&SystemPaths);
    // `MUESLI_CHANNEL` points the command at another channel (the simulator, for development).
    let channel = std::env::var("MUESLI_CHANNEL").ok().filter(|c| !c.is_empty()).unwrap_or_else(|| paths.control_channel());
    let context = Context { paths, channel, trash: Arc::new(SystemTrash { name: muesli_core::trash_name() }) };
    let args: Vec<String> = std::env::args().collect();
    let code = muesli_cli::run(&args, &context, &mut std::io::stdout(), &mut std::io::stderr());
    std::process::exit(code);
}
