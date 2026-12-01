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
use mixtape_core::playlist::{PlaylistKind, generate_playlists};
use mixtape_core::stats::scan_library;
use mixtape_core::sync::{ChangeKind, SyncEvent, SyncRequest, run_sync};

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
) -> Result<()> {
    match command {
        Command::Tui => unreachable!("handled in main"),
        Command::Sync(args) => cmd_sync(&config, profile_override.as_deref(), args),
        Command::Preview(args) => cmd_preview(&config, profile_override.as_deref(), args),
        Command::Playlists(args) => cmd_playlists(&config, profile_override.as_deref(), args),
        Command::Devices(args) => cmd_devices(&config, profile_override.as_deref(), args),
        Command::Stats(args) => cmd_stats(&config, profile_override.as_deref(), args),
        Command::Profiles { action } => cmd_profiles(
            config,
            config_path,
            config_exists,
            profile_override.as_deref(),
            action,
        ),
    }
}

fn resolve_src_path(
    profile: &mixtape_core::config::Profile,
    override_path: Option<&PathBuf>,
) -> Result<(PathBuf, String)> {
    if let Some(p) = override_path {
        if !p.is_dir() {
            return Err(MixtapeError::SourceNotFound(p.clone()).into());
        }
        return Ok((p.clone(), format!("{} (Manual)", p.display())));
    }
    let resolved = resolve_source(&profile.source, true)?;
    Ok((
        resolved.path,
        format!("{} [{}]", resolved.display, resolved.method.label()),
    ))
}

fn resolve_dst_path(
    profile: &mixtape_core::config::Profile,
    override_path: Option<&PathBuf>,
) -> Result<(PathBuf, Option<mixtape_core::discovery::DiskSpace>, String)> {
    if let Some(p) = override_path {
        if !p.is_dir() {
            return Err(MixtapeError::DestinationNotFound(p.display().to_string()).into());
        }
        let sp = disk_space(p).ok();
        return Ok((p.clone(), sp, "Ruta manual".to_string()));
    }
    let devices = discover_devices().unwrap_or_default();
    let resolved = resolve_destination(&profile.destination, &devices)?;
    Ok((resolved.path, resolved.space, resolved.matched_by))
}

fn cmd_sync(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: SyncArgs,
) -> Result<()> {
    let (pname, profile) = config.get_profile(profile_name)?;
    let (src_path, src_desc) = resolve_src_path(profile, args.source.as_ref())?;
    let (dst_path, dst_space, dst_desc) = resolve_dst_path(profile, args.dest.as_ref())?;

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

    println!("Perfil:  {pname}");
    println!("Origen:  {} ({src_desc})", src_path.display());
    println!("Destino: {} ({dst_desc})", dst_path.display());
    if let Some(sp) = dst_space {
        println!(
            "Espacio: {} libres de {} ({:.1}% usado)",
            format_bytes(sp.available_bytes),
            format_bytes(sp.total_bytes),
            sp.used_percent
        );
    }

    let protected_dirs = vec![profile.playlists.directory.clone()];
    let cancel = Arc::new(AtomicBool::new(false));

    // Verificación previa de espacio antes de copiar archivos reales.
    if !args.dry_run
        && let Some(sp) = dst_space
    {
        println!("🔎 Verificando cambios pendientes y espacio en destino...");
        let check_req = SyncRequest {
            source: src_path.clone(),
            destination: dst_path.clone(),
            options: sync_opts.clone(),
            dry_run: true,
            protected_dirs: protected_dirs.clone(),
        };
        let pre = run_sync(&check_req, Arc::clone(&cancel), |_| {})?;
        let needed = pre.pending_transfer_bytes();
        match check_space(&sp, needed) {
            SpaceStatus::Ok => {}
            SpaceStatus::LowSpace { margin_bytes } => {
                println!(
                    "⚠️  Advertencia: espacio ajustado tras copiar {} (margen restante: {}).",
                    format_bytes(needed),
                    format_bytes(margin_bytes)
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
                    "⚠️  Espacio insuficiente (faltan {}), continuando por --force...",
                    format_bytes(deficit_bytes)
                );
            }
        }
    }

    if args.dry_run {
        println!("⚠️  Ejecutando en MODO SIMULACIÓN (--dry-run). No se modificará el destino.");
    } else if sync_opts.delete {
        println!(
            "⚠️  --delete activo: los archivos ausentes en origen se eliminarán del destino (conservando {}/).",
            profile.playlists.directory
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
            let file_hint = p
                .current_file
                .as_deref()
                .map(|f| truncate_tail(f, 32))
                .unwrap_or_default();
            print!(
                "\r⏳ {:>3}% | {} | {:>10} | ETA {} | {}   ",
                p.percent,
                format_bytes(p.bytes_transferred),
                p.speed,
                if p.eta.is_empty() { "--:--" } else { &p.eta },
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
                    ch.kind.label(),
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
        "Resumen: +{} nuevos ({}) | ~{} actualizados ({}) | -{} borrados | {}",
        report.added_count,
        format_bytes(report.added_bytes),
        report.updated_count,
        format_bytes(report.updated_bytes),
        report.deleted_count,
        format_duration(report.duration_secs)
    );

    if args.dry_run {
        if let Some(sp) = dst_space {
            print_space_impact(&sp, report.pending_transfer_bytes());
        }
        if make_playlists {
            println!("ℹ️  Las playlists no se escriben en modo simulación.");
        }
        return Ok(());
    }

    if make_playlists {
        println!(
            "🎵 Generando listas {} en {}/...",
            profile.playlists.format.extension().to_uppercase(),
            profile.playlists.directory
        );
        let pl = generate_playlists(&dst_path, &profile.playlists, false)?;
        println!(
            "✅ {} listas generadas ({} pistas indexadas, {} listas anteriores limpiadas).",
            pl.playlists.len(),
            pl.total_tracks,
            pl.removed_old_count
        );
    }

    Ok(())
}

fn cmd_preview(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: PreviewArgs,
) -> Result<()> {
    let (pname, profile) = config.get_profile(profile_name)?;
    let (src_path, src_desc) = resolve_src_path(profile, args.source.as_ref())?;
    let (dst_path, dst_space, dst_desc) = resolve_dst_path(profile, args.dest.as_ref())?;

    let mut opts = profile.sync.clone();
    if args.delete {
        opts.delete = true;
    }

    println!("Vista previa (simulación) — perfil '{pname}'");
    println!("Origen:  {} ({src_desc})", src_path.display());
    println!("Destino: {} ({dst_desc})", dst_path.display());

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

    print_change_group("Nuevos", &added);
    print_change_group("Actualizados", &updated);
    print_change_group("Borrados", &deleted);

    println!();
    println!(
        "Total estimado a transferir: {} ({} nuevos, {} actualizados, {} borrados) en {}",
        format_bytes(report.pending_transfer_bytes()),
        report.added_count,
        report.updated_count,
        report.deleted_count,
        format_duration(report.duration_secs)
    );

    if let Some(sp) = dst_space {
        print_space_impact(&sp, report.pending_transfer_bytes());
    }
    Ok(())
}

fn print_change_group(title: &str, items: &[&mixtape_core::sync::FileChange]) {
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
        println!("  ... y {} archivos más", items.len() - 40);
    }
}

fn print_space_impact(sp: &mixtape_core::discovery::DiskSpace, needed: u64) {
    match check_space(sp, needed) {
        SpaceStatus::Ok => {
            println!(
                "✅ Espacio disponible suficiente: {} libres (requerido {}).",
                format_bytes(sp.available_bytes),
                format_bytes(needed)
            );
        }
        SpaceStatus::LowSpace { margin_bytes } => {
            println!(
                "⚠️  Espacio ajustado: quedarían {} libres después de copiar {}.",
                format_bytes(margin_bytes),
                format_bytes(needed)
            );
        }
        SpaceStatus::Insufficient { deficit_bytes } => {
            println!(
                "❌ Espacio insuficiente: faltan {} (disponible {}, requerido {}).",
                format_bytes(deficit_bytes),
                format_bytes(sp.available_bytes),
                format_bytes(needed)
            );
        }
    }
}

fn cmd_playlists(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: PlaylistsArgs,
) -> Result<()> {
    let (pname, profile) = config.get_profile(profile_name)?;
    let (dst_path, _, dst_desc) = resolve_dst_path(profile, args.dest.as_ref())?;

    println!(
        "Generando listas {} en {} ({dst_desc}, perfil '{pname}')...",
        profile.playlists.format.extension().to_uppercase(),
        dst_path.display()
    );
    let report = generate_playlists(&dst_path, &profile.playlists, args.dry_run)?;
    if args.dry_run {
        println!("(Simulación: no se escribieron archivos)");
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
        "Carpeta: {} | Pistas indexadas: {} | Listas: {} (Global: {}, Artista: {}, Álbum: {})",
        report.output_dir.display(),
        report.total_tracks,
        report.playlists.len(),
        all_count,
        artist_count,
        album_count
    );

    for p in report.playlists.iter().take(25) {
        let tag = match p.kind {
            PlaylistKind::All => "GLOBAL ",
            PlaylistKind::Artist => "ARTISTA",
            PlaylistKind::Album => "ÁLBUM  ",
        };
        println!("  [{tag}] {:>4} pistas  {}", p.track_count, p.name);
    }
    if report.playlists.len() > 25 {
        println!("  ... y {} listas más", report.playlists.len() - 25);
    }
    Ok(())
}

fn cmd_devices(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: DevicesArgs,
) -> Result<()> {
    let (pname, profile) = config.get_profile(profile_name)?;
    let devices = discover_devices()?;
    let filtered: Vec<_> = devices
        .into_iter()
        .filter(|d| args.all || d.removable)
        .collect();

    println!(
        "Dispositivos de almacenamiento ({}):",
        if args.all { "todos" } else { "extraíbles" }
    );
    if filtered.is_empty() {
        println!("  (No se detectaron dispositivos extraíbles. Usa --all para ver discos internos.)");
    } else {
        println!(
            "  {:<12} {:<16} {:<18} {:>10} {:>10} MONTAJE",
            "DISPOSITIVO", "ETIQUETA", "UUID", "TAMAÑO", "LIBRE"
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
                .unwrap_or_else(|| "(no montado)".to_string());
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

    println!("\nEstado de origen del perfil '{pname}':");
    match &profile.source {
        SourceConfig::Smb { server, share, .. } => {
            let run_user = current_run_user_dir();
            match find_smb_mount_in(&run_user, server, share) {
                Some((path, method)) => {
                    println!(
                        "  ✅ SMB //{server}/{share} montado vía {} en {}",
                        method.label(),
                        path.display()
                    );
                }
                None => {
                    println!("  ⚠️  SMB //{server}/{share} no está montado actualmente.");
                }
            }
        }
        SourceConfig::Local { path } => {
            let status = if path.is_dir() { "✅ disponible" } else { "❌ no encontrado" };
            println!("  {status}: {}", path.display());
        }
    }

    if let DestinationConfig::Device { uuid, label, .. } = &profile.destination {
        println!(
            "Destino configurado en '{pname}': UUID={}, Etiqueta={}",
            uuid.as_deref().unwrap_or("-"),
            label.as_deref().unwrap_or("-")
        );
    }

    Ok(())
}

fn cmd_stats(
    config: &MixtapeConfig,
    profile_name: Option<&str>,
    args: StatsArgs,
) -> Result<()> {
    let (pname, profile) = config.get_profile(profile_name)?;
    let root = if let Some(p) = args.path {
        p
    } else {
        match args.target {
            StatsTarget::Dest => resolve_dst_path(profile, None)?.0,
            StatsTarget::Source => resolve_src_path(profile, None)?.0,
        }
    };

    println!("Escaneando biblioteca en {} (perfil '{pname}')...", root.display());
    let stats = scan_library(&root, &profile.playlists, None)?;

    println!("------------------------------------------------------------");
    println!(
        "Pistas: {} | Artistas: {} | Álbumes: {} | Tamaño: {} | Playlists: {}",
        stats.total_tracks,
        stats.artists_count,
        stats.albums_count,
        format_bytes(stats.total_bytes),
        stats.playlist_count
    );

    if !stats.formats.is_empty() {
        println!("\nDistribución por formato:");
        for f in &stats.formats {
            let filled = ((f.percent_tracks / 100.0) * 24.0).round() as usize;
            let bar = format!(
                "{}{}",
                "█".repeat(filled.min(24)),
                "░".repeat(24usize.saturating_sub(filled.min(24)))
            );
            println!(
                "  {:<6} {} {:>5.1}%  {:>5} pistas ({})",
                f.extension,
                bar,
                f.percent_tracks,
                f.count,
                format_bytes(f.bytes)
            );
        }
    }

    if !stats.top_artists.is_empty() {
        println!("\nTop 15 artistas por tamaño:");
        println!(
            "  {:<32} {:>7} {:>7} {:>10}",
            "ARTISTA", "ÁLBUMES", "PISTAS", "TAMAÑO"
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
) -> Result<()> {
    match action {
        ProfilesAction::List => {
            println!(
                "Archivo de configuración: {} ({})",
                config_path.display(),
                if config_exists { "guardado" } else { "por defecto sin guardar" }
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
                "Perfil '{pname}'{} ({}):",
                if pname == config.active_profile { " [activo]" } else { "" },
                config_path.display()
            );
            let toml_str = toml::to_string_pretty(prof).context("Error serializando perfil")?;
            println!("{toml_str}");
        }
        ProfilesAction::Use { name } => {
            config.set_active_profile(&name)?;
            config.save(&config_path)?;
            println!(
                "✅ Perfil activo cambiado a '{name}' en {}",
                config_path.display()
            );
        }
        ProfilesAction::Init { force } => {
            if config_path.exists() && !force {
                bail!(
                    "El archivo {} ya existe. Usa --force si deseas sobrescribirlo.",
                    config_path.display()
                );
            }
            let default_cfg = MixtapeConfig::default();
            default_cfg.save(&config_path)?;
            println!("✅ Configuración inicial escrita en {}", config_path.display());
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
