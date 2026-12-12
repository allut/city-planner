//! `cp`: the engine from the command line.

use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use cp_core::Seed;
use cp_core::probe::DeterminismProbe;
use cp_sim::{Analysis, SimParams, Stages};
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
    /// Generate a world, compute its derived state, and print a summary with
    /// the time each stage took (to stderr).
    Analyze {
        #[arg(default_value_t = 42)]
        seed: u64,
        #[arg(long, value_enum, default_value_t = Size::Reference)]
        size: Size,
        /// Print the full derived state instead of the summary.
        #[arg(long)]
        full: bool,
        /// Repeat the recompute this many times and report the fastest run.
        #[arg(long, default_value_t = 1)]
        repeat: u32,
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
        Command::Analyze {
            seed,
            size,
            full,
            repeat,
        } => match parse_seed(seed) {
            Ok(seed) => analyze(seed, size.into(), full, repeat.max(1)),
            Err(code) => code,
        },
    }
}

/// Wall-clock timing for the benchmark report only: never an input to results.
#[allow(clippy::disallowed_methods)]
fn now() -> std::time::Instant {
    std::time::Instant::now()
}

fn analyze(seed: Seed, size: WorldSize, full: bool, repeat: u32) -> ExitCode {
    use cp_sim::derived::stage;

    let generated = GeneratedWorld::new(WorldConfig { seed, size });
    let world = &generated.world;
    let params = SimParams::default();
    let mut best: Vec<(&str, f64)> = Vec::new();
    let mut stages = None;
    for _ in 0..repeat {
        let mut timings = Vec::new();
        let mut lap = now();
        let mut mark = |name: &'static str, timings: &mut Vec<(&str, f64)>| {
            timings.push((name, lap.elapsed().as_secs_f64() * 1000.0));
            lap = now();
        };
        let (networks, reversed) = stage::networks(world);
        mark("networks", &mut timings);
        let access = stage::access(world, &reversed);
        mark("accessibility", &mut timings);
        let skims = stage::skims(world, &networks);
        mark("skims", &mut timings);
        let demand = stage::demand(world, &skims, &params);
        mark("demand", &mut timings);
        let assignment = stage::traffic(world, &networks, &demand, &params);
        mark("traffic", &mut timings);
        let transit = stage::transit(world, &networks, &demand);
        mark("transit", &mut timings);
        if best.is_empty() {
            best = timings;
        } else {
            for (b, t) in best.iter_mut().zip(timings) {
                b.1 = b.1.min(t.1);
            }
        }
        stages = Some(Stages {
            networks,
            reversed,
            access,
            skims,
            demand,
            assignment,
            transit,
        });
    }
    let derived = stages.expect("ran at least once").summarize(world, &params);
    let analysis = Analysis::new(generated.fingerprint, derived);

    let total: f64 = best.iter().map(|(_, t)| t).sum();
    eprintln!(
        "{} roads, {} zones (fastest of {repeat}):",
        world.roads.len(),
        world.zones.len()
    );
    for (name, ms) in &best {
        eprintln!("  {name:<14}{ms:>9.1} ms");
    }
    eprintln!("  {:<14}{total:>9.1} ms", "total");

    if full {
        return print_json(&analysis);
    }
    let d = &analysis.derived;
    let busiest_line = d.lines.iter().map(|l| l.peak_ratio).fold(0.0, f64::max);
    let busiest_hub = d.hubs.iter().map(|h| h.ratio).fold(0.0, f64::max);
    let congested = d.roads.iter().filter(|r| r.volume_capacity > 0.9).count();
    print_json(&serde_json::json!({
        "fingerprint": analysis.fingerprint,
        "demand": d.demand,
        "assignment": d.assignment,
        "roads_over_90_percent": congested,
        "busiest_line_ratio": busiest_line,
        "busiest_hub_ratio": busiest_hub,
        "transit_walked_instead": d.transit_walked_instead,
    }))
}

fn print_json<T: serde::Serialize>(value: &T) -> ExitCode {
    let mut text = serde_json::to_string_pretty(value).expect("API types serialize to JSON");
    text.push('\n');
    print!("{text}");
    ExitCode::SUCCESS
}
