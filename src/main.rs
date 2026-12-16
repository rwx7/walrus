use clap::{Parser, Subcommand};
use commands::merge::{MergeArgs, run_merge};
use commands::print::{PrintArgs, run_print};
use commands::render::{RenderArgs, run_render};

#[cfg(feature = "wallpaper")]
use commands::airo::{AiroArgs, run_airo};
#[cfg(feature = "wallpaper")]
use commands::air::{AirArgs, run_air};
#[cfg(feature = "wallpaper")]
use commands::avg_color::{AvgColorArgs, run_avg_color};
#[cfg(feature = "wallpaper")]
use commands::gen_apple::{Args as GenAppleArgs, run_gen_apple};
#[cfg(feature = "wallpaper")]
use commands::gen_kitty::{GenKittyArgs, run_gen_kitty};
#[cfg(feature = "wallpaper")]
use commands::metasize::{MetasizeArgs, run_metasize};
#[cfg(feature = "dotfiles")]
use commands::prioritize::{PrioritizeOpts, cmd_prioritize};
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

    /// Wallpaper compositing, region analysis and theme generators (feature = "wallpaper")
    #[cfg(feature = "wallpaper")]
    GenMaterial(commands::gen_material::Args),

    #[cfg(feature = "wallpaper")]
    Airo(Box<AiroArgs>),

    /// Waybar strip + swaylock full image (feature = "wallpaper")
    #[cfg(feature = "wallpaper")]
    Air(Box<AirArgs>),

    #[cfg(feature = "wallpaper")]
    GenApple(GenAppleArgs),

    #[cfg(feature = "wallpaper")]
    GenKitty(GenKittyArgs),

    #[cfg(feature = "wallpaper")]
    Metasize(MetasizeArgs),

    #[cfg(feature = "wallpaper")]
    AvgColor(AvgColorArgs),

    #[cfg(feature = "wallpaper")]
    Quantize(QuantizeArgs),

    /// Dotfiles file ordering (feature = "dotfiles")
    #[cfg(feature = "dotfiles")]
    Prioritize(PrioritizeOpts),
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
        Commands::Airo(args) => {
            let mut airo_args = args.clone();
            airo_args.config = Some(config.airo.clone());
            if let Err(e) = run_airo(*airo_args, None) {
                eprintln!("Error: {e}");
                eprintln!("Backtrace:\n{}", e.backtrace());
                std::process::exit(1);
            }
        }
        #[cfg(feature = "wallpaper")]
        Commands::GenMaterial(args) => {
            if let Err(e) = commands::gen_material::run_gen_material(args.clone()) {
                eprintln!("Error: {e}");
                eprintln!("Backtrace:\n{}", e.backtrace());
                std::process::exit(1);
            }
        }
        #[cfg(feature = "wallpaper")]
        Commands::Metasize(args) => {
            if let Err(e) = run_metasize(args.clone(), &config) {
                eprintln!("Error: {e}");
                eprintln!("Backtrace:\n{}", e.backtrace());
                std::process::exit(1);
            }
        }
        #[cfg(feature = "wallpaper")]
        Commands::GenApple(args) => {
            if let Err(e) = run_gen_apple(args.clone()) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        #[cfg(feature = "wallpaper")]
        Commands::GenKitty(args) => {
            if let Err(e) = run_gen_kitty(args.clone()) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        #[cfg(feature = "wallpaper")]
        Commands::AvgColor(args) => {
            if let Err(e) = run_avg_color(args.clone()) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        #[cfg(feature = "wallpaper")]
        Commands::Air(args) => {
            let mut air = config.air.clone();
            if let Some(s) = &args.size {
                air.size = Some(s.clone());
            }
            if let Some(o) = &args.output_dir {
                air.output_dir = Some(o.clone());
            }
            if let Some(m) = &args.mode {
                air.mode = Some(m.clone());
            }
            let resolved = match air.resolve() {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            if let Err(e) = run_air((**args).clone(), &resolved) {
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
        #[cfg(feature = "dotfiles")]
        Commands::Prioritize(args) => {
            if let Err(e) = cmd_prioritize(args.clone()) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
    }
}
