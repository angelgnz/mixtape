//! `mixtape`: CLI y TUI interactiva (`ratatui`) para sincronizar música a Micro SD/DAP
//! y generar listas M3U/M3U8.

mod cli;
mod i18n;
mod tui;

use anyhow::Result;
use clap::Parser;
use mixtape_core::config::MixtapeConfig;
use mixtape_core::i18n::{LanguageMode, detect_system_language, resolve_language};

fn main() -> Result<()> {
    let parsed = cli::Cli::parse();
    let (config, config_path, config_exists) =
        MixtapeConfig::load_or_default(parsed.config.as_deref())?;
    let lang_override: Option<LanguageMode> = parsed.lang.map(Into::into);
    let sys_lang = detect_system_language();
    let lang = resolve_language(lang_override.unwrap_or(config.ui.language), Some(sys_lang));

    match parsed.command {
        None | Some(cli::Command::Tui) => tui::run(
            config,
            config_path,
            config_exists,
            parsed.profile,
            lang_override,
        ),
        Some(cmd) => cli::run_command(
            cmd,
            config,
            config_path,
            config_exists,
            parsed.profile,
            lang,
        ),
    }
}
