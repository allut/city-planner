//! `cp`: the engine from the command line.

use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use cp_core::Seed;
use cp_core::probe::DeterminismProbe;
use cp_world::WorldSize;
use cp_worldgen::{GeneratedWorld, WorldConfig};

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
    /// Generate a world and print it as JSON (with its stats and fingerprint).
    World {
        #[arg(default_value_t = 42)]
        seed: u64,
        #[arg(long, value_enum, default_value_t = Size::Reference)]
        size: Size,
        /// Print only the stats and fingerprint.
        #[arg(long)]
        summary: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Size {
    Small,
    Reference,
}

impl From<Size> for WorldSize {
    fn from(size: Size) -> Self {
        match size {
            Size::Small => Self::Small,
            Size::Reference => Self::Reference,
        }
    }
}

fn parse_seed(seed: u64) -> Result<Seed, ExitCode> {
    Seed::new(seed).map_err(|e| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Schema => print_json(&cp_api::api_schema()),
        Command::Probe { seed } => match parse_seed(seed) {
            Ok(seed) => print_json(&DeterminismProbe::run(seed)),
            Err(code) => code,
        },
        Command::World {
            seed,
            size,
            summary,
        } => match parse_seed(seed) {
            Ok(seed) => {
                let generated = GeneratedWorld::new(WorldConfig {
                    seed,
                    size: size.into(),
                });
                if summary {
                    print_json(&(&generated.stats, &generated.fingerprint))
                } else {
                    print_json(&generated)
                }
            }
            Err(code) => code,
        },
    }
}

fn print_json<T: serde::Serialize>(value: &T) -> ExitCode {
    let mut text = serde_json::to_string_pretty(value).expect("API types serialize to JSON");
    text.push('\n');
    print!("{text}");
    ExitCode::SUCCESS
}
