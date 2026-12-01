//! `mixtape-gui`: aplicación nativa de escritorio (`eframe`/`egui` 0.37) para sincronizar
//! música a Micro SD/DAP y generar listas M3U/M3U8.

mod theme;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::anyhow;
use clap::Parser;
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
use mixtape_core::playlist::{PlaylistKind, PlaylistReport, generate_playlists};
use mixtape_core::stats::{LibraryStats, scan_library};
use mixtape_core::sync::{
    ChangeKind, FileChange, SyncEvent, SyncProgress, SyncReport, SyncRequest, run_sync,
};
use theme::*;

#[derive(Parser, Debug)]
#[command(
    name = "mixtape-gui",
    version,
    about = "Interfaz gráfica para Mixtape (sincronización de música y listas M3U/M3U8)"
)]
struct Cli {
    /// Ruta alternativa al archivo config.toml.
    #[arg(long, value_name = "RUTA")]
    config: Option<PathBuf>,

    /// Nombre del perfil inicial.
    #[arg(short = 'p', long, value_name = "PERFIL")]
    profile: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Sync,
    Devices,
    Library,
    Profiles,
}

impl View {
    const ALL: [View; 4] = [View::Sync, View::Devices, View::Library, View::Profiles];

    fn label(self) -> &'static str {
        match self {
            View::Sync => "Sincronización",
            View::Devices => "Dispositivos",
            View::Library => "Biblioteca",
            View::Profiles => "Perfiles",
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
    fn label(self) -> &'static str {
        match self {
            ActiveJob::Sync => "Sincronizando...",
            ActiveJob::Preview => "Simulando...",
            ActiveJob::Playlists => "Generando playlists...",
            ActiveJob::ScanLibrary => "Escaneando biblioteca...",
            ActiveJob::Mount => "Montando recurso...",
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

    // Biblioteca
    library_stats: Option<LibraryStats>,

    // Editor de perfiles
    editing_profile_key: String,
    draft: ProfileDraft,
    new_profile_name: String,

    // Toast
    toast: Option<(String, bool, Instant)>,

    tx: Sender<GuiEvent>,
    rx: Receiver<GuiEvent>,
}

impl MixtapeApp {
    fn new(cc: &eframe::CreationContext<'_>, cli: Cli) -> Self {
        apply_theme(&cc.egui_ctx);

        let (config, config_path, _) =
            MixtapeConfig::load_or_default(cli.config.as_deref()).unwrap_or_else(|_| {
                (
                    MixtapeConfig::default(),
                    mixtape_core::config::default_config_path(),
                    false,
                )
            });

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
        let app = Self {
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
            library_stats: None,
            editing_profile_key: active_name,
            draft,
            new_profile_name: String::new(),
            toast: None,
            tx,
            rx,
        };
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
            self.set_toast(format!("Perfil activo: '{name}'."), false);
            self.refresh_environment();
        }
    }

    fn start_sync(&mut self, force_dry_run: bool) {
        if self.active_job.is_some() {
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            self.set_toast("No hay perfil activo.", true);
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
            self.set_toast("Destino no conectado. Refresca primero.", true);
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
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = mount_smb_gio(&server, &share)
                .map(|()| format!("Recurso //{server}/{share} montado."))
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
                self.set_toast(format!("Error guardando config: {e}"), true);
            } else {
                if self.editing_profile_key == name {
                    self.draft = ProfileDraft::from_profile(&name, &cloned);
                }
                self.set_toast(
                    format!("Dispositivo '{}' guardado en perfil '{name}'.", dev.name),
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
                            let msg = if rep.cancelled {
                                "Sincronización cancelada.".to_string()
                            } else if rep.dry_run {
                                format!(
                                    "Simulación completa: +{} nuevos, ~{} act., -{} borrados ({}).",
                                    rep.added_count,
                                    rep.updated_count,
                                    rep.deleted_count,
                                    format_bytes(rep.pending_transfer_bytes())
                                )
                            } else {
                                format!(
                                    "Sincronizado en {}: +{} nuevos, ~{} act., -{} borrados.",
                                    format_duration(rep.duration_secs),
                                    rep.added_count,
                                    rep.updated_count,
                                    rep.deleted_count
                                )
                            };
                            self.last_report = Some(rep);
                            if let Some(pl_res) = playlists {
                                match pl_res {
                                    Ok(pl) => {
                                        let n = pl.playlists.len();
                                        self.last_playlist_report = Some(pl);
                                        self.set_toast(format!("{msg} {n} playlists creadas."), false);
                                    }
                                    Err(e) => {
                                        self.set_toast(format!("{msg} Error playlists: {e}"), true);
                                    }
                                }
                            } else {
                                self.set_toast(msg, false);
                            }
                            self.refresh_environment();
                        }
                        Err(e) => self.set_toast(format!("Error rsync: {e}"), true),
                    }
                }
                GuiEvent::PlaylistsDone(res) => {
                    self.active_job = None;
                    match res {
                        Ok(pl) => {
                            let msg = format!(
                                "{} playlists procesadas ({} pistas).",
                                pl.playlists.len(),
                                pl.total_tracks
                            );
                            self.last_playlist_report = Some(pl);
                            self.set_toast(msg, false);
                        }
                        Err(e) => self.set_toast(format!("Error generando playlists: {e}"), true),
                    }
                }
                GuiEvent::StatsDone(res) => {
                    self.active_job = None;
                    match res {
                        Ok(st) => {
                            let msg = format!(
                                "Biblioteca escaneada: {} pistas ({}).",
                                st.total_tracks,
                                format_bytes(st.total_bytes)
                            );
                            self.library_stats = Some(st);
                            self.set_toast(msg, false);
                        }
                        Err(e) => self.set_toast(format!("Error escaneando: {e}"), true),
                    }
                }
                GuiEvent::MountDone(res) => {
                    self.active_job = None;
                    match res {
                        Ok(msg) => {
                            self.set_toast(msg, false);
                            self.refresh_environment();
                        }
                        Err(e) => self.set_toast(format!("Error al montar: {e}"), true),
                    }
                }
            }
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("◈").size(20.0).color(ACCENT_AMBER).strong());
            ui.vertical(|ui| {
                ui.label(RichText::new("Mixtape").size(18.0).strong().color(TEXT_PRIMARY));
                ui.label(RichText::new("Sincronizador de Música").size(11.0).color(TEXT_MUTED));
            });
        });

        ui.add_space(20.0);

        for view in View::ALL {
            let selected = self.view == view;
            let fill = if selected { BG_CONTROL } else { Color32::TRANSPARENT };
            let stroke = if selected {
                Stroke::new(1.0, ACCENT_AMBER)
            } else {
                Stroke::NONE
            };
            let text_col = if selected { TEXT_PRIMARY } else { TEXT_SECONDARY };
            let btn = egui::Button::new(RichText::new(view.label()).size(14.0).color(text_col))
                .fill(fill)
                .stroke(stroke)
                .corner_radius(RADIUS_CONTROL)
                .min_size(Vec2::new(ui.available_width(), 34.0));
            if ui.add(btn).clicked() {
                self.view = view;
            }
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.label(
                RichText::new(self.config_path.display().to_string())
                    .size(10.5)
                    .color(TEXT_MUTED),
            );
            ui.label(RichText::new("Configuración:").size(10.5).color(TEXT_SECONDARY));
        });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.label(
                RichText::new(self.view.label())
                    .size(16.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );

            ui.add_space(16.0);
            ui.label(RichText::new("Perfil:").size(12.5).color(TEXT_MUTED));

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

            if ui.button("↻ Refrescar").clicked() {
                self.refresh_environment();
                self.set_toast("Refrescando orígenes y dispositivos...", false);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(job) = self.active_job {
                    if ui.button("Cancelar").clicked() {
                        self.cancel_flag.store(true, Ordering::Relaxed);
                    }
                    status_badge(ui, job.label(), ACCENT_AMBER);
                } else if let Some((msg, is_err, at)) = &self.toast
                    && at.elapsed() < Duration::from_secs(12)
                {
                    let color = if *is_err { SEMANTIC_CORAL } else { SEMANTIC_MINT };
                    ui.label(RichText::new(msg).size(12.0).color(color));
                }
            });
        });
    }

    fn view_sync(&mut self, ui: &mut egui::Ui) {
        // 1. Tarjetas Origen y Destino
        ui.columns(2, |cols| {
            card_frame().show(&mut cols[0], |ui| {
                ui.set_min_height(106.0);
                ui.horizontal(|ui| {
                    section_heading(ui, "Origen Musical");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(src) = &self.resolved_source {
                            status_badge(ui, src.method.label(), SEMANTIC_MINT);
                        } else {
                            status_badge(ui, "Desconectado", SEMANTIC_CORAL);
                        }
                    });
                });
                ui.add_space(6.0);
                if let Some(src) = &self.resolved_source {
                    ui.label(RichText::new(&src.display).strong().color(TEXT_PRIMARY));
                    ui.label(
                        RichText::new(src.path.display().to_string())
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                } else {
                    ui.label(
                        RichText::new(
                            self.source_error
                                .as_deref()
                                .unwrap_or("Recurso no montado todavía."),
                        )
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                    );
                    if matches!(
                        self.current_profile().map(|p| &p.source),
                        Some(SourceConfig::Smb { .. })
                    ) {
                        ui.add_space(6.0);
                        if ui
                            .add_enabled(self.active_job.is_none(), egui::Button::new("Montar SMB (gio)"))
                            .clicked()
                        {
                            self.start_mount_smb();
                        }
                    }
                }
            });

            card_frame().show(&mut cols[1], |ui| {
                ui.set_min_height(106.0);
                ui.horizontal(|ui| {
                    section_heading(ui, "Destino (Micro SD / DAP)");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(dst) = &self.resolved_dest {
                            status_badge(ui, &dst.matched_by, SEMANTIC_MINT);
                        } else {
                            status_badge(ui, "No detectado", SEMANTIC_CORAL);
                        }
                    });
                });
                ui.add_space(6.0);
                if let Some(dst) = self.resolved_dest.clone() {
                    ui.label(
                        RichText::new(dst.path.display().to_string())
                            .strong()
                            .color(TEXT_PRIMARY),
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
                        let label = format!(
                            "{} libres de {} ({:.1}% usado)",
                            format_bytes(sp.available_bytes),
                            format_bytes(sp.total_bytes),
                            sp.used_percent
                        );
                        storage_bar(ui, used_ratio, delta_ratio, &label);
                    }
                } else {
                    ui.label(
                        RichText::new(
                            self.dest_error
                                .as_deref()
                                .unwrap_or("Conecta tu Micro SD para continuar."),
                        )
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                    );
                }
            });
        });

        ui.add_space(12.0);

        // 2. Opciones y botones de acción
        card_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.dry_run, "Simulación (--dry-run)");
                ui.checkbox(&mut self.make_playlists, "Generar Playlists M3U/M3U8");
                ui.checkbox(&mut self.delete_mode, "Espejo (--delete)");
                if self.delete_mode {
                    status_badge(ui, "Borra archivos ausentes en origen", SEMANTIC_CORAL);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let idle = self.active_job.is_none();
                    ui.add_enabled_ui(idle, |ui| {
                        let sync_lbl = if self.dry_run {
                            "Simular Sincronización"
                        } else {
                            "Sincronizar Ahora"
                        };
                        if accent_button(ui, sync_lbl, ACCENT_AMBER).clicked() {
                            self.start_sync(false);
                        }
                        if ui.button("Vista Previa").clicked() {
                            self.start_sync(true);
                        }
                        if ui.button("Solo Playlists").clicked() {
                            self.start_playlists_only();
                        }
                    });
                });
            });
        });

        ui.add_space(12.0);

        // 3. Progreso y verificación de espacio
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                section_heading(ui, "Estado y Progreso");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(rep) = &self.last_report {
                        let txt = format!(
                            "+{} nuevos ({}) • ~{} act. ({}) • -{} borrados • {}",
                            rep.added_count,
                            format_bytes(rep.added_bytes),
                            rep.updated_count,
                            format_bytes(rep.updated_bytes),
                            rep.deleted_count,
                            format_duration(rep.duration_secs)
                        );
                        ui.label(RichText::new(txt).size(12.0).color(TEXT_SECONDARY));
                    }
                });
            });
            ui.add_space(6.0);

            let frac = if self.last_report.is_some() && self.active_job.is_none() {
                1.0
            } else {
                self.progress.percent as f32 / 100.0
            };
            let bar_text = if !self.progress.speed.is_empty() {
                format!(
                    "{}% • {} • {} • ETA {}",
                    self.progress.percent,
                    format_bytes(self.progress.bytes_transferred),
                    self.progress.speed,
                    if self.progress.eta.is_empty() {
                        "--:--"
                    } else {
                        &self.progress.eta
                    }
                )
            } else if let Some(rep) = &self.last_report {
                if rep.dry_run {
                    "Simulación finalizada".to_string()
                } else {
                    "Sincronización finalizada".to_string()
                }
            } else {
                "En espera".to_string()
            };

            ui.add(egui::ProgressBar::new(frac).text(bar_text).desired_width(ui.available_width()));

            if let Some(file) = &self.progress.current_file
                && self.active_job.is_some()
            {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("Archivo: {file}")).size(11.5).color(TEXT_MUTED));
            }

            if let Some(rep) = &self.last_report
                && rep.dry_run
                && let Some(sp) = self.resolved_dest.as_ref().and_then(|d| d.space)
            {
                ui.add_space(6.0);
                match check_space(&sp, rep.pending_transfer_bytes()) {
                    SpaceStatus::Ok => {
                        status_badge(
                            ui,
                            &format!(
                                "Espacio suficiente: {} requeridos / {} libres",
                                format_bytes(rep.pending_transfer_bytes()),
                                format_bytes(sp.available_bytes)
                            ),
                            SEMANTIC_MINT,
                        );
                    }
                    SpaceStatus::LowSpace { margin_bytes } => {
                        status_badge(
                            ui,
                            &format!("Espacio justo: quedarían {}", format_bytes(margin_bytes)),
                            ACCENT_AMBER,
                        );
                    }
                    SpaceStatus::Insufficient { deficit_bytes } => {
                        status_badge(
                            ui,
                            &format!("Espacio insuficiente: faltan {}", format_bytes(deficit_bytes)),
                            SEMANTIC_CORAL,
                        );
                    }
                }
            }
        });

        ui.add_space(12.0);

        // 4. Reporte de cambios y listas generadas
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                section_heading(ui, &format!("Cambios ({})", self.changes.len()));
                ui.add_space(12.0);
                ui.selectable_value(&mut self.change_filter, ChangeFilter::All, "Todos");
                ui.selectable_value(&mut self.change_filter, ChangeFilter::Added, "Nuevos");
                ui.selectable_value(&mut self.change_filter, ChangeFilter::Updated, "Actualizados");
                ui.selectable_value(&mut self.change_filter, ChangeFilter::Deleted, "Borrados");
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
                            RichText::new("No hay cambios en esta vista todavía.")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                        return;
                    }
                    for idx in range {
                        if let Some(ch) = filtered.get(idx) {
                            ui.horizontal(|ui| {
                                let (tag, col) = match ch.kind {
                                    ChangeKind::Added => ("+ NUEVO", SEMANTIC_MINT),
                                    ChangeKind::Updated => ("~ ACT  ", SEMANTIC_SKY),
                                    ChangeKind::Deleted => ("- BORR ", SEMANTIC_CORAL),
                                    _ => ("  OTRO ", TEXT_MUTED),
                                };
                                ui.label(RichText::new(tag).monospace().strong().color(col));
                                ui.label(
                                    RichText::new(format!("{:>9}", format_bytes(ch.size_bytes)))
                                        .monospace()
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                                ui.label(RichText::new(&ch.rel_path).size(12.0).color(TEXT_PRIMARY));
                            });
                        }
                    }
                });

            if let Some(pl) = &self.last_playlist_report {
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Playlists en {} ({} listas, {} pistas):",
                        pl.output_dir.display(),
                        pl.playlists.len(),
                        pl.total_tracks
                    ))
                    .strong()
                    .color(SEMANTIC_MINT),
                );
                egui::ScrollArea::vertical()
                    .id_salt("playlists_summary_scroll")
                    .max_height(110.0)
                    .show(ui, |ui| {
                        for p in &pl.playlists {
                            let kind_tag = match p.kind {
                                PlaylistKind::All => "GLOBAL",
                                PlaylistKind::Artist => "ARTISTA",
                                PlaylistKind::Album => "ÁLBUM",
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("[{kind_tag}]"))
                                        .monospace()
                                        .size(11.0)
                                        .color(ACCENT_AMBER),
                                );
                                ui.label(
                                    RichText::new(format!("{} ({} pistas)", p.name, p.track_count))
                                        .size(12.0)
                                        .color(TEXT_PRIMARY),
                                );
                            });
                        }
                    });
            }
        });
    }

    fn view_devices(&mut self, ui: &mut egui::Ui) {
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                section_heading(ui, "Dispositivos de Almacenamiento (lsblk)");
                ui.add_space(12.0);
                ui.checkbox(&mut self.show_all_devices, "Mostrar todos los discos");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻ Detectar").clicked() {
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
                ui.label(
                    RichText::new(
                        "No se detectaron dispositivos extraíbles. Activa 'Mostrar todos los discos' para ver particiones internas.",
                    )
                    .color(TEXT_MUTED),
                );
            } else {
                for dev in devs {
                    egui::Frame::new()
                        .fill(BG_CONTROL)
                        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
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
                                    ui.label(RichText::new(title).strong().color(TEXT_PRIMARY));
                                    ui.label(
                                        RichText::new(format!(
                                            "UUID: {}  •  Bus: {}  •  Ruta: {}",
                                            dev.uuid.as_deref().unwrap_or("-"),
                                            dev.transport.as_deref().unwrap_or("-"),
                                            dev.mountpoint
                                                .as_ref()
                                                .map(|p| p.display().to_string())
                                                .unwrap_or_else(|| "No montado".to_string())
                                        ))
                                        .size(11.5)
                                        .color(TEXT_SECONDARY),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if accent_button(ui, "Usar como destino", ACCENT_AMBER).clicked() {
                                        self.assign_device_as_destination(&dev);
                                    }
                                    if dev.mountpoint.is_none()
                                        && ui
                                            .add_enabled(
                                                self.active_job.is_none(),
                                                egui::Button::new("Montar"),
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
                                    format!(
                                        "{} libres de {}",
                                        format_bytes(avail),
                                        format_bytes(total)
                                    )
                                } else {
                                    format!("Capacidad: {}", format_bytes(total))
                                };
                                storage_bar(ui, ratio, 0.0, &lbl);
                            }
                        });
                    ui.add_space(6.0);
                }
            }
        });

        ui.add_space(12.0);

        card_frame().show(ui, |ui| {
            section_heading(ui, "Recurso de Red SMB del Perfil Activo");
            ui.add_space(6.0);
            match self.current_profile().map(|p| &p.source).cloned() {
                Some(SourceConfig::Smb { server, share, .. }) => {
                    ui.horizontal(|ui| {
                        if let Some(src) = &self.resolved_source {
                            status_badge(ui, "Montado", SEMANTIC_MINT);
                            ui.label(format!("//{server}/{share} → {}", src.path.display()));
                        } else {
                            status_badge(ui, "Sin montar", SEMANTIC_CORAL);
                            ui.label(format!("//{server}/{share}"));
                            if ui
                                .add_enabled(
                                    self.active_job.is_none(),
                                    egui::Button::new("Montar SMB (gio)"),
                                )
                                .clicked()
                            {
                                self.start_mount_smb();
                            }
                        }
                    });
                }
                Some(SourceConfig::Local { path }) => {
                    ui.label(format!("Origen local: {}", path.display()));
                }
                None => {}
            }
        });
    }

    fn view_library(&mut self, ui: &mut egui::Ui) {
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                section_heading(ui, "Análisis de Biblioteca");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let idle = self.active_job.is_none();
                    if let Some(dst) = self.resolved_dest.as_ref().map(|d| d.path.clone())
                        && ui
                            .add_enabled(idle, egui::Button::new("Escanear Destino (SD)"))
                            .clicked()
                    {
                        self.start_scan_library(dst);
                    }
                    if let Some(src) = self.resolved_source.as_ref().map(|s| s.path.clone())
                        && ui
                            .add_enabled(idle, egui::Button::new("Escanear Origen"))
                            .clicked()
                    {
                        self.start_scan_library(src);
                    }
                });
            });

            if let Some(st) = &self.library_stats {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Ruta analizada: {}", st.root.display()))
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
                ui.add_space(10.0);

                ui.columns(5, |cols| {
                    kpi_card(&mut cols[0], "Pistas", &st.total_tracks.to_string(), ACCENT_AMBER);
                    kpi_card(&mut cols[1], "Artistas", &st.artists_count.to_string(), SEMANTIC_MINT);
                    kpi_card(&mut cols[2], "Álbumes", &st.albums_count.to_string(), SEMANTIC_SKY);
                    kpi_card(&mut cols[3], "Tamaño", &format_bytes(st.total_bytes), TEXT_PRIMARY);
                    kpi_card(&mut cols[4], "Playlists", &st.playlist_count.to_string(), TEXT_SECONDARY);
                });
            } else {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Pulsa 'Escanear Destino (SD)' o 'Escanear Origen' para indexar pistas y formatos.")
                        .color(TEXT_MUTED),
                );
            }
        });

        if let Some(st) = self.library_stats.clone() {
            ui.add_space(12.0);
            ui.columns(2, |cols| {
                card_frame().show(&mut cols[0], |ui| {
                    section_heading(ui, "Distribución por Formato");
                    ui.add_space(8.0);
                    for f in &st.formats {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{:<6}", f.extension)).monospace().strong().color(ACCENT_AMBER));
                            ui.add(
                                egui::ProgressBar::new((f.percent_tracks / 100.0).clamp(0.0, 1.0))
                                    .desired_width(140.0)
                                    .text(format!("{:.1}%", f.percent_tracks)),
                            );
                            ui.label(
                                RichText::new(format!("{} ({})", f.count, format_bytes(f.bytes)))
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            );
                        });
                    }
                });

                card_frame().show(&mut cols[1], |ui| {
                    section_heading(ui, "Top Artistas");
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .id_salt("top_artists_scroll")
                        .max_height(300.0)
                        .show(ui, |ui| {
                            for a in st.top_artists.iter().take(40) {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&a.name).color(TEXT_PRIMARY));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} álb. • {} pistas • {}",
                                                a.albums,
                                                a.tracks,
                                                format_bytes(a.bytes)
                                            ))
                                            .size(11.5)
                                            .color(TEXT_SECONDARY),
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
        ui.columns(2, |cols| {
            // Lista y acciones de perfiles
            card_frame().show(&mut cols[0], |ui| {
                section_heading(ui, "Perfiles Guardados");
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
                            if !is_active && ui.small_button("Activar").clicked() {
                                self.activate_profile(key.clone());
                            }
                        });
                    });
                }

                ui.add_space(12.0);
                ui.separator();
                ui.label(RichText::new("Crear / Duplicar perfil").strong().color(TEXT_PRIMARY));
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.new_profile_name);
                    if ui.button("Crear").clicked() {
                        let name = self.new_profile_name.trim().to_string();
                        if name.is_empty() {
                            self.set_toast("Escribe un nombre para el nuevo perfil.", true);
                        } else if self.config.profiles.contains_key(&name) {
                            self.set_toast(format!("El perfil '{name}' ya existe."), true);
                        } else {
                            let base = self.draft.to_profile();
                            self.config.profiles.insert(name.clone(), base.clone());
                            self.editing_profile_key = name.clone();
                            self.draft = ProfileDraft::from_profile(&name, &base);
                            self.new_profile_name.clear();
                            self.set_toast(format!("Perfil '{name}' creado."), false);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Duplicar seleccionado").clicked() {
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
                        self.set_toast(format!("Perfil duplicado como '{cand}'."), false);
                    }

                    let can_delete = self.config.profiles.len() > 1;
                    if ui
                        .add_enabled(can_delete, egui::Button::new("Eliminar seleccionado"))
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
                            self.set_toast(format!("Perfil '{target}' eliminado."), false);
                        }
                    }
                });
            });

            // Editor del perfil seleccionado
            card_frame().show(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    section_heading(ui, &format!("Editar '{}'", self.editing_profile_key));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if accent_button(ui, "Guardar config.toml", ACCENT_AMBER).clicked() {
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
                                        format!("Guardado en {}", self.config_path.display()),
                                        false,
                                    );
                                    self.refresh_environment();
                                }
                                Err(e) => self.set_toast(format!("Error guardando: {e}"), true),
                            }
                        }
                    });
                });

                ui.add_space(8.0);
                ui.label("Descripción:");
                ui.text_edit_singleline(&mut self.draft.description);

                ui.separator();
                ui.label(RichText::new("Origen").strong().color(SEMANTIC_SKY));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.draft.source_is_smb, true, "Red SMB");
                    ui.radio_value(&mut self.draft.source_is_smb, false, "Ruta Local");
                });
                if self.draft.source_is_smb {
                    ui.horizontal(|ui| {
                        ui.label("Servidor:");
                        ui.text_edit_singleline(&mut self.draft.smb_server);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Recurso:");
                        ui.text_edit_singleline(&mut self.draft.smb_share);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Subcarpeta:");
                        ui.text_edit_singleline(&mut self.draft.smb_subpath);
                    });
                    ui.checkbox(&mut self.draft.smb_auto_mount, "Montar automáticamente con gio");
                } else {
                    ui.horizontal(|ui| {
                        ui.label("Ruta origen:");
                        ui.text_edit_singleline(&mut self.draft.local_source_path);
                    });
                }

                ui.separator();
                ui.label(RichText::new("Destino").strong().color(SEMANTIC_SKY));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.draft.dest_is_device, true, "Dispositivo (UUID/Etiqueta)");
                    ui.radio_value(&mut self.draft.dest_is_device, false, "Ruta Directa");
                });
                if self.draft.dest_is_device {
                    ui.horizontal(|ui| {
                        ui.label("UUID:");
                        ui.text_edit_singleline(&mut self.draft.dest_uuid);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Etiqueta:");
                        ui.text_edit_singleline(&mut self.draft.dest_label);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Subcarpeta:");
                        ui.text_edit_singleline(&mut self.draft.dest_subpath);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Fallback:");
                        ui.text_edit_singleline(&mut self.draft.dest_fallback_path);
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label("Ruta destino:");
                        ui.text_edit_singleline(&mut self.draft.dest_direct_path);
                    });
                }

                ui.separator();
                ui.label(RichText::new("Rsync").strong().color(SEMANTIC_SKY));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.draft.sync_update_only, "Solo actualizar más nuevos (-u)");
                    ui.checkbox(&mut self.draft.sync_delete, "--delete");
                });
                ui.horizontal(|ui| {
                    ui.label("modify-window (s):");
                    ui.add(egui::DragValue::new(&mut self.draft.sync_modify_window).range(0..=10));
                });
                ui.label("Exclusiones (separadas por coma):");
                ui.text_edit_singleline(&mut self.draft.sync_excludes);

                ui.separator();
                ui.label(RichText::new("Playlists").strong().color(SEMANTIC_SKY));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.draft.pl_enabled, "Habilitadas");
                    ui.radio_value(&mut self.draft.pl_format, PlaylistFormat::M3u8, ".m3u8");
                    ui.radio_value(&mut self.draft.pl_format, PlaylistFormat::M3u, ".m3u");
                    ui.checkbox(&mut self.draft.pl_extended_header, "#EXTM3U");
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.draft.pl_artist, "Artista");
                    ui.checkbox(&mut self.draft.pl_album, "Álbum");
                    ui.checkbox(&mut self.draft.pl_all, "Global");
                    ui.checkbox(&mut self.draft.pl_clean_existing, "Limpiar previas");
                });
                ui.horizontal(|ui| {
                    ui.label("Carpeta:");
                    ui.text_edit_singleline(&mut self.draft.pl_directory);
                    ui.label("Prefijo:");
                    ui.text_edit_singleline(&mut self.draft.pl_relative_prefix);
                });
                ui.horizontal(|ui| {
                    ui.label("Nombre global:");
                    ui.text_edit_singleline(&mut self.draft.pl_all_name);
                });
                ui.label("Extensiones de audio (coma):");
                ui.text_edit_singleline(&mut self.draft.pl_extensions);
            });
        });
    }
}

fn kpi_card(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) {
    egui::Frame::new()
        .fill(BG_CONTROL)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(RADIUS_CONTROL)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.5).color(TEXT_MUTED));
            ui.label(RichText::new(value).size(18.0).strong().color(color));
        });
}

impl eframe::App for MixtapeApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();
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
                    .fill(BG_SIDEBAR)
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
            Stroke::new(1.0, BORDER_SUBTLE),
        );

        let topbar_resp = egui::Panel::top("topbar")
            .exact_size(56.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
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
            Stroke::new(1.0, BORDER_SUBTLE),
        );

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_CANVAS)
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
