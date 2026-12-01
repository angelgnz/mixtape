//! Interfaz de terminal (`mixtape` / `mixtape tui`) basada en `ratatui` + `crossterm`.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;
use mixtape_core::config::{
    DestinationConfig, MixtapeConfig, PlaylistFormat, Profile, SourceConfig,
};
use mixtape_core::discovery::{
    ResolvedDestination, ResolvedSource, SpaceStatus, StorageDevice, check_space,
    discover_devices, mount_block_device, mount_smb_gio, resolve_destination, resolve_source,
};
use mixtape_core::format::{format_bytes, format_duration};
use mixtape_core::playlist::{PlaylistReport, generate_playlists};
use mixtape_core::stats::{LibraryStats, scan_library};
use mixtape_core::sync::{ChangeKind, FileChange, SyncEvent, SyncProgress, SyncReport, SyncRequest, run_sync};
use ratatui::Frame;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Clear, Gauge, List, ListItem, ListState, Paragraph, Row,
    Table, TableState, Tabs, Wrap,
};

// Paleta Cassette Deck
const BG: Color = Color::Rgb(16, 17, 20);
const SURFACE: Color = Color::Rgb(25, 26, 30);
const AMBER: Color = Color::Rgb(230, 162, 60);
const MINT: Color = Color::Rgb(76, 195, 138);
const CORAL: Color = Color::Rgb(229, 83, 75);
const SKY: Color = Color::Rgb(92, 164, 222);
const MUTED: Color = Color::Rgb(133, 133, 139);
const TEXT: Color = Color::Rgb(235, 235, 240);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Sync,
    Devices,
    Stats,
    Profiles,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Sync, Tab::Devices, Tab::Stats, Tab::Profiles];

    fn title(self) -> &'static str {
        match self {
            Tab::Sync => "1 Sincronización",
            Tab::Devices => "2 Dispositivos",
            Tab::Stats => "3 Estadísticas",
            Tab::Profiles => "4 Perfiles",
        }
    }

    fn index(self) -> usize {
        match self {
            Tab::Sync => 0,
            Tab::Devices => 1,
            Tab::Stats => 2,
            Tab::Profiles => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsTarget {
    Destination,
    Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BusyJob {
    Sync,
    Preview,
    Playlists,
    ScanStats,
    Mount,
}

impl BusyJob {
    fn label(self) -> &'static str {
        match self {
            BusyJob::Sync => "Sincronizando",
            BusyJob::Preview => "Simulando",
            BusyJob::Playlists => "Generando playlists",
            BusyJob::ScanStats => "Escaneando biblioteca",
            BusyJob::Mount => "Montando recurso",
        }
    }
}

#[derive(Debug)]
enum WorkerMsg {
    EnvironmentRefreshed {
        source: Result<ResolvedSource, String>,
        destination: Result<ResolvedDestination, String>,
        devices: Result<Vec<StorageDevice>, String>,
    },
    SyncEvent(SyncEvent),
    SyncJobDone {
        report: Result<SyncReport, String>,
        playlists: Option<Result<PlaylistReport, String>>,
    },
    PlaylistsDone(Result<PlaylistReport, String>),
    StatsDone(Result<LibraryStats, String>),
    MountDone(Result<String, String>),
}

/// Estado completo de la aplicación TUI.
pub struct App {
    pub config: MixtapeConfig,
    pub config_path: PathBuf,
    pub config_exists: bool,
    pub active_profile_name: String,
    pub tab: Tab,
    pub show_help: bool,
    pub should_quit: bool,

    // Opciones de ejecución rápida en Tab Sync
    pub dry_run: bool,
    pub make_playlists: bool,
    pub delete_mode: bool,

    // Estado del entorno
    pub resolved_source: Option<ResolvedSource>,
    pub source_error: Option<String>,
    pub resolved_dest: Option<ResolvedDestination>,
    pub dest_error: Option<String>,
    pub devices: Vec<StorageDevice>,
    pub show_all_devices: bool,
    pub device_table_state: TableState,

    // Ejecución / progreso / logs
    busy: Option<BusyJob>,
    cancel_flag: Arc<AtomicBool>,
    pub progress: SyncProgress,
    pub changes: Vec<FileChange>,
    pub change_scroll: usize,
    pub last_report: Option<SyncReport>,
    pub last_playlist_report: Option<PlaylistReport>,
    pub log_lines: Vec<String>,

    // Estadísticas
    pub stats_target: StatsTarget,
    pub library_stats: Option<LibraryStats>,
    pub artist_table_state: TableState,

    // Perfiles
    pub profile_list_state: ListState,

    // Notificación / estado
    pub status_msg: String,
    pub status_is_error: bool,
    status_at: Option<Instant>,

    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
}

impl App {
    pub fn new(
        config: MixtapeConfig,
        config_path: PathBuf,
        config_exists: bool,
        profile_override: Option<String>,
    ) -> Self {
        let active_name = profile_override
            .filter(|name| config.profiles.contains_key(name))
            .unwrap_or_else(|| config.active_profile.clone());

        let (make_playlists, delete_mode) = config
            .get_profile(Some(&active_name))
            .map(|(_, p)| (p.playlists.enabled, p.sync.delete))
            .unwrap_or((true, false));

        let (tx, rx) = mpsc::channel();

        let mut profile_list_state = ListState::default();
        if let Some(idx) = config.profiles.keys().position(|k| k == &active_name) {
            profile_list_state.select(Some(idx));
        } else if !config.profiles.is_empty() {
            profile_list_state.select(Some(0));
        }

        let mut device_table_state = TableState::default();
        device_table_state.select(Some(0));

        Self {
            config,
            config_path,
            config_exists,
            active_profile_name: active_name,
            tab: Tab::Sync,
            show_help: false,
            should_quit: false,
            dry_run: false,
            make_playlists,
            delete_mode,
            resolved_source: None,
            source_error: None,
            resolved_dest: None,
            dest_error: None,
            devices: Vec::new(),
            show_all_devices: false,
            device_table_state,
            busy: None,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            progress: SyncProgress::default(),
            changes: Vec::new(),
            change_scroll: 0,
            last_report: None,
            last_playlist_report: None,
            log_lines: Vec::new(),
            stats_target: StatsTarget::Destination,
            library_stats: None,
            artist_table_state: TableState::default(),
            profile_list_state,
            status_msg: "Listo. Pulsa ? para ver los atajos.".to_string(),
            status_is_error: false,
            status_at: None,
            tx,
            rx,
        }
    }

    fn current_profile(&self) -> Option<&Profile> {
        self.config
            .get_profile(Some(&self.active_profile_name))
            .ok()
            .map(|(_, p)| p)
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_msg = msg.into();
        self.status_is_error = is_error;
        self.status_at = Some(Instant::now());
    }

    fn spawn_refresh_environment(&self) {
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        let tx = self.tx.clone();
        thread::spawn(move || {
            let devices_res = discover_devices().map_err(|e| e.to_string());
            let dest_res = match &devices_res {
                Ok(devs) => resolve_destination(&profile.destination, devs).map_err(|e| e.to_string()),
                Err(_) => resolve_destination(&profile.destination, &[]).map_err(|e| e.to_string()),
            };
            // En refresco pasivo no forzamos montaje automático para no bloquear la UI.
            let src_res = resolve_source(&profile.source, false).map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::EnvironmentRefreshed {
                source: src_res,
                destination: dest_res,
                devices: devices_res,
            });
        });
    }

    fn start_sync_or_preview(&mut self, force_dry_run: bool) {
        if self.busy.is_some() {
            self.set_status("Ya hay una tarea en ejecución. Pulsa 'c' para cancelar.", true);
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            self.set_status("No hay un perfil activo válido.", true);
            return;
        };

        let effective_dry_run = force_dry_run || self.dry_run;
        let make_playlists = self.make_playlists && !effective_dry_run;
        let mut sync_opts = profile.sync.clone();
        sync_opts.delete = self.delete_mode;

        self.busy = Some(if effective_dry_run {
            BusyJob::Preview
        } else {
            BusyJob::Sync
        });
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel_flag);
        self.progress = SyncProgress::default();
        self.changes.clear();
        self.change_scroll = 0;
        self.last_report = None;
        self.last_playlist_report = None;
        self.log_lines.clear();

        let tx = self.tx.clone();
        let cached_src = self.resolved_source.as_ref().map(|s| s.path.clone());
        let cached_dst = self.resolved_dest.as_ref().map(|d| d.path.clone());

        self.set_status(
            if effective_dry_run {
                "Ejecutando simulación (--dry-run)..."
            } else {
                "Sincronizando biblioteca con rsync..."
            },
            false,
        );

        thread::spawn(move || {
            let src_path = match cached_src {
                Some(p) if p.is_dir() => p,
                _ => match resolve_source(&profile.source, true) {
                    Ok(s) => s.path,
                    Err(e) => {
                        let _ = tx.send(WorkerMsg::SyncJobDone {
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
                            let _ = tx.send(WorkerMsg::SyncJobDone {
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
            let report_res = run_sync(&req, Arc::clone(&cancel), |ev| {
                let _ = tx_ev.send(WorkerMsg::SyncEvent(ev));
            });

            match report_res {
                Ok(rep) => {
                    let pl_res = if make_playlists && !rep.cancelled {
                        Some(
                            generate_playlists(&dst_path, &profile.playlists, false)
                                .map_err(|e| e.to_string()),
                        )
                    } else {
                        None
                    };
                    let _ = tx.send(WorkerMsg::SyncJobDone {
                        report: Ok(rep),
                        playlists: pl_res,
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerMsg::SyncJobDone {
                        report: Err(e.to_string()),
                        playlists: None,
                    });
                }
            }
        });
    }

    fn start_playlists_only(&mut self) {
        if self.busy.is_some() {
            self.set_status("Ya hay una tarea en ejecución.", true);
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        let Some(dst) = self.resolved_dest.as_ref().map(|d| d.path.clone()) else {
            self.set_status("Destino no disponible. Conecta y refresca primero ('r').", true);
            return;
        };

        self.busy = Some(BusyJob::Playlists);
        self.set_status("Generando listas M3U/M3U8...", false);
        let tx = self.tx.clone();
        let dry_run = self.dry_run;
        thread::spawn(move || {
            let res = generate_playlists(&dst, &profile.playlists, dry_run)
                .map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::PlaylistsDone(res));
        });
    }

    fn start_stats_scan(&mut self) {
        if self.busy.is_some() {
            self.set_status("Ya hay una tarea en ejecución.", true);
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        let target_path = match self.stats_target {
            StatsTarget::Destination => self.resolved_dest.as_ref().map(|d| d.path.clone()),
            StatsTarget::Source => self.resolved_source.as_ref().map(|s| s.path.clone()),
        };

        let Some(root) = target_path else {
            self.set_status("La ruta seleccionada no está montada o accesible.", true);
            return;
        };

        self.busy = Some(BusyJob::ScanStats);
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel_flag);
        self.set_status(format!("Escaneando {}...", root.display()), false);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = scan_library(&root, &profile.playlists, Some(&cancel))
                .map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::StatsDone(res));
        });
    }

    fn start_smb_mount(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        let SourceConfig::Smb { server, share, .. } = profile.source else {
            self.set_status("El perfil activo usa una ruta local, no SMB.", false);
            return;
        };
        self.busy = Some(BusyJob::Mount);
        self.set_status(format!("Montando //{server}/{share} con gio..."), false);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = mount_smb_gio(&server, &share)
                .map(|()| format!("Recurso //{server}/{share} montado."))
                .map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::MountDone(res));
        });
    }

    fn filtered_devices(&self) -> Vec<&StorageDevice> {
        self.devices
            .iter()
            .filter(|d| self.show_all_devices || d.removable)
            .collect()
    }

    fn mount_selected_device(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let devs = self.filtered_devices();
        let Some(idx) = self.device_table_state.selected() else {
            return;
        };
        let Some(dev) = devs.get(idx) else {
            return;
        };
        if dev.mountpoint.is_some() {
            self.set_status(format!("{} ya está montado.", dev.name), false);
            return;
        }
        let dev_path = dev.dev_path.clone();
        self.busy = Some(BusyJob::Mount);
        self.set_status(format!("Montando {dev_path}..."), false);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = mount_block_device(&dev_path).map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::MountDone(res));
        });
    }

    fn assign_selected_device_to_profile(&mut self) {
        let Some(idx) = self.device_table_state.selected() else {
            return;
        };
        let Some(dev) = self.filtered_devices().get(idx).copied().cloned() else {
            return;
        };
        let new_dest = DestinationConfig::Device {
            uuid: dev.uuid.clone(),
            label: dev.label.clone(),
            subpath: None,
            fallback_path: dev.mountpoint.clone(),
        };
        let name = self.active_profile_name.clone();
        if let Ok((_, profile)) = self.config.get_profile_mut(Some(&name)) {
            profile.destination = new_dest;
            if let Err(e) = self.config.save(&self.config_path) {
                self.set_status(format!("Error guardando config: {e}"), true);
            } else {
                self.config_exists = true;
                self.set_status(
                    format!("Dispositivo '{}' asignado al perfil '{name}'.", dev.name),
                    false,
                );
                self.spawn_refresh_environment();
            }
        }
    }

    fn drain_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::EnvironmentRefreshed {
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
                        let count = self.filtered_devices().len();
                        if count == 0 {
                            self.device_table_state.select(None);
                        } else if self
                            .device_table_state
                            .selected()
                            .is_none_or(|i| i >= count)
                        {
                            self.device_table_state.select(Some(0));
                        }
                    }
                }
                WorkerMsg::SyncEvent(ev) => match ev {
                    SyncEvent::Progress(p) => {
                        self.progress = p;
                    }
                    SyncEvent::FileChanged(ch) => {
                        if matches!(
                            ch.kind,
                            ChangeKind::Added | ChangeKind::Updated | ChangeKind::Deleted
                        ) {
                            self.changes.push(ch);
                        }
                    }
                    SyncEvent::LogLine(l) => {
                        self.log_lines.push(l);
                    }
                    SyncEvent::Started { .. } | SyncEvent::Finished(_) => {}
                },
                WorkerMsg::SyncJobDone { report, playlists } => {
                    self.busy = None;
                    match report {
                        Ok(rep) => {
                            let summary = if rep.cancelled {
                                "Sincronización cancelada por el usuario.".to_string()
                            } else if rep.dry_run {
                                format!(
                                    "Simulación lista: +{} nuevos, ~{} act., -{} borrados ({}).",
                                    rep.added_count,
                                    rep.updated_count,
                                    rep.deleted_count,
                                    format_bytes(rep.pending_transfer_bytes())
                                )
                            } else {
                                format!(
                                    "Sincronización completa en {}: +{} nuevos, ~{} act., -{} borrados.",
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
                                        let pl_msg = format!(
                                            "{summary} {} listas generadas.",
                                            pl.playlists.len()
                                        );
                                        self.last_playlist_report = Some(pl);
                                        self.set_status(pl_msg, false);
                                    }
                                    Err(e) => {
                                        self.set_status(format!("{summary} Error playlists: {e}"), true);
                                    }
                                }
                            } else {
                                self.set_status(summary, false);
                            }
                            self.spawn_refresh_environment();
                        }
                        Err(e) => {
                            self.set_status(format!("Error en rsync: {e}"), true);
                        }
                    }
                }
                WorkerMsg::PlaylistsDone(res) => {
                    self.busy = None;
                    match res {
                        Ok(pl) => {
                            let n = pl.playlists.len();
                            let tracks = pl.total_tracks;
                            self.last_playlist_report = Some(pl);
                            self.set_status(
                                format!("{n} playlists procesadas ({tracks} pistas)."),
                                false,
                            );
                        }
                        Err(e) => {
                            self.set_status(format!("Error generando playlists: {e}"), true);
                        }
                    }
                }
                WorkerMsg::StatsDone(res) => {
                    self.busy = None;
                    match res {
                        Ok(st) => {
                            let msg = format!(
                                "Escaneo completo: {} pistas en {}.",
                                st.total_tracks,
                                format_bytes(st.total_bytes)
                            );
                            if !st.top_artists.is_empty() {
                                self.artist_table_state.select(Some(0));
                            }
                            self.library_stats = Some(st);
                            self.set_status(msg, false);
                        }
                        Err(e) => {
                            self.set_status(format!("Error escaneando biblioteca: {e}"), true);
                        }
                    }
                }
                WorkerMsg::MountDone(res) => {
                    self.busy = None;
                    match res {
                        Ok(msg) => {
                            self.set_status(msg, false);
                            self.spawn_refresh_environment();
                        }
                        Err(e) => {
                            self.set_status(format!("Error al montar: {e}"), true);
                        }
                    }
                }
            }
        }
    }

    fn cycle_profile(&mut self) {
        let keys: Vec<String> = self.config.profiles.keys().cloned().collect();
        if keys.len() <= 1 {
            return;
        }
        let pos = keys
            .iter()
            .position(|k| k == &self.active_profile_name)
            .unwrap_or(0);
        let next = &keys[(pos + 1) % keys.len()];
        self.activate_profile(next.clone());
    }

    fn activate_profile(&mut self, name: String) {
        if let Ok((_, p)) = self.config.get_profile(Some(&name)) {
            self.make_playlists = p.playlists.enabled;
            self.delete_mode = p.sync.delete;
            self.active_profile_name = name.clone();
            let _ = self.config.set_active_profile(&name);
            if let Some(idx) = self.config.profiles.keys().position(|k| k == &name) {
                self.profile_list_state.select(Some(idx));
            }
            self.set_status(format!("Perfil activo: '{name}'."), false);
            self.spawn_refresh_environment();
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        if self.show_help {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')) {
                self.show_help = false;
            }
            return;
        }

        match key.code {
            KeyCode::Char('q') => {
                self.should_quit = true;
                return;
            }
            KeyCode::Char('?') => {
                self.show_help = true;
                return;
            }
            KeyCode::Tab => {
                let next = (self.tab.index() + 1) % Tab::ALL.len();
                self.tab = Tab::ALL[next];
                return;
            }
            KeyCode::BackTab => {
                let prev = (self.tab.index() + Tab::ALL.len() - 1) % Tab::ALL.len();
                self.tab = Tab::ALL[prev];
                return;
            }
            KeyCode::Char('1') if self.tab != Tab::Profiles => {
                self.tab = Tab::Sync;
                return;
            }
            KeyCode::Char('2') if self.tab != Tab::Profiles => {
                self.tab = Tab::Devices;
                return;
            }
            KeyCode::Char('3') if self.tab != Tab::Profiles => {
                self.tab = Tab::Stats;
                return;
            }
            KeyCode::Char('4') => {
                self.tab = Tab::Profiles;
                return;
            }
            KeyCode::Char('p') => {
                self.cycle_profile();
                return;
            }
            KeyCode::Char('c') => {
                if self.busy.is_some() {
                    self.cancel_flag.store(true, Ordering::Relaxed);
                    self.set_status("Cancelando tarea en curso...", false);
                }
                return;
            }
            _ => {}
        }

        match self.tab {
            Tab::Sync => self.handle_sync_key(key.code),
            Tab::Devices => self.handle_devices_key(key.code),
            Tab::Stats => self.handle_stats_key(key.code),
            Tab::Profiles => self.handle_profiles_key(key.code),
        }
    }

    fn handle_sync_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('d') => {
                self.dry_run = !self.dry_run;
                self.set_status(
                    if self.dry_run {
                        "Modo simulación (--dry-run) activado."
                    } else {
                        "Modo simulación desactivado."
                    },
                    false,
                );
            }
            KeyCode::Char('m') => {
                self.make_playlists = !self.make_playlists;
            }
            KeyCode::Char('x') => {
                self.delete_mode = !self.delete_mode;
            }
            KeyCode::Char('r') => {
                self.spawn_refresh_environment();
                self.set_status("Refrescando rutas y dispositivos...", false);
            }
            KeyCode::Char('s') | KeyCode::Enter => {
                self.start_sync_or_preview(false);
            }
            KeyCode::Char('v') => {
                self.start_sync_or_preview(true);
            }
            KeyCode::Char('g') => {
                self.start_playlists_only();
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.change_scroll + 1 < self.changes.len() {
                    self.change_scroll += 1;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.change_scroll = self.change_scroll.saturating_sub(1);
            }
            KeyCode::PageDown => {
                self.change_scroll = (self.change_scroll + 10).min(self.changes.len().saturating_sub(1));
            }
            KeyCode::PageUp => {
                self.change_scroll = self.change_scroll.saturating_sub(10);
            }
            _ => {}
        }
    }

    fn handle_devices_key(&mut self, code: KeyCode) {
        let len = self.filtered_devices().len();
        match code {
            KeyCode::Char('a') => {
                self.show_all_devices = !self.show_all_devices;
                let new_len = self.filtered_devices().len();
                self.device_table_state
                    .select(if new_len > 0 { Some(0) } else { None });
            }
            KeyCode::Char('r') => {
                self.spawn_refresh_environment();
                self.set_status("Refrescando dispositivos lsblk...", false);
            }
            KeyCode::Char('u') => self.start_smb_mount(),
            KeyCode::Char('o') => self.mount_selected_device(),
            KeyCode::Enter => self.assign_selected_device_to_profile(),
            KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                let next = self
                    .device_table_state
                    .selected()
                    .map(|i| (i + 1).min(len - 1))
                    .unwrap_or(0);
                self.device_table_state.select(Some(next));
            }
            KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                let prev = self
                    .device_table_state
                    .selected()
                    .map(|i| i.saturating_sub(1))
                    .unwrap_or(0);
                self.device_table_state.select(Some(prev));
            }
            _ => {}
        }
    }

    fn handle_stats_key(&mut self, code: KeyCode) {
        let len = self
            .library_stats
            .as_ref()
            .map(|s| s.top_artists.len())
            .unwrap_or(0);
        match code {
            KeyCode::Char('t') => {
                self.stats_target = match self.stats_target {
                    StatsTarget::Destination => StatsTarget::Source,
                    StatsTarget::Source => StatsTarget::Destination,
                };
            }
            KeyCode::Char('r') | KeyCode::Enter => self.start_stats_scan(),
            KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                let next = self
                    .artist_table_state
                    .selected()
                    .map(|i| (i + 1).min(len - 1))
                    .unwrap_or(0);
                self.artist_table_state.select(Some(next));
            }
            KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                let prev = self
                    .artist_table_state
                    .selected()
                    .map(|i| i.saturating_sub(1))
                    .unwrap_or(0);
                self.artist_table_state.select(Some(prev));
            }
            _ => {}
        }
    }

    fn handle_profiles_key(&mut self, code: KeyCode) {
        let keys: Vec<String> = self.config.profiles.keys().cloned().collect();
        let len = keys.len();
        let selected_name = self
            .profile_list_state
            .selected()
            .and_then(|i| keys.get(i))
            .cloned();

        match code {
            KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                let next = self
                    .profile_list_state
                    .selected()
                    .map(|i| (i + 1).min(len - 1))
                    .unwrap_or(0);
                self.profile_list_state.select(Some(next));
            }
            KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                let prev = self
                    .profile_list_state
                    .selected()
                    .map(|i| i.saturating_sub(1))
                    .unwrap_or(0);
                self.profile_list_state.select(Some(prev));
            }
            KeyCode::Enter => {
                if let Some(name) = selected_name {
                    self.activate_profile(name);
                }
            }
            KeyCode::Char('f') => {
                if let Some(name) = selected_name
                    && let Ok((_, p)) = self.config.get_profile_mut(Some(&name))
                {
                    p.playlists.format = match p.playlists.format {
                        PlaylistFormat::M3u8 => PlaylistFormat::M3u,
                        PlaylistFormat::M3u => PlaylistFormat::M3u8,
                    };
                    let ext = p.playlists.format.extension();
                    self.set_status(
                        format!("Formato cambiado a .{ext} (pulsa 'w' para guardar)."),
                        false,
                    );
                }
            }
            KeyCode::Char('e') => {
                if let Some(name) = selected_name
                    && let Ok((_, p)) = self.config.get_profile_mut(Some(&name))
                {
                    p.playlists.extended_header = !p.playlists.extended_header;
                }
            }
            KeyCode::Char('1') => {
                if let Some(name) = selected_name
                    && let Ok((_, p)) = self.config.get_profile_mut(Some(&name))
                {
                    p.playlists.generate_artist = !p.playlists.generate_artist;
                }
            }
            KeyCode::Char('2') => {
                if let Some(name) = selected_name
                    && let Ok((_, p)) = self.config.get_profile_mut(Some(&name))
                {
                    p.playlists.generate_album = !p.playlists.generate_album;
                }
            }
            KeyCode::Char('3') => {
                if let Some(name) = selected_name
                    && let Ok((_, p)) = self.config.get_profile_mut(Some(&name))
                {
                    p.playlists.generate_all = !p.playlists.generate_all;
                }
            }
            KeyCode::Char('n') => {
                if let Some(base_name) = selected_name
                    && let Some(base_prof) = self.config.profiles.get(&base_name).cloned()
                {
                    let mut idx = 2usize;
                    let mut candidate = format!("{base_name}-{idx}");
                    while self.config.profiles.contains_key(&candidate) {
                        idx += 1;
                        candidate = format!("{base_name}-{idx}");
                    }
                    let mut cloned = base_prof;
                    cloned.description = format!("Copia de {base_name}");
                    self.config.profiles.insert(candidate.clone(), cloned);
                    if let Some(pos) = self.config.profiles.keys().position(|k| k == &candidate) {
                        self.profile_list_state.select(Some(pos));
                    }
                    self.set_status(
                        format!("Perfil '{candidate}' creado (pulsa 'w' para guardar)."),
                        false,
                    );
                }
            }
            KeyCode::Char('w') => {
                if let Err(e) = self.config.save(&self.config_path) {
                    self.set_status(format!("Error guardando {}: {e}", self.config_path.display()), true);
                } else {
                    self.config_exists = true;
                    self.set_status(
                        format!("Configuración guardada en {}", self.config_path.display()),
                        false,
                    );
                }
            }
            _ => {}
        }
    }

    /// Renderiza toda la interfaz en el `Frame` de `ratatui`.
    pub fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        frame.render_widget(Block::default().style(Style::default().bg(BG).fg(TEXT)), area);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(10),
                Constraint::Length(2),
            ])
            .split(area);

        self.draw_header(frame, chunks[0]);
        match self.tab {
            Tab::Sync => self.draw_sync_tab(frame, chunks[1]),
            Tab::Devices => self.draw_devices_tab(frame, chunks[1]),
            Tab::Stats => self.draw_stats_tab(frame, chunks[1]),
            Tab::Profiles => self.draw_profiles_tab(frame, chunks[1]),
        }
        self.draw_footer(frame, chunks[2]);

        if self.show_help {
            self.draw_help_overlay(frame, area);
        }
    }

    fn draw_header(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(Color::Rgb(45, 48, 56)))
            .style(Style::default().bg(SURFACE));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(24),
                Constraint::Min(30),
                Constraint::Length(28),
            ])
            .split(inner);

        let brand = Paragraph::new(Line::from(vec![
            Span::styled(" ◈ ", Style::default().fg(AMBER).add_modifier(Modifier::BOLD)),
            Span::styled("MIXTAPE", Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
            Span::styled(" TUI", Style::default().fg(MUTED)),
        ]));
        frame.render_widget(brand, cols[0]);

        let titles: Vec<Line> = Tab::ALL.iter().map(|t| Line::from(t.title())).collect();
        let tabs = Tabs::new(titles)
            .select(self.tab.index())
            .style(Style::default().fg(MUTED))
            .highlight_style(Style::default().fg(AMBER).add_modifier(Modifier::BOLD))
            .divider(Span::styled(" │ ", Style::default().fg(Color::Rgb(55, 58, 66))));
        frame.render_widget(tabs, cols[1]);

        let right_text = if let Some(job) = self.busy {
            Line::from(vec![
                Span::styled("● ", Style::default().fg(AMBER)),
                Span::styled(job.label(), Style::default().fg(AMBER)),
                Span::raw(" "),
            ])
        } else {
            Line::from(vec![
                Span::styled("Perfil: ", Style::default().fg(MUTED)),
                Span::styled(
                    &self.active_profile_name,
                    Style::default().fg(SKY).add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
            ])
        };
        let right = Paragraph::new(right_text).alignment(Alignment::Right);
        frame.render_widget(right, cols[2]);
    }

    fn draw_sync_tab(&self, frame: &mut Frame, area: Rect) {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(6),
                Constraint::Length(3),
                Constraint::Length(5),
                Constraint::Min(6),
            ])
            .margin(1)
            .split(area);

        // 1. Tarjetas Origen / Destino
        let cards = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(rows[0]);

        let src_lines = match &self.resolved_source {
            Some(s) => vec![
                Line::from(vec![
                    Span::styled("● Conectado ", Style::default().fg(MINT).add_modifier(Modifier::BOLD)),
                    Span::styled(format!("[{}]", s.method.label()), Style::default().fg(SKY)),
                ]),
                Line::from(Span::styled(&s.display, Style::default().fg(TEXT))),
                Line::from(Span::styled(
                    s.path.display().to_string(),
                    Style::default().fg(MUTED),
                )),
            ],
            None => vec![
                Line::from(Span::styled(
                    "● Origen no disponible",
                    Style::default().fg(CORAL).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    self.source_error.as_deref().unwrap_or("Verificando..."),
                    Style::default().fg(MUTED),
                )),
            ],
        };
        frame.render_widget(
            Paragraph::new(src_lines)
                .block(card_block("Origen Musical"))
                .wrap(Wrap { trim: true }),
            cards[0],
        );

        let dst_lines = match &self.resolved_dest {
            Some(d) => {
                let space_line = if let Some(sp) = d.space {
                    Line::from(vec![
                        Span::styled("Libre: ", Style::default().fg(MUTED)),
                        Span::styled(
                            format_bytes(sp.available_bytes),
                            Style::default().fg(MINT).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            format!(" / {} ({:.1}% usado)", format_bytes(sp.total_bytes), sp.used_percent),
                            Style::default().fg(MUTED),
                        ),
                    ])
                } else {
                    Line::from(Span::styled("Espacio desconocido", Style::default().fg(MUTED)))
                };
                vec![
                    Line::from(vec![
                        Span::styled("● Listo ", Style::default().fg(MINT).add_modifier(Modifier::BOLD)),
                        Span::styled(format!("[{}]", d.matched_by), Style::default().fg(SKY)),
                    ]),
                    Line::from(Span::styled(
                        d.path.display().to_string(),
                        Style::default().fg(TEXT),
                    )),
                    space_line,
                ]
            }
            None => vec![
                Line::from(Span::styled(
                    "● Destino no detectado",
                    Style::default().fg(CORAL).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    self.dest_error.as_deref().unwrap_or("Conecta la Micro SD o pulsa 'r'"),
                    Style::default().fg(MUTED),
                )),
            ],
        };
        frame.render_widget(
            Paragraph::new(dst_lines)
                .block(card_block("Destino (SD / DAP)"))
                .wrap(Wrap { trim: true }),
            cards[1],
        );

        // 2. Barra de opciones rápidas + espacio
        let ctrl_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
            .split(rows[1]);

        let pills = Line::from(vec![
            pill("[d] Dry-Run", self.dry_run, AMBER),
            Span::raw("  "),
            pill("[m] Playlists", self.make_playlists, MINT),
            Span::raw("  "),
            pill("[x] --delete", self.delete_mode, CORAL),
            Span::raw("   "),
            Span::styled("[s/Enter]", Style::default().fg(AMBER).add_modifier(Modifier::BOLD)),
            Span::styled(" Sincronizar  ", Style::default().fg(TEXT)),
            Span::styled("[v]", Style::default().fg(SKY).add_modifier(Modifier::BOLD)),
            Span::styled(" Preview  ", Style::default().fg(TEXT)),
            Span::styled("[g]", Style::default().fg(MINT).add_modifier(Modifier::BOLD)),
            Span::styled(" Playlists", Style::default().fg(TEXT)),
        ]);
        frame.render_widget(
            Paragraph::new(pills).block(card_block("Modos y Acciones")),
            ctrl_cols[0],
        );

        let (used_pct, sd_label) = match self.resolved_dest.as_ref().and_then(|d| d.space) {
            Some(sp) => {
                let pct = sp.used_percent.clamp(0.0, 100.0) as u16;
                (
                    pct,
                    format!(
                        "{} libres / {}",
                        format_bytes(sp.available_bytes),
                        format_bytes(sp.total_bytes)
                    ),
                )
            }
            None => (0, "Sin destino montado".to_string()),
        };
        let sd_color = if used_pct >= 92 {
            CORAL
        } else if used_pct >= 80 {
            AMBER
        } else {
            MINT
        };
        frame.render_widget(
            Gauge::default()
                .block(card_block("Capacidad Destino"))
                .gauge_style(Style::default().fg(sd_color).bg(Color::Rgb(35, 37, 43)))
                .percent(used_pct)
                .label(sd_label),
            ctrl_cols[1],
        );

        // 3. Progreso de rsync
        let prog_block = card_block("Progreso de Transferencia");
        let prog_inner = prog_block.inner(rows[2]);
        frame.render_widget(prog_block, rows[2]);

        let prog_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(2)])
            .split(prog_inner);

        let info_line = if let Some(rep) = &self.last_report {
            let mut spans = vec![
                Span::styled(
                    if rep.dry_run { "SIMULACIÓN: " } else { "COMPLETO: " },
                    Style::default().fg(AMBER).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(
                        "+{} nuevos ({})  ~{} act. ({})  -{} borrados  ({})",
                        rep.added_count,
                        format_bytes(rep.added_bytes),
                        rep.updated_count,
                        format_bytes(rep.updated_bytes),
                        rep.deleted_count,
                        format_duration(rep.duration_secs)
                    ),
                    Style::default().fg(TEXT),
                ),
            ];
            if rep.dry_run
                && let Some(sp) = self.resolved_dest.as_ref().and_then(|d| d.space)
            {
                let space_span = match check_space(&sp, rep.pending_transfer_bytes()) {
                    SpaceStatus::Ok => Span::styled("  [Espacio OK]", Style::default().fg(MINT)),
                    SpaceStatus::LowSpace { margin_bytes } => Span::styled(
                        format!("  [Espacio justo: {}]", format_bytes(margin_bytes)),
                        Style::default().fg(AMBER),
                    ),
                    SpaceStatus::Insufficient { deficit_bytes } => Span::styled(
                        format!("  [Faltan {}]", format_bytes(deficit_bytes)),
                        Style::default().fg(CORAL).add_modifier(Modifier::BOLD),
                    ),
                };
                spans.push(space_span);
            }
            Line::from(spans)
        } else {
            let file_hint = self.progress.current_file.as_deref().unwrap_or("-");
            Line::from(vec![
                Span::styled("Archivo: ", Style::default().fg(MUTED)),
                Span::styled(file_hint, Style::default().fg(TEXT)),
            ])
        };
        frame.render_widget(Paragraph::new(info_line), prog_rows[0]);

        let gauge_label = if self.progress.speed.is_empty() && self.last_report.is_some() {
            "100%".to_string()
        } else if self.progress.speed.is_empty() {
            "En espera".to_string()
        } else {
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
        };
        let pct_val = if self.last_report.is_some() && self.busy.is_none() {
            100
        } else {
            self.progress.percent as u16
        };
        frame.render_widget(
            Gauge::default()
                .gauge_style(Style::default().fg(AMBER).bg(Color::Rgb(35, 37, 43)))
                .percent(pct_val.min(100))
                .label(gauge_label),
            prog_rows[1],
        );

        // 4. Registro de cambios desplazable
        let visible_height = rows[3].height.saturating_sub(2) as usize;
        let total = self.changes.len();
        let max_scroll = total.saturating_sub(visible_height);
        let offset = self.change_scroll.min(max_scroll);

        let items: Vec<ListItem> = if self.changes.is_empty() {
            vec![ListItem::new(Line::from(Span::styled(
                "Sin cambios registrados todavía. Pulsa 'v' para simular o 's' para sincronizar.",
                Style::default().fg(MUTED),
            )))]
        } else {
            self.changes
                .iter()
                .skip(offset)
                .take(visible_height.max(1))
                .map(|ch| {
                    let (badge, color) = match ch.kind {
                        ChangeKind::Added => ("+ NUEVO ", MINT),
                        ChangeKind::Updated => ("~ ACTUAL", SKY),
                        ChangeKind::Deleted => ("- BORRAR", CORAL),
                        ChangeKind::MetadataOnly => (". META  ", MUTED),
                        ChangeKind::Directory => ("  DIR   ", MUTED),
                    };
                    ListItem::new(Line::from(vec![
                        Span::styled(badge, Style::default().fg(color).add_modifier(Modifier::BOLD)),
                        Span::styled(
                            format!(" {:>9}  ", format_bytes(ch.size_bytes)),
                            Style::default().fg(MUTED),
                        ),
                        Span::styled(&ch.rel_path, Style::default().fg(TEXT)),
                    ]))
                })
                .collect()
        };

        let title = format!("Cambios ({total}) — j/k para desplazar");
        frame.render_widget(List::new(items).block(card_block(&title)), rows[3]);
    }

    fn draw_devices_tab(&mut self, frame: &mut Frame, area: Rect) {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(8), Constraint::Length(5)])
            .margin(1)
            .split(area);

        let filtered: Vec<StorageDevice> = self.filtered_devices().into_iter().cloned().collect();
        let header = Row::new(["Disp.", "Etiqueta", "UUID", "Transp.", "Tamaño", "Libre", "Montaje"])
            .style(Style::default().fg(AMBER).add_modifier(Modifier::BOLD))
            .height(1);

        let table_rows: Vec<Row> = filtered
            .iter()
            .map(|d| {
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
                Row::new([
                    Cell::from(d.name.clone()),
                    Cell::from(d.label.clone().unwrap_or_else(|| "-".to_string())),
                    Cell::from(d.uuid.clone().unwrap_or_else(|| "-".to_string())),
                    Cell::from(d.transport.clone().unwrap_or_else(|| "-".to_string())),
                    Cell::from(size),
                    Cell::from(avail),
                    Cell::from(mp),
                ])
            })
            .collect();

        let title = format!(
            "Dispositivos ({}) — [a] {} | [o] Montar | [Enter] Asignar al perfil",
            filtered.len(),
            if self.show_all_devices {
                "Solo extraíbles"
            } else {
                "Mostrar todos"
            }
        );
        let table = Table::new(
            table_rows,
            [
                Constraint::Length(12),
                Constraint::Length(16),
                Constraint::Length(18),
                Constraint::Length(8),
                Constraint::Length(11),
                Constraint::Length(11),
                Constraint::Min(18),
            ],
        )
        .header(header)
        .block(card_block(&title))
        .row_highlight_style(Style::default().bg(Color::Rgb(42, 46, 56)).fg(AMBER));

        frame.render_stateful_widget(table, rows[0], &mut self.device_table_state);

        let smb_info = match self.current_profile().map(|p| &p.source) {
            Some(SourceConfig::Smb { server, share, .. }) => {
                if let Some(res) = &self.resolved_source {
                    vec![
                        Line::from(vec![
                            Span::styled("SMB Montado: ", Style::default().fg(MINT).add_modifier(Modifier::BOLD)),
                            Span::styled(
                                format!("//{server}/{share} → {}", res.path.display()),
                                Style::default().fg(TEXT),
                            ),
                        ]),
                        Line::from(Span::styled(
                            "Pulsa 'r' para refrescar o 'u' para intentar montar con gio.",
                            Style::default().fg(MUTED),
                        )),
                    ]
                } else {
                    vec![
                        Line::from(vec![
                            Span::styled("SMB Desconectado: ", Style::default().fg(CORAL).add_modifier(Modifier::BOLD)),
                            Span::styled(format!("//{server}/{share}"), Style::default().fg(TEXT)),
                        ]),
                        Line::from(Span::styled(
                            "Pulsa 'u' para montar vía gio mount o monta la carpeta en tu gestor de archivos.",
                            Style::default().fg(MUTED),
                        )),
                    ]
                }
            }
            Some(SourceConfig::Local { path }) => vec![Line::from(format!(
                "Origen local configurado: {}",
                path.display()
            ))],
            None => vec![Line::from("Sin perfil activo")],
        };

        frame.render_widget(
            Paragraph::new(smb_info).block(card_block("Recurso SMB / Origen")),
            rows[1],
        );
    }

    fn draw_stats_tab(&mut self, frame: &mut Frame, area: Rect) {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(5),
                Constraint::Length(8),
                Constraint::Min(6),
            ])
            .margin(1)
            .split(area);

        let target_label = match self.stats_target {
            StatsTarget::Destination => "Destino (SD)",
            StatsTarget::Source => "Origen (SMB / Local)",
        };

        let kpi_text = if let Some(st) = &self.library_stats {
            vec![
                Line::from(vec![
                    Span::styled("Objetivo: ", Style::default().fg(MUTED)),
                    Span::styled(target_label, Style::default().fg(SKY).add_modifier(Modifier::BOLD)),
                    Span::styled("  •  Ruta: ", Style::default().fg(MUTED)),
                    Span::styled(st.root.display().to_string(), Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Pistas: ", Style::default().fg(MUTED)),
                    Span::styled(st.total_tracks.to_string(), Style::default().fg(AMBER).add_modifier(Modifier::BOLD)),
                    Span::styled("   Artistas: ", Style::default().fg(MUTED)),
                    Span::styled(st.artists_count.to_string(), Style::default().fg(MINT).add_modifier(Modifier::BOLD)),
                    Span::styled("   Álbumes: ", Style::default().fg(MUTED)),
                    Span::styled(st.albums_count.to_string(), Style::default().fg(SKY).add_modifier(Modifier::BOLD)),
                    Span::styled("   Tamaño: ", Style::default().fg(MUTED)),
                    Span::styled(format_bytes(st.total_bytes), Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
                    Span::styled("   Playlists: ", Style::default().fg(MUTED)),
                    Span::styled(st.playlist_count.to_string(), Style::default().fg(TEXT)),
                ]),
            ]
        } else {
            vec![
                Line::from(vec![
                    Span::styled("Objetivo actual: ", Style::default().fg(MUTED)),
                    Span::styled(target_label, Style::default().fg(SKY).add_modifier(Modifier::BOLD)),
                ]),
                Line::from(Span::styled(
                    "Pulsa 'r' o Enter para escanear la biblioteca, o 't' para cambiar Destino/Origen.",
                    Style::default().fg(MUTED),
                )),
            ]
        };
        frame.render_widget(
            Paragraph::new(kpi_text).block(card_block("Resumen de Biblioteca ([t] Destino/Origen, [r] Escanear)")),
            rows[0],
        );

        let format_lines: Vec<Line> = if let Some(st) = &self.library_stats {
            st.formats
                .iter()
                .take(6)
                .map(|f| {
                    let filled = ((f.percent_tracks / 100.0) * 24.0).round() as usize;
                    let bar = format!(
                        "{}{}",
                        "█".repeat(filled.min(24)),
                        "░".repeat(24usize.saturating_sub(filled.min(24)))
                    );
                    Line::from(vec![
                        Span::styled(format!(" {:<6} ", f.extension), Style::default().fg(AMBER)),
                        Span::styled(bar, Style::default().fg(SKY)),
                        Span::styled(
                            format!(" {:>5.1}%  {:>5} pistas  ({})", f.percent_tracks, f.count, format_bytes(f.bytes)),
                            Style::default().fg(TEXT),
                        ),
                    ])
                })
                .collect()
        } else {
            vec![Line::from(Span::styled("Sin datos aún.", Style::default().fg(MUTED)))]
        };
        frame.render_widget(
            Paragraph::new(format_lines).block(card_block("Formatos de Audio")),
            rows[1],
        );

        let artist_rows: Vec<Row> = if let Some(st) = &self.library_stats {
            st.top_artists
                .iter()
                .map(|a| {
                    Row::new([
                        Cell::from(a.name.clone()),
                        Cell::from(a.albums.to_string()),
                        Cell::from(a.tracks.to_string()),
                        Cell::from(format_bytes(a.bytes)),
                    ])
                })
                .collect()
        } else {
            Vec::new()
        };
        let header = Row::new(["Artista", "Álbumes", "Pistas", "Tamaño"])
            .style(Style::default().fg(AMBER).add_modifier(Modifier::BOLD));
        let table = Table::new(
            artist_rows,
            [
                Constraint::Min(24),
                Constraint::Length(10),
                Constraint::Length(10),
                Constraint::Length(12),
            ],
        )
        .header(header)
        .block(card_block("Top Artistas"))
        .row_highlight_style(Style::default().bg(Color::Rgb(42, 46, 56)).fg(AMBER));
        frame.render_stateful_widget(table, rows[2], &mut self.artist_table_state);
    }

    fn draw_profiles_tab(&mut self, frame: &mut Frame, area: Rect) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(28), Constraint::Min(30)])
            .margin(1)
            .split(area);

        let keys: Vec<String> = self.config.profiles.keys().cloned().collect();
        let items: Vec<ListItem> = keys
            .iter()
            .map(|k| {
                let marker = if k == &self.active_profile_name { "★ " } else { "  " };
                ListItem::new(Line::from(vec![
                    Span::styled(marker, Style::default().fg(AMBER)),
                    Span::styled(k, Style::default().fg(TEXT)),
                ]))
            })
            .collect();

        let list = List::new(items)
            .block(card_block("Perfiles ([Enter] Activar)"))
            .highlight_style(Style::default().bg(Color::Rgb(42, 46, 56)).fg(AMBER).add_modifier(Modifier::BOLD));
        frame.render_stateful_widget(list, cols[0], &mut self.profile_list_state);

        let selected_key = self
            .profile_list_state
            .selected()
            .and_then(|i| keys.get(i))
            .cloned()
            .unwrap_or_else(|| self.active_profile_name.clone());

        let detail_lines = if let Some(prof) = self.config.profiles.get(&selected_key) {
            let src_line = match &prof.source {
                SourceConfig::Smb {
                    server,
                    share,
                    subpath,
                    auto_mount,
                } => format!("SMB //{server}/{share} (sub: '{subpath}', auto_mount: {auto_mount})"),
                SourceConfig::Local { path } => format!("Local: {}", path.display()),
            };
            let dst_line = match &prof.destination {
                DestinationConfig::Device {
                    uuid,
                    label,
                    fallback_path,
                    ..
                } => format!(
                    "Dispositivo UUID={}, Etiqueta={}, Fallback={}",
                    uuid.as_deref().unwrap_or("-"),
                    label.as_deref().unwrap_or("-"),
                    fallback_path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "-".to_string())
                ),
                DestinationConfig::Path { path } => format!("Ruta: {}", path.display()),
            };

            vec![
                Line::from(vec![
                    Span::styled("Perfil: ", Style::default().fg(MUTED)),
                    Span::styled(&selected_key, Style::default().fg(AMBER).add_modifier(Modifier::BOLD)),
                    Span::styled(format!(" — {}", prof.description), Style::default().fg(TEXT)),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Origen:  ", Style::default().fg(SKY)),
                    Span::styled(src_line, Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Destino: ", Style::default().fg(SKY)),
                    Span::styled(dst_line, Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Rsync:   ", Style::default().fg(SKY)),
                    Span::styled(
                        format!(
                            "modify-window={}, update_only={}, delete={}",
                            prof.sync.modify_window, prof.sync.update_only, prof.sync.delete
                        ),
                        Style::default().fg(TEXT),
                    ),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "Opciones rápidas de Playlists (edición en vivo):",
                    Style::default().fg(AMBER),
                )),
                Line::from(format!(
                    "  [f] Formato: .{}   [e] #EXTM3U: {}",
                    prof.playlists.format.extension(),
                    si_no(prof.playlists.extended_header)
                )),
                Line::from(format!(
                    "  [1] Artista: {}   [2] Álbum: {}   [3] Global: {}",
                    si_no(prof.playlists.generate_artist),
                    si_no(prof.playlists.generate_album),
                    si_no(prof.playlists.generate_all)
                )),
                Line::from(format!(
                    "  Carpeta: {}/   Prefijo relativo: '{}'",
                    prof.playlists.directory, prof.playlists.relative_prefix
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "[n] Clonar perfil   [w] Guardar config.toml",
                    Style::default().fg(MINT),
                )),
                Line::from(Span::styled(
                    format!("Archivo: {}", self.config_path.display()),
                    Style::default().fg(MUTED),
                )),
            ]
        } else {
            vec![Line::from("No hay perfiles.")]
        };

        frame.render_widget(
            Paragraph::new(detail_lines)
                .block(card_block("Inspector y Edición de Perfil"))
                .wrap(Wrap { trim: false }),
            cols[1],
        );
    }

    fn draw_footer(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::TOP)
            .border_style(Style::default().fg(Color::Rgb(45, 48, 56)))
            .style(Style::default().bg(SURFACE));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
            .split(inner);

        let msg_color = if self.status_is_error { CORAL } else { TEXT };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw(" "),
                Span::styled(&self.status_msg, Style::default().fg(msg_color)),
            ])),
            cols[0],
        );

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("Tab ", Style::default().fg(AMBER)),
                Span::styled("Cambiar vista  ", Style::default().fg(MUTED)),
                Span::styled("p ", Style::default().fg(AMBER)),
                Span::styled("Perfil  ", Style::default().fg(MUTED)),
                Span::styled("? ", Style::default().fg(AMBER)),
                Span::styled("Ayuda  ", Style::default().fg(MUTED)),
                Span::styled("q ", Style::default().fg(AMBER)),
                Span::styled("Salir ", Style::default().fg(MUTED)),
            ]))
            .alignment(Alignment::Right),
            cols[1],
        );
    }

    fn draw_help_overlay(&self, frame: &mut Frame, area: Rect) {
        let popup = centered_rect(70, 70, area);
        frame.render_widget(Clear, popup);
        let lines = vec![
            Line::from(Span::styled("Atajos de teclado", Style::default().fg(AMBER).add_modifier(Modifier::BOLD))),
            Line::from(""),
            Line::from("Generales:"),
            Line::from("  Tab / Shift+Tab / 1-4   Cambiar de pestaña"),
            Line::from("  p                       Rotar perfil activo"),
            Line::from("  c                       Cancelar tarea en ejecución"),
            Line::from("  ?                       Mostrar / ocultar esta ayuda"),
            Line::from("  q / Ctrl+C              Salir"),
            Line::from(""),
            Line::from("Sincronización (Tab 1):"),
            Line::from("  d / m / x               Alternar Dry-Run / Playlists / --delete"),
            Line::from("  s / Enter               Ejecutar sincronización"),
            Line::from("  v                       Vista previa (--dry-run)"),
            Line::from("  g                       Generar solo playlists"),
            Line::from("  r                       Refrescar rutas y SD"),
            Line::from(""),
            Line::from("Dispositivos (Tab 2) y Estadísticas (Tab 3):"),
            Line::from("  a / o / u / Enter       Todos / Montar SD / Montar SMB / Asignar"),
            Line::from("  t / r                   Alternar Destino/Origen y escanear"),
        ];
        frame.render_widget(
            Paragraph::new(lines)
                .block(
                    Block::default()
                        .title(" Ayuda (Esc o ? para cerrar) ")
                        .borders(Borders::ALL)
                        .border_type(BorderType::Rounded)
                        .border_style(Style::default().fg(AMBER))
                        .style(Style::default().bg(SURFACE).fg(TEXT)),
                )
                .wrap(Wrap { trim: false }),
            popup,
        );
    }
}

fn card_block(title: &str) -> Block<'_> {
    Block::default()
        .title(format!(" {title} "))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Rgb(55, 59, 69)))
        .style(Style::default().bg(SURFACE).fg(TEXT))
}

fn pill(label: &str, active: bool, active_color: Color) -> Span<'static> {
    if active {
        Span::styled(
            format!(" {label}: ON "),
            Style::default()
                .bg(active_color)
                .fg(Color::Rgb(16, 17, 20))
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            format!(" {label}: off "),
            Style::default().bg(Color::Rgb(36, 38, 44)).fg(MUTED),
        )
    }
}

fn si_no(v: bool) -> &'static str {
    if v { "Sí" } else { "No" }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vert = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vert[1])[1]
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

/// Inicia el bucle principal de la interfaz TUI restaurando el terminal siempre al salir.
pub fn run(
    config: MixtapeConfig,
    config_path: PathBuf,
    config_exists: bool,
    profile_override: Option<String>,
) -> Result<()> {
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        prev_hook(info);
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let mut app = App::new(config, config_path, config_exists, profile_override);
    app.spawn_refresh_environment();

    while !app.should_quit {
        app.drain_messages();
        terminal.draw(|f| app.draw(f))?;

        if event::poll(Duration::from_millis(60))?
            && let Event::Key(key) = event::read()?
        {
            app.handle_key(key);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    #[test]
    fn renders_all_four_tabs_without_panic() {
        let cfg = MixtapeConfig::default();
        let mut app = App::new(cfg, PathBuf::from("/tmp/config.toml"), false, None);
        app.changes.push(FileChange {
            kind: ChangeKind::Added,
            size_bytes: 2048,
            rel_path: "Artist/Album/01.flac".to_string(),
        });

        let backend = TestBackend::new(110, 32);
        let mut terminal = Terminal::new(backend).unwrap();

        for tab in Tab::ALL {
            app.tab = tab;
            terminal.draw(|f| app.draw(f)).unwrap();
        }
        app.show_help = true;
        terminal.draw(|f| app.draw(f)).unwrap();
    }
}
