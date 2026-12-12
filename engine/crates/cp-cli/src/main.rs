//! `cp`: the engine from the command line.

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use cp_core::Seed;
use cp_core::api::api_schema;
use cp_core::probe::DeterminismProbe;

#[derive(Debug, Parser)]
#[command(
    name = "cp",
    version,
    about = "City planner engine CLI (synthetic worlds only)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the JSON Schema of every API type.
    Schema,
    /// Run the determinism probe for a seed and print it as JSON.
    Probe {
        #[arg(default_value_t = 42)]
        seed: u64,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Schema => print_json(&api_schema()),
        Command::Probe { seed } => match Seed::new(seed) {
            Ok(seed) => print_json(&DeterminismProbe::run(seed)),
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
    }
}

fn print_json<T: serde::Serialize>(value: &T) -> ExitCode {
    let mut text = serde_json::to_string_pretty(value).expect("API types serialize to JSON");
    text.push('\n');
    print!("{text}");
    ExitCode::SUCCESS
}
