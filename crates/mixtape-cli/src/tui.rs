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
    ResolvedDestination, ResolvedSource, SpaceStatus, StorageDevice, check_space, discover_devices,
    mount_block_device, mount_smb_gio, resolve_destination, resolve_source,
};
use mixtape_core::format::{format_bytes, format_duration};
use mixtape_core::i18n::{Language, LanguageMode, detect_system_language, resolve_language};
use mixtape_core::playlist::{PlaylistReport, generate_playlists};
use mixtape_core::stats::{LibraryStats, scan_library};
use mixtape_core::sync::{
    ChangeKind, FileChange, SyncEvent, SyncProgress, SyncReport, SyncRequest, run_sync,
};
use mixtape_core::theme::{
    ResolvedTheme, ThemeMode, detect_system_theme, format_hex_rgb, next_accent_preset,
    resolve_theme_mode,
};

use crate::i18n::{self, strings, yes_no};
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

#[derive(Debug, Clone, Copy)]
struct TuiPalette {
    bg: Color,
    surface: Color,
    border: Color,
    bar_border: Color,
    highlight_bg: Color,
    gauge_bg: Color,
    pill_off_bg: Color,
    accent: Color,
    mint: Color,
    coral: Color,
    sky: Color,
    muted: Color,
    text: Color,
}

impl TuiPalette {
    fn for_theme(theme: ResolvedTheme, accent_rgb: [u8; 3]) -> Self {
        let accent = Color::Rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
        match theme {
            ResolvedTheme::Dark => Self {
                bg: Color::Rgb(16, 17, 20),
                surface: Color::Rgb(25, 26, 30),
                border: Color::Rgb(55, 59, 69),
                bar_border: Color::Rgb(45, 48, 56),
                highlight_bg: Color::Rgb(42, 46, 56),
                gauge_bg: Color::Rgb(35, 37, 43),
                pill_off_bg: Color::Rgb(36, 38, 44),
                accent,
                mint: Color::Rgb(76, 195, 138),
                coral: Color::Rgb(229, 83, 75),
                sky: Color::Rgb(92, 164, 222),
                muted: Color::Rgb(133, 133, 139),
                text: Color::Rgb(235, 235, 240),
            },
            ResolvedTheme::Light => Self {
                bg: Color::Rgb(246, 244, 240),
                surface: Color::Rgb(255, 255, 255),
                border: Color::Rgb(210, 205, 194),
                bar_border: Color::Rgb(215, 210, 200),
                highlight_bg: Color::Rgb(232, 228, 219),
                gauge_bg: Color::Rgb(234, 231, 224),
                pill_off_bg: Color::Rgb(234, 231, 224),
                accent,
                mint: Color::Rgb(30, 135, 85),
                coral: Color::Rgb(201, 54, 47),
                sky: Color::Rgb(35, 109, 176),
                muted: Color::Rgb(110, 116, 130),
                text: Color::Rgb(26, 28, 32),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Sync,
    Devices,
    Stats,
    Profiles,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Sync, Tab::Devices, Tab::Stats, Tab::Profiles];

    fn title(self, lang: Language) -> &'static str {
        let s = strings(lang);
        match self {
            Tab::Sync => s.tab_sync,
            Tab::Devices => s.tab_devices,
            Tab::Stats => s.tab_stats,
            Tab::Profiles => s.tab_profiles,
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
    fn label(self, lang: Language) -> &'static str {
        let s = strings(lang);
        match self {
            BusyJob::Sync => s.job_sync,
            BusyJob::Preview => s.job_preview,
            BusyJob::Playlists => s.job_playlists,
            BusyJob::ScanStats => s.job_scan_stats,
            BusyJob::Mount => s.job_mount,
        }
    }
}

#[derive(Debug)]
enum WorkerMsg {
    EnvironmentRefreshed {
        source: Result<ResolvedSource, String>,
        destination: Box<Result<ResolvedDestination, String>>,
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
    SystemThemeDetected(ResolvedTheme),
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
    last_preview_bytes: Option<(String, bool, u64)>,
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

    // Apariencia e idioma
    system_theme: ResolvedTheme,
    palette: TuiPalette,
    system_language: Language,
    lang: Language,

    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
}

impl App {
    pub fn new(
        config: MixtapeConfig,
        config_path: PathBuf,
        config_exists: bool,
        profile_override: Option<String>,
        lang_override: Option<LanguageMode>,
    ) -> Self {
        let active_name = profile_override
            .filter(|name| config.profiles.contains_key(name))
            .unwrap_or_else(|| config.active_profile.clone());

        let (make_playlists, delete_mode) = config
            .get_profile(Some(&active_name))
            .map(|(_, p)| (p.playlists.enabled, p.sync.delete))
            .unwrap_or((true, false));

        let system_theme = ResolvedTheme::Dark;
        let resolved = resolve_theme_mode(config.ui.theme, Some(system_theme));
        let palette = TuiPalette::for_theme(resolved, config.ui.accent_rgb());

        let system_language = detect_system_language();
        let lang = resolve_language(
            lang_override.unwrap_or(config.ui.language),
            Some(system_language),
        );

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
            last_preview_bytes: None,
            log_lines: Vec::new(),
            stats_target: StatsTarget::Destination,
            library_stats: None,
            artist_table_state: TableState::default(),
            profile_list_state,
            status_msg: strings(lang).tui_ready.to_string(),
            status_is_error: false,
            status_at: None,
            system_theme,
            palette,
            system_language,
            lang,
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
            let sys_theme = detect_system_theme();
            let _ = tx.send(WorkerMsg::SystemThemeDetected(sys_theme));
            let devices_res = discover_devices().map_err(|e| e.to_string());
            let dest_res = match &devices_res {
                Ok(devs) => {
                    resolve_destination(&profile.destination, devs).map_err(|e| e.to_string())
                }
                Err(_) => resolve_destination(&profile.destination, &[]).map_err(|e| e.to_string()),
            };
            // En refresco pasivo no forzamos montaje automático para no bloquear la UI.
            let src_res = resolve_source(&profile.source, false).map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::EnvironmentRefreshed {
                source: src_res,
                destination: Box::new(dest_res),
                devices: devices_res,
            });
        });
    }

    fn start_sync_or_preview(&mut self, force_dry_run: bool) {
        let s = strings(self.lang);
        if self.busy.is_some() {
            self.set_status(s.tui_busy_cancel_hint, true);
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            self.set_status(s.tui_no_valid_profile, true);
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
                s.tui_running_dry_run
            } else {
                s.tui_running_sync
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
        let s = strings(self.lang);
        if self.busy.is_some() {
            self.set_status(s.tui_busy, true);
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        let Some(dst) = self.resolved_dest.as_ref().map(|d| d.path.clone()) else {
            self.set_status(s.tui_dest_unavailable, true);
            return;
        };

        self.busy = Some(BusyJob::Playlists);
        self.set_status(s.tui_generating_playlists, false);
        let tx = self.tx.clone();
        let dry_run = self.dry_run;
        thread::spawn(move || {
            let res =
                generate_playlists(&dst, &profile.playlists, dry_run).map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::PlaylistsDone(res));
        });
    }

    fn start_stats_scan(&mut self) {
        let s = strings(self.lang);
        if self.busy.is_some() {
            self.set_status(s.tui_busy, true);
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
            self.set_status(s.tui_target_unaccessible, true);
            return;
        };

        self.busy = Some(BusyJob::ScanStats);
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel_flag);
        self.set_status(
            i18n::tui_scanning_path(self.lang, &root.display().to_string()),
            false,
        );
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res =
                scan_library(&root, &profile.playlists, Some(&cancel)).map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::StatsDone(res));
        });
    }

    fn start_smb_mount(&mut self) {
        let s = strings(self.lang);
        if self.busy.is_some() {
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        let SourceConfig::Smb { server, share, .. } = profile.source else {
            self.set_status(s.tui_local_profile_not_smb, false);
            return;
        };
        self.busy = Some(BusyJob::Mount);
        self.set_status(i18n::tui_mounting_smb(self.lang, &server, &share), false);
        let lang = self.lang;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = mount_smb_gio(&server, &share)
                .map(|()| i18n::tui_mounted_smb(lang, &server, &share))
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
            self.set_status(i18n::tui_already_mounted(self.lang, &dev.name), false);
            return;
        }
        let dev_path = dev.dev_path.clone();
        self.busy = Some(BusyJob::Mount);
        self.set_status(i18n::tui_mounting_device(self.lang, &dev_path), false);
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
        let lang = self.lang;
        if let Ok((_, profile)) = self.config.get_profile_mut(Some(&name)) {
            profile.destination = new_dest;
            if let Err(e) = self.config.save(&self.config_path) {
                self.set_status(i18n::tui_err_saving_cfg(lang, &e.to_string()), true);
            } else {
                self.config_exists = true;
                self.set_status(i18n::tui_device_assigned(lang, &dev.name, &name), false);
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
                    match *destination {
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
                            self.progress.current_file = Some(ch.rel_path.clone());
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
                            if rep.dry_run && !rep.cancelled {
                                self.last_preview_bytes = Some((
                                    self.active_profile_name.clone(),
                                    self.delete_mode,
                                    rep.pending_transfer_bytes(),
                                ));
                            } else if !rep.dry_run && !rep.cancelled {
                                self.last_preview_bytes = None;
                            }
                            let lang = self.lang;
                            let summary = if rep.cancelled {
                                strings(lang).tui_sync_cancelled.to_string()
                            } else if rep.dry_run {
                                i18n::tui_dry_run_summary(
                                    lang,
                                    rep.added_count,
                                    rep.updated_count,
                                    rep.deleted_count,
                                    &format_bytes(rep.pending_transfer_bytes()),
                                )
                            } else {
                                i18n::tui_sync_done_summary(
                                    lang,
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
                                        let pl_msg = i18n::tui_sync_with_playlists(
                                            lang,
                                            &summary,
                                            pl.playlists.len(),
                                        );
                                        self.last_playlist_report = Some(pl);
                                        self.set_status(pl_msg, false);
                                    }
                                    Err(e) => {
                                        self.set_status(
                                            i18n::tui_sync_playlists_err(
                                                lang,
                                                &summary,
                                                &e.to_string(),
                                            ),
                                            true,
                                        );
                                    }
                                }
                            } else {
                                self.set_status(summary, false);
                            }
                            self.spawn_refresh_environment();
                        }
                        Err(e) => {
                            self.set_status(i18n::tui_rsync_err(self.lang, &e.to_string()), true);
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
                                i18n::tui_playlists_processed(self.lang, n, tracks),
                                false,
                            );
                        }
                        Err(e) => {
                            self.set_status(
                                i18n::tui_playlists_err(self.lang, &e.to_string()),
                                true,
                            );
                        }
                    }
                }
                WorkerMsg::StatsDone(res) => {
                    self.busy = None;
                    match res {
                        Ok(st) => {
                            let msg = i18n::tui_scan_done(
                                self.lang,
                                st.total_tracks,
                                &format_bytes(st.total_bytes),
                            );
                            if !st.top_artists.is_empty() {
                                self.artist_table_state.select(Some(0));
                            }
                            self.library_stats = Some(st);
                            self.set_status(msg, false);
                        }
                        Err(e) => {
                            self.set_status(i18n::tui_scan_err(self.lang, &e.to_string()), true);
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
                            self.set_status(i18n::tui_mount_err(self.lang, &e.to_string()), true);
                        }
                    }
                }
                WorkerMsg::SystemThemeDetected(theme) => {
                    if theme != self.system_theme {
                        self.system_theme = theme;
                        self.refresh_palette();
                    }
                }
            }
        }
    }

    fn refresh_palette(&mut self) {
        let resolved = resolve_theme_mode(self.config.ui.theme, Some(self.system_theme));
        self.palette = TuiPalette::for_theme(resolved, self.config.ui.accent_rgb());
    }

    fn cycle_theme(&mut self) {
        self.config.ui.theme = self.config.ui.theme.next();
        if self.config.ui.theme == ThemeMode::System {
            self.system_theme = detect_system_theme();
        }
        self.refresh_palette();
        let label = match self.config.ui.theme {
            ThemeMode::System => format!(
                "{} ({})",
                ThemeMode::System.label_for(self.lang),
                self.system_theme.label_for(self.lang)
            ),
            other => other.label_for(self.lang).to_string(),
        };
        if let Err(e) = self.config.save(&self.config_path) {
            self.set_status(
                i18n::tui_theme_save_err(self.lang, &label, &e.to_string()),
                true,
            );
        } else {
            self.config_exists = true;
            self.set_status(i18n::tui_theme_changed(self.lang, &label), false);
        }
    }

    fn cycle_accent(&mut self) {
        let next = next_accent_preset(self.config.ui.accent_rgb());
        self.config.ui.accent = format_hex_rgb(next.rgb);
        self.refresh_palette();
        let accent_label = next.label_for(self.lang);
        if let Err(e) = self.config.save(&self.config_path) {
            self.set_status(
                i18n::tui_accent_save_err(self.lang, accent_label, &e.to_string()),
                true,
            );
        } else {
            self.config_exists = true;
            self.set_status(
                i18n::tui_accent_changed(self.lang, accent_label, next.hex),
                false,
            );
        }
    }

    fn cycle_language(&mut self) {
        self.config.ui.language = self.config.ui.language.next();
        self.lang = resolve_language(self.config.ui.language, Some(self.system_language));
        self.refresh_palette();
        let label = match self.config.ui.language {
            LanguageMode::System => format!(
                "{} ({})",
                LanguageMode::System.label(self.lang),
                self.system_language.native_name()
            ),
            other => other.label(self.lang).to_string(),
        };
        if let Err(e) = self.config.save(&self.config_path) {
            self.set_status(
                i18n::tui_lang_save_err(self.lang, &label, &e.to_string()),
                true,
            );
        } else {
            self.config_exists = true;
            self.set_status(i18n::tui_lang_changed(self.lang, &label), false);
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
            self.set_status(i18n::tui_profile_activated(self.lang, &name), false);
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
            if matches!(
                key.code,
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')
            ) {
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
            KeyCode::Char('T') => {
                self.cycle_theme();
                return;
            }
            KeyCode::Char('A') => {
                self.cycle_accent();
                return;
            }
            KeyCode::Char('L') => {
                self.cycle_language();
                return;
            }
            KeyCode::Char('c') => {
                if self.busy.is_some() {
                    self.cancel_flag.store(true, Ordering::Relaxed);
                    self.set_status(strings(self.lang).tui_cancelling, false);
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
        let s = strings(self.lang);
        match code {
            KeyCode::Char('d') => {
                self.dry_run = !self.dry_run;
                self.set_status(
                    if self.dry_run {
                        s.tui_dry_run_on
                    } else {
                        s.tui_dry_run_off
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
                self.set_status(s.tui_refreshing_paths, false);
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
                self.change_scroll =
                    (self.change_scroll + 10).min(self.changes.len().saturating_sub(1));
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
                self.set_status(strings(self.lang).tui_refreshing_devices, false);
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
                let lang = self.lang;
                if let Some(name) = selected_name
                    && let Ok((_, p)) = self.config.get_profile_mut(Some(&name))
                {
                    p.playlists.format = match p.playlists.format {
                        PlaylistFormat::M3u8 => PlaylistFormat::M3u,
                        PlaylistFormat::M3u => PlaylistFormat::M3u8,
                    };
                    let ext = p.playlists.format.extension();
                    self.set_status(i18n::tui_format_changed(lang, ext), false);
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
                    cloned.description = i18n::tui_copy_of(self.lang, &base_name);
                    self.config.profiles.insert(candidate.clone(), cloned);
                    if let Some(pos) = self.config.profiles.keys().position(|k| k == &candidate) {
                        self.profile_list_state.select(Some(pos));
                    }
                    self.set_status(i18n::tui_profile_created(self.lang, &candidate), false);
                }
            }
            KeyCode::Char('w') => {
                if let Err(e) = self.config.save(&self.config_path) {
                    self.set_status(
                        i18n::tui_cfg_save_err(
                            self.lang,
                            &self.config_path.display().to_string(),
                            &e.to_string(),
                        ),
                        true,
                    );
                } else {
                    self.config_exists = true;
                    self.set_status(
                        i18n::tui_cfg_saved(self.lang, &self.config_path.display().to_string()),
                        false,
                    );
                }
            }
            _ => {}
        }
    }

    /// Renderiza toda la interfaz en el `Frame` de `ratatui`.
    pub fn draw(&mut self, frame: &mut Frame) {
        let pal = self.palette;
        let area = frame.area();
        frame.render_widget(
            Block::default().style(Style::default().bg(pal.bg).fg(pal.text)),
            area,
        );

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
        let pal = self.palette;
        let s = strings(self.lang);
        let block = Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(pal.bar_border))
            .style(Style::default().bg(pal.surface));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(16),
                Constraint::Min(30),
                Constraint::Length(42),
            ])
            .split(inner);

        let brand = Paragraph::new(Line::from(vec![
            Span::styled(
                " ◈ ",
                Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "MIXTAPE",
                Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" TUI", Style::default().fg(pal.muted)),
        ]));
        frame.render_widget(brand, cols[0]);

        let titles: Vec<Line> = Tab::ALL
            .iter()
            .map(|t| Line::from(t.title(self.lang)))
            .collect();
        let tabs = Tabs::new(titles)
            .select(self.tab.index())
            .style(Style::default().fg(pal.muted))
            .highlight_style(Style::default().fg(pal.accent).add_modifier(Modifier::BOLD))
            .divider(Span::styled(" │ ", Style::default().fg(pal.border)));
        frame.render_widget(tabs, cols[1]);

        let lang_code = self.lang.code().to_uppercase();
        let right_text = if let Some(job) = self.busy {
            Line::from(vec![
                Span::styled("● ", Style::default().fg(pal.accent)),
                Span::styled(job.label(self.lang), Style::default().fg(pal.accent)),
                Span::raw(" "),
            ])
        } else {
            Line::from(vec![
                Span::styled(format!("[{lang_code}] "), Style::default().fg(pal.sky)),
                Span::styled(s.hdr_theme, Style::default().fg(pal.muted)),
                Span::styled(
                    self.config.ui.theme.label_for(self.lang),
                    Style::default().fg(pal.accent),
                ),
                Span::styled(s.hdr_profile, Style::default().fg(pal.muted)),
                Span::styled(
                    &self.active_profile_name,
                    Style::default().fg(pal.sky).add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
            ])
        };
        let right = Paragraph::new(right_text).alignment(Alignment::Right);
        frame.render_widget(right, cols[2]);
    }

    fn draw_sync_tab(&self, frame: &mut Frame, area: Rect) {
        let pal = self.palette;
        let lang = self.lang;
        let s = strings(lang);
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
            Some(src) => vec![
                Line::from(vec![
                    Span::styled(
                        s.src_connected,
                        Style::default().fg(pal.mint).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("[{}]", src.method.label_for(lang)),
                        Style::default().fg(pal.sky),
                    ),
                ]),
                Line::from(Span::styled(&src.display, Style::default().fg(pal.text))),
                Line::from(Span::styled(
                    src.path.display().to_string(),
                    Style::default().fg(pal.muted),
                )),
            ],
            None => vec![
                Line::from(Span::styled(
                    s.src_unavailable,
                    Style::default().fg(pal.coral).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    self.source_error.as_deref().unwrap_or(s.src_checking),
                    Style::default().fg(pal.muted),
                )),
            ],
        };
        frame.render_widget(
            Paragraph::new(src_lines)
                .block(card_block(s.card_source, &pal))
                .wrap(Wrap { trim: true }),
            cards[0],
        );

        let dst_lines = match &self.resolved_dest {
            Some(d) => {
                let space_line = if let Some(sp) = d.space {
                    Line::from(vec![
                        Span::styled(s.dst_free_prefix, Style::default().fg(pal.muted)),
                        Span::styled(
                            format_bytes(sp.available_bytes),
                            Style::default().fg(pal.mint).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            i18n::tui_space_used_suffix(
                                lang,
                                &format_bytes(sp.total_bytes),
                                sp.used_percent,
                            ),
                            Style::default().fg(pal.muted),
                        ),
                    ])
                } else {
                    Line::from(Span::styled(
                        s.dst_unknown_space,
                        Style::default().fg(pal.muted),
                    ))
                };
                vec![
                    Line::from(vec![
                        Span::styled(
                            s.dst_ready,
                            Style::default().fg(pal.mint).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(format!("[{}]", d.matched_by), Style::default().fg(pal.sky)),
                    ]),
                    Line::from(Span::styled(
                        d.path.display().to_string(),
                        Style::default().fg(pal.text),
                    )),
                    space_line,
                ]
            }
            None => vec![
                Line::from(Span::styled(
                    s.dst_unavailable,
                    Style::default().fg(pal.coral).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    self.dest_error.as_deref().unwrap_or(s.dst_hint_connect),
                    Style::default().fg(pal.muted),
                )),
            ],
        };
        frame.render_widget(
            Paragraph::new(dst_lines)
                .block(card_block(s.card_dest, &pal))
                .wrap(Wrap { trim: true }),
            cards[1],
        );

        // 2. Barra de opciones rápidas + espacio
        let ctrl_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
            .split(rows[1]);

        let pills = Line::from(vec![
            pill("[d] Dry-Run", self.dry_run, pal.accent, &pal),
            Span::raw("  "),
            pill("[m] Playlists", self.make_playlists, pal.mint, &pal),
            Span::raw("  "),
            pill("[x] --delete", self.delete_mode, pal.coral, &pal),
            Span::raw("   "),
            Span::styled(
                "[s/Enter]",
                Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(s.action_sync, Style::default().fg(pal.text)),
            Span::styled(
                "[v]",
                Style::default().fg(pal.sky).add_modifier(Modifier::BOLD),
            ),
            Span::styled(s.action_preview, Style::default().fg(pal.text)),
            Span::styled(
                "[g]",
                Style::default().fg(pal.mint).add_modifier(Modifier::BOLD),
            ),
            Span::styled(s.action_playlists, Style::default().fg(pal.text)),
        ]);
        frame.render_widget(
            Paragraph::new(pills).block(card_block(s.card_modes, &pal)),
            ctrl_cols[0],
        );

        let (used_pct, sd_label) = match self.resolved_dest.as_ref().and_then(|d| d.space) {
            Some(sp) => {
                let pct = sp.used_percent.clamp(0.0, 100.0) as u16;
                (
                    pct,
                    i18n::tui_space_gauge_label(
                        lang,
                        &format_bytes(sp.available_bytes),
                        &format_bytes(sp.total_bytes),
                    ),
                )
            }
            None => (0, s.dst_unmounted_gauge.to_string()),
        };
        let sd_color = if used_pct >= 92 {
            pal.coral
        } else if used_pct >= 80 {
            pal.accent
        } else {
            pal.mint
        };
        frame.render_widget(
            Gauge::default()
                .block(card_block(s.card_capacity, &pal))
                .gauge_style(Style::default().fg(sd_color).bg(pal.gauge_bg))
                .percent(used_pct)
                .label(sd_label),
            ctrl_cols[1],
        );

        // 3. Progreso de rsync
        let prog_block = card_block(s.card_progress, &pal);
        let prog_inner = prog_block.inner(rows[2]);
        frame.render_widget(prog_block, rows[2]);

        let prog_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(2)])
            .split(prog_inner);

        let info_line = if let Some(rep) = &self.last_report {
            let mut spans = vec![
                Span::styled(
                    if rep.dry_run {
                        s.tag_dry_run
                    } else {
                        s.tag_done
                    },
                    Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    i18n::tui_report_counts(
                        lang,
                        rep.added_count,
                        &format_bytes(rep.added_bytes),
                        rep.updated_count,
                        &format_bytes(rep.updated_bytes),
                        rep.deleted_count,
                        &format_duration(rep.duration_secs),
                    ),
                    Style::default().fg(pal.text),
                ),
            ];
            if rep.dry_run
                && let Some(sp) = self.resolved_dest.as_ref().and_then(|d| d.space)
            {
                let space_span = match check_space(&sp, rep.pending_transfer_bytes()) {
                    SpaceStatus::Ok => Span::styled(s.space_ok_tag, Style::default().fg(pal.mint)),
                    SpaceStatus::LowSpace { margin_bytes } => Span::styled(
                        i18n::tui_low_space_tag(lang, &format_bytes(margin_bytes)),
                        Style::default().fg(pal.accent),
                    ),
                    SpaceStatus::Insufficient { deficit_bytes } => Span::styled(
                        i18n::tui_short_space_tag(lang, &format_bytes(deficit_bytes)),
                        Style::default().fg(pal.coral).add_modifier(Modifier::BOLD),
                    ),
                };
                spans.push(space_span);
            }
            Line::from(spans)
        } else {
            let file_hint = self.progress.current_file.as_deref().unwrap_or("-");
            Line::from(vec![
                Span::styled(s.file_label, Style::default().fg(pal.muted)),
                Span::styled(file_hint, Style::default().fg(pal.text)),
            ])
        };
        frame.render_widget(Paragraph::new(info_line), prog_rows[0]);

        let expected_bytes = if self.busy == Some(BusyJob::Sync) {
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

        let gauge_label = if let Some(job) = self.busy {
            if matches!(job, BusyJob::Sync | BusyJob::Preview) {
                if has_progress {
                    let chk = self
                        .progress
                        .checked_files()
                        .map(|(c, t)| format!(" • {c}/{t}"))
                        .unwrap_or_default();
                    format!(
                        "{:.0}% • {} • {} • ETA {}{}",
                        eff_pct,
                        format_bytes(self.progress.bytes_transferred),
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
                        chk
                    )
                } else {
                    s.scanning_files.to_string()
                }
            } else {
                job.label(lang).to_string()
            }
        } else if self.last_report.is_some() {
            "100%".to_string()
        } else {
            s.idle.to_string()
        };
        let pct_val = if self.last_report.is_some() && self.busy.is_none() {
            100
        } else {
            eff_pct.round().clamp(0.0, 100.0) as u16
        };
        frame.render_widget(
            Gauge::default()
                .gauge_style(Style::default().fg(pal.accent).bg(pal.gauge_bg))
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
                s.no_changes_yet,
                Style::default().fg(pal.muted),
            )))]
        } else {
            self.changes
                .iter()
                .skip(offset)
                .take(visible_height.max(1))
                .map(|ch| {
                    let (badge, color) = match ch.kind {
                        ChangeKind::Added => (s.badge_new, pal.mint),
                        ChangeKind::Updated => (s.badge_update, pal.sky),
                        ChangeKind::Deleted => (s.badge_delete, pal.coral),
                        ChangeKind::MetadataOnly => (". META  ", pal.muted),
                        ChangeKind::Directory => ("  DIR   ", pal.muted),
                    };
                    ListItem::new(Line::from(vec![
                        Span::styled(
                            badge,
                            Style::default().fg(color).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            format!(" {:>9}  ", format_bytes(ch.size_bytes)),
                            Style::default().fg(pal.muted),
                        ),
                        Span::styled(&ch.rel_path, Style::default().fg(pal.text)),
                    ]))
                })
                .collect()
        };

        let title = i18n::tui_changes_title(lang, total);
        frame.render_widget(List::new(items).block(card_block(&title, &pal)), rows[3]);
    }

    fn draw_devices_tab(&mut self, frame: &mut Frame, area: Rect) {
        let pal = self.palette;
        let lang = self.lang;
        let s = strings(lang);
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(8), Constraint::Length(5)])
            .margin(1)
            .split(area);

        let filtered: Vec<StorageDevice> = self.filtered_devices().into_iter().cloned().collect();
        let header = Row::new([
            s.tbl_dev,
            s.tbl_label,
            s.tbl_uuid,
            s.tbl_transp,
            s.tbl_size,
            s.tbl_free,
            s.tbl_mount,
        ])
        .style(Style::default().fg(pal.accent).add_modifier(Modifier::BOLD))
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
                    .unwrap_or_else(|| s.cli_not_mounted.to_string());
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

        let title = i18n::tui_devices_title(
            lang,
            filtered.len(),
            if self.show_all_devices {
                s.dev_only_removable
            } else {
                s.dev_show_all
            },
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
        .block(card_block(&title, &pal))
        .row_highlight_style(Style::default().bg(pal.highlight_bg).fg(pal.accent));

        frame.render_stateful_widget(table, rows[0], &mut self.device_table_state);

        let smb_info = match self.current_profile().map(|p| &p.source) {
            Some(SourceConfig::Smb { server, share, .. }) => {
                if let Some(res) = &self.resolved_source {
                    vec![
                        Line::from(vec![
                            Span::styled(
                                s.smb_mounted,
                                Style::default().fg(pal.mint).add_modifier(Modifier::BOLD),
                            ),
                            Span::styled(
                                format!("//{server}/{share} → {}", res.path.display()),
                                Style::default().fg(pal.text),
                            ),
                        ]),
                        Line::from(Span::styled(
                            s.smb_mounted_hint,
                            Style::default().fg(pal.muted),
                        )),
                    ]
                } else {
                    vec![
                        Line::from(vec![
                            Span::styled(
                                s.smb_disconnected,
                                Style::default().fg(pal.coral).add_modifier(Modifier::BOLD),
                            ),
                            Span::styled(
                                format!("//{server}/{share}"),
                                Style::default().fg(pal.text),
                            ),
                        ]),
                        Line::from(Span::styled(
                            s.smb_disconnected_hint,
                            Style::default().fg(pal.muted),
                        )),
                    ]
                }
            }
            Some(SourceConfig::Local { path }) => vec![Line::from(i18n::tui_local_source_line(
                lang,
                &path.display().to_string(),
            ))],
            None => vec![Line::from(s.no_active_profile)],
        };

        frame.render_widget(
            Paragraph::new(smb_info).block(card_block(s.card_smb_source, &pal)),
            rows[1],
        );
    }

    fn draw_stats_tab(&mut self, frame: &mut Frame, area: Rect) {
        let pal = self.palette;
        let lang = self.lang;
        let s = strings(lang);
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
            StatsTarget::Destination => s.target_dest,
            StatsTarget::Source => s.target_src,
        };

        let kpi_text = if let Some(st) = &self.library_stats {
            vec![
                Line::from(vec![
                    Span::styled(s.stat_target, Style::default().fg(pal.muted)),
                    Span::styled(
                        target_label,
                        Style::default().fg(pal.sky).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(s.stat_path, Style::default().fg(pal.muted)),
                    Span::styled(st.root.display().to_string(), Style::default().fg(pal.text)),
                ]),
                Line::from(vec![
                    Span::styled(s.stat_tracks, Style::default().fg(pal.muted)),
                    Span::styled(
                        st.total_tracks.to_string(),
                        Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(s.stat_artists, Style::default().fg(pal.muted)),
                    Span::styled(
                        st.artists_count.to_string(),
                        Style::default().fg(pal.mint).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(s.stat_albums, Style::default().fg(pal.muted)),
                    Span::styled(
                        st.albums_count.to_string(),
                        Style::default().fg(pal.sky).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(s.stat_size, Style::default().fg(pal.muted)),
                    Span::styled(
                        format_bytes(st.total_bytes),
                        Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(s.stat_playlists, Style::default().fg(pal.muted)),
                    Span::styled(st.playlist_count.to_string(), Style::default().fg(pal.text)),
                ]),
            ]
        } else {
            vec![
                Line::from(vec![
                    Span::styled(s.stat_current_target, Style::default().fg(pal.muted)),
                    Span::styled(
                        target_label,
                        Style::default().fg(pal.sky).add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(Span::styled(
                    s.stat_empty_hint,
                    Style::default().fg(pal.muted),
                )),
            ]
        };
        frame.render_widget(
            Paragraph::new(kpi_text).block(card_block(s.card_library_summary, &pal)),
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
                        Span::styled(
                            format!(" {:<6} ", f.extension),
                            Style::default().fg(pal.accent),
                        ),
                        Span::styled(bar, Style::default().fg(pal.sky)),
                        Span::styled(
                            format!(
                                " {:>5.1}%  {:>5} {}  ({})",
                                f.percent_tracks,
                                f.count,
                                s.cli_tracks_word,
                                format_bytes(f.bytes)
                            ),
                            Style::default().fg(pal.text),
                        ),
                    ])
                })
                .collect()
        } else {
            vec![Line::from(Span::styled(
                s.no_data_yet,
                Style::default().fg(pal.muted),
            ))]
        };
        frame.render_widget(
            Paragraph::new(format_lines).block(card_block(s.card_audio_formats, &pal)),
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
        let header = Row::new([s.tbl_artist, s.tbl_albums, s.tbl_tracks, s.tbl_size])
            .style(Style::default().fg(pal.accent).add_modifier(Modifier::BOLD));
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
        .block(card_block(s.card_top_artists, &pal))
        .row_highlight_style(Style::default().bg(pal.highlight_bg).fg(pal.accent));
        frame.render_stateful_widget(table, rows[2], &mut self.artist_table_state);
    }

    fn draw_profiles_tab(&mut self, frame: &mut Frame, area: Rect) {
        let pal = self.palette;
        let lang = self.lang;
        let s = strings(lang);
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(28), Constraint::Min(30)])
            .margin(1)
            .split(area);

        let keys: Vec<String> = self.config.profiles.keys().cloned().collect();
        let items: Vec<ListItem> = keys
            .iter()
            .map(|k| {
                let marker = if k == &self.active_profile_name {
                    "★ "
                } else {
                    "  "
                };
                ListItem::new(Line::from(vec![
                    Span::styled(marker, Style::default().fg(pal.accent)),
                    Span::styled(k, Style::default().fg(pal.text)),
                ]))
            })
            .collect();

        let list = List::new(items)
            .block(card_block(s.card_profiles, &pal))
            .highlight_style(
                Style::default()
                    .bg(pal.highlight_bg)
                    .fg(pal.accent)
                    .add_modifier(Modifier::BOLD),
            );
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
                } => i18n::tui_device_spec(
                    lang,
                    uuid.as_deref().unwrap_or("-"),
                    label.as_deref().unwrap_or("-"),
                    &fallback_path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "-".to_string()),
                ),
                DestinationConfig::Path { path } => {
                    i18n::tui_path_spec(lang, &path.display().to_string())
                }
            };

            vec![
                Line::from(vec![
                    Span::styled(s.prof_label, Style::default().fg(pal.muted)),
                    Span::styled(
                        &selected_key,
                        Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" — {}", prof.description),
                        Style::default().fg(pal.text),
                    ),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled(s.prof_source, Style::default().fg(pal.sky)),
                    Span::styled(src_line, Style::default().fg(pal.text)),
                ]),
                Line::from(vec![
                    Span::styled(s.prof_dest, Style::default().fg(pal.sky)),
                    Span::styled(dst_line, Style::default().fg(pal.text)),
                ]),
                Line::from(vec![
                    Span::styled("Rsync:   ", Style::default().fg(pal.sky)),
                    Span::styled(
                        format!(
                            "modify-window={}, update_only={}, delete={}",
                            prof.sync.modify_window, prof.sync.update_only, prof.sync.delete
                        ),
                        Style::default().fg(pal.text),
                    ),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    s.prof_playlist_opts_title,
                    Style::default().fg(pal.accent),
                )),
                Line::from(i18n::tui_playlist_fmt_line(
                    lang,
                    prof.playlists.format.extension(),
                    yes_no(lang, prof.playlists.extended_header),
                )),
                Line::from(i18n::tui_playlist_toggles_line(
                    lang,
                    yes_no(lang, prof.playlists.generate_artist),
                    yes_no(lang, prof.playlists.generate_album),
                    yes_no(lang, prof.playlists.generate_all),
                )),
                Line::from(i18n::tui_playlist_dir_line(
                    lang,
                    &prof.playlists.directory,
                    &prof.playlists.relative_prefix,
                )),
                Line::from(""),
                Line::from(Span::styled(
                    s.prof_keys_hint,
                    Style::default().fg(pal.mint),
                )),
                Line::from(Span::styled(
                    i18n::tui_file_line(lang, &self.config_path.display().to_string()),
                    Style::default().fg(pal.muted),
                )),
            ]
        } else {
            vec![Line::from(s.no_profiles)]
        };

        frame.render_widget(
            Paragraph::new(detail_lines)
                .block(card_block(s.card_profile_inspector, &pal))
                .wrap(Wrap { trim: false }),
            cols[1],
        );
    }

    fn draw_footer(&self, frame: &mut Frame, area: Rect) {
        let pal = self.palette;
        let s = strings(self.lang);
        let block = Block::default()
            .borders(Borders::TOP)
            .border_style(Style::default().fg(pal.bar_border))
            .style(Style::default().bg(pal.surface));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
            .split(inner);

        let msg_color = if self.status_is_error {
            pal.coral
        } else {
            pal.text
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw(" "),
                Span::styled(&self.status_msg, Style::default().fg(msg_color)),
            ])),
            cols[0],
        );

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("Tab ", Style::default().fg(pal.accent)),
                Span::styled(s.footer_view, Style::default().fg(pal.muted)),
                Span::styled("T ", Style::default().fg(pal.accent)),
                Span::styled(s.footer_theme, Style::default().fg(pal.muted)),
                Span::styled("A ", Style::default().fg(pal.accent)),
                Span::styled(s.footer_accent, Style::default().fg(pal.muted)),
                Span::styled("L ", Style::default().fg(pal.accent)),
                Span::styled(s.footer_lang, Style::default().fg(pal.muted)),
                Span::styled("p ", Style::default().fg(pal.accent)),
                Span::styled(s.footer_profile, Style::default().fg(pal.muted)),
                Span::styled("? ", Style::default().fg(pal.accent)),
                Span::styled(s.footer_help, Style::default().fg(pal.muted)),
                Span::styled("q ", Style::default().fg(pal.accent)),
                Span::styled(s.footer_quit, Style::default().fg(pal.muted)),
            ]))
            .alignment(Alignment::Right),
            cols[1],
        );
    }

    fn draw_help_overlay(&self, frame: &mut Frame, area: Rect) {
        let pal = self.palette;
        let s = strings(self.lang);
        let popup = centered_rect(72, 78, area);
        frame.render_widget(Clear, popup);
        let lines = vec![
            Line::from(Span::styled(
                s.help_heading,
                Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(s.help_general),
            Line::from(s.help_tabs),
            Line::from(s.help_profile_key),
            Line::from(s.help_theme_accent),
            Line::from(s.help_lang_key),
            Line::from(s.help_cancel),
            Line::from(s.help_toggle),
            Line::from(s.help_quit),
            Line::from(""),
            Line::from(s.help_sync_section),
            Line::from(s.help_sync_toggles),
            Line::from(s.help_sync_run),
            Line::from(s.help_sync_preview),
            Line::from(s.help_sync_playlists),
            Line::from(s.help_sync_refresh),
            Line::from(""),
            Line::from(s.help_dev_stats_section),
            Line::from(s.help_dev_keys),
            Line::from(s.help_stats_keys),
        ];
        frame.render_widget(
            Paragraph::new(lines)
                .block(
                    Block::default()
                        .title(s.help_title)
                        .borders(Borders::ALL)
                        .border_type(BorderType::Rounded)
                        .border_style(Style::default().fg(pal.accent))
                        .style(Style::default().bg(pal.surface).fg(pal.text)),
                )
                .wrap(Wrap { trim: false }),
            popup,
        );
    }
}

fn card_block<'a>(title: &'a str, pal: &TuiPalette) -> Block<'a> {
    Block::default()
        .title(format!(" {title} "))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border))
        .style(Style::default().bg(pal.surface).fg(pal.text))
}

fn contrast_fg(color: Color) -> Color {
    match color {
        Color::Rgb(r, g, b) => {
            let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
            if luma >= 155.0 {
                Color::Rgb(16, 17, 20)
            } else {
                Color::Rgb(250, 251, 253)
            }
        }
        _ => Color::Rgb(16, 17, 20),
    }
}

fn pill(label: &str, active: bool, active_color: Color, pal: &TuiPalette) -> Span<'static> {
    if active {
        Span::styled(
            format!(" {label}: ON "),
            Style::default()
                .bg(active_color)
                .fg(contrast_fg(active_color))
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            format!(" {label}: off "),
            Style::default().bg(pal.pill_off_bg).fg(pal.muted),
        )
    }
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
    lang_override: Option<LanguageMode>,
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

    let mut app = App::new(
        config,
        config_path,
        config_exists,
        profile_override,
        lang_override,
    );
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
        for (mode, lang_mode) in [
            (ThemeMode::Dark, LanguageMode::Es),
            (ThemeMode::Light, LanguageMode::En),
        ] {
            let mut cfg = MixtapeConfig::default();
            cfg.ui.theme = mode;
            cfg.ui.language = lang_mode;
            let mut app = App::new(cfg, PathBuf::from("/tmp/config.toml"), false, None, None);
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
}
