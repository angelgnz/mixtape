//! `mixtape`: CLI y TUI interactiva (`ratatui`) para sincronizar música a Micro SD/DAP
//! y generar listas M3U/M3U8.

mod cli;
mod tui;

use anyhow::Result;
use clap::Parser;
use mixtape_core::config::MixtapeConfig;

fn main() -> Result<()> {
    let parsed = cli::Cli::parse();
    let (config, config_path, config_exists) =
        MixtapeConfig::load_or_default(parsed.config.as_deref())?;

    match parsed.command {
        None | Some(cli::Command::Tui) => {
            tui::run(config, config_path, config_exists, parsed.profile)
        }
        Some(cmd) => cli::run_command(cmd, config, config_path, config_exists, parsed.profile),
    }
}
