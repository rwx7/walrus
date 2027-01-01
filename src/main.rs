use clap::{Parser, Subcommand};
use commands::merge::{MergeArgs, run_merge};
use commands::print::{PrintArgs, run_print};
use commands::render::{RenderArgs, run_render};

#[cfg(feature = "wallpaper")]
use commands::airify::{AirifyArgs, run_airify};
#[cfg(feature = "wallpaper")]
use commands::quantize::{QuantizeArgs, run_quantize};

mod assets;
mod color;
mod commands;
mod config;
mod core;
mod render;

#[derive(Parser)]
#[command(name = "walrus", version = env!("WALRUS_VERSION"))]
#[command(about = "Wallpaper and color utility", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Path to config file (overrides default config locations)
    #[clap(global = true, long)]
    config: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    Render(RenderArgs),

    Merge(MergeArgs),

    Print(PrintArgs),

    /// Composite wallpaper areas, write metadata, and emit a Material theme
    /// sidecar (feature = "wallpaper")
    #[cfg(feature = "wallpaper")]
    Airify(Box<AirifyArgs>),

    #[cfg(feature = "wallpaper")]
    Quantize(QuantizeArgs),
}

fn main() {
    let cli = Cli::parse();

    let config_result = config::load_config(cli.config.as_deref());

    let config = match config_result {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            eprintln!("Backtrace:\n{}", e.backtrace());
            std::process::exit(1);
        }
    };

    match &cli.command {
        Commands::Render(args) => {
            if let Err(e) = run_render(args.clone(), &config) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        Commands::Merge(args) => {
            if let Err(e) = run_merge(args.clone()) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        Commands::Print(args) => {
            if let Err(e) = run_print(args.clone()) {
                eprintln!("Error: {e}");
                eprintln!("Backtrace:\n{}", e.backtrace());
                std::process::exit(1);
            }
        }
        #[cfg(feature = "wallpaper")]
        Commands::Airify(args) => {
            let mut air = config.air.clone();
            if let Some(s) = &args.size {
                air.size = Some(s.clone());
            }
            if let Some(o) = &args.output {
                air.output = o.clone();
            }
            let resolved = match air.resolve() {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            if let Err(e) = run_airify((**args).clone(), &resolved) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        #[cfg(feature = "wallpaper")]
        Commands::Quantize(args) => {
            if let Err(e) = run_quantize(args.clone()) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
    }
}
