//! Subcomandos CLI de `mixtape`.

use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use mixtape_core::MixtapeError;
use mixtape_core::config::{DestinationConfig, MixtapeConfig, SourceConfig};
use mixtape_core::discovery::{
    SpaceStatus, check_space, current_run_user_dir, discover_devices, disk_space,
    find_smb_mount_in, resolve_destination, resolve_source,
};
use mixtape_core::format::{format_bytes, format_duration};
use mixtape_core::i18n::{Language, LanguageMode};
use mixtape_core::playlist::{PlaylistKind, generate_playlists};
use mixtape_core::stats::scan_library;
use mixtape_core::sync::{ChangeKind, SyncEvent, SyncRequest, run_sync};

use crate::i18n::{self, strings};

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
pub enum LangArg {
    System,
    Es,
    En,
}

impl From<LangArg> for LanguageMode {
    fn from(value: LangArg) -> Self {
        match value {
            LangArg::System => LanguageMode::System,
            LangArg::Es => LanguageMode::Es,
            LangArg::En => LanguageMode::En,
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "mixtape",
    version,
    about = "Sincronizador de música hacia Micro SD/DAP y generador de listas M3U/M3U8"
)]
pub struct Cli {
    /// Ruta alternativa al archivo config.toml.
    #[arg(long, global = true, value_name = "RUTA")]
    pub config: Option<PathBuf>,

    /// Nombre del perfil a utilizar.
    #[arg(short = 'p', long, global = true, value_name = "PERFIL")]
    pub profile: Option<String>,

    /// Idioma de la interfaz (system, es, en).
    #[arg(long, global = true, value_enum, value_name = "LANG")]
    pub lang: Option<LangArg>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Abre la interfaz interactiva de terminal (TUI).
    Tui,
    /// Sincroniza la biblioteca desde el origen hacia el destino y genera playlists.
    Sync(SyncArgs),
    /// Ejecuta una simulación (--dry-run) mostrando cambios e impacto de espacio.
    Preview(PreviewArgs),
    /// Genera listas de reproducción M3U/M3U8 directamente en el destino.
    Playlists(PlaylistsArgs),
    /// Lista dispositivos de almacenamiento detectados (lsblk) y estado SMB.
    Devices(DevicesArgs),
    /// Muestra estadísticas de biblioteca (pistas, artistas, álbumes y formatos).
    Stats(StatsArgs),
    /// Gestiona perfiles en config.toml.
    Profiles {
        #[command(subcommand)]
        action: ProfilesAction,
    },
}

#[derive(Args, Debug)]
pub struct SyncArgs {
    /// Simula la sincronización sin modificar archivos en el destino.
    #[arg(short = 'n', long)]
    pub dry_run: bool,

    /// Fuerza la generación de listas M3U/M3U8 al terminar.
    #[arg(long, conflicts_with = "no_m3u")]
    pub m3u: bool,

    /// Omite la generación de listas M3U/M3U8 aunque el perfil la tenga activa.
    #[arg(long)]
    pub no_m3u: bool,

    /// Elimina en el destino archivos que ya no existen en el origen.
    #[arg(long, conflicts_with = "no_delete")]
    pub delete: bool,

    /// Desactiva la eliminación de archivos aunque el perfil la tenga activa.
    #[arg(long)]
    pub no_delete: bool,

    /// Ruta local manual para el origen (sobrescribe el perfil).
    #[arg(long, value_name = "RUTA")]
    pub source: Option<PathBuf>,

    /// Ruta local manual para el destino (sobrescribe el perfil).
    #[arg(long, value_name = "RUTA")]
    pub dest: Option<PathBuf>,

    /// Omite el bloqueo por espacio insuficiente en el destino.
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug)]
pub struct PreviewArgs {
    /// Incluye en la simulación los archivos que se borrarían con --delete.
    #[arg(long)]
    pub delete: bool,

    /// Ruta local manual para el origen.
    #[arg(long, value_name = "RUTA")]
    pub source: Option<PathBuf>,

    /// Ruta local manual para el destino.
    #[arg(long, value_name = "RUTA")]
    pub dest: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct PlaylistsArgs {
    /// Ruta manual del destino donde escanear música y crear Playlists.
    #[arg(long, value_name = "RUTA")]
    pub dest: Option<PathBuf>,

    /// Simula la generación de listas sin escribir archivos.
    #[arg(short = 'n', long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct DevicesArgs {
    /// Muestra todos los discos y particiones, no solo dispositivos extraíbles.
    #[arg(short = 'a', long)]
    pub all: bool,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
pub enum StatsTarget {
    Dest,
    Source,
}

#[derive(Args, Debug)]
pub struct StatsArgs {
    /// Objetivo a escanear (destino o origen del perfil activo).
    #[arg(long, value_enum, default_value_t = StatsTarget::Dest)]
    pub target: StatsTarget,

    /// Ruta manual a escanear (sobrescribe --target).
    #[arg(long, value_name = "RUTA")]
    pub path: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
pub enum ProfilesAction {
    /// Lista todos los perfiles definidos.
    List,
    /// Muestra el detalle de un perfil (o del activo).
    Show {
        /// Nombre del perfil a inspeccionar.
        name: Option<String>,
    },
    /// Cambia el perfil activo en config.toml.
    Use {
        /// Nombre del perfil a activar.
        name: String,
    },
    /// Crea ~/.config/mixtape/config.toml con la configuración inicial.
    Init {
        /// Sobrescribe el archivo existente si ya fue creado.
        #[arg(long)]
        force: bool,
    },
}

pub fn run_command(
    command: Command,
    config: MixtapeConfig,
    config_path: PathBuf,
    config_exists: bool,
    profile_override: Option<String>,
    lang: Language,
) -> Result<()> {
    match command {
        Command::Tui => unreachable!("handled in main"),
        Command::Sync(args) => cmd_sync(&config, profile_override.as_deref(), args, lang),
        Command::Preview(args) => cmd_preview(&config, profile_override.as_deref(), args, lang),
        Command::Playlists(args) => {
            cmd_playlists(&config, profile_override.as_deref(), args, lang)
        }
        Command::Devices(args) => cmd_devices(&config, profile_override.as_deref(), args, lang),
        Command::Stats(args) => cmd_stats(&config, profile_override.as_deref(), args, lang),
        Command::Profiles { action } => cmd_profiles(
            config,
            config_path,
            config_exists,
            profile_override.as_deref(),
            action,
            lang,
        ),
    }
}

fn resolve_src_path(
    profile: &mixtape_core::config::Profile,
    override_path: Option<&PathBuf>,
    lang: Language,
) -> Result<(PathBuf, String)> {
    let s = strings(lang);
    if let Some(p) = override_path {
        if !p.is_dir() {
            return Err(MixtapeError::SourceNotFound(p.clone()).into());
        }
        return Ok((p.clone(), format!("{} {}", p.display(), s.cli_manual_tag)));
    }
    let resolved = resolve_source(&profile.source, true)?;
    Ok((
        resolved.path,
        format!("{} [{}]", resolved.display, resolved.method.label_for(lang)),
    ))
}

fn resolve_dst_path(
    profile: &mixtape_core::config::Profile,
    override_path: Option<&PathBuf>,
    lang: Language,
) -> Result<(PathBuf, Option<mixtape_core::discovery::DiskSpace>, String)> {
    let s = strings(lang);
    if let Some(p) = override_path {
        if !p.is_dir() {
            return Err(MixtapeError::DestinationNotFound(p.display().to_string()).into());
        }
        let sp = disk_space(p).ok();
        return Ok((p.clone(), sp, s.cli_manual_path.to_string()));
    }
    let devices = discover_devices().unwrap_or_default();
    let resolved = resolve_destination(&profile.destination, &devices)?;
    Ok((resolved.path, resolved.space, resolved.matched_by))
}

fn cmd_sync(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: SyncArgs,
    lang: Language,
) -> Result<()> {
    let s = strings(lang);
    let (pname, profile) = config.get_profile(profile_name)?;
    let (src_path, src_desc) = resolve_src_path(profile, args.source.as_ref(), lang)?;
    let (dst_path, dst_space, dst_desc) = resolve_dst_path(profile, args.dest.as_ref(), lang)?;

    let mut sync_opts = profile.sync.clone();
    if args.delete {
        sync_opts.delete = true;
    } else if args.no_delete {
        sync_opts.delete = false;
    }

    let make_playlists = if args.m3u {
        true
    } else if args.no_m3u {
        false
    } else {
        profile.playlists.enabled
    };

    println!("{} {pname}", s.cli_profile_label);
    println!("{} {} ({src_desc})", s.cli_source_label, src_path.display());
    println!("{} {} ({dst_desc})", s.cli_dest_label, dst_path.display());
    if let Some(sp) = dst_space {
        println!(
            "{}",
            i18n::cli_space_line(
                lang,
                &format_bytes(sp.available_bytes),
                &format_bytes(sp.total_bytes),
                sp.used_percent,
            )
        );
    }

    let protected_dirs = vec![profile.playlists.directory.clone()];
    let cancel = Arc::new(AtomicBool::new(false));
    let mut preflight_needed_bytes: Option<u64> = None;

    // Verificación previa de espacio antes de copiar archivos reales.
    if !args.dry_run
        && let Some(sp) = dst_space
    {
        println!("{}", s.cli_checking_space);
        let check_req = SyncRequest {
            source: src_path.clone(),
            destination: dst_path.clone(),
            options: sync_opts.clone(),
            dry_run: true,
            protected_dirs: protected_dirs.clone(),
        };
        let pre = run_sync(&check_req, Arc::clone(&cancel), |_| {})?;
        let needed = pre.pending_transfer_bytes();
        preflight_needed_bytes = Some(needed);
        match check_space(&sp, needed) {
            SpaceStatus::Ok => {}
            SpaceStatus::LowSpace { margin_bytes } => {
                println!(
                    "{}",
                    i18n::cli_low_space_warn(
                        lang,
                        &format_bytes(needed),
                        &format_bytes(margin_bytes),
                    )
                );
            }
            SpaceStatus::Insufficient { deficit_bytes } => {
                if !args.force {
                    return Err(MixtapeError::InsufficientSpace {
                        deficit: format_bytes(deficit_bytes),
                        available: format_bytes(sp.available_bytes),
                        required: format_bytes(needed),
                    }
                    .into());
                }
                println!(
                    "{}",
                    i18n::cli_insufficient_force(lang, &format_bytes(deficit_bytes))
                );
            }
        }
    }

    if args.dry_run {
        println!("{}", s.cli_dry_run_banner);
    } else if sync_opts.delete {
        println!(
            "{}",
            i18n::cli_delete_warn(lang, &profile.playlists.directory)
        );
    }

    println!("------------------------------------------------------------");
    let req = SyncRequest {
        source: src_path,
        destination: dst_path.clone(),
        options: sync_opts,
        dry_run: args.dry_run,
        protected_dirs,
    };

    let mut had_progress_line = false;
    let report = run_sync(&req, cancel, |ev| match ev {
        SyncEvent::Progress(p) => {
            let eff_pct = p.effective_percent(preflight_needed_bytes);
            let chk_hint = p
                .checked_files()
                .map(|(c, t)| format!(" | {c}/{t}"))
                .unwrap_or_default();
            let file_hint = p
                .current_file
                .as_deref()
                .map(|f| truncate_tail(f, 32))
                .unwrap_or_default();
            print!(
                "\r⏳ {:>3.0}% | {} | {:>10} | ETA {}{} | {}   ",
                eff_pct,
                format_bytes(p.bytes_transferred),
                p.speed,
                if p.eta.is_empty() { "--:--" } else { &p.eta },
                chk_hint,
                file_hint
            );
            let _ = io::stdout().flush();
            had_progress_line = true;
        }
        SyncEvent::FileChanged(ch) => {
            if matches!(
                ch.kind,
                ChangeKind::Added | ChangeKind::Updated | ChangeKind::Deleted
            ) {
                if had_progress_line {
                    println!();
                    had_progress_line = false;
                }
                println!(
                    "  [{:<11}] {:>9}  {}",
                    ch.kind.label_for(lang),
                    format_bytes(ch.size_bytes),
                    ch.rel_path
                );
            }
        }
        SyncEvent::Started { .. } | SyncEvent::LogLine(_) | SyncEvent::Finished(_) => {}
    })?;

    if had_progress_line {
        println!();
    }
    println!("------------------------------------------------------------");
    println!(
        "{}",
        i18n::cli_sync_summary(
            lang,
            report.added_count,
            &format_bytes(report.added_bytes),
            report.updated_count,
            &format_bytes(report.updated_bytes),
            report.deleted_count,
            &format_duration(report.duration_secs),
        )
    );

    if args.dry_run {
        if let Some(sp) = dst_space {
            print_space_impact(&sp, report.pending_transfer_bytes(), lang);
        }
        if make_playlists {
            println!("{}", s.cli_playlists_skipped_dry_run);
        }
        return Ok(());
    }

    if make_playlists {
        println!(
            "{}",
            i18n::cli_generating_playlists_dir(
                lang,
                &profile.playlists.format.extension().to_uppercase(),
                &profile.playlists.directory,
            )
        );
        let pl = generate_playlists(&dst_path, &profile.playlists, false)?;
        println!(
            "{}",
            i18n::cli_playlists_done(
                lang,
                pl.playlists.len(),
                pl.total_tracks,
                pl.removed_old_count,
            )
        );
    }

    Ok(())
}

fn cmd_preview(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: PreviewArgs,
    lang: Language,
) -> Result<()> {
    let s = strings(lang);
    let (pname, profile) = config.get_profile(profile_name)?;
    let (src_path, src_desc) = resolve_src_path(profile, args.source.as_ref(), lang)?;
    let (dst_path, dst_space, dst_desc) = resolve_dst_path(profile, args.dest.as_ref(), lang)?;

    let mut opts = profile.sync.clone();
    if args.delete {
        opts.delete = true;
    }

    println!("{}", i18n::cli_preview_header(lang, pname));
    println!("{} {} ({src_desc})", s.cli_source_label, src_path.display());
    println!("{} {} ({dst_desc})", s.cli_dest_label, dst_path.display());

    let req = SyncRequest {
        source: src_path,
        destination: dst_path,
        options: opts,
        dry_run: true,
        protected_dirs: vec![profile.playlists.directory.clone()],
    };
    let report = run_sync(&req, Arc::new(AtomicBool::new(false)), |_| {})?;

    let added: Vec<_> = report
        .changes
        .iter()
        .filter(|c| c.kind == ChangeKind::Added)
        .collect();
    let updated: Vec<_> = report
        .changes
        .iter()
        .filter(|c| c.kind == ChangeKind::Updated)
        .collect();
    let deleted: Vec<_> = report
        .changes
        .iter()
        .filter(|c| c.kind == ChangeKind::Deleted)
        .collect();

    print_change_group(s.cli_group_added, &added, lang);
    print_change_group(s.cli_group_updated, &updated, lang);
    print_change_group(s.cli_group_deleted, &deleted, lang);

    println!();
    println!(
        "{}",
        i18n::cli_preview_total(
            lang,
            &format_bytes(report.pending_transfer_bytes()),
            report.added_count,
            report.updated_count,
            report.deleted_count,
            &format_duration(report.duration_secs),
        )
    );

    if let Some(sp) = dst_space {
        print_space_impact(&sp, report.pending_transfer_bytes(), lang);
    }
    Ok(())
}

fn print_change_group(title: &str, items: &[&mixtape_core::sync::FileChange], lang: Language) {
    if items.is_empty() {
        return;
    }
    println!("\n{title} ({}):", items.len());
    for item in items.iter().take(40) {
        println!(
            "  {:>9}  {}",
            format_bytes(item.size_bytes),
            item.rel_path
        );
    }
    if items.len() > 40 {
        println!("{}", i18n::cli_more_files(lang, items.len() - 40));
    }
}

fn print_space_impact(sp: &mixtape_core::discovery::DiskSpace, needed: u64, lang: Language) {
    match check_space(sp, needed) {
        SpaceStatus::Ok => {
            println!(
                "{}",
                i18n::cli_space_ok(
                    lang,
                    &format_bytes(sp.available_bytes),
                    &format_bytes(needed),
                )
            );
        }
        SpaceStatus::LowSpace { margin_bytes } => {
            println!(
                "{}",
                i18n::cli_space_low(
                    lang,
                    &format_bytes(margin_bytes),
                    &format_bytes(needed),
                )
            );
        }
        SpaceStatus::Insufficient { deficit_bytes } => {
            println!(
                "{}",
                i18n::cli_space_insufficient(
                    lang,
                    &format_bytes(deficit_bytes),
                    &format_bytes(sp.available_bytes),
                    &format_bytes(needed),
                )
            );
        }
    }
}

fn cmd_playlists(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: PlaylistsArgs,
    lang: Language,
) -> Result<()> {
    let s = strings(lang);
    let (pname, profile) = config.get_profile(profile_name)?;
    let (dst_path, _, dst_desc) = resolve_dst_path(profile, args.dest.as_ref(), lang)?;

    println!(
        "{}",
        i18n::cli_playlists_cmd_banner(
            lang,
            &profile.playlists.format.extension().to_uppercase(),
            &dst_path.display().to_string(),
            &dst_desc,
            pname,
        )
    );
    let report = generate_playlists(&dst_path, &profile.playlists, args.dry_run)?;
    if args.dry_run {
        println!("{}", s.cli_playlists_dry_run_note);
    }

    let all_count = report
        .playlists
        .iter()
        .filter(|p| p.kind == PlaylistKind::All)
        .count();
    let artist_count = report
        .playlists
        .iter()
        .filter(|p| p.kind == PlaylistKind::Artist)
        .count();
    let album_count = report
        .playlists
        .iter()
        .filter(|p| p.kind == PlaylistKind::Album)
        .count();

    println!(
        "{}",
        i18n::cli_playlists_summary_line(
            lang,
            &report.output_dir.display().to_string(),
            report.total_tracks,
            report.playlists.len(),
            all_count,
            artist_count,
            album_count,
        )
    );

    for p in report.playlists.iter().take(25) {
        let tag = match p.kind {
            PlaylistKind::All => s.cli_tag_all,
            PlaylistKind::Artist => s.cli_tag_artist,
            PlaylistKind::Album => s.cli_tag_album,
        };
        println!(
            "  [{tag}] {:>4} {}  {}",
            p.track_count, s.cli_tracks_word, p.name
        );
    }
    if report.playlists.len() > 25 {
        println!(
            "{}",
            i18n::cli_more_playlists(lang, report.playlists.len() - 25)
        );
    }
    Ok(())
}

fn cmd_devices(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: DevicesArgs,
    lang: Language,
) -> Result<()> {
    let s = strings(lang);
    let (pname, profile) = config.get_profile(profile_name)?;
    let devices = discover_devices()?;
    let filtered: Vec<_> = devices
        .into_iter()
        .filter(|d| args.all || d.removable)
        .collect();

    println!(
        "{}",
        i18n::cli_devices_heading(
            lang,
            if args.all {
                s.cli_devices_all
            } else {
                s.cli_devices_removable
            },
        )
    );
    if filtered.is_empty() {
        println!("{}", s.cli_devices_none);
    } else {
        println!(
            "  {:<12} {:<16} {:<18} {:>10} {:>10} {}",
            s.cli_col_device,
            s.cli_col_label,
            s.cli_col_uuid,
            s.cli_col_size,
            s.cli_col_free,
            s.cli_col_mount
        );
        for d in &filtered {
            let lbl = d.label.as_deref().unwrap_or("-");
            let uuid = d.uuid.as_deref().unwrap_or("-");
            let size = format_bytes(d.fs_size_bytes.unwrap_or(d.size_bytes));
            let avail = d
                .fs_avail_bytes
                .map(format_bytes)
                .unwrap_or_else(|| "-".to_string());
            let mp = d
                .mountpoint
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| s.cli_not_mounted.to_string());
            println!(
                "  {:<12} {:<16} {:<18} {:>10} {:>10} {}",
                d.name,
                truncate_tail(lbl, 16),
                truncate_tail(uuid, 18),
                size,
                avail,
                mp
            );
        }
    }

    println!("{}", i18n::cli_source_status_heading(lang, pname));
    match &profile.source {
        SourceConfig::Smb { server, share, .. } => {
            let run_user = current_run_user_dir();
            match find_smb_mount_in(&run_user, server, share) {
                Some((path, method)) => {
                    println!(
                        "{}",
                        i18n::cli_smb_mounted_line(
                            lang,
                            server,
                            share,
                            method.label_for(lang),
                            &path.display().to_string(),
                        )
                    );
                }
                None => {
                    println!("{}", i18n::cli_smb_not_mounted_line(lang, server, share));
                }
            }
        }
        SourceConfig::Local { path } => {
            let status = if path.is_dir() {
                s.cli_local_available
            } else {
                s.cli_local_not_found
            };
            println!("  {status}: {}", path.display());
        }
    }

    if let DestinationConfig::Device { uuid, label, .. } = &profile.destination {
        println!(
            "{}",
            i18n::cli_configured_dest(
                lang,
                pname,
                uuid.as_deref().unwrap_or("-"),
                label.as_deref().unwrap_or("-"),
            )
        );
    }

    Ok(())
}

fn cmd_stats(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: StatsArgs,
    lang: Language,
) -> Result<()> {
    let s = strings(lang);
    let (pname, profile) = config.get_profile(profile_name)?;
    let root = if let Some(p) = args.path {
        p
    } else {
        match args.target {
            StatsTarget::Dest => resolve_dst_path(profile, None, lang)?.0,
            StatsTarget::Source => resolve_src_path(profile, None, lang)?.0,
        }
    };

    println!(
        "{}",
        i18n::cli_scanning_library(lang, &root.display().to_string(), pname)
    );
    let stats = scan_library(&root, &profile.playlists, None)?;

    println!("------------------------------------------------------------");
    println!(
        "{}",
        i18n::cli_stats_summary(
            lang,
            stats.total_tracks,
            stats.artists_count,
            stats.albums_count,
            &format_bytes(stats.total_bytes),
            stats.playlist_count,
        )
    );

    if !stats.formats.is_empty() {
        println!("{}", s.cli_format_distribution);
        for f in &stats.formats {
            let filled = ((f.percent_tracks / 100.0) * 24.0).round() as usize;
            let bar = format!(
                "{}{}",
                "█".repeat(filled.min(24)),
                "░".repeat(24usize.saturating_sub(filled.min(24)))
            );
            println!(
                "  {:<6} {} {:>5.1}%  {:>5} {} ({})",
                f.extension,
                bar,
                f.percent_tracks,
                f.count,
                s.cli_tracks_word,
                format_bytes(f.bytes)
            );
        }
    }

    if !stats.top_artists.is_empty() {
        println!("{}", s.cli_top_artists);
        println!(
            "  {:<32} {:>7} {:>7} {:>10}",
            s.cli_col_artist, s.cli_col_albums, s.cli_col_tracks, s.cli_col_size
        );
        for a in stats.top_artists.iter().take(15) {
            println!(
                "  {:<32} {:>7} {:>7} {:>10}",
                truncate_tail(&a.name, 32),
                a.albums,
                a.tracks,
                format_bytes(a.bytes)
            );
        }
    }
    Ok(())
}

fn cmd_profiles(
    mut config: MixtapeConfig,
    config_path: PathBuf,
    config_exists: bool,
    profile_override: Option<&str>,
    action: ProfilesAction,
    lang: Language,
) -> Result<()> {
    let s = strings(lang);
    match action {
        ProfilesAction::List => {
            println!(
                "{}",
                i18n::cli_cfg_file_line(
                    lang,
                    &config_path.display().to_string(),
                    if config_exists {
                        s.cli_cfg_saved
                    } else {
                        s.cli_cfg_unsaved
                    },
                )
            );
            for (name, prof) in &config.profiles {
                let marker = if name == &config.active_profile { "*" } else { " " };
                println!(" {marker} {:<16} {}", name, prof.description);
            }
        }
        ProfilesAction::Show { name } => {
            let target = name.as_deref().or(profile_override);
            let (pname, prof) = config.get_profile(target)?;
            println!(
                "{}",
                i18n::cli_profile_detail_header(
                    lang,
                    pname,
                    if pname == config.active_profile {
                        s.cli_profile_active_tag
                    } else {
                        ""
                    },
                    &config_path.display().to_string(),
                )
            );
            let toml_str = toml::to_string_pretty(prof).context(s.cli_serialize_err)?;
            println!("{toml_str}");
        }
        ProfilesAction::Use { name } => {
            config.set_active_profile(&name)?;
            config.save(&config_path)?;
            println!(
                "{}",
                i18n::cli_profile_switched(lang, &name, &config_path.display().to_string())
            );
        }
        ProfilesAction::Init { force } => {
            if config_path.exists() && !force {
                bail!(
                    "{}",
                    i18n::cli_init_exists_err(lang, &config_path.display().to_string())
                );
            }
            let default_cfg = MixtapeConfig::default();
            default_cfg.save(&config_path)?;
            println!(
                "{}",
                i18n::cli_init_written(lang, &config_path.display().to_string())
            );
        }
    }
    Ok(())
}

fn truncate_tail(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    let skip = count - (max_chars - 1);
    let tail: String = s.chars().skip(skip).collect();
    format!("…{tail}")
}
