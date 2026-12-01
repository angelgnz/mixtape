//! `mixtape-gui`: aplicación nativa de escritorio (`eframe`/`egui` 0.37) para sincronizar
//! música a Micro SD/DAP y generar listas M3U/M3U8.

mod i18n;
mod theme;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::anyhow;
use clap::{Parser, ValueEnum};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use mixtape_core::config::{
    DestinationConfig, MixtapeConfig, PlaylistFormat, PlaylistOptions, Profile, SourceConfig,
    SyncOptions,
};
use mixtape_core::discovery::{
    ResolvedDestination, ResolvedSource, SpaceStatus, StorageDevice, check_space,
    discover_devices, mount_block_device, mount_smb_gio, resolve_destination, resolve_source,
};
use mixtape_core::format::{format_bytes, format_duration};
use mixtape_core::i18n::{
    Language, LanguageMode, detect_system_language, resolve_language,
};
use mixtape_core::playlist::{PlaylistKind, PlaylistReport, generate_playlists};
use mixtape_core::stats::{LibraryStats, scan_library};
use mixtape_core::sync::{
    ChangeKind, FileChange, SyncEvent, SyncProgress, SyncReport, SyncRequest, run_sync,
};
use mixtape_core::theme::{
    ACCENT_PRESETS, DEFAULT_ACCENT_HEX, ResolvedTheme, ThemeMode, detect_system_theme,
    format_hex_rgb, parse_hex_rgb, resolve_theme_mode,
};
use theme::*;

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
enum LangArg {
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
    name = "mixtape-gui",
    version,
    about = "Mixtape GUI (music sync & M3U/M3U8 playlist generator)"
)]
struct Cli {
    /// Ruta alternativa al archivo config.toml.
    #[arg(long, value_name = "RUTA")]
    config: Option<PathBuf>,

    /// Nombre del perfil inicial.
    #[arg(short = 'p', long, value_name = "PERFIL")]
    profile: Option<String>,

    /// Idioma de la interfaz (system, es, en).
    #[arg(long, value_enum)]
    lang: Option<LangArg>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Sync,
    Devices,
    Library,
    Profiles,
    Settings,
}

impl View {
    const ALL: [View; 5] = [
        View::Sync,
        View::Devices,
        View::Library,
        View::Profiles,
        View::Settings,
    ];

    fn label(self, lang: Language) -> &'static str {
        let s = i18n::strings(lang);
        match self {
            View::Sync => s.nav_sync,
            View::Devices => s.nav_devices,
            View::Library => s.nav_library,
            View::Profiles => s.nav_profiles,
            View::Settings => s.nav_settings,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChangeFilter {
    All,
    Added,
    Updated,
    Deleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveJob {
    Sync,
    Preview,
    Playlists,
    ScanLibrary,
    Mount,
}

impl ActiveJob {
    fn label(self, lang: Language) -> &'static str {
        let s = i18n::strings(lang);
        match self {
            ActiveJob::Sync => s.job_sync,
            ActiveJob::Preview => s.job_preview,
            ActiveJob::Playlists => s.job_playlists,
            ActiveJob::ScanLibrary => s.job_scan,
            ActiveJob::Mount => s.job_mount,
        }
    }
}

enum GuiEvent {
    EnvironmentRefreshed {
        source: Result<ResolvedSource, String>,
        destination: Result<ResolvedDestination, String>,
        devices: Result<Vec<StorageDevice>, String>,
    },
    SyncEvent(SyncEvent),
    SyncDone {
        report: Result<SyncReport, String>,
        playlists: Option<Result<PlaylistReport, String>>,
    },
    PlaylistsDone(Result<PlaylistReport, String>),
    StatsDone(Result<LibraryStats, String>),
    MountDone(Result<String, String>),
    SystemThemeDetected(ResolvedTheme),
}

/// Estado editable del formulario de perfiles para evitar mutar la config antes de validar/guardar.
#[derive(Clone)]
struct ProfileDraft {
    description: String,
    source_is_smb: bool,
    smb_server: String,
    smb_share: String,
    smb_subpath: String,
    smb_auto_mount: bool,
    local_source_path: String,
    dest_is_device: bool,
    dest_uuid: String,
    dest_label: String,
    dest_subpath: String,
    dest_fallback_path: String,
    dest_direct_path: String,
    sync_delete: bool,
    sync_update_only: bool,
    sync_modify_window: u32,
    sync_excludes: String,
    pl_enabled: bool,
    pl_format: PlaylistFormat,
    pl_directory: String,
    pl_extended_header: bool,
    pl_relative_prefix: String,
    pl_artist: bool,
    pl_album: bool,
    pl_all: bool,
    pl_all_name: String,
    pl_clean_existing: bool,
    pl_extensions: String,
}

impl ProfileDraft {
    fn from_profile(_name: &str, p: &Profile) -> Self {
        let (source_is_smb, smb_server, smb_share, smb_subpath, smb_auto_mount, local_source_path) =
            match &p.source {
                SourceConfig::Smb {
                    server,
                    share,
                    subpath,
                    auto_mount,
                } => (
                    true,
                    server.clone(),
                    share.clone(),
                    subpath.clone(),
                    *auto_mount,
                    String::new(),
                ),
                SourceConfig::Local { path } => (
                    false,
                    String::new(),
                    String::new(),
                    String::new(),
                    true,
                    path.display().to_string(),
                ),
            };

        let (dest_is_device, dest_uuid, dest_label, dest_subpath, dest_fallback_path, dest_direct_path) =
            match &p.destination {
                DestinationConfig::Device {
                    uuid,
                    label,
                    subpath,
                    fallback_path,
                } => (
                    true,
                    uuid.clone().unwrap_or_default(),
                    label.clone().unwrap_or_default(),
                    subpath.clone().unwrap_or_default(),
                    fallback_path
                        .as_ref()
                        .map(|pb| pb.display().to_string())
                        .unwrap_or_default(),
                    String::new(),
                ),
                DestinationConfig::Path { path } => (
                    false,
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    path.display().to_string(),
                ),
            };

        Self {
            description: p.description.clone(),
            source_is_smb,
            smb_server,
            smb_share,
            smb_subpath,
            smb_auto_mount,
            local_source_path,
            dest_is_device,
            dest_uuid,
            dest_label,
            dest_subpath,
            dest_fallback_path,
            dest_direct_path,
            sync_delete: p.sync.delete,
            sync_update_only: p.sync.update_only,
            sync_modify_window: p.sync.modify_window,
            sync_excludes: p.sync.exclude.join(", "),
            pl_enabled: p.playlists.enabled,
            pl_format: p.playlists.format,
            pl_directory: p.playlists.directory.clone(),
            pl_extended_header: p.playlists.extended_header,
            pl_relative_prefix: p.playlists.relative_prefix.clone(),
            pl_artist: p.playlists.generate_artist,
            pl_album: p.playlists.generate_album,
            pl_all: p.playlists.generate_all,
            pl_all_name: p.playlists.all_tracks_name.clone(),
            pl_clean_existing: p.playlists.clean_existing,
            pl_extensions: p.playlists.extensions.join(", "),
        }
    }

    fn to_profile(&self) -> Profile {
        let source = if self.source_is_smb {
            SourceConfig::Smb {
                server: self.smb_server.trim().to_string(),
                share: self.smb_share.trim().to_string(),
                subpath: self.smb_subpath.trim().to_string(),
                auto_mount: self.smb_auto_mount,
            }
        } else {
            SourceConfig::Local {
                path: PathBuf::from(self.local_source_path.trim()),
            }
        };

        let opt_str = |s: &str| {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        };

        let destination = if self.dest_is_device {
            DestinationConfig::Device {
                uuid: opt_str(&self.dest_uuid),
                label: opt_str(&self.dest_label),
                subpath: opt_str(&self.dest_subpath),
                fallback_path: opt_str(&self.dest_fallback_path).map(PathBuf::from),
            }
        } else {
            DestinationConfig::Path {
                path: PathBuf::from(self.dest_direct_path.trim()),
            }
        };

        let exclude: Vec<String> = self
            .sync_excludes
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        let extensions: Vec<String> = self
            .pl_extensions
            .split(',')
            .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        Profile {
            description: self.description.trim().to_string(),
            source,
            destination,
            sync: SyncOptions {
                delete: self.sync_delete,
                modify_window: self.sync_modify_window,
                update_only: self.sync_update_only,
                exclude,
                extra_args: Vec::new(),
            },
            playlists: PlaylistOptions {
                enabled: self.pl_enabled,
                format: self.pl_format,
                directory: if self.pl_directory.trim().is_empty() {
                    "Playlists".to_string()
                } else {
                    self.pl_directory.trim().to_string()
                },
                extended_header: self.pl_extended_header,
                relative_prefix: self.pl_relative_prefix.clone(),
                generate_artist: self.pl_artist,
                generate_album: self.pl_album,
                generate_all: self.pl_all,
                all_tracks_name: if self.pl_all_name.trim().is_empty() {
                    "_All Tracks".to_string()
                } else {
                    self.pl_all_name.trim().to_string()
                },
                clean_existing: self.pl_clean_existing,
                extensions: if extensions.is_empty() {
                    PlaylistOptions::default().extensions
                } else {
                    extensions
                },
            },
        }
    }
}

struct MixtapeApp {
    view: View,
    config: MixtapeConfig,
    config_path: PathBuf,
    active_profile_name: String,

    // Opciones de ejecución rápida
    dry_run: bool,
    make_playlists: bool,
    delete_mode: bool,

    // Estado del entorno
    resolved_source: Option<ResolvedSource>,
    source_error: Option<String>,
    resolved_dest: Option<ResolvedDestination>,
    dest_error: Option<String>,
    devices: Vec<StorageDevice>,
    show_all_devices: bool,

    // Ejecución
    active_job: Option<ActiveJob>,
    cancel_flag: Arc<AtomicBool>,
    progress: SyncProgress,
    changes: Vec<FileChange>,
    change_filter: ChangeFilter,
    last_report: Option<SyncReport>,
    last_playlist_report: Option<PlaylistReport>,
    last_preview_bytes: Option<(String, bool, u64)>,

    // Biblioteca
    library_stats: Option<LibraryStats>,

    // Editor de perfiles
    editing_profile_key: String,
    draft: ProfileDraft,
    new_profile_name: String,

    // Toast
    toast: Option<(String, bool, Instant)>,

    // Apariencia e idioma
    system_theme: ResolvedTheme,
    system_language: Language,
    lang: Language,
    palette: Palette,
    accent_rgb: [u8; 3],
    palette_dirty: bool,
    accent_save_pending: bool,
    last_system_theme_check: Instant,
    system_theme_inflight: bool,

    tx: Sender<GuiEvent>,
    rx: Receiver<GuiEvent>,
}

impl MixtapeApp {
    fn new(cc: &eframe::CreationContext<'_>, cli: Cli) -> Self {
        install_fonts(&cc.egui_ctx);

        let (mut config, config_path, _) =
            MixtapeConfig::load_or_default(cli.config.as_deref()).unwrap_or_else(|_| {
                (
                    MixtapeConfig::default(),
                    mixtape_core::config::default_config_path(),
                    false,
                )
            });

        if let Some(lang_arg) = cli.lang {
            config.ui.language = lang_arg.into();
        }
        let system_language = detect_system_language();
        let lang = resolve_language(config.ui.language, Some(system_language));

        let accent_rgb = config.ui.accent_rgb();
        let system_theme = cc
            .egui_ctx
            .system_theme()
            .map(|t| match t {
                egui::Theme::Light => ResolvedTheme::Light,
                egui::Theme::Dark => ResolvedTheme::Dark,
            })
            .unwrap_or(ResolvedTheme::Dark);
        let resolved_theme = resolve_theme_mode(config.ui.theme, Some(system_theme));
        let palette = Palette::for_theme(resolved_theme, accent_rgb);
        apply_palette(&cc.egui_ctx, &palette);

        let active_name = cli
            .profile
            .filter(|p| config.profiles.contains_key(p))
            .unwrap_or_else(|| config.active_profile.clone());

        let (make_playlists, delete_mode, draft) = config
            .get_profile(Some(&active_name))
            .map(|(k, p)| {
                (
                    p.playlists.enabled,
                    p.sync.delete,
                    ProfileDraft::from_profile(k, p),
                )
            })
            .unwrap_or_else(|_| {
                let def = MixtapeConfig::default();
                let (k, p) = def.get_profile(None).expect("default profile");
                (true, false, ProfileDraft::from_profile(k, p))
            });

        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            view: View::Sync,
            config,
            config_path,
            active_profile_name: active_name.clone(),
            dry_run: false,
            make_playlists,
            delete_mode,
            resolved_source: None,
            source_error: None,
            resolved_dest: None,
            dest_error: None,
            devices: Vec::new(),
            show_all_devices: false,
            active_job: None,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            progress: SyncProgress::default(),
            changes: Vec::new(),
            change_filter: ChangeFilter::All,
            last_report: None,
            last_playlist_report: None,
            last_preview_bytes: None,
            library_stats: None,
            editing_profile_key: active_name,
            draft,
            new_profile_name: String::new(),
            toast: None,
            system_theme,
            system_language,
            lang,
            palette,
            accent_rgb,
            palette_dirty: false,
            accent_save_pending: false,
            last_system_theme_check: Instant::now(),
            system_theme_inflight: false,
            tx,
            rx,
        };
        app.spawn_system_theme_check();
        app.refresh_environment();
        app
    }

    fn current_profile(&self) -> Option<&Profile> {
        self.config
            .get_profile(Some(&self.active_profile_name))
            .ok()
            .map(|(_, p)| p)
    }

    fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error, Instant::now()));
    }

    fn spawn_system_theme_check(&mut self) {
        if self.system_theme_inflight {
            return;
        }
        self.system_theme_inflight = true;
        self.last_system_theme_check = Instant::now();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let detected = detect_system_theme();
            let _ = tx.send(GuiEvent::SystemThemeDetected(detected));
        });
    }

    fn rebuild_palette(&mut self) {
        let resolved = resolve_theme_mode(self.config.ui.theme, Some(self.system_theme));
        let next = Palette::for_theme(resolved, self.accent_rgb);
        if next != self.palette {
            self.palette = next;
            self.palette_dirty = true;
        }
    }

    fn save_ui_config(&mut self) {
        self.config.ui.accent = format_hex_rgb(self.accent_rgb);
        if let Err(e) = self.config.save(&self.config_path) {
            let msg = i18n::fmt_toast_error(
                self.lang,
                "Error guardando ajustes",
                "Error saving settings",
                &e.to_string(),
            );
            self.set_toast(msg, true);
        }
    }

    fn recompute_language(&mut self) {
        self.lang = resolve_language(self.config.ui.language, Some(self.system_language));
    }

    fn refresh_environment(&self) {
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        let tx = self.tx.clone();
        thread::spawn(move || {
            let devices_res = discover_devices().map_err(|e| e.to_string());
            let dest_res = match &devices_res {
                Ok(devs) => {
                    resolve_destination(&profile.destination, devs).map_err(|e| e.to_string())
                }
                Err(_) => resolve_destination(&profile.destination, &[]).map_err(|e| e.to_string()),
            };
            let src_res = resolve_source(&profile.source, false).map_err(|e| e.to_string());
            let _ = tx.send(GuiEvent::EnvironmentRefreshed {
                source: src_res,
                destination: dest_res,
                devices: devices_res,
            });
        });
    }

    fn activate_profile(&mut self, name: String) {
        if let Ok((_, p)) = self.config.get_profile(Some(&name)) {
            let make_pl = p.playlists.enabled;
            let del_mode = p.sync.delete;
            let draft = ProfileDraft::from_profile(&name, p);
            self.active_profile_name = name.clone();
            self.make_playlists = make_pl;
            self.delete_mode = del_mode;
            let _ = self.config.set_active_profile(&name);
            self.editing_profile_key = name.clone();
            self.draft = draft;
            self.set_toast(i18n::fmt_toast_profile_active(self.lang, &name), false);
            self.refresh_environment();
        }
    }

    fn start_sync(&mut self, force_dry_run: bool) {
        if self.active_job.is_some() {
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            self.set_toast(i18n::strings(self.lang).toast_no_active_profile, true);
            return;
        };
        let effective_dry_run = force_dry_run || self.dry_run;
        let run_playlists = self.make_playlists && !effective_dry_run;
        let mut sync_opts = profile.sync.clone();
        sync_opts.delete = self.delete_mode;

        self.active_job = Some(if effective_dry_run {
            ActiveJob::Preview
        } else {
            ActiveJob::Sync
        });
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel_flag);
        self.progress = SyncProgress::default();
        self.changes.clear();
        self.last_report = None;
        self.last_playlist_report = None;

        let cached_src = self.resolved_source.as_ref().map(|s| s.path.clone());
        let cached_dst = self.resolved_dest.as_ref().map(|d| d.path.clone());
        let tx = self.tx.clone();

        thread::spawn(move || {
            let src_path = match cached_src {
                Some(p) if p.is_dir() => p,
                _ => match resolve_source(&profile.source, true) {
                    Ok(s) => s.path,
                    Err(e) => {
                        let _ = tx.send(GuiEvent::SyncDone {
                            report: Err(e.to_string()),
                            playlists: None,
                        });
                        return;
                    }
                },
            };

            let dst_path = match cached_dst {
                Some(p) if p.is_dir() => p,
                _ => {
                    let devs = discover_devices().unwrap_or_default();
                    match resolve_destination(&profile.destination, &devs) {
                        Ok(d) => d.path,
                        Err(e) => {
                            let _ = tx.send(GuiEvent::SyncDone {
                                report: Err(e.to_string()),
                                playlists: None,
                            });
                            return;
                        }
                    }
                }
            };

            let req = SyncRequest {
                source: src_path,
                destination: dst_path.clone(),
                options: sync_opts,
                dry_run: effective_dry_run,
                protected_dirs: vec![profile.playlists.directory.clone()],
            };

            let tx_ev = tx.clone();
            let rep_res = run_sync(&req, Arc::clone(&cancel), |ev| {
                let _ = tx_ev.send(GuiEvent::SyncEvent(ev));
            });

            match rep_res {
                Ok(rep) => {
                    let pl_res = if run_playlists && !rep.cancelled {
                        Some(
                            generate_playlists(&dst_path, &profile.playlists, false)
                                .map_err(|e| e.to_string()),
                        )
                    } else {
                        None
                    };
                    let _ = tx.send(GuiEvent::SyncDone {
                        report: Ok(rep),
                        playlists: pl_res,
                    });
                }
                Err(e) => {
                    let _ = tx.send(GuiEvent::SyncDone {
                        report: Err(e.to_string()),
                        playlists: None,
                    });
                }
            }
        });
    }

    fn start_playlists_only(&mut self) {
        if self.active_job.is_some() {
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        let Some(dst) = self.resolved_dest.as_ref().map(|d| d.path.clone()) else {
            self.set_toast(i18n::strings(self.lang).toast_dest_disconnected, true);
            return;
        };

        self.active_job = Some(ActiveJob::Playlists);
        let dry = self.dry_run;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res =
                generate_playlists(&dst, &profile.playlists, dry).map_err(|e| e.to_string());
            let _ = tx.send(GuiEvent::PlaylistsDone(res));
        });
    }

    fn start_mount_smb(&mut self) {
        if self.active_job.is_some() {
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        let SourceConfig::Smb { server, share, .. } = profile.source else {
            return;
        };
        self.active_job = Some(ActiveJob::Mount);
        let lang = self.lang;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = mount_smb_gio(&server, &share)
                .map(|()| i18n::fmt_toast_smb_mounted(lang, &server, &share))
                .map_err(|e| e.to_string());
            let _ = tx.send(GuiEvent::MountDone(res));
        });
    }

    fn start_mount_device(&mut self, dev_path: String) {
        if self.active_job.is_some() {
            return;
        }
        self.active_job = Some(ActiveJob::Mount);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = mount_block_device(&dev_path).map_err(|e| e.to_string());
            let _ = tx.send(GuiEvent::MountDone(res));
        });
    }

    fn start_scan_library(&mut self, root: PathBuf) {
        if self.active_job.is_some() {
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        self.active_job = Some(ActiveJob::ScanLibrary);
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel_flag);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = scan_library(&root, &profile.playlists, Some(&cancel))
                .map_err(|e| e.to_string());
            let _ = tx.send(GuiEvent::StatsDone(res));
        });
    }

    fn assign_device_as_destination(&mut self, dev: &StorageDevice) {
        let name = self.active_profile_name.clone();
        let new_dest = DestinationConfig::Device {
            uuid: dev.uuid.clone(),
            label: dev.label.clone(),
            subpath: None,
            fallback_path: dev.mountpoint.clone(),
        };
        if let Ok((_, prof)) = self.config.get_profile_mut(Some(&name)) {
            prof.destination = new_dest;
            let cloned = prof.clone();
            if let Err(e) = self.config.save(&self.config_path) {
                self.set_toast(
                    i18n::fmt_toast_error(
                        self.lang,
                        "Error guardando config",
                        "Error saving config",
                        &e.to_string(),
                    ),
                    true,
                );
            } else {
                if self.editing_profile_key == name {
                    self.draft = ProfileDraft::from_profile(&name, &cloned);
                }
                self.set_toast(
                    i18n::fmt_toast_device_assigned(self.lang, &dev.name, &name),
                    false,
                );
                self.refresh_environment();
            }
        }
    }

    fn drain_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                GuiEvent::EnvironmentRefreshed {
                    source,
                    destination,
                    devices,
                } => {
                    match source {
                        Ok(s) => {
                            self.resolved_source = Some(s);
                            self.source_error = None;
                        }
                        Err(e) => {
                            self.resolved_source = None;
                            self.source_error = Some(e);
                        }
                    }
                    match destination {
                        Ok(d) => {
                            self.resolved_dest = Some(d);
                            self.dest_error = None;
                        }
                        Err(e) => {
                            self.resolved_dest = None;
                            self.dest_error = Some(e);
                        }
                    }
                    if let Ok(devs) = devices {
                        self.devices = devs;
                    }
                }
                GuiEvent::SyncEvent(sev) => match sev {
                    SyncEvent::Progress(p) => self.progress = p,
                    SyncEvent::FileChanged(ch) => {
                        if matches!(
                            ch.kind,
                            ChangeKind::Added | ChangeKind::Updated | ChangeKind::Deleted
                        ) {
                            self.progress.current_file = Some(ch.rel_path.clone());
                            self.changes.push(ch);
                        }
                    }
                    SyncEvent::Started { .. }
                    | SyncEvent::LogLine(_)
                    | SyncEvent::Finished(_) => {}
                },
                GuiEvent::SyncDone { report, playlists } => {
                    self.active_job = None;
                    match report {
                        Ok(rep) => {
                            if rep.dry_run && !rep.cancelled {
                                self.last_preview_bytes = Some((
                                    self.active_profile_name.clone(),
                                    self.delete_mode,
                                    rep.pending_transfer_bytes(),
                                ));
                            } else if !rep.dry_run && !rep.cancelled {
                                self.last_preview_bytes = None;
                            }
                            let msg = if rep.cancelled {
                                i18n::strings(self.lang).toast_sync_cancelled.to_string()
                            } else if rep.dry_run {
                                i18n::fmt_toast_preview_done(
                                    self.lang,
                                    rep.added_count,
                                    rep.updated_count,
                                    rep.deleted_count,
                                    &format_bytes(rep.pending_transfer_bytes()),
                                )
                            } else {
                                i18n::fmt_toast_sync_done(
                                    self.lang,
                                    &format_duration(rep.duration_secs),
                                    rep.added_count,
                                    rep.updated_count,
                                    rep.deleted_count,
                                )
                            };
                            self.last_report = Some(rep);
                            if let Some(pl_res) = playlists {
                                match pl_res {
                                    Ok(pl) => {
                                        let n = pl.playlists.len();
                                        self.last_playlist_report = Some(pl);
                                        self.set_toast(
                                            i18n::fmt_toast_playlists_created(self.lang, &msg, n),
                                            false,
                                        );
                                    }
                                    Err(e) => {
                                        let err_msg = i18n::fmt_toast_error(
                                            self.lang,
                                            &format!("{msg} Error playlists"),
                                            &format!("{msg} Playlist error"),
                                            &e,
                                        );
                                        self.set_toast(err_msg, true);
                                    }
                                }
                            } else {
                                self.set_toast(msg, false);
                            }
                            self.refresh_environment();
                        }
                        Err(e) => self.set_toast(
                            i18n::fmt_toast_error(self.lang, "Error rsync", "rsync error", &e),
                            true,
                        ),
                    }
                }
                GuiEvent::PlaylistsDone(res) => {
                    self.active_job = None;
                    match res {
                        Ok(pl) => {
                            let msg = i18n::fmt_toast_playlists_done(
                                self.lang,
                                pl.playlists.len(),
                                pl.total_tracks,
                            );
                            self.last_playlist_report = Some(pl);
                            self.set_toast(msg, false);
                        }
                        Err(e) => self.set_toast(
                            i18n::fmt_toast_error(
                                self.lang,
                                "Error generando playlists",
                                "Error generating playlists",
                                &e,
                            ),
                            true,
                        ),
                    }
                }
                GuiEvent::StatsDone(res) => {
                    self.active_job = None;
                    match res {
                        Ok(st) => {
                            let msg = i18n::fmt_toast_stats_done(
                                self.lang,
                                st.total_tracks,
                                &format_bytes(st.total_bytes),
                            );
                            self.library_stats = Some(st);
                            self.set_toast(msg, false);
                        }
                        Err(e) => self.set_toast(
                            i18n::fmt_toast_error(
                                self.lang,
                                "Error escaneando",
                                "Scan error",
                                &e,
                            ),
                            true,
                        ),
                    }
                }
                GuiEvent::MountDone(res) => {
                    self.active_job = None;
                    match res {
                        Ok(msg) => {
                            self.set_toast(msg, false);
                            self.refresh_environment();
                        }
                        Err(e) => self.set_toast(
                            i18n::fmt_toast_error(
                                self.lang,
                                "Error al montar",
                                "Mount error",
                                &e,
                            ),
                            true,
                        ),
                    }
                }
                GuiEvent::SystemThemeDetected(detected) => {
                    self.system_theme_inflight = false;
                    if detected != self.system_theme {
                        self.system_theme = detected;
                        self.rebuild_palette();
                    }
                }
            }
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let s = i18n::strings(self.lang);
        egui::ScrollArea::vertical()
            .id_salt("sidebar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("◈")
                            .size(20.0)
                            .color(self.palette.accent_text)
                            .strong(),
                    );
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Mixtape")
                                .size(18.0)
                                .strong()
                                .color(self.palette.text_primary),
                        );
                        ui.label(
                            RichText::new(s.subtitle)
                                .size(11.0)
                                .color(self.palette.text_muted),
                        );
                    });
                });

                ui.add_space(18.0);

                for view in View::ALL {
                    let selected = self.view == view;
                    let fill = if selected {
                        self.palette.bg_control
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if selected {
                        Stroke::new(1.0, self.palette.accent)
                    } else {
                        Stroke::NONE
                    };
                    let text_col = if selected {
                        self.palette.text_primary
                    } else {
                        self.palette.text_secondary
                    };
                    let btn = egui::Button::new(
                        RichText::new(view.label(self.lang))
                            .size(14.0)
                            .color(text_col),
                    )
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(RADIUS_CONTROL)
                    .min_size(Vec2::new(ui.available_width(), 34.0));
                    if ui.add(btn).clicked() {
                        self.view = view;
                    }
                }

                let spacer = (ui.available_height() - 56.0).max(16.0);
                ui.add_space(spacer);

                ui.label(
                    RichText::new(s.config_label)
                        .size(10.5)
                        .color(self.palette.text_secondary),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(self.config_path.display().to_string())
                            .size(10.5)
                            .color(self.palette.text_muted),
                    )
                    .wrap(),
                );
            });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let s = i18n::strings(self.lang);
        ui.horizontal_centered(|ui| {
            ui.label(
                RichText::new(self.view.label(self.lang))
                    .size(16.0)
                    .strong()
                    .color(self.palette.text_primary),
            );

            ui.add_space(16.0);
            ui.label(
                RichText::new(s.profile_label)
                    .size(12.5)
                    .color(self.palette.text_muted),
            );

            let keys: Vec<String> = self.config.profiles.keys().cloned().collect();
            let mut chosen = self.active_profile_name.clone();
            egui::ComboBox::from_id_salt("topbar_profile_combo")
                .selected_text(&chosen)
                .show_ui(ui, |ui| {
                    for k in &keys {
                        ui.selectable_value(&mut chosen, k.clone(), k);
                    }
                });
            if chosen != self.active_profile_name {
                self.activate_profile(chosen);
            }

            if ui.button(s.refresh_btn).clicked() {
                self.refresh_environment();
                self.set_toast(s.toast_refreshing, false);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(job) = self.active_job {
                    if ui.button(s.cancel_btn).clicked() {
                        self.cancel_flag.store(true, Ordering::Relaxed);
                    }
                    self.palette.status_badge(
                        ui,
                        job.label(self.lang),
                        self.palette.accent_text,
                    );
                } else if let Some((msg, is_err, at)) = &self.toast
                    && at.elapsed() < Duration::from_secs(12)
                {
                    let color = if *is_err {
                        self.palette.semantic_err
                    } else {
                        self.palette.semantic_ok
                    };
                    ui.label(RichText::new(msg).size(12.0).color(color));
                }
            });
        });
    }

    fn view_sync(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);

        // 1. Tarjetas Origen y Destino
        ui.columns(2, |cols| {
            self.palette.card_frame().show(&mut cols[0], |ui| {
                ui.set_min_height(106.0);
                ui.horizontal(|ui| {
                    self.palette.section_heading(ui, s.source_heading);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(src) = &self.resolved_source {
                            self.palette.status_badge(
                                ui,
                                src.method.label_for(lang),
                                self.palette.semantic_ok,
                            );
                        } else {
                            self.palette
                                .status_badge(ui, s.disconnected, self.palette.semantic_err);
                        }
                    });
                });
                ui.add_space(6.0);
                if let Some(src) = &self.resolved_source {
                    ui.label(RichText::new(&src.display).strong().color(self.palette.text_primary));
                    ui.label(
                        RichText::new(src.path.display().to_string())
                            .size(11.5)
                            .color(self.palette.text_muted),
                    );
                } else {
                    ui.label(
                        RichText::new(
                            self.source_error
                                .as_deref()
                                .unwrap_or(s.source_not_mounted),
                        )
                        .size(12.0)
                        .color(self.palette.text_secondary),
                    );
                    if matches!(
                        self.current_profile().map(|p| &p.source),
                        Some(SourceConfig::Smb { .. })
                    ) {
                        ui.add_space(6.0);
                        if ui
                            .add_enabled(self.active_job.is_none(), egui::Button::new(s.mount_smb_btn))
                            .clicked()
                        {
                            self.start_mount_smb();
                        }
                    }
                }
            });

            self.palette.card_frame().show(&mut cols[1], |ui| {
                ui.set_min_height(106.0);
                ui.horizontal(|ui| {
                    self.palette.section_heading(ui, s.dest_heading);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(dst) = &self.resolved_dest {
                            self.palette.status_badge(ui, &dst.matched_by, self.palette.semantic_ok);
                        } else {
                            self.palette
                                .status_badge(ui, s.not_detected, self.palette.semantic_err);
                        }
                    });
                });
                ui.add_space(6.0);
                if let Some(dst) = self.resolved_dest.clone() {
                    ui.label(
                        RichText::new(dst.path.display().to_string())
                            .strong()
                            .color(self.palette.text_primary),
                    );
                    ui.add_space(6.0);
                    if let Some(sp) = dst.space {
                        let used_ratio = if sp.total_bytes > 0 {
                            sp.used_bytes as f32 / sp.total_bytes as f32
                        } else {
                            0.0
                        };
                        let delta_bytes = self
                            .last_report
                            .as_ref()
                            .filter(|r| r.dry_run)
                            .map(|r| r.pending_transfer_bytes())
                            .unwrap_or(0);
                        let delta_ratio = if sp.total_bytes > 0 {
                            delta_bytes as f32 / sp.total_bytes as f32
                        } else {
                            0.0
                        };
                        let label = i18n::fmt_free_of(
                            lang,
                            &format_bytes(sp.available_bytes),
                            &format_bytes(sp.total_bytes),
                            sp.used_percent,
                        );
                        self.palette.storage_bar(ui, used_ratio, delta_ratio, &label);
                    }
                } else {
                    ui.label(
                        RichText::new(
                            self.dest_error
                                .as_deref()
                                .unwrap_or(s.connect_sd_hint),
                        )
                        .size(12.0)
                        .color(self.palette.text_secondary),
                    );
                }
            });
        });

        ui.add_space(12.0);

        // 2. Opciones y botones de acción
        self.palette.card_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.dry_run, s.dry_run_chk);
                ui.checkbox(&mut self.make_playlists, s.playlists_chk);
                ui.checkbox(&mut self.delete_mode, s.delete_chk);
                if self.delete_mode {
                    self.palette.status_badge(
                        ui,
                        s.delete_warn_badge,
                        self.palette.semantic_err,
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let idle = self.active_job.is_none();
                    ui.add_enabled_ui(idle, |ui| {
                        let sync_lbl = if self.dry_run {
                            s.simulate_btn
                        } else {
                            s.sync_now_btn
                        };
                        if self.palette.accent_button(ui, sync_lbl).clicked() {
                            self.start_sync(false);
                        }
                        if ui.button(s.preview_btn).clicked() {
                            self.start_sync(true);
                        }
                        if ui.button(s.playlists_only_btn).clicked() {
                            self.start_playlists_only();
                        }
                    });
                });
            });
        });

        ui.add_space(12.0);

        // 3. Progreso y verificación de espacio
        self.palette.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                self.palette.section_heading(ui, s.progress_heading);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(rep) = &self.last_report {
                        let txt = i18n::fmt_report_summary(
                            lang,
                            rep.added_count,
                            &format_bytes(rep.added_bytes),
                            rep.updated_count,
                            &format_bytes(rep.updated_bytes),
                            rep.deleted_count,
                            &format_duration(rep.duration_secs),
                        );
                        ui.label(RichText::new(txt).size(12.0).color(self.palette.text_secondary));
                    } else if self.active_job.is_some() {
                        let mut added = 0usize;
                        let mut updated = 0usize;
                        let mut deleted = 0usize;
                        for ch in &self.changes {
                            match ch.kind {
                                ChangeKind::Added => added += 1,
                                ChangeKind::Updated => updated += 1,
                                ChangeKind::Deleted => deleted += 1,
                                ChangeKind::MetadataOnly | ChangeKind::Directory => {}
                            }
                        }
                        let txt = i18n::fmt_live_counts(lang, added, updated, deleted);
                        ui.label(RichText::new(txt).size(12.0).color(self.palette.text_secondary));
                    }
                });
            });
            ui.add_space(6.0);

            let expected_bytes = if self.active_job == Some(ActiveJob::Sync) {
                self.last_preview_bytes
                    .as_ref()
                    .filter(|(prof, del, _)| {
                        prof == &self.active_profile_name && *del == self.delete_mode
                    })
                    .map(|(_, _, b)| *b)
            } else {
                None
            };
            let eff_pct = self.progress.effective_percent(expected_bytes);
            let has_progress = !self.progress.speed.is_empty()
                || self.progress.remaining_checks.is_some()
                || self.progress.bytes_transferred > 0;

            let frac = if self.last_report.is_some() && self.active_job.is_none() {
                1.0
            } else if matches!(self.active_job, Some(ActiveJob::Sync | ActiveJob::Preview)) {
                (eff_pct / 100.0).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let bar_text = if let Some(job) = self.active_job {
                if matches!(job, ActiveJob::Sync | ActiveJob::Preview) {
                    if has_progress {
                        i18n::fmt_progress_bar(
                            lang,
                            eff_pct,
                            &format_bytes(self.progress.bytes_transferred),
                            if self.progress.speed.is_empty() {
                                "0B/s"
                            } else {
                                &self.progress.speed
                            },
                            if self.progress.eta.is_empty() {
                                "--:--"
                            } else {
                                &self.progress.eta
                            },
                            self.progress.checked_files(),
                        )
                    } else {
                        s.scanning_files.to_string()
                    }
                } else {
                    job.label(lang).to_string()
                }
            } else if let Some(rep) = &self.last_report {
                if rep.cancelled {
                    s.cancelled.to_string()
                } else if rep.dry_run {
                    s.preview_finished.to_string()
                } else {
                    s.sync_finished.to_string()
                }
            } else {
                s.waiting.to_string()
            };

            let bar_text_color = if frac > 0.5 {
                self.palette.accent_on_fill
            } else {
                self.palette.text_primary
            };
            ui.add(
                egui::ProgressBar::new(frac)
                    .fill(self.palette.accent)
                    .text(RichText::new(bar_text).color(bar_text_color))
                    .desired_width(ui.available_width())
                    .animate(self.active_job.is_some()),
            );

            if let Some(file) = &self.progress.current_file
                && self.active_job.is_some()
            {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(i18n::fmt_current_file(lang, file))
                        .size(11.5)
                        .color(self.palette.text_muted),
                );
            }

            if let Some(rep) = &self.last_report
                && rep.dry_run
                && let Some(sp) = self.resolved_dest.as_ref().and_then(|d| d.space)
            {
                ui.add_space(6.0);
                match check_space(&sp, rep.pending_transfer_bytes()) {
                    SpaceStatus::Ok => {
                        self.palette.status_badge(
                            ui,
                            &i18n::fmt_space_ok(
                                lang,
                                &format_bytes(rep.pending_transfer_bytes()),
                                &format_bytes(sp.available_bytes),
                            ),
                            self.palette.semantic_ok,
                        );
                    }
                    SpaceStatus::LowSpace { margin_bytes } => {
                        self.palette.status_badge(
                            ui,
                            &i18n::fmt_space_low(lang, &format_bytes(margin_bytes)),
                            self.palette.semantic_warn,
                        );
                    }
                    SpaceStatus::Insufficient { deficit_bytes } => {
                        self.palette.status_badge(
                            ui,
                            &i18n::fmt_space_insufficient(lang, &format_bytes(deficit_bytes)),
                            self.palette.semantic_err,
                        );
                    }
                }
            }
        });

        ui.add_space(12.0);

        // 4. Reporte de cambios y listas generadas
        self.palette.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                self.palette
                    .section_heading(ui, &i18n::fmt_changes_heading(lang, self.changes.len()));
                ui.add_space(12.0);
                ui.selectable_value(&mut self.change_filter, ChangeFilter::All, s.filter_all);
                ui.selectable_value(&mut self.change_filter, ChangeFilter::Added, s.filter_added);
                ui.selectable_value(
                    &mut self.change_filter,
                    ChangeFilter::Updated,
                    s.filter_updated,
                );
                ui.selectable_value(
                    &mut self.change_filter,
                    ChangeFilter::Deleted,
                    s.filter_deleted,
                );
            });
            ui.add_space(6.0);

            let filtered: Vec<&FileChange> = self
                .changes
                .iter()
                .filter(|c| match self.change_filter {
                    ChangeFilter::All => true,
                    ChangeFilter::Added => c.kind == ChangeKind::Added,
                    ChangeFilter::Updated => c.kind == ChangeKind::Updated,
                    ChangeFilter::Deleted => c.kind == ChangeKind::Deleted,
                })
                .collect();

            egui::ScrollArea::vertical()
                .id_salt("changes_scroll")
                .max_height(220.0)
                .auto_shrink([false, false])
                .show_rows(ui, 20.0, filtered.len().max(1), |ui, range| {
                    if filtered.is_empty() {
                        ui.label(
                            RichText::new(s.no_changes_yet)
                                .size(12.0)
                                .color(self.palette.text_muted),
                        );
                        return;
                    }
                    for idx in range {
                        if let Some(ch) = filtered.get(idx) {
                            ui.horizontal(|ui| {
                                let col = match ch.kind {
                                    ChangeKind::Added => self.palette.semantic_ok,
                                    ChangeKind::Updated => self.palette.semantic_info,
                                    ChangeKind::Deleted => self.palette.semantic_err,
                                    _ => self.palette.text_muted,
                                };
                                let tag = i18n::fmt_change_tag(lang, ch.kind);
                                ui.label(RichText::new(tag).monospace().strong().color(col));
                                ui.label(
                                    RichText::new(format!("{:>9}", format_bytes(ch.size_bytes)))
                                        .monospace()
                                        .size(11.5)
                                        .color(self.palette.text_muted),
                                );
                                ui.label(
                                    RichText::new(&ch.rel_path)
                                        .size(12.0)
                                        .color(self.palette.text_primary),
                                );
                            });
                        }
                    }
                });

            if let Some(pl) = &self.last_playlist_report {
                ui.separator();
                ui.label(
                    RichText::new(i18n::fmt_playlists_header(
                        lang,
                        &pl.output_dir.display().to_string(),
                        pl.playlists.len(),
                        pl.total_tracks,
                    ))
                    .strong()
                    .color(self.palette.semantic_ok),
                );
                egui::ScrollArea::vertical()
                    .id_salt("playlists_summary_scroll")
                    .max_height(110.0)
                    .show(ui, |ui| {
                        for p in &pl.playlists {
                            let kind_tag = match p.kind {
                                PlaylistKind::All => s.kind_global,
                                PlaylistKind::Artist => s.kind_artist,
                                PlaylistKind::Album => s.kind_album,
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("[{kind_tag}]"))
                                        .monospace()
                                        .size(11.0)
                                        .color(self.palette.accent_text),
                                );
                                ui.label(
                                    RichText::new(i18n::fmt_playlist_item(
                                        lang,
                                        &p.name,
                                        p.track_count,
                                    ))
                                    .size(12.0)
                                    .color(self.palette.text_primary),
                                );
                            });
                        }
                    });
            }
        });
    }

    fn view_devices(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);

        self.palette.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                self.palette.section_heading(ui, s.devices_heading);
                ui.add_space(12.0);
                ui.checkbox(&mut self.show_all_devices, s.show_all_disks);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(s.detect_btn).clicked() {
                        self.refresh_environment();
                    }
                });
            });
            ui.add_space(8.0);

            let devs: Vec<StorageDevice> = self
                .devices
                .iter()
                .filter(|d| self.show_all_devices || d.removable)
                .cloned()
                .collect();

            if devs.is_empty() {
                ui.label(RichText::new(s.no_removable_devices).color(self.palette.text_muted));
            } else {
                for dev in devs {
                    egui::Frame::new()
                        .fill(self.palette.bg_control)
                        .stroke(Stroke::new(1.0, self.palette.border_subtle))
                        .corner_radius(RADIUS_CONTROL)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    let title = match (&dev.label, &dev.model) {
                                        (Some(l), Some(m)) => format!("{} — {} ({})", dev.name, l, m),
                                        (Some(l), None) => format!("{} — {}", dev.name, l),
                                        (None, Some(m)) => format!("{} ({})", dev.name, m),
                                        (None, None) => dev.name.clone(),
                                    };
                                    ui.label(
                                        RichText::new(title)
                                            .strong()
                                            .color(self.palette.text_primary),
                                    );
                                    let mp_str = dev
                                        .mountpoint
                                        .as_ref()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or_else(|| s.not_mounted.to_string());
                                    ui.label(
                                        RichText::new(i18n::fmt_device_meta(
                                            lang,
                                            dev.uuid.as_deref().unwrap_or("-"),
                                            dev.transport.as_deref().unwrap_or("-"),
                                            &mp_str,
                                        ))
                                        .size(11.5)
                                        .color(self.palette.text_secondary),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if self.palette.accent_button(ui, s.use_as_dest_btn).clicked() {
                                        self.assign_device_as_destination(&dev);
                                    }
                                    if dev.mountpoint.is_none()
                                        && ui
                                            .add_enabled(
                                                self.active_job.is_none(),
                                                egui::Button::new(s.mount_btn),
                                            )
                                            .clicked()
                                    {
                                        self.start_mount_device(dev.dev_path.clone());
                                    }
                                });
                            });

                            let total = dev.fs_size_bytes.unwrap_or(dev.size_bytes);
                            if total > 0 {
                                ui.add_space(6.0);
                                let avail = dev.fs_avail_bytes.unwrap_or(0);
                                let used = total.saturating_sub(avail);
                                let ratio = if dev.fs_avail_bytes.is_some() {
                                    used as f32 / total as f32
                                } else {
                                    0.0
                                };
                                let lbl = if dev.fs_avail_bytes.is_some() {
                                    i18n::fmt_device_free(
                                        lang,
                                        &format_bytes(avail),
                                        &format_bytes(total),
                                    )
                                } else {
                                    i18n::fmt_device_capacity(lang, &format_bytes(total))
                                };
                                self.palette.storage_bar(ui, ratio, 0.0, &lbl);
                            }
                        });
                    ui.add_space(6.0);
                }
            }
        });

        ui.add_space(12.0);

        self.palette.card_frame().show(ui, |ui| {
            self.palette.section_heading(ui, s.smb_heading);
            ui.add_space(6.0);
            match self.current_profile().map(|p| &p.source).cloned() {
                Some(SourceConfig::Smb { server, share, .. }) => {
                    ui.horizontal(|ui| {
                        if let Some(src) = &self.resolved_source {
                            self.palette.status_badge(ui, s.mounted, self.palette.semantic_ok);
                            ui.label(format!("//{server}/{share} → {}", src.path.display()));
                        } else {
                            self.palette
                                .status_badge(ui, s.unmounted, self.palette.semantic_err);
                            ui.label(format!("//{server}/{share}"));
                            if ui
                                .add_enabled(
                                    self.active_job.is_none(),
                                    egui::Button::new(s.mount_smb_btn),
                                )
                                .clicked()
                            {
                                self.start_mount_smb();
                            }
                        }
                    });
                }
                Some(SourceConfig::Local { path }) => {
                    ui.label(format!("{} {}", s.local_source_prefix, path.display()));
                }
                None => {}
            }
        });
    }

    fn view_library(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);

        self.palette.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                self.palette.section_heading(ui, s.library_heading);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let idle = self.active_job.is_none();
                    if let Some(dst) = self.resolved_dest.as_ref().map(|d| d.path.clone())
                        && ui
                            .add_enabled(idle, egui::Button::new(s.scan_dest_btn))
                            .clicked()
                    {
                        self.start_scan_library(dst);
                    }
                    if let Some(src) = self.resolved_source.as_ref().map(|s| s.path.clone())
                        && ui
                            .add_enabled(idle, egui::Button::new(s.scan_source_btn))
                            .clicked()
                    {
                        self.start_scan_library(src);
                    }
                });
            });

            if let Some(st) = &self.library_stats {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(i18n::fmt_scanned_path(lang, &st.root.display().to_string()))
                        .size(12.0)
                        .color(self.palette.text_muted),
                );
                ui.add_space(10.0);

                ui.columns(5, |cols| {
                    kpi_card(
                        &mut cols[0],
                        &self.palette,
                        s.kpi_tracks,
                        &st.total_tracks.to_string(),
                        self.palette.accent_text,
                    );
                    kpi_card(
                        &mut cols[1],
                        &self.palette,
                        s.kpi_artists,
                        &st.artists_count.to_string(),
                        self.palette.semantic_ok,
                    );
                    kpi_card(
                        &mut cols[2],
                        &self.palette,
                        s.kpi_albums,
                        &st.albums_count.to_string(),
                        self.palette.semantic_info,
                    );
                    kpi_card(
                        &mut cols[3],
                        &self.palette,
                        s.kpi_size,
                        &format_bytes(st.total_bytes),
                        self.palette.text_primary,
                    );
                    kpi_card(
                        &mut cols[4],
                        &self.palette,
                        s.kpi_playlists,
                        &st.playlist_count.to_string(),
                        self.palette.text_secondary,
                    );
                });
            } else {
                ui.add_space(8.0);
                ui.label(RichText::new(s.scan_hint).color(self.palette.text_muted));
            }
        });

        if let Some(st) = self.library_stats.clone() {
            ui.add_space(12.0);
            ui.columns(2, |cols| {
                self.palette.card_frame().show(&mut cols[0], |ui| {
                    self.palette.section_heading(ui, s.format_dist_heading);
                    ui.add_space(8.0);
                    for f in &st.formats {
                        let frac = (f.percent_tracks / 100.0).clamp(0.0, 1.0);
                        let txt_col = if frac > 0.5 {
                            self.palette.accent_on_fill
                        } else {
                            self.palette.text_primary
                        };
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{:<6}", f.extension))
                                    .monospace()
                                    .strong()
                                    .color(self.palette.accent_text),
                            );
                            ui.add(
                                egui::ProgressBar::new(frac)
                                    .fill(self.palette.accent)
                                    .desired_width(140.0)
                                    .text(RichText::new(format!("{:.1}%", f.percent_tracks)).color(txt_col)),
                            );
                            ui.label(
                                RichText::new(format!("{} ({})", f.count, format_bytes(f.bytes)))
                                    .size(11.5)
                                    .color(self.palette.text_secondary),
                            );
                        });
                    }
                });

                self.palette.card_frame().show(&mut cols[1], |ui| {
                    self.palette.section_heading(ui, s.top_artists_heading);
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .id_salt("top_artists_scroll")
                        .max_height(300.0)
                        .show(ui, |ui| {
                            for a in st.top_artists.iter().take(40) {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&a.name).color(self.palette.text_primary));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(i18n::fmt_artist_stats(
                                                lang,
                                                a.albums,
                                                a.tracks,
                                                &format_bytes(a.bytes),
                                            ))
                                            .size(11.5)
                                            .color(self.palette.text_secondary),
                                        );
                                    });
                                });
                                ui.separator();
                            }
                        });
                });
            });
        }
    }

    fn view_profiles(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);

        ui.columns(2, |cols| {
            // Lista y acciones de perfiles
            self.palette.card_frame().show(&mut cols[0], |ui| {
                self.palette.section_heading(ui, s.saved_profiles_heading);
                ui.add_space(8.0);

                let keys: Vec<String> = self.config.profiles.keys().cloned().collect();
                for key in &keys {
                    let is_active = key == &self.active_profile_name;
                    let is_editing = key == &self.editing_profile_key;
                    ui.horizontal(|ui| {
                        let prefix = if is_active { "★ " } else { "  " };
                        if ui
                            .selectable_label(is_editing, format!("{prefix}{key}"))
                            .clicked()
                            && let Some(p) = self.config.profiles.get(key)
                        {
                            self.editing_profile_key = key.clone();
                            self.draft = ProfileDraft::from_profile(key, p);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !is_active && ui.small_button(s.activate_btn).clicked() {
                                self.activate_profile(key.clone());
                            }
                        });
                    });
                }

                ui.add_space(12.0);
                ui.separator();
                ui.label(
                    RichText::new(s.create_duplicate_heading)
                        .strong()
                        .color(self.palette.text_primary),
                );
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.new_profile_name);
                    if ui.button(s.create_btn).clicked() {
                        let name = self.new_profile_name.trim().to_string();
                        if name.is_empty() {
                            self.set_toast(s.toast_enter_profile_name, true);
                        } else if self.config.profiles.contains_key(&name) {
                            self.set_toast(i18n::fmt_toast_profile_exists(lang, &name), true);
                        } else {
                            let base = self.draft.to_profile();
                            self.config.profiles.insert(name.clone(), base.clone());
                            self.editing_profile_key = name.clone();
                            self.draft = ProfileDraft::from_profile(&name, &base);
                            self.new_profile_name.clear();
                            self.set_toast(i18n::fmt_toast_profile_created(lang, &name), false);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(s.duplicate_btn).clicked() {
                        let mut idx = 2usize;
                        let mut cand = format!("{}-{idx}", self.editing_profile_key);
                        while self.config.profiles.contains_key(&cand) {
                            idx += 1;
                            cand = format!("{}-{idx}", self.editing_profile_key);
                        }
                        let cloned = self.draft.to_profile();
                        self.config.profiles.insert(cand.clone(), cloned.clone());
                        self.editing_profile_key = cand.clone();
                        self.draft = ProfileDraft::from_profile(&cand, &cloned);
                        self.set_toast(i18n::fmt_toast_profile_duplicated(lang, &cand), false);
                    }

                    let can_delete = self.config.profiles.len() > 1;
                    if ui
                        .add_enabled(can_delete, egui::Button::new(s.delete_btn))
                        .clicked()
                    {
                        let target = self.editing_profile_key.clone();
                        self.config.profiles.remove(&target);
                        if let Some((first_k, first_p)) = self.config.profiles.iter().next() {
                            let fk = first_k.clone();
                            let fp = first_p.clone();
                            if self.active_profile_name == target {
                                self.active_profile_name = fk.clone();
                                let _ = self.config.set_active_profile(&fk);
                            }
                            self.editing_profile_key = fk.clone();
                            self.draft = ProfileDraft::from_profile(&fk, &fp);
                            self.set_toast(i18n::fmt_toast_profile_deleted(lang, &target), false);
                        }
                    }
                });
            });

            // Editor del perfil seleccionado
            self.palette.card_frame().show(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    self.palette
                        .section_heading(ui, &i18n::fmt_edit_profile(lang, &self.editing_profile_key));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.palette.accent_button(ui, s.save_config_btn).clicked() {
                            let updated = self.draft.to_profile();
                            let key = self.editing_profile_key.clone();
                            self.config.profiles.insert(key.clone(), updated);
                            if key == self.active_profile_name {
                                self.make_playlists = self.draft.pl_enabled;
                                self.delete_mode = self.draft.sync_delete;
                            }
                            match self.config.save(&self.config_path) {
                                Ok(()) => {
                                    self.set_toast(
                                        i18n::fmt_toast_saved(
                                            lang,
                                            &self.config_path.display().to_string(),
                                        ),
                                        false,
                                    );
                                    self.refresh_environment();
                                }
                                Err(e) => self.set_toast(
                                    i18n::fmt_toast_error(
                                        lang,
                                        "Error guardando",
                                        "Error saving",
                                        &e.to_string(),
                                    ),
                                    true,
                                ),
                            }
                        }
                    });
                });

                ui.add_space(8.0);
                ui.label(s.description_label);
                ui.text_edit_singleline(&mut self.draft.description);

                ui.separator();
                ui.label(
                    RichText::new(s.source_section)
                        .strong()
                        .color(self.palette.semantic_info),
                );
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.draft.source_is_smb, true, s.smb_network);
                    ui.radio_value(&mut self.draft.source_is_smb, false, s.local_path);
                });
                if self.draft.source_is_smb {
                    ui.horizontal(|ui| {
                        ui.label(s.server_label);
                        ui.text_edit_singleline(&mut self.draft.smb_server);
                    });
                    ui.horizontal(|ui| {
                        ui.label(s.share_label);
                        ui.text_edit_singleline(&mut self.draft.smb_share);
                    });
                    ui.horizontal(|ui| {
                        ui.label(s.subpath_label);
                        ui.text_edit_singleline(&mut self.draft.smb_subpath);
                    });
                    ui.checkbox(&mut self.draft.smb_auto_mount, s.auto_mount_chk);
                } else {
                    ui.horizontal(|ui| {
                        ui.label(s.source_path_label);
                        ui.text_edit_singleline(&mut self.draft.local_source_path);
                    });
                }

                ui.separator();
                ui.label(
                    RichText::new(s.dest_section)
                        .strong()
                        .color(self.palette.semantic_info),
                );
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.draft.dest_is_device, true, s.device_uuid_label);
                    ui.radio_value(&mut self.draft.dest_is_device, false, s.direct_path_label);
                });
                if self.draft.dest_is_device {
                    ui.horizontal(|ui| {
                        ui.label("UUID:");
                        ui.text_edit_singleline(&mut self.draft.dest_uuid);
                    });
                    ui.horizontal(|ui| {
                        ui.label(s.label_field);
                        ui.text_edit_singleline(&mut self.draft.dest_label);
                    });
                    ui.horizontal(|ui| {
                        ui.label(s.subpath_label);
                        ui.text_edit_singleline(&mut self.draft.dest_subpath);
                    });
                    ui.horizontal(|ui| {
                        ui.label(s.fallback_field);
                        ui.text_edit_singleline(&mut self.draft.dest_fallback_path);
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(s.dest_path_label);
                        ui.text_edit_singleline(&mut self.draft.dest_direct_path);
                    });
                }

                ui.separator();
                ui.label(
                    RichText::new("Rsync")
                        .strong()
                        .color(self.palette.semantic_info),
                );
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.draft.sync_update_only, s.update_only_chk);
                    ui.checkbox(&mut self.draft.sync_delete, "--delete");
                });
                ui.horizontal(|ui| {
                    ui.label("modify-window (s):");
                    ui.add(egui::DragValue::new(&mut self.draft.sync_modify_window).range(0..=10));
                });
                ui.label(s.excludes_label);
                ui.text_edit_singleline(&mut self.draft.sync_excludes);

                ui.separator();
                ui.label(
                    RichText::new("Playlists")
                        .strong()
                        .color(self.palette.semantic_info),
                );
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.draft.pl_enabled, s.enabled_chk);
                    ui.radio_value(&mut self.draft.pl_format, PlaylistFormat::M3u8, ".m3u8");
                    ui.radio_value(&mut self.draft.pl_format, PlaylistFormat::M3u, ".m3u");
                    ui.checkbox(&mut self.draft.pl_extended_header, "#EXTM3U");
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.draft.pl_artist, s.artist_chk);
                    ui.checkbox(&mut self.draft.pl_album, s.album_chk);
                    ui.checkbox(&mut self.draft.pl_all, s.global_chk);
                    ui.checkbox(&mut self.draft.pl_clean_existing, s.clean_prev_chk);
                });
                ui.horizontal(|ui| {
                    ui.label(s.folder_label);
                    ui.text_edit_singleline(&mut self.draft.pl_directory);
                    ui.label(s.prefix_label);
                    ui.text_edit_singleline(&mut self.draft.pl_relative_prefix);
                });
                ui.horizontal(|ui| {
                    ui.label(s.global_name_label);
                    ui.text_edit_singleline(&mut self.draft.pl_all_name);
                });
                ui.label(s.extensions_label);
                ui.text_edit_singleline(&mut self.draft.pl_extensions);
            });
        });
    }

    fn view_settings(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);

        // Tarjeta 1: Idioma (Sistema / Español / English)
        self.palette.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                self.palette.section_heading(ui, s.lang_heading);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.config.ui.language == LanguageMode::System {
                        self.palette.status_badge(
                            ui,
                            &i18n::fmt_detected(lang, self.system_language.native_name()),
                            self.palette.semantic_info,
                        );
                    }
                });
            });
            ui.add_space(8.0);

            let lang_modes = [
                (LanguageMode::System, s.lang_system_title, s.lang_system_desc),
                (LanguageMode::Es, s.lang_es_title, s.lang_es_desc),
                (LanguageMode::En, s.lang_en_title, s.lang_en_desc),
            ];
            let mut selected_lang: Option<LanguageMode> = None;
            ui.columns(3, |cols| {
                for (idx, (mode, title, desc)) in lang_modes.into_iter().enumerate() {
                    let active = self.config.ui.language == mode;
                    let stroke = if active {
                        Stroke::new(1.5, self.palette.accent)
                    } else {
                        Stroke::new(1.0, self.palette.border_subtle)
                    };
                    let fill = if active {
                        self.palette.bg_control_hover
                    } else {
                        self.palette.bg_control
                    };
                    let resp = egui::Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(RADIUS_CONTROL)
                        .inner_margin(egui::Margin::same(12))
                        .show(&mut cols[idx], |ui| {
                            ui.set_min_height(64.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(title)
                                        .size(14.0)
                                        .strong()
                                        .color(self.palette.text_primary),
                                );
                                if active {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            self.palette.status_badge(
                                                ui,
                                                s.active_badge,
                                                self.palette.accent_text,
                                            );
                                        },
                                    );
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(desc)
                                    .size(12.0)
                                    .color(self.palette.text_secondary),
                            );
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() && !active {
                        selected_lang = Some(mode);
                    }
                }
            });

            if let Some(mode) = selected_lang {
                self.config.ui.language = mode;
                self.recompute_language();
                self.save_ui_config();
            }
        });

        ui.add_space(12.0);

        // Tarjeta 2: Tema (Sistema / Claro / Oscuro)
        let lang = self.lang;
        let s = i18n::strings(lang);
        self.palette.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                self.palette.section_heading(ui, s.theme_heading);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.config.ui.theme == ThemeMode::System {
                        if ui.button(s.detect_now_btn).clicked() {
                            self.spawn_system_theme_check();
                        }
                        self.palette.status_badge(
                            ui,
                            &i18n::fmt_detected(lang, self.system_theme.label_for(lang)),
                            self.palette.semantic_info,
                        );
                    }
                });
            });
            ui.add_space(8.0);

            let modes = [
                (ThemeMode::System, s.theme_system_title, s.theme_system_desc),
                (ThemeMode::Light, s.theme_light_title, s.theme_light_desc),
                (ThemeMode::Dark, s.theme_dark_title, s.theme_dark_desc),
            ];

            let mut selected_mode: Option<ThemeMode> = None;
            ui.columns(3, |cols| {
                for (idx, (mode, title, desc)) in modes.into_iter().enumerate() {
                    let active = self.config.ui.theme == mode;
                    let stroke = if active {
                        Stroke::new(1.5, self.palette.accent)
                    } else {
                        Stroke::new(1.0, self.palette.border_subtle)
                    };
                    let fill = if active {
                        self.palette.bg_control_hover
                    } else {
                        self.palette.bg_control
                    };
                    let resp = egui::Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(RADIUS_CONTROL)
                        .inner_margin(egui::Margin::same(12))
                        .show(&mut cols[idx], |ui| {
                            ui.set_min_height(68.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(title)
                                        .size(14.0)
                                        .strong()
                                        .color(self.palette.text_primary),
                                );
                                if active {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            self.palette.status_badge(
                                                ui,
                                                s.active_badge,
                                                self.palette.accent_text,
                                            );
                                        },
                                    );
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(desc)
                                    .size(12.0)
                                    .color(self.palette.text_secondary),
                            );
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() && !active {
                        selected_mode = Some(mode);
                    }
                }
            });

            if let Some(mode) = selected_mode {
                self.config.ui.theme = mode;
                if mode == ThemeMode::System {
                    self.spawn_system_theme_check();
                }
                self.rebuild_palette();
                self.save_ui_config();
            }
        });

        ui.add_space(12.0);

        // Tarjeta 3: Color de acento (presets + selector personalizado)
        self.palette.card_frame().show(ui, |ui| {
            self.palette.section_heading(ui, s.accent_heading);
            ui.add_space(8.0);

            let mut clicked_preset: Option<[u8; 3]> = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for preset in ACCENT_PRESETS {
                    let color = Color32::from_rgb(preset.rgb[0], preset.rgb[1], preset.rgb[2]);
                    if accent_chip(
                        ui,
                        color,
                        preset.label_for(lang),
                        self.accent_rgb == preset.rgb,
                        &self.palette,
                    )
                    .clicked()
                    {
                        clicked_preset = Some(preset.rgb);
                    }
                }
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(s.custom_color_label)
                        .size(13.0)
                        .color(self.palette.text_secondary),
                );
                let picker_resp =
                    egui::color_picker::color_edit_button_srgb(ui, &mut self.accent_rgb)
                        .on_hover_text(s.custom_color_tooltip);
                if picker_resp.changed() {
                    self.rebuild_palette();
                    self.accent_save_pending = true;
                }
                ui.label(
                    RichText::new(format_hex_rgb(self.accent_rgb))
                        .monospace()
                        .strong()
                        .color(self.palette.text_primary),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let default_rgb =
                        parse_hex_rgb(DEFAULT_ACCENT_HEX).unwrap_or(ACCENT_PRESETS[0].rgb);
                    let is_default = self.accent_rgb == default_rgb;
                    if ui
                        .add_enabled(
                            !is_default,
                            egui::Button::new(i18n::fmt_reset_accent(lang, DEFAULT_ACCENT_HEX)),
                        )
                        .clicked()
                    {
                        clicked_preset = Some(default_rgb);
                    }
                });
            });

            if let Some(rgb) = clicked_preset {
                self.accent_rgb = rgb;
                self.accent_save_pending = false;
                self.rebuild_palette();
                self.save_ui_config();
            } else if self.accent_save_pending && !egui::Popup::is_any_open(ui.ctx()) {
                self.accent_save_pending = false;
                self.save_ui_config();
            }
        });

        ui.add_space(12.0);

        // Tarjeta 4: Vista previa en vivo
        self.palette.card_frame().show(ui, |ui| {
            self.palette.section_heading(ui, s.preview_heading);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let _ = self.palette.accent_button(ui, s.sync_now_btn);
                self.palette
                    .status_badge(ui, s.preview_connected, self.palette.semantic_ok);
                self.palette
                    .status_badge(ui, s.preview_low_space, self.palette.semantic_warn);
                self.palette
                    .status_badge(ui, s.preview_error, self.palette.semantic_err);
            });
            ui.add_space(10.0);
            ui.add(
                egui::ProgressBar::new(0.68)
                    .fill(self.palette.accent)
                    .text(
                        RichText::new("68% • 142.3 MiB • 28.4 MB/s")
                            .color(self.palette.accent_on_fill),
                    )
                    .desired_width(ui.available_width()),
            );
            ui.add_space(8.0);
            self.palette.storage_bar(
                ui,
                0.56,
                0.14,
                &i18n::fmt_device_free(lang, "52.4 GiB", "119.0 GiB"),
            );
        });
    }
}

fn kpi_card(ui: &mut egui::Ui, palette: &Palette, label: &str, value: &str, color: Color32) {
    egui::Frame::new()
        .fill(palette.bg_control)
        .stroke(Stroke::new(1.0, palette.border_subtle))
        .corner_radius(RADIUS_CONTROL)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.5).color(palette.text_muted));
            ui.label(RichText::new(value).size(18.0).strong().color(color));
        });
}

impl eframe::App for MixtapeApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();

        if self.config.ui.theme == ThemeMode::System {
            if let Some(sys) = ctx.system_theme() {
                let mapped = match sys {
                    egui::Theme::Light => ResolvedTheme::Light,
                    egui::Theme::Dark => ResolvedTheme::Dark,
                };
                if mapped != self.system_theme && !self.system_theme_inflight {
                    // `detect_system_theme()` tiene prioridad para entornos Linux XDG/GTK;
                    // `ctx.system_theme()` sirve de respaldo cuando cambia el entorno.
                    if self.last_system_theme_check.elapsed() >= Duration::from_secs(3) {
                        self.spawn_system_theme_check();
                    }
                }
            }
            if self.last_system_theme_check.elapsed() >= Duration::from_secs(3) {
                self.spawn_system_theme_check();
            }
            ctx.request_repaint_after(Duration::from_secs(3));
        }

        if self.palette_dirty {
            apply_palette(ctx, &self.palette);
            self.palette_dirty = false;
        }

        if self.active_job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let sidebar_resp = egui::Panel::left("sidebar")
            .exact_size(220.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(self.palette.bg_sidebar)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(16, 20)),
            )
            .show(ui, |ui| self.sidebar(ui));
        let sr = sidebar_resp.response.rect;
        ui.painter().line_segment(
            [
                egui::pos2(sr.right() - 0.5, sr.top()),
                egui::pos2(sr.right() - 0.5, sr.bottom()),
            ],
            Stroke::new(1.0, self.palette.border_subtle),
        );

        let topbar_resp = egui::Panel::top("topbar")
            .exact_size(56.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(self.palette.bg_sidebar)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(20, 0)),
            )
            .show(ui, |ui| self.top_bar(ui));
        let tr = topbar_resp.response.rect;
        ui.painter().line_segment(
            [
                egui::pos2(tr.left(), tr.bottom() - 0.5),
                egui::pos2(tr.right(), tr.bottom() - 0.5),
            ],
            Stroke::new(1.0, self.palette.border_subtle),
        );

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(self.palette.bg_canvas)
                    .inner_margin(egui::Margin::same(20)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| match self.view {
                        View::Sync => self.view_sync(ui),
                        View::Devices => self.view_devices(ui),
                        View::Library => self.view_library(ui),
                        View::Profiles => self.view_profiles(ui),
                        View::Settings => self.view_settings(ui),
                    });
            });
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let viewport = egui::ViewportBuilder::default()
        .with_title("Mixtape")
        .with_inner_size([1160.0, 740.0])
        .with_min_inner_size([920.0, 580.0]);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "mixtape-gui",
        options,
        Box::new(move |cc| Ok(Box::new(MixtapeApp::new(cc, cli)))),
    )
    .map_err(|e| anyhow!("{e}"))
}
