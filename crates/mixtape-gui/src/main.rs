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
use eframe::egui::{
    self, Color32, CornerRadius, Key, Modifiers, Pos2, Rect, RichText, Role, Sense, Stroke, Vec2,
    WidgetInfo,
};
use mixtape_core::MixtapeError;
use mixtape_core::config::{
    DestinationConfig, MixtapeConfig, PlaylistFormat, PlaylistOptions, Profile, SourceConfig,
    SyncOptions,
};
use mixtape_core::discovery::{
    ResolvedDestination, ResolvedSource, SpaceStatus, StorageDevice, check_space, discover_devices,
    mount_block_device, mount_smb_gio, resolve_destination, resolve_source,
};
use mixtape_core::format::{format_bytes, format_duration};
use mixtape_core::i18n::{Language, LanguageMode, detect_system_language, resolve_language};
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

const WINDOW_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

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

    fn shows_profile_bar(self) -> bool {
        matches!(self, View::Sync | View::Devices | View::Library)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChangeFilter {
    All,
    Added,
    Updated,
    Deleted,
}

impl ChangeFilter {
    fn matches(self, kind: ChangeKind) -> bool {
        match self {
            ChangeFilter::All => true,
            ChangeFilter::Added => kind == ChangeKind::Added,
            ChangeFilter::Updated => kind == ChangeKind::Updated,
            ChangeFilter::Deleted => kind == ChangeKind::Deleted,
        }
    }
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

    fn is_cancellable(self) -> bool {
        matches!(
            self,
            ActiveJob::Sync | ActiveJob::Preview | ActiveJob::ScanLibrary
        )
    }
}

#[derive(Debug, Clone)]
enum PendingConfirm {
    Sync {
        delete_mode: bool,
        deficit_bytes: Option<u64>,
    },
    DeleteProfile(String),
    DiscardProfileEdits {
        next_key: String,
        also_activate: bool,
    },
    ResetBrokenConfig,
}

enum GuiEvent {
    EnvironmentRefreshed {
        source: Result<ResolvedSource, String>,
        destination: Box<Result<ResolvedDestination, (String, Option<String>)>>,
        devices: Result<Vec<StorageDevice>, String>,
    },
    SyncEvent(SyncEvent),
    SyncPhasePlaylists,
    SyncDone {
        report: Box<Result<SyncReport, String>>,
        playlists: Option<Result<PlaylistReport, String>>,
    },
    PlaylistsDone(Result<PlaylistReport, String>),
    StatsDone(Result<LibraryStats, String>),
    MountDone(Result<String, String>),
    SystemThemeDetected(ResolvedTheme),
}

fn validate_source_fields(
    is_smb: bool,
    server: &str,
    share: &str,
    local_path: &str,
    lang: Language,
) -> Option<&'static str> {
    let s = i18n::strings(lang);
    if is_smb {
        if server.trim().is_empty() || share.trim().is_empty() {
            return Some(s.toast_profile_invalid_smb);
        }
    } else if local_path.trim().is_empty() {
        return Some(s.toast_profile_invalid_local);
    }
    None
}

fn labeled_text_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    width: f32,
    hint: Option<&str>,
) {
    let lbl = ui.label(label);
    let mut edit = egui::TextEdit::singleline(value).desired_width(width);
    if let Some(hint_text) = hint {
        edit = edit.hint_text(hint_text);
    }
    ui.add(edit).labelled_by(lbl.id);
    ui.end_row();
}

/// Estado editable rápido para cambiar el origen (SMB o ruta local) del perfil activo.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SourceEditorDraft {
    is_smb: bool,
    server: String,
    share: String,
    subpath: String,
    auto_mount: bool,
    local_path: String,
}

impl SourceEditorDraft {
    fn from_source(src: &SourceConfig) -> Self {
        match src {
            SourceConfig::Smb {
                server,
                share,
                subpath,
                auto_mount,
            } => Self {
                is_smb: true,
                server: server.clone(),
                share: share.clone(),
                subpath: subpath.clone(),
                auto_mount: *auto_mount,
                local_path: String::new(),
            },
            SourceConfig::Local { path } => Self {
                is_smb: false,
                server: String::new(),
                share: String::new(),
                subpath: String::new(),
                auto_mount: true,
                local_path: path.display().to_string(),
            },
        }
    }

    fn validate(&self, lang: Language) -> Option<&'static str> {
        validate_source_fields(
            self.is_smb,
            &self.server,
            &self.share,
            &self.local_path,
            lang,
        )
    }

    fn to_source(&self) -> SourceConfig {
        if self.is_smb {
            SourceConfig::Smb {
                server: self.server.trim().to_string(),
                share: self.share.trim().to_string(),
                subpath: self.subpath.trim().to_string(),
                auto_mount: self.auto_mount,
            }
        } else {
            SourceConfig::Local {
                path: PathBuf::from(self.local_path.trim()),
            }
        }
    }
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
    sync_extra_args: Vec<String>,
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

        let (
            dest_is_device,
            dest_uuid,
            dest_label,
            dest_subpath,
            dest_fallback_path,
            dest_direct_path,
        ) = match &p.destination {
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
            sync_extra_args: p.sync.extra_args.clone(),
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

    fn validate(&self, lang: Language) -> Option<&'static str> {
        if let Some(err) = validate_source_fields(
            self.source_is_smb,
            &self.smb_server,
            &self.smb_share,
            &self.local_source_path,
            lang,
        ) {
            return Some(err);
        }
        let s = i18n::strings(lang);

        if self.dest_is_device {
            if self.dest_uuid.trim().is_empty()
                && self.dest_label.trim().is_empty()
                && self.dest_fallback_path.trim().is_empty()
            {
                return Some(s.toast_profile_invalid_dest);
            }
        } else if self.dest_direct_path.trim().is_empty() {
            return Some(s.toast_profile_invalid_dest);
        }
        None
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
                extra_args: self.sync_extra_args.clone(),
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
    ctx: egui::Context,
    view: View,
    cli_lang_override: Option<LanguageMode>,
    config: MixtapeConfig,
    config_path: PathBuf,
    config_load_error: Option<String>,
    config_write_locked: bool,
    active_profile_name: String,

    // Opciones de ejecución en Sync
    make_playlists: bool,
    delete_mode: bool,

    // Estado del entorno
    env_refreshing: bool,
    resolved_source: Option<ResolvedSource>,
    source_error: Option<String>,
    resolved_dest: Option<ResolvedDestination>,
    dest_error: Option<String>,
    unmounted_dest_dev_path: Option<String>,
    devices: Vec<StorageDevice>,
    devices_error: Option<String>,
    show_all_devices: bool,

    // Ejecución y resultados
    active_job: Option<ActiveJob>,
    cancel_flag: Arc<AtomicBool>,
    progress: SyncProgress,
    last_progress_frac: f32,
    changes: Vec<FileChange>,
    filtered_indices: Vec<usize>,
    live_added: usize,
    live_updated: usize,
    live_deleted: usize,
    change_filter: ChangeFilter,
    last_report: Option<SyncReport>,
    last_sync_error: Option<String>,
    last_playlist_report: Option<PlaylistReport>,
    last_preview_bytes: Option<(String, bool, u64)>,

    // Biblioteca
    library_stats: Option<LibraryStats>,

    // Editor de perfiles y origen rápido
    source_editor: Option<SourceEditorDraft>,
    editing_profile_key: String,
    draft: ProfileDraft,
    new_profile_name: String,

    // Modales de confirmación y toasts
    pending_confirm: Option<PendingConfirm>,
    toast: Option<(String, bool, Instant)>,

    // Apariencia e idioma
    last_ctx_system_theme: Option<egui::Theme>,
    system_theme: ResolvedTheme,
    system_language: Language,
    lang: Language,
    palette: Palette,
    accent_rgb: [u8; 3],
    palette_dirty: bool,
    accent_save_pending: bool,
    system_theme_inflight: bool,

    tx: Sender<GuiEvent>,
    rx: Receiver<GuiEvent>,
}

impl MixtapeApp {
    fn new(cc: &eframe::CreationContext<'_>, cli: Cli) -> Self {
        install_fonts(&cc.egui_ctx);

        let system_language = detect_system_language();
        let cli_lang_override = cli.lang.map(Into::into);
        let config_path = cli
            .config
            .clone()
            .unwrap_or_else(mixtape_core::config::default_config_path);

        let (mut config, config_load_error, config_write_locked) =
            match MixtapeConfig::load_or_default(cli.config.as_deref()) {
                Ok((cfg, _, _)) => (cfg, None, false),
                Err(e) => {
                    let fallback_lang = resolve_language(
                        cli_lang_override.unwrap_or(LanguageMode::System),
                        Some(system_language),
                    );
                    (
                        MixtapeConfig::default(),
                        Some(e.display_for(fallback_lang)),
                        true,
                    )
                }
            };

        if let Some(lang_arg) = cli_lang_override {
            config.ui.language = lang_arg;
        }
        let lang = resolve_language(config.ui.language, Some(system_language));

        let accent_rgb = config.ui.accent_rgb();
        let last_ctx_system_theme = cc.egui_ctx.system_theme();
        let system_theme = last_ctx_system_theme
            .map(|t| match t {
                egui::Theme::Light => ResolvedTheme::Light,
                egui::Theme::Dark => ResolvedTheme::Dark,
            })
            .unwrap_or(ResolvedTheme::Dark);
        let resolved_theme = resolve_theme_mode(config.ui.theme, Some(system_theme));
        let palette = Palette::for_theme(resolved_theme, accent_rgb);
        apply_palette(&cc.egui_ctx, &palette);

        let mut active_name = cli
            .profile
            .filter(|p| config.profiles.contains_key(p))
            .unwrap_or_else(|| config.active_profile.clone());

        if !config.profiles.contains_key(&active_name) {
            if let Some(first_key) = config.profiles.keys().next().cloned() {
                active_name = first_key;
            } else {
                let def = MixtapeConfig::default();
                config.profiles = def.profiles;
                active_name = def.active_profile;
            }
            config.active_profile = active_name.clone();
        }

        let (k, p) = config
            .get_profile(Some(&active_name))
            .expect("active profile exists");
        let (make_playlists, delete_mode, draft) = (
            p.playlists.enabled,
            p.sync.delete,
            ProfileDraft::from_profile(k, p),
        );

        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            view: View::Sync,
            cli_lang_override,
            config,
            config_path,
            config_load_error,
            config_write_locked,
            active_profile_name: active_name.clone(),
            make_playlists,
            delete_mode,
            env_refreshing: false,
            resolved_source: None,
            source_error: None,
            resolved_dest: None,
            dest_error: None,
            unmounted_dest_dev_path: None,
            devices: Vec::new(),
            devices_error: None,
            show_all_devices: false,
            active_job: None,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            progress: SyncProgress::default(),
            last_progress_frac: 0.0,
            changes: Vec::new(),
            filtered_indices: Vec::new(),
            live_added: 0,
            live_updated: 0,
            live_deleted: 0,
            change_filter: ChangeFilter::All,
            last_report: None,
            last_sync_error: None,
            last_playlist_report: None,
            last_preview_bytes: None,
            library_stats: None,
            source_editor: None,
            editing_profile_key: active_name,
            draft,
            new_profile_name: String::new(),
            pending_confirm: None,
            toast: None,
            last_ctx_system_theme,
            system_theme,
            system_language,
            lang,
            palette,
            accent_rgb,
            palette_dirty: false,
            accent_save_pending: false,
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

    fn is_draft_dirty(&self) -> bool {
        self.config
            .profiles
            .get(&self.editing_profile_key)
            .is_some_and(|saved| self.draft.to_profile() != *saved)
    }

    fn save_config_if_unlocked(&mut self) -> Result<(), String> {
        if self.config_write_locked {
            return Err(i18n::strings(self.lang).toast_config_locked.to_string());
        }
        self.config
            .save(&self.config_path)
            .map_err(|e| e.display_for(self.lang))
    }

    fn reload_config_from_disk(&mut self) {
        match MixtapeConfig::load_or_default(Some(&self.config_path)) {
            Ok((mut cfg, _, _)) => {
                if let Some(lang_arg) = self.cli_lang_override {
                    cfg.ui.language = lang_arg;
                }
                self.config = cfg;
                self.config_load_error = None;
                self.config_write_locked = false;
                self.recompute_language();
                self.accent_rgb = self.config.ui.accent_rgb();
                self.rebuild_palette();

                let active = if self.config.profiles.contains_key(&self.active_profile_name) {
                    self.active_profile_name.clone()
                } else {
                    self.config.active_profile.clone()
                };
                self.sync_state_to_profile(&active);
                self.set_toast(i18n::strings(self.lang).toast_config_reloaded, false);
                self.refresh_environment();
            }
            Err(e) => {
                let msg = e.display_for(self.lang);
                self.config_load_error = Some(msg.clone());
                self.config_write_locked = true;
                self.set_toast(msg, true);
            }
        }
    }

    fn reset_config_to_default(&mut self) {
        let mut cfg = MixtapeConfig::default();
        if let Some(lang_arg) = self.cli_lang_override {
            cfg.ui.language = lang_arg;
        }
        match cfg.save(&self.config_path) {
            Ok(()) => {
                self.config = cfg;
                self.config_load_error = None;
                self.config_write_locked = false;
                self.recompute_language();
                self.accent_rgb = self.config.ui.accent_rgb();
                self.rebuild_palette();
                let active = self.config.active_profile.clone();
                self.sync_state_to_profile(&active);
                self.set_toast(i18n::strings(self.lang).toast_config_reset, false);
                self.refresh_environment();
            }
            Err(e) => {
                self.set_toast(e.display_for(self.lang), true);
            }
        }
    }

    fn sync_state_to_profile(&mut self, name: &str) {
        if let Ok((key, prof)) = self.config.get_profile(Some(name)) {
            let key_owned = key.to_string();
            self.active_profile_name = key_owned.clone();
            self.make_playlists = prof.playlists.enabled;
            self.delete_mode = prof.sync.delete;
            self.editing_profile_key = key_owned;
            self.draft = ProfileDraft::from_profile(key, prof);
            self.clear_profile_runtime_state();
        }
    }

    fn clear_profile_runtime_state(&mut self) {
        self.resolved_source = None;
        self.source_error = None;
        self.source_editor = None;
        self.resolved_dest = None;
        self.dest_error = None;
        self.unmounted_dest_dev_path = None;
        self.last_report = None;
        self.last_sync_error = None;
        self.last_progress_frac = 0.0;
        self.changes.clear();
        self.filtered_indices.clear();
        self.live_added = 0;
        self.live_updated = 0;
        self.live_deleted = 0;
        self.last_playlist_report = None;
        self.last_preview_bytes = None;
        self.library_stats = None;
    }

    fn toggle_source_editor(&mut self) {
        if self.source_editor.is_some() {
            self.source_editor = None;
        } else if let Some(prof) = self.current_profile() {
            self.source_editor = Some(SourceEditorDraft::from_source(&prof.source));
        }
    }

    fn apply_source_editor(&mut self) {
        if self.config_write_locked {
            self.set_toast(i18n::strings(self.lang).toast_config_locked, true);
            return;
        }
        let Some(ed) = self.source_editor.clone() else {
            return;
        };
        if let Some(err_msg) = ed.validate(self.lang) {
            self.set_toast(err_msg, true);
            return;
        }

        let new_source = ed.to_source();
        let name = self.active_profile_name.clone();
        let Ok((_, prof)) = self.config.get_profile_mut(Some(&name)) else {
            self.set_toast(i18n::strings(self.lang).toast_no_active_profile, true);
            return;
        };
        let old_source = prof.source.clone();
        prof.source = new_source;

        match self.config.save(&self.config_path) {
            Ok(()) => {
                if self.editing_profile_key == name {
                    self.draft.source_is_smb = ed.is_smb;
                    if ed.is_smb {
                        self.draft.smb_server = ed.server.trim().to_string();
                        self.draft.smb_share = ed.share.trim().to_string();
                        self.draft.smb_subpath = ed.subpath.trim().to_string();
                        self.draft.smb_auto_mount = ed.auto_mount;
                    } else {
                        self.draft.local_source_path = ed.local_path.trim().to_string();
                    }
                }
                self.clear_profile_runtime_state();
                self.set_toast(i18n::fmt_toast_source_updated(self.lang, &name), false);
                self.refresh_environment();
            }
            Err(e) => {
                if let Ok((_, prof)) = self.config.get_profile_mut(Some(&name)) {
                    prof.source = old_source;
                }
                let prefix = i18n::strings(self.lang).err_saving_config;
                let detail = e.display_for(self.lang);
                self.set_toast(format!("{prefix}: {detail}"), true);
            }
        }
    }

    fn rebuild_filtered_indices(&mut self) {
        self.filtered_indices = rebuild_filtered_indices_for(&self.changes, self.change_filter);
    }

    fn spawn_system_theme_check(&mut self) {
        if self.system_theme_inflight {
            return;
        }
        self.system_theme_inflight = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let detected = detect_system_theme();
            let _ = tx.send(GuiEvent::SystemThemeDetected(detected));
            ctx.request_repaint();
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
        if self.config_write_locked {
            self.set_toast(i18n::strings(self.lang).toast_config_locked, true);
            return;
        }
        self.config.ui.accent = format_hex_rgb(self.accent_rgb);
        if let Err(e) = self.config.save(&self.config_path) {
            let prefix = i18n::strings(self.lang).err_saving_settings;
            let detail = e.display_for(self.lang);
            self.set_toast(format!("{prefix}: {detail}"), true);
        }
    }

    fn recompute_language(&mut self) {
        self.lang = resolve_language(self.config.ui.language, Some(self.system_language));
    }

    fn refresh_environment(&mut self) {
        let Some(profile) = self.current_profile().cloned() else {
            return;
        };
        self.env_refreshing = true;
        let lang = self.lang;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let devices_res = discover_devices().map_err(|e| e.display_for(lang));
            let devs_slice: &[StorageDevice] = match &devices_res {
                Ok(devs) => devs.as_slice(),
                Err(_) => &[],
            };
            let dest_res = resolve_destination(&profile.destination, devs_slice).map_err(|e| {
                let unmounted_dev = match &e {
                    MixtapeError::DeviceNotMounted { dev_path, .. } => Some(dev_path.clone()),
                    _ => None,
                };
                (e.display_for(lang), unmounted_dev)
            });
            let src_res = resolve_source(&profile.source, false).map_err(|e| e.display_for(lang));
            let _ = tx.send(GuiEvent::EnvironmentRefreshed {
                source: src_res,
                destination: Box::new(dest_res),
                devices: devices_res,
            });
            ctx.request_repaint();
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
            if !self.config_write_locked {
                let _ = self.config.save(&self.config_path);
            }
            if !self.is_draft_dirty() || self.editing_profile_key == name {
                self.editing_profile_key = name.clone();
                self.draft = draft;
            }
            self.clear_profile_runtime_state();
            self.set_toast(i18n::fmt_toast_profile_active(self.lang, &name), false);
            self.refresh_environment();
        }
    }

    fn matching_dry_run_report(&self) -> Option<&SyncReport> {
        let rep = self
            .last_report
            .as_ref()
            .filter(|r| r.dry_run && !r.cancelled)?;
        let matches = self
            .last_preview_bytes
            .as_ref()
            .is_some_and(|(p, del, _)| p == &self.active_profile_name && *del == self.delete_mode);
        matches.then_some(rep)
    }

    fn trigger_sync_or_confirm(&mut self) {
        if self.active_job.is_some() {
            return;
        }
        let preview_deficit = self
            .last_preview_bytes
            .as_ref()
            .filter(|(prof, del, _)| prof == &self.active_profile_name && *del == self.delete_mode)
            .and_then(|(_, _, bytes)| {
                self.resolved_dest
                    .as_ref()
                    .and_then(|d| d.space)
                    .and_then(|sp| match check_space(&sp, *bytes) {
                        SpaceStatus::Insufficient { deficit_bytes } => Some(deficit_bytes),
                        _ => None,
                    })
            });

        if self.delete_mode || preview_deficit.is_some() {
            self.pending_confirm = Some(PendingConfirm::Sync {
                delete_mode: self.delete_mode,
                deficit_bytes: preview_deficit,
            });
        } else {
            self.start_sync(false);
        }
    }

    fn start_sync(&mut self, dry_run: bool) {
        if self.active_job.is_some() {
            return;
        }
        let Some(profile) = self.current_profile().cloned() else {
            self.set_toast(i18n::strings(self.lang).toast_no_active_profile, true);
            return;
        };
        let run_playlists = self.make_playlists && !dry_run;
        let mut sync_opts = profile.sync.clone();
        sync_opts.delete = self.delete_mode;

        self.active_job = Some(if dry_run {
            ActiveJob::Preview
        } else {
            ActiveJob::Sync
        });
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel_flag);
        self.progress = SyncProgress::default();
        self.last_progress_frac = 0.0;
        self.changes.clear();
        self.filtered_indices.clear();
        self.live_added = 0;
        self.live_updated = 0;
        self.live_deleted = 0;
        self.last_report = None;
        self.last_sync_error = None;
        self.last_playlist_report = None;

        let cached_src = self.resolved_source.as_ref().map(|s| s.path.clone());
        let cached_dst = self.resolved_dest.as_ref().map(|d| d.path.clone());
        let lang = self.lang;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        thread::spawn(move || {
            let src_path = match cached_src {
                Some(p) if p.is_dir() => p,
                _ => match resolve_source(&profile.source, true) {
                    Ok(s) => s.path,
                    Err(e) => {
                        let _ = tx.send(GuiEvent::SyncDone {
                            report: Box::new(Err(e.display_for(lang))),
                            playlists: None,
                        });
                        ctx.request_repaint();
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
                                report: Box::new(Err(e.display_for(lang))),
                                playlists: None,
                            });
                            ctx.request_repaint();
                            return;
                        }
                    }
                }
            };

            let req = SyncRequest {
                source: src_path,
                destination: dst_path.clone(),
                options: sync_opts,
                dry_run,
                protected_dirs: vec![profile.playlists.directory.clone()],
            };

            let tx_ev = tx.clone();
            let ctx_ev = ctx.clone();
            let rep_res = run_sync(&req, Arc::clone(&cancel), |ev| {
                let _ = tx_ev.send(GuiEvent::SyncEvent(ev));
                ctx_ev.request_repaint();
            });

            match rep_res {
                Ok(rep) => {
                    let pl_res = if run_playlists && !rep.cancelled {
                        let _ = tx.send(GuiEvent::SyncPhasePlaylists);
                        ctx.request_repaint();
                        Some(
                            generate_playlists(&dst_path, &profile.playlists, false)
                                .map_err(|e| e.display_for(lang)),
                        )
                    } else {
                        None
                    };
                    let _ = tx.send(GuiEvent::SyncDone {
                        report: Box::new(Ok(rep)),
                        playlists: pl_res,
                    });
                }
                Err(e) => {
                    let _ = tx.send(GuiEvent::SyncDone {
                        report: Box::new(Err(e.display_for(lang))),
                        playlists: None,
                    });
                }
            }
            ctx.request_repaint();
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
        self.last_report = None;
        self.last_sync_error = None;
        self.last_progress_frac = 0.0;
        let lang = self.lang;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let res = generate_playlists(&dst, &profile.playlists, false)
                .map_err(|e| e.display_for(lang));
            let _ = tx.send(GuiEvent::PlaylistsDone(res));
            ctx.request_repaint();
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
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let res = mount_smb_gio(&server, &share)
                .map(|()| i18n::fmt_toast_smb_mounted(lang, &server, &share))
                .map_err(|e| e.display_for(lang));
            let _ = tx.send(GuiEvent::MountDone(res));
            ctx.request_repaint();
        });
    }

    fn start_mount_device(&mut self, dev_path: String) {
        if self.active_job.is_some() {
            return;
        }
        self.active_job = Some(ActiveJob::Mount);
        let lang = self.lang;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let res = mount_block_device(&dev_path).map_err(|e| e.display_for(lang));
            let _ = tx.send(GuiEvent::MountDone(res));
            ctx.request_repaint();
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
        let lang = self.lang;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let res = scan_library(&root, &profile.playlists, Some(&cancel))
                .map_err(|e| e.display_for(lang));
            let _ = tx.send(GuiEvent::StatsDone(res));
            ctx.request_repaint();
        });
    }

    fn assign_device_as_destination(&mut self, dev: &StorageDevice) {
        if self.config_write_locked {
            self.set_toast(i18n::strings(self.lang).toast_config_locked, true);
            return;
        }
        let name = self.active_profile_name.clone();
        let new_dest = DestinationConfig::Device {
            uuid: dev.uuid.clone(),
            label: dev.label.clone(),
            subpath: None,
            fallback_path: dev.mountpoint.clone(),
        };
        if let Ok((_, prof)) = self.config.get_profile_mut(Some(&name)) {
            prof.destination = new_dest.clone();
            match self.config.save(&self.config_path) {
                Ok(()) => {
                    if self.editing_profile_key == name {
                        self.draft.dest_is_device = true;
                        self.draft.dest_uuid = dev.uuid.clone().unwrap_or_default();
                        self.draft.dest_label = dev.label.clone().unwrap_or_default();
                        self.draft.dest_subpath.clear();
                        self.draft.dest_fallback_path = dev
                            .mountpoint
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default();
                    }
                    self.clear_profile_runtime_state();
                    self.set_toast(
                        i18n::fmt_toast_device_assigned(self.lang, &dev.name, &name),
                        false,
                    );
                    self.refresh_environment();
                }
                Err(e) => {
                    let prefix = i18n::strings(self.lang).err_saving_config;
                    let detail = e.display_for(self.lang);
                    self.set_toast(format!("{prefix}: {detail}"), true);
                }
            }
        }
    }

    fn save_edited_profile(&mut self) {
        if self.config_write_locked {
            self.set_toast(i18n::strings(self.lang).toast_config_locked, true);
            return;
        }
        if let Some(err_msg) = self.draft.validate(self.lang) {
            self.set_toast(err_msg, true);
            return;
        }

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
                    i18n::fmt_toast_saved(self.lang, &self.config_path.display().to_string()),
                    false,
                );
                if key == self.active_profile_name {
                    self.clear_profile_runtime_state();
                    self.refresh_environment();
                }
            }
            Err(e) => {
                let prefix = i18n::strings(self.lang).err_saving;
                let detail = e.display_for(self.lang);
                self.set_toast(format!("{prefix}: {detail}"), true);
            }
        }
    }

    fn select_or_confirm_profile_switch(&mut self, next_key: String, also_activate: bool) {
        if !also_activate && next_key == self.editing_profile_key {
            return;
        }
        if self.is_draft_dirty() {
            self.pending_confirm = Some(PendingConfirm::DiscardProfileEdits {
                next_key,
                also_activate,
            });
        } else if also_activate {
            self.activate_profile(next_key);
        } else if let Some(p) = self.config.profiles.get(&next_key) {
            self.editing_profile_key = next_key.clone();
            self.draft = ProfileDraft::from_profile(&next_key, p);
        }
    }

    fn delete_profile_confirmed(&mut self, target: &str) {
        if self.config_write_locked {
            self.set_toast(i18n::strings(self.lang).toast_config_locked, true);
            return;
        }
        if self.config.profiles.len() <= 1 {
            return;
        }
        self.config.profiles.remove(target);
        if let Some((first_k, first_p)) = self.config.profiles.iter().next() {
            let fk = first_k.clone();
            let fp = first_p.clone();
            let was_active = self.active_profile_name == target;
            if was_active {
                self.active_profile_name = fk.clone();
                let _ = self.config.set_active_profile(&fk);
                self.make_playlists = fp.playlists.enabled;
                self.delete_mode = fp.sync.delete;
            }
            self.editing_profile_key = fk.clone();
            self.draft = ProfileDraft::from_profile(&fk, &fp);
            match self.save_config_if_unlocked() {
                Ok(()) => {
                    self.set_toast(i18n::fmt_toast_profile_deleted(self.lang, target), false);
                    if was_active {
                        self.clear_profile_runtime_state();
                        self.refresh_environment();
                    }
                }
                Err(e) => self.set_toast(e, true),
            }
        }
    }

    fn current_expected_bytes(&self) -> Option<u64> {
        if self.active_job == Some(ActiveJob::Sync) {
            self.last_preview_bytes
                .as_ref()
                .filter(|(prof, del, _)| {
                    prof == &self.active_profile_name && *del == self.delete_mode
                })
                .map(|(_, _, b)| *b)
        } else {
            None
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
                    self.env_refreshing = false;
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
                            self.unmounted_dest_dev_path = None;
                        }
                        Err((e, dev_path)) => {
                            self.resolved_dest = None;
                            self.dest_error = Some(e);
                            self.unmounted_dest_dev_path = dev_path;
                        }
                    }
                    match devices {
                        Ok(devs) => {
                            self.devices = devs;
                            self.devices_error = None;
                        }
                        Err(e) => {
                            self.devices_error = Some(e);
                        }
                    }
                }
                GuiEvent::SyncEvent(sev) => match sev {
                    SyncEvent::Progress(p) => {
                        let expected = self.current_expected_bytes();
                        let pct = p.effective_percent(expected);
                        self.last_progress_frac = (pct / 100.0).clamp(0.0, 1.0);
                        self.progress = p;
                    }
                    SyncEvent::FileChanged(ch) => {
                        if matches!(
                            ch.kind,
                            ChangeKind::Added | ChangeKind::Updated | ChangeKind::Deleted
                        ) {
                            match ch.kind {
                                ChangeKind::Added => self.live_added += 1,
                                ChangeKind::Updated => self.live_updated += 1,
                                ChangeKind::Deleted => self.live_deleted += 1,
                                ChangeKind::MetadataOnly | ChangeKind::Directory => {}
                            }
                            self.progress.current_file = Some(ch.rel_path.clone());
                            let idx = self.changes.len();
                            if self.change_filter.matches(ch.kind) {
                                self.filtered_indices.push(idx);
                            }
                            self.changes.push(ch);
                        }
                    }
                    SyncEvent::Started { .. } | SyncEvent::LogLine(_) | SyncEvent::Finished(_) => {}
                },
                GuiEvent::SyncPhasePlaylists => {
                    self.active_job = Some(ActiveJob::Playlists);
                }
                GuiEvent::SyncDone { report, playlists } => {
                    self.active_job = None;
                    match *report {
                        Ok(rep) => {
                            self.last_sync_error = None;
                            if !rep.cancelled {
                                self.last_progress_frac = 1.0;
                            }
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
                                        self.last_sync_error = Some(e.clone());
                                        let prefix =
                                            i18n::strings(self.lang).err_playlist_after_sync;
                                        self.set_toast(format!("{msg} {prefix}: {e}"), true);
                                    }
                                }
                            } else {
                                self.set_toast(msg, false);
                            }
                            self.refresh_environment();
                        }
                        Err(e) => {
                            self.last_sync_error = Some(e.clone());
                            let prefix = i18n::strings(self.lang).err_rsync;
                            self.set_toast(format!("{prefix}: {e}"), true);
                        }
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
                        Err(e) => {
                            self.last_sync_error = Some(e.clone());
                            let prefix = i18n::strings(self.lang).err_generating_playlists;
                            self.set_toast(format!("{prefix}: {e}"), true);
                        }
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
                        Err(e) => {
                            let prefix = i18n::strings(self.lang).err_scanning;
                            self.set_toast(format!("{prefix}: {e}"), true);
                        }
                    }
                }
                GuiEvent::MountDone(res) => {
                    self.active_job = None;
                    match res {
                        Ok(msg) => {
                            self.set_toast(msg, false);
                            self.refresh_environment();
                        }
                        Err(e) => {
                            let prefix = i18n::strings(self.lang).err_mounting;
                            self.set_toast(format!("{prefix}: {e}"), true);
                        }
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

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.pending_confirm.is_some() {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let popup_open = egui::Popup::is_any_open(ctx);
        let can_cancel_job = !typing && self.active_job.is_some_and(ActiveJob::is_cancellable);
        let can_close_source_editor = self.source_editor.is_some();

        let action = ctx.input_mut(|i| {
            if !popup_open && i.consume_key(Modifiers::NONE, Key::Escape) {
                if can_cancel_job {
                    return Some(ShortcutAction::CancelJob);
                }
                if can_close_source_editor {
                    return Some(ShortcutAction::CloseSourceEditor);
                }
            }
            if i.consume_key(Modifiers::NONE, Key::F5) || i.consume_key(Modifiers::CTRL, Key::R) {
                return Some(ShortcutAction::Refresh);
            }
            if i.consume_key(Modifiers::CTRL, Key::S) {
                return Some(ShortcutAction::SaveProfile);
            }
            for (key, view) in [
                (Key::Num1, View::Sync),
                (Key::Num2, View::Devices),
                (Key::Num3, View::Library),
                (Key::Num4, View::Profiles),
                (Key::Num5, View::Settings),
            ] {
                if i.consume_key(Modifiers::CTRL, key) {
                    return Some(ShortcutAction::SwitchView(view));
                }
            }
            None
        });

        match action {
            Some(ShortcutAction::CancelJob) => {
                if self.active_job.is_some_and(ActiveJob::is_cancellable) {
                    self.cancel_flag.store(true, Ordering::Relaxed);
                }
            }
            Some(ShortcutAction::CloseSourceEditor) => {
                self.source_editor = None;
            }
            Some(ShortcutAction::Refresh) => {
                if self.active_job.is_none() {
                    self.refresh_environment();
                    self.set_toast(i18n::strings(self.lang).toast_refreshing, false);
                }
            }
            Some(ShortcutAction::SaveProfile) => {
                if self.view == View::Profiles {
                    self.save_edited_profile();
                }
            }
            Some(ShortcutAction::SwitchView(view)) => {
                self.view = view;
            }
            None => {}
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let s = i18n::strings(self.lang);
        egui::ScrollArea::vertical()
            .id_salt("sidebar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Wordmark limpio + franja sutil de óxido de cinta (sin iconos genéricos).
                ui.label(
                    RichText::new("Mixtape")
                        .size(19.0)
                        .strong()
                        .color(self.palette.text_primary),
                );
                let (rule_rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 2.5), Sense::hover());
                ui.painter().rect_filled(
                    rule_rect,
                    CornerRadius::same(1),
                    self.palette.accent_fill,
                );
                ui.add_space(3.0);
                ui.label(
                    RichText::new(s.subtitle)
                        .size(11.5)
                        .color(self.palette.text_muted),
                );

                ui.add_space(18.0);

                for view in View::ALL {
                    let selected = self.view == view;
                    let fill = if selected {
                        self.palette.bg_control
                    } else {
                        Color32::TRANSPARENT
                    };
                    let text_col = if selected {
                        self.palette.text_primary
                    } else {
                        self.palette.text_secondary
                    };
                    let label_text = view.label(self.lang);
                    let btn = egui::Button::new(
                        RichText::new(label_text)
                            .size(13.5)
                            .strong()
                            .color(text_col),
                    )
                    .fill(fill)
                    .stroke(Stroke::NONE)
                    .corner_radius(RADIUS_CONTROL)
                    .min_size(Vec2::new(ui.available_width(), 34.0));
                    let resp = ui.add(btn);
                    resp.widget_info(|| {
                        WidgetInfo::selected(Role::Tab, true, selected, label_text)
                    });
                    if selected {
                        let r = resp.rect;
                        let bar = Rect::from_min_size(
                            Pos2::new(r.left() + 2.0, r.top() + 7.0),
                            Vec2::new(3.0, (r.height() - 14.0).max(8.0)),
                        );
                        ui.painter().rect_filled(
                            bar,
                            CornerRadius::same(2),
                            self.palette.accent_fill,
                        );
                    }
                    if resp.clicked() {
                        self.view = view;
                    }
                }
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

            if self.view.shows_profile_bar() {
                ui.add_space(16.0);
                let prof_lbl = ui.label(
                    RichText::new(s.profile_label)
                        .size(12.5)
                        .color(self.palette.text_muted),
                );

                let keys: Vec<String> = self.config.profiles.keys().cloned().collect();
                let mut chosen = self.active_profile_name.clone();
                let combo_resp = egui::ComboBox::from_id_salt("topbar_profile_combo")
                    .selected_text(&chosen)
                    .show_ui(ui, |ui| {
                        for k in &keys {
                            ui.selectable_value(&mut chosen, k.clone(), k);
                        }
                    });
                combo_resp.response.labelled_by(prof_lbl.id);
                if chosen != self.active_profile_name {
                    self.activate_profile(chosen);
                }

                if ui
                    .add_enabled(
                        self.active_job.is_none() && !self.env_refreshing,
                        egui::Button::new(s.refresh_btn),
                    )
                    .clicked()
                {
                    self.refresh_environment();
                    self.set_toast(s.toast_refreshing, false);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(job) = self.active_job {
                    if job.is_cancellable() && ui.button(s.cancel_btn).clicked() {
                        self.cancel_flag.store(true, Ordering::Relaxed);
                    }
                    self.palette
                        .status_badge(ui, job.label(self.lang), self.palette.accent_text);
                } else if let Some((msg, is_err, at)) = &self.toast
                    && at.elapsed() < Duration::from_secs(8)
                {
                    let color = if *is_err {
                        self.palette.semantic_err
                    } else {
                        self.palette.semantic_ok
                    };
                    ui.add(egui::Label::new(RichText::new(msg).size(12.0).color(color)).truncate())
                        .on_hover_text(msg);
                }
            });
        });
    }

    fn render_config_error_banner(&mut self, ui: &mut egui::Ui) {
        let Some(err_msg) = self.config_load_error.clone() else {
            return;
        };
        let s = i18n::strings(self.lang);
        let mut action: Option<bool> = None;

        self.palette
            .banner_frame(self.palette.semantic_err)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(s.config_err_title)
                        .strong()
                        .color(self.palette.semantic_err),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("{}: {}", self.config_path.display(), err_msg))
                            .size(12.0)
                            .color(self.palette.text_primary),
                    )
                    .wrap(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(s.config_err_hint)
                            .size(11.5)
                            .color(self.palette.text_secondary),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(s.reset_default_btn).clicked() {
                            action = Some(true);
                        }
                        if ui.button(s.reload_btn).clicked() {
                            action = Some(false);
                        }
                    });
                });
            });
        ui.add_space(12.0);

        match action {
            Some(true) => self.pending_confirm = Some(PendingConfirm::ResetBrokenConfig),
            Some(false) => self.reload_config_from_disk(),
            None => {}
        }
    }

    fn view_sync(&mut self, ui: &mut egui::Ui) {
        self.render_signal_path_panel(ui);
        ui.add_space(12.0);
        self.render_progress_panel(ui);
        ui.add_space(12.0);
        self.render_changes_panel(ui);
    }

    fn render_source_editor_panel(&mut self, ui: &mut egui::Ui, grid_id: &str) {
        let lang = self.lang;
        let s = i18n::strings(lang);
        let mut save_req = false;
        let mut cancel_req = false;

        if let Some(ed) = self.source_editor.as_mut() {
            self.palette.subsection_heading(ui, s.source_editor_heading);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.radio_value(&mut ed.is_smb, true, s.smb_network);
                ui.radio_value(&mut ed.is_smb, false, s.local_path);
            });
            ui.add_space(6.0);

            let field_w = (ui.available_width() - 172.0).max(140.0);
            egui::Grid::new(grid_id)
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    if ed.is_smb {
                        labeled_text_row(
                            ui,
                            s.server_label,
                            &mut ed.server,
                            field_w,
                            Some(s.server_hint),
                        );
                        labeled_text_row(
                            ui,
                            s.share_label,
                            &mut ed.share,
                            field_w,
                            Some(s.share_hint),
                        );
                        labeled_text_row(
                            ui,
                            s.subpath_label,
                            &mut ed.subpath,
                            field_w,
                            Some(s.subpath_hint),
                        );
                        ui.label("");
                        ui.checkbox(&mut ed.auto_mount, s.auto_mount_chk);
                        ui.end_row();
                    } else {
                        labeled_text_row(
                            ui,
                            s.source_path_label,
                            &mut ed.local_path,
                            field_w,
                            Some(s.local_path_hint),
                        );
                    }
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.palette.accent_button(ui, s.apply_source_btn).clicked() {
                        save_req = true;
                    }
                    if ui.button(s.cancel_btn).clicked() {
                        cancel_req = true;
                    }
                });
            });
        }

        if save_req {
            self.apply_source_editor();
        } else if cancel_req {
            self.source_editor = None;
        }
    }

    fn render_signal_path_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);
        let edit_src_lbl = if self.source_editor.is_some() {
            s.close_source_editor_btn
        } else {
            s.change_source_btn
        };

        let mut mount_smb = false;
        let mut mount_dev_path: Option<String> = None;
        let mut go_to: Option<View> = None;
        let mut toggle_source_edit = false;
        let mut run_sync_req = false;
        let mut run_preview_req = false;
        let mut run_playlists_req = false;

        self.palette.surface_frame().show(ui, |ui| {
            let total_w = ui.available_width();
            let col_w = ((total_w - 25.0) * 0.5).max(200.0);

            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.set_min_height(90.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.env_refreshing && self.resolved_source.is_none() {
                                self.palette.status_badge(
                                    ui,
                                    s.checking_badge,
                                    self.palette.semantic_info,
                                );
                            } else if let Some(src) = &self.resolved_source {
                                self.palette.status_badge(
                                    ui,
                                    src.method.label_for(lang),
                                    self.palette.semantic_ok,
                                );
                            } else {
                                self.palette.status_badge(
                                    ui,
                                    s.disconnected,
                                    self.palette.semantic_err,
                                );
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    self.palette.section_heading(ui, s.source_heading);
                                },
                            );
                        });
                    });
                    ui.add_space(6.0);
                    if let Some(src) = &self.resolved_source {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&src.display)
                                    .strong()
                                    .color(self.palette.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&src.display);
                        let src_path = src.path.display().to_string();
                        ui.add(
                            egui::Label::new(
                                RichText::new(&src_path)
                                    .monospace()
                                    .size(11.5)
                                    .color(self.palette.text_muted),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&src_path);
                        ui.add_space(6.0);
                        if ui.small_button(edit_src_lbl).clicked() {
                            toggle_source_edit = true;
                        }
                    } else if self.env_refreshing {
                        ui.label(
                            RichText::new(s.checking_badge)
                                .size(12.0)
                                .color(self.palette.text_secondary),
                        );
                    } else {
                        ui.label(
                            RichText::new(
                                self.source_error.as_deref().unwrap_or(s.source_not_mounted),
                            )
                            .size(12.0)
                            .color(self.palette.text_secondary),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if matches!(
                                self.current_profile().map(|p| &p.source),
                                Some(SourceConfig::Smb { .. })
                            ) && ui
                                .add_enabled(
                                    self.active_job.is_none(),
                                    egui::Button::new(s.mount_smb_btn),
                                )
                                .clicked()
                            {
                                mount_smb = true;
                            }
                            if ui.button(edit_src_lbl).clicked() {
                                toggle_source_edit = true;
                            }
                            if ui.button(s.edit_profile_btn).clicked() {
                                go_to = Some(View::Profiles);
                            }
                        });
                    }
                });

                ui.add_space(8.0);
                let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 92.0), Sense::hover());
                ui.painter().line_segment(
                    [sep_rect.center_top(), sep_rect.center_bottom()],
                    Stroke::new(1.0, self.palette.border_subtle),
                );
                ui.add_space(8.0);

                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(90.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.env_refreshing && self.resolved_dest.is_none() {
                                self.palette.status_badge(
                                    ui,
                                    s.checking_badge,
                                    self.palette.semantic_info,
                                );
                            } else if let Some(dst) = &self.resolved_dest {
                                let badge = dst.matched_by_for(lang);
                                self.palette
                                    .status_badge(ui, &badge, self.palette.semantic_ok);
                            } else {
                                self.palette.status_badge(
                                    ui,
                                    s.not_detected,
                                    self.palette.semantic_err,
                                );
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    self.palette.section_heading(ui, s.dest_heading);
                                },
                            );
                        });
                    });
                    ui.add_space(6.0);
                    if let Some(dst) = &self.resolved_dest {
                        let dst_path = dst.path.display().to_string();
                        ui.add(
                            egui::Label::new(
                                RichText::new(&dst_path)
                                    .monospace()
                                    .strong()
                                    .color(self.palette.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&dst_path);
                        ui.add_space(6.0);
                        if let Some(sp) = dst.space {
                            let used_ratio = if sp.total_bytes > 0 {
                                sp.used_bytes as f32 / sp.total_bytes as f32
                            } else {
                                0.0
                            };
                            let delta_bytes = self
                                .matching_dry_run_report()
                                .map(|r| r.pending_transfer_bytes())
                                .unwrap_or(0);
                            let delta_ratio = if sp.total_bytes > 0 {
                                delta_bytes as f32 / sp.total_bytes as f32
                            } else {
                                0.0
                            };
                            let delta_status =
                                (delta_bytes > 0).then(|| check_space(&sp, delta_bytes));
                            let primary =
                                i18n::fmt_storage_primary(lang, &format_bytes(sp.available_bytes));
                            let secondary = i18n::fmt_storage_total(
                                lang,
                                &format_bytes(sp.total_bytes),
                                sp.used_percent,
                            );
                            let delta_lbl = if delta_bytes > 0 {
                                Some(i18n::fmt_storage_delta(lang, &format_bytes(delta_bytes)))
                            } else {
                                None
                            };
                            self.palette.storage_meter(
                                ui,
                                used_ratio,
                                delta_ratio,
                                delta_status,
                                &primary,
                                &secondary,
                                delta_lbl.as_deref(),
                            );
                        }
                    } else if self.env_refreshing {
                        ui.label(
                            RichText::new(s.checking_badge)
                                .size(12.0)
                                .color(self.palette.text_secondary),
                        );
                    } else {
                        ui.label(
                            RichText::new(self.dest_error.as_deref().unwrap_or(s.connect_sd_hint))
                                .size(12.0)
                                .color(self.palette.text_secondary),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if let Some(dev_path) = &self.unmounted_dest_dev_path
                                && ui
                                    .add_enabled(
                                        self.active_job.is_none(),
                                        egui::Button::new(s.mount_device_btn),
                                    )
                                    .clicked()
                            {
                                mount_dev_path = Some(dev_path.clone());
                            }
                            if ui.button(s.choose_device_btn).clicked() {
                                go_to = Some(View::Devices);
                            }
                            if ui.button(s.edit_profile_btn).clicked() {
                                go_to = Some(View::Profiles);
                            }
                        });
                    }
                });
            });

            if self.source_editor.is_some() {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                self.render_source_editor_panel(ui, "sync_source_editor_grid");
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.make_playlists, s.playlists_chk);
                ui.checkbox(&mut self.delete_mode, s.delete_chk)
                    .on_hover_text(s.delete_chk_tooltip);
                if self.delete_mode {
                    self.palette
                        .status_badge(ui, s.delete_warn_badge, self.palette.semantic_err);
                    ui.label(
                        RichText::new(s.delete_chk_tooltip)
                            .size(11.5)
                            .color(self.palette.text_muted),
                    );
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let idle = self.active_job.is_none();
                let has_dest = self.resolved_dest.is_some();
                let can_dest_action = idle && has_dest;

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let sync_resp = ui
                        .add_enabled_ui(can_dest_action, |ui| {
                            self.palette.accent_button(ui, s.sync_now_btn)
                        })
                        .inner;
                    if !has_dest {
                        sync_resp
                            .clone()
                            .on_disabled_hover_text(s.connect_dest_tooltip);
                    }
                    if sync_resp.clicked() {
                        run_sync_req = true;
                    }

                    let preview_resp = ui.add_enabled(
                        can_dest_action,
                        egui::Button::new(s.preview_btn)
                            .corner_radius(RADIUS_CONTROL)
                            .min_size(Vec2::new(0.0, 30.0)),
                    );
                    if !has_dest {
                        preview_resp
                            .clone()
                            .on_disabled_hover_text(s.connect_dest_tooltip);
                    }
                    if preview_resp.clicked() {
                        run_preview_req = true;
                    }

                    let pl_resp = ui.add_enabled(
                        can_dest_action,
                        egui::Button::new(s.playlists_only_btn)
                            .corner_radius(RADIUS_CONTROL)
                            .min_size(Vec2::new(0.0, 30.0)),
                    );
                    if !has_dest {
                        pl_resp
                            .clone()
                            .on_disabled_hover_text(s.connect_dest_tooltip);
                    }
                    if pl_resp.clicked() {
                        run_playlists_req = true;
                    }

                    if !has_dest {
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(s.connect_dest_tooltip)
                                        .size(11.5)
                                        .color(self.palette.text_muted),
                                )
                                .wrap(),
                            );
                        });
                    }
                });
            });
        });

        if toggle_source_edit {
            self.toggle_source_editor();
        }
        if mount_smb {
            self.start_mount_smb();
        }
        if let Some(dp) = mount_dev_path {
            self.start_mount_device(dp);
        }
        if let Some(v) = go_to {
            self.view = v;
        }
        if run_sync_req {
            self.trigger_sync_or_confirm();
        } else if run_preview_req {
            self.start_sync(true);
        } else if run_playlists_req {
            self.start_playlists_only();
        }
    }

    fn render_progress_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);
        let mut dismiss_err = false;
        let mut retry_sync = false;

        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(4, 2))
            .show(ui, |ui| {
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
                            ui.label(
                                RichText::new(txt)
                                    .size(12.0)
                                    .color(self.palette.text_secondary),
                            );
                        } else if self.active_job.is_some() {
                            let txt = i18n::fmt_live_counts(
                                lang,
                                self.live_added,
                                self.live_updated,
                                self.live_deleted,
                            );
                            ui.label(
                                RichText::new(txt)
                                    .size(12.0)
                                    .color(self.palette.text_secondary),
                            );
                        }
                    });
                });

                if let Some(err) = &self.last_sync_error {
                    ui.add_space(8.0);
                    self.palette
                        .banner_frame(self.palette.semantic_err)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(s.sync_failed_heading)
                                    .strong()
                                    .color(self.palette.semantic_err),
                            );
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(err)
                                        .size(12.0)
                                        .color(self.palette.text_primary),
                                )
                                .wrap(),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button(s.dismiss_btn).clicked() {
                                            dismiss_err = true;
                                        }
                                        if ui
                                            .add_enabled(
                                                self.active_job.is_none(),
                                                egui::Button::new(s.retry_btn),
                                            )
                                            .clicked()
                                        {
                                            retry_sync = true;
                                        }
                                    },
                                );
                            });
                        });
                }

                ui.add_space(8.0);

                let expected_bytes = self.current_expected_bytes();
                let eff_pct = self.progress.effective_percent(expected_bytes);
                let has_progress = !self.progress.speed.is_empty()
                    || self.progress.remaining_checks.is_some()
                    || self.progress.bytes_transferred > 0;

                let (frac, state_color, left_text, right_text) = if let Some(job) = self.active_job
                {
                    if matches!(job, ActiveJob::Sync | ActiveJob::Preview) {
                        if has_progress {
                            let detail = i18n::fmt_progress_bar(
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
                            );
                            (
                                Some((eff_pct / 100.0).clamp(0.0, 1.0)),
                                self.palette.accent_fill,
                                job.label(lang).to_string(),
                                Some(detail),
                            )
                        } else {
                            (
                                None,
                                self.palette.accent_fill,
                                s.scanning_files.to_string(),
                                None,
                            )
                        }
                    } else {
                        (
                            None,
                            self.palette.accent_fill,
                            job.label(lang).to_string(),
                            None,
                        )
                    }
                } else if self.last_sync_error.is_some() {
                    (
                        Some(self.last_progress_frac),
                        self.palette.semantic_err,
                        s.sync_failed_heading.to_string(),
                        None,
                    )
                } else if let Some(rep) = &self.last_report {
                    if rep.cancelled {
                        let pct = (self.last_progress_frac * 100.0).clamp(0.0, 100.0);
                        (
                            Some(self.last_progress_frac),
                            self.palette.semantic_warn,
                            i18n::fmt_cancelled_at(lang, pct),
                            None,
                        )
                    } else if rep.dry_run {
                        (
                            Some(1.0),
                            self.palette.semantic_info,
                            s.preview_finished.to_string(),
                            None,
                        )
                    } else {
                        (
                            Some(1.0),
                            self.palette.semantic_ok,
                            s.sync_finished.to_string(),
                            None,
                        )
                    }
                } else {
                    (
                        Some(0.0),
                        self.palette.border_active,
                        s.waiting.to_string(),
                        None,
                    )
                };

                self.palette.progress_meter(
                    ui,
                    frac,
                    state_color,
                    &left_text,
                    right_text.as_deref(),
                );

                if let Some(file) = &self.progress.current_file
                    && self.active_job.is_some()
                {
                    ui.add_space(4.0);
                    let line = i18n::fmt_current_file(lang, file);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&line)
                                .monospace()
                                .size(11.5)
                                .color(self.palette.text_muted),
                        )
                        .truncate(),
                    )
                    .on_hover_text(file);
                }

                if let Some(rep) = self.matching_dry_run_report()
                    && let Some(sp) = self.resolved_dest.as_ref().and_then(|d| d.space)
                {
                    ui.add_space(8.0);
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

        if dismiss_err {
            self.last_sync_error = None;
        }
        if retry_sync {
            self.trigger_sync_or_confirm();
        }
    }

    fn render_changes_panel(&mut self, ui: &mut egui::Ui) {
        if self.changes.is_empty()
            && self.last_report.is_none()
            && self.last_playlist_report.is_none()
            && self.active_job.is_none()
        {
            return;
        }

        let lang = self.lang;
        let s = i18n::strings(lang);

        self.palette.surface_frame().show(ui, |ui| {
            let mut next_filter = self.change_filter;
            ui.horizontal_wrapped(|ui| {
                self.palette
                    .section_heading(ui, &i18n::fmt_changes_heading(lang, self.changes.len()));
                ui.add_space(10.0);
                ui.selectable_value(
                    &mut next_filter,
                    ChangeFilter::All,
                    format!("{} ({})", s.filter_all, self.changes.len()),
                );
                ui.selectable_value(
                    &mut next_filter,
                    ChangeFilter::Added,
                    format!("{} ({})", s.filter_added, self.live_added),
                );
                ui.selectable_value(
                    &mut next_filter,
                    ChangeFilter::Updated,
                    format!("{} ({})", s.filter_updated, self.live_updated),
                );
                ui.selectable_value(
                    &mut next_filter,
                    ChangeFilter::Deleted,
                    format!("{} ({})", s.filter_deleted, self.live_deleted),
                );
            });
            if next_filter != self.change_filter {
                self.change_filter = next_filter;
                self.rebuild_filtered_indices();
            }

            ui.add_space(6.0);

            let row_count = self.filtered_indices.len().max(1);
            egui::ScrollArea::vertical()
                .id_salt("changes_scroll")
                .max_height(210.0)
                .auto_shrink([false, false])
                .show_rows(ui, 20.0, row_count, |ui, range| {
                    if self.filtered_indices.is_empty() {
                        ui.label(
                            RichText::new(s.no_changes_yet)
                                .size(12.0)
                                .color(self.palette.text_muted),
                        );
                        return;
                    }
                    for row_idx in range {
                        if let Some(&ch_idx) = self.filtered_indices.get(row_idx)
                            && let Some(ch) = self.changes.get(ch_idx)
                        {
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
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&ch.rel_path)
                                            .size(12.0)
                                            .color(self.palette.text_primary),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&ch.rel_path);
                            });
                        }
                    }
                });

            if let Some(pl) = &self.last_playlist_report {
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);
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
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("playlists_summary_scroll")
                    .max_height(110.0)
                    .auto_shrink([false, false])
                    .show_rows(ui, 19.0, pl.playlists.len().max(1), |ui, range| {
                        for idx in range {
                            if let Some(p) = pl.playlists.get(idx) {
                                let kind_tag = match p.kind {
                                    PlaylistKind::All => s.kind_global,
                                    PlaylistKind::Artist => s.kind_artist,
                                    PlaylistKind::Album => s.kind_album,
                                };
                                let item = i18n::fmt_playlist_item(lang, &p.name, p.track_count);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("[{kind_tag}]"))
                                            .monospace()
                                            .size(11.0)
                                            .color(self.palette.accent_text),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&item)
                                                .size(12.0)
                                                .color(self.palette.text_primary),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&item);
                                });
                            }
                        }
                    });
            }
        });
    }

    fn view_devices(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);
        let mut retry_detect = false;
        let mut mount_dev: Option<String> = None;
        let mut assign_dev: Option<StorageDevice> = None;
        let mut mount_smb = false;

        self.palette.surface_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                self.palette.section_heading(ui, s.devices_heading);
                ui.add_space(12.0);
                ui.checkbox(&mut self.show_all_devices, s.show_all_disks);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!self.env_refreshing, egui::Button::new(s.detect_btn))
                        .clicked()
                    {
                        retry_detect = true;
                    }
                });
            });

            if let Some(err) = &self.devices_error {
                ui.add_space(8.0);
                self.palette
                    .banner_frame(self.palette.semantic_err)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{} {err}", s.devices_err_prefix))
                                    .size(12.0)
                                    .color(self.palette.text_primary),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button(s.retry_btn).clicked() {
                                        retry_detect = true;
                                    }
                                },
                            );
                        });
                    });
            }

            ui.add_space(8.0);

            let devs: Vec<StorageDevice> = self
                .devices
                .iter()
                .filter(|d| self.show_all_devices || d.removable)
                .cloned()
                .collect();

            if devs.is_empty() {
                if self.devices_error.is_none() {
                    ui.label(RichText::new(s.no_removable_devices).color(self.palette.text_muted));
                }
            } else {
                for (idx, dev) in devs.iter().enumerate() {
                    if idx > 0 {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(6.0);
                    }
                    let title = match (&dev.label, &dev.model) {
                        (Some(l), Some(m)) => format!("{} — {} ({})", dev.name, l, m),
                        (Some(l), None) => format!("{} — {}", dev.name, l),
                        (None, Some(m)) => format!("{} ({})", dev.name, m),
                        (None, None) => dev.name.clone(),
                    };

                    // Fila superior: título truncado + botones fijos a la derecha sin recorte.
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.palette.accent_button(ui, s.use_as_dest_btn).clicked() {
                                assign_dev = Some(dev.clone());
                            }
                            if dev.mountpoint.is_none()
                                && ui
                                    .add_enabled_ui(self.active_job.is_none(), |ui| {
                                        self.palette.secondary_button(ui, s.mount_btn)
                                    })
                                    .inner
                                    .clicked()
                            {
                                mount_dev = Some(dev.dev_path.clone());
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&title)
                                                .strong()
                                                .color(self.palette.text_primary),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&title);
                                },
                            );
                        });
                    });

                    let mp_str = dev
                        .mountpoint
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| s.not_mounted.to_string());
                    let meta = i18n::fmt_device_meta(
                        lang,
                        dev.uuid.as_deref().unwrap_or("-"),
                        dev.transport.as_deref().unwrap_or("-"),
                        &mp_str,
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&meta)
                                .size(11.5)
                                .color(self.palette.text_secondary),
                        )
                        .wrap(),
                    );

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
                        let (primary, secondary) = if dev.fs_avail_bytes.is_some() {
                            let pct = ratio * 100.0;
                            (
                                i18n::fmt_device_free(lang, &format_bytes(avail)),
                                i18n::fmt_storage_total(lang, &format_bytes(total), pct),
                            )
                        } else {
                            (
                                i18n::fmt_device_capacity(lang, &format_bytes(total)),
                                s.not_mounted.to_string(),
                            )
                        };
                        self.palette
                            .storage_meter(ui, ratio, 0.0, None, &primary, &secondary, None);
                    }
                }
            }
        });

        ui.add_space(12.0);

        let mut toggle_source_edit = false;
        self.palette.surface_frame().show(ui, |ui| {
            let edit_src_lbl = if self.source_editor.is_some() {
                s.close_source_editor_btn
            } else {
                s.change_source_btn
            };
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(edit_src_lbl).clicked() {
                        toggle_source_edit = true;
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        self.palette.section_heading(ui, s.smb_heading);
                    });
                });
            });
            ui.add_space(6.0);
            match self.current_profile().map(|p| &p.source).cloned() {
                Some(SourceConfig::Smb { server, share, .. }) => {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(src) = &self.resolved_source {
                            self.palette
                                .status_badge(ui, s.mounted, self.palette.semantic_ok);
                            let line = format!("//{server}/{share} → {}", src.path.display());
                            ui.label(RichText::new(line).monospace().size(12.0));
                        } else {
                            self.palette
                                .status_badge(ui, s.unmounted, self.palette.semantic_err);
                            ui.label(RichText::new(format!("//{server}/{share}")).monospace());
                            if ui
                                .add_enabled(
                                    self.active_job.is_none(),
                                    egui::Button::new(s.mount_smb_btn),
                                )
                                .clicked()
                            {
                                mount_smb = true;
                            }
                        }
                    });
                }
                Some(SourceConfig::Local { path }) => {
                    ui.label(
                        RichText::new(format!("{} {}", s.local_source_prefix, path.display()))
                            .monospace()
                            .size(12.0),
                    );
                }
                None => {}
            }
            if self.source_editor.is_some() {
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                self.render_source_editor_panel(ui, "devices_source_editor_grid");
            }
        });

        if toggle_source_edit {
            self.toggle_source_editor();
        }
        if retry_detect {
            self.refresh_environment();
        }
        if let Some(dp) = mount_dev {
            self.start_mount_device(dp);
        }
        if let Some(dev) = assign_dev {
            self.assign_device_as_destination(&dev);
        }
        if mount_smb {
            self.start_mount_smb();
        }
    }

    fn view_library(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);
        let mut scan_path: Option<PathBuf> = None;
        let mut go_devices = false;

        let idle = self.active_job.is_none();
        let src_path = self.resolved_source.as_ref().map(|r| r.path.clone());
        let dst_path = self.resolved_dest.as_ref().map(|d| d.path.clone());
        let any_connected = src_path.is_some() || dst_path.is_some();

        self.palette.surface_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                self.palette.section_heading(ui, s.library_heading);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let dst_resp = ui.add_enabled(
                        idle && dst_path.is_some(),
                        egui::Button::new(s.scan_dest_btn),
                    );
                    if dst_path.is_none() {
                        dst_resp
                            .clone()
                            .on_disabled_hover_text(s.endpoint_disconnected_tooltip);
                    }
                    if dst_resp.clicked()
                        && let Some(p) = &dst_path
                    {
                        scan_path = Some(p.clone());
                    }

                    let src_resp = ui.add_enabled(
                        idle && src_path.is_some(),
                        egui::Button::new(s.scan_source_btn),
                    );
                    if src_path.is_none() {
                        src_resp
                            .clone()
                            .on_disabled_hover_text(s.endpoint_disconnected_tooltip);
                    }
                    if src_resp.clicked()
                        && let Some(p) = &src_path
                    {
                        scan_path = Some(p.clone());
                    }
                });
            });

            if let Some(st) = &self.library_stats {
                ui.add_space(6.0);
                let scanned_line = i18n::fmt_scanned_path(lang, &st.root.display().to_string());
                ui.add(
                    egui::Label::new(
                        RichText::new(&scanned_line)
                            .monospace()
                            .size(11.5)
                            .color(self.palette.text_muted),
                    )
                    .truncate(),
                )
                .on_hover_text(&scanned_line);

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);

                // Tira tabular limpia de métricas (sin cajas anidadas ni colores arbitrarios).
                let kpis = [
                    (s.kpi_tracks, st.total_tracks.to_string()),
                    (s.kpi_artists, st.artists_count.to_string()),
                    (s.kpi_albums, st.albums_count.to_string()),
                    (s.kpi_size, format_bytes(st.total_bytes)),
                    (s.kpi_playlists, st.playlist_count.to_string()),
                ];
                ui.columns(kpis.len(), |cols| {
                    for (idx, (label, value)) in kpis.iter().enumerate() {
                        cols[idx].vertical(|ui| {
                            ui.label(
                                RichText::new(*label)
                                    .size(11.5)
                                    .color(self.palette.text_muted),
                            );
                            ui.label(
                                RichText::new(value)
                                    .size(19.0)
                                    .strong()
                                    .color(self.palette.text_primary),
                            );
                        });
                    }
                });
            } else {
                ui.add_space(10.0);
                if any_connected {
                    ui.label(RichText::new(s.scan_hint).color(self.palette.text_secondary));
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(s.library_disconnected_hint)
                                .color(self.palette.text_secondary),
                        );
                        if ui.button(s.go_to_devices_btn).clicked() {
                            go_devices = true;
                        }
                    });
                }
            }
        });

        if let Some(st) = &self.library_stats {
            ui.add_space(12.0);
            let total_w = ui.available_width();
            let left_w = (total_w * 0.44).clamp(240.0, 380.0);

            self.palette.surface_frame().show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(left_w);
                        self.palette.section_heading(ui, s.format_dist_heading);
                        ui.add_space(8.0);
                        for f in &st.formats {
                            let frac = (f.percent_tracks / 100.0).clamp(0.0, 1.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{:<5}", f.extension))
                                        .monospace()
                                        .strong()
                                        .color(self.palette.text_primary),
                                );
                                let bar_w = (ui.available_width() * 0.26).clamp(54.0, 110.0);
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::new(bar_w, 8.0), Sense::hover());
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(4),
                                    self.palette.bg_control,
                                );
                                let fw = rect.width() * frac;
                                if fw > 0.5 {
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(rect.min, Vec2::new(fw, rect.height())),
                                        CornerRadius::same(4),
                                        self.palette.accent_fill,
                                    );
                                }
                                let stats_text = format!(
                                    "{:.1}% · {} ({})",
                                    f.percent_tracks,
                                    f.count,
                                    format_bytes(f.bytes)
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&stats_text)
                                            .size(11.5)
                                            .color(self.palette.text_secondary),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&stats_text);
                            });
                            ui.add_space(3.0);
                        }
                    });

                    ui.add_space(10.0);
                    let (sep_rect, _) =
                        ui.allocate_exact_size(Vec2::new(1.0, 260.0), Sense::hover());
                    ui.painter().line_segment(
                        [sep_rect.center_top(), sep_rect.center_bottom()],
                        Stroke::new(1.0, self.palette.border_subtle),
                    );
                    ui.add_space(10.0);

                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        self.palette.section_heading(ui, s.top_artists_heading);
                        ui.add_space(8.0);
                        let artist_count = st.top_artists.len().min(60);
                        egui::ScrollArea::vertical()
                            .id_salt("top_artists_scroll")
                            .max_height(260.0)
                            .auto_shrink([false, false])
                            .show_rows(ui, 22.0, artist_count.max(1), |ui, range| {
                                for idx in range {
                                    if let Some(a) = st.top_artists.get(idx) {
                                        let stats_str = i18n::fmt_artist_stats(
                                            lang,
                                            a.albums,
                                            a.tracks,
                                            &format_bytes(a.bytes),
                                        );
                                        ui.horizontal(|ui| {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(stats_str)
                                                            .size(11.5)
                                                            .color(self.palette.text_secondary),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::left_to_right(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(&a.name).color(
                                                                        self.palette.text_primary,
                                                                    ),
                                                                )
                                                                .truncate(),
                                                            )
                                                            .on_hover_text(&a.name);
                                                        },
                                                    );
                                                },
                                            );
                                        });
                                    }
                                }
                            });
                    });
                });
            });
        }

        if let Some(path) = scan_path {
            self.start_scan_library(path);
        }
        if go_devices {
            self.view = View::Devices;
        }
    }

    fn view_profiles(&mut self, ui: &mut egui::Ui) {
        let total_w = ui.available_width();
        let list_w = 232.0_f32.min((total_w * 0.34).max(200.0));

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(list_w);
                self.render_profile_list_column(ui);
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                self.render_profile_editor_column(ui);
            });
        });
    }

    fn render_profile_list_column(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);

        let mut switch_to: Option<String> = None;
        let mut activate_key: Option<String> = None;
        let mut create_req = false;
        let mut duplicate_req = false;
        let mut delete_req: Option<String> = None;

        self.palette.surface_frame().show(ui, |ui| {
            self.palette.section_heading(ui, s.saved_profiles_heading);
            ui.add_space(8.0);

            let keys: Vec<String> = self.config.profiles.keys().cloned().collect();
            for key in &keys {
                let is_active = key == &self.active_profile_name;
                let is_editing = key == &self.editing_profile_key;
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if is_active {
                            self.palette
                                .status_badge(ui, s.active_badge, self.palette.accent_text);
                        } else if ui.small_button(s.activate_btn).clicked() {
                            activate_key = Some(key.clone());
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            if ui
                                .add(egui::Button::selectable(is_editing, key).truncate())
                                .on_hover_text(key)
                                .clicked()
                            {
                                switch_to = Some(key.clone());
                            }
                        });
                    });
                });
                ui.add_space(2.0);
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);

            self.palette
                .subsection_heading(ui, s.create_duplicate_heading);
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.new_profile_name)
                    .hint_text(s.new_profile_hint)
                    .desired_width(ui.available_width()),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button(s.create_btn).clicked() {
                    create_req = true;
                }
                if ui.button(s.duplicate_btn).clicked() {
                    duplicate_req = true;
                }
                let can_delete = self.config.profiles.len() > 1;
                if ui
                    .add_enabled(can_delete, egui::Button::new(s.delete_btn))
                    .clicked()
                {
                    delete_req = Some(self.editing_profile_key.clone());
                }
            });
        });

        if let Some(k) = switch_to {
            self.select_or_confirm_profile_switch(k, false);
        }
        if let Some(k) = activate_key {
            self.select_or_confirm_profile_switch(k, true);
        }
        if create_req {
            let name = self.new_profile_name.trim().to_string();
            if name.is_empty() {
                self.set_toast(s.toast_enter_profile_name, true);
            } else if self.config.profiles.contains_key(&name) {
                self.set_toast(i18n::fmt_toast_profile_exists(lang, &name), true);
            } else if self.config_write_locked {
                self.set_toast(s.toast_config_locked, true);
            } else if let Some(err_msg) = self.draft.validate(lang) {
                self.set_toast(err_msg, true);
            } else {
                let base = self.draft.to_profile();
                self.config.profiles.insert(name.clone(), base.clone());
                self.editing_profile_key = name.clone();
                self.draft = ProfileDraft::from_profile(&name, &base);
                self.new_profile_name.clear();
                match self.save_config_if_unlocked() {
                    Ok(()) => self.set_toast(i18n::fmt_toast_profile_created(lang, &name), false),
                    Err(e) => self.set_toast(e, true),
                }
            }
        }
        if duplicate_req {
            if self.config_write_locked {
                self.set_toast(s.toast_config_locked, true);
            } else if let Some(err_msg) = self.draft.validate(lang) {
                self.set_toast(err_msg, true);
            } else {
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
                match self.save_config_if_unlocked() {
                    Ok(()) => {
                        self.set_toast(i18n::fmt_toast_profile_duplicated(lang, &cand), false);
                    }
                    Err(e) => self.set_toast(e, true),
                }
            }
        }
        if let Some(target) = delete_req {
            self.pending_confirm = Some(PendingConfirm::DeleteProfile(target));
        }
    }

    fn render_profile_editor_column(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);
        let dirty = self.is_draft_dirty();
        let mut save_req = false;

        self.palette.surface_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.palette.accent_button(ui, s.save_config_btn).clicked() {
                        save_req = true;
                    }
                    if dirty {
                        self.palette
                            .status_badge(ui, s.unsaved_badge, self.palette.semantic_warn);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let heading = i18n::fmt_edit_profile(lang, &self.editing_profile_key);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&heading)
                                    .size(14.5)
                                    .strong()
                                    .color(self.palette.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&self.editing_profile_key);
                    });
                });
            });

            ui.add_space(10.0);
            let field_w = (ui.available_width() - 172.0).max(120.0);

            egui::Grid::new("profile_meta_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    labeled_text_row(
                        ui,
                        s.description_label,
                        &mut self.draft.description,
                        field_w,
                        None,
                    );
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            self.palette.subsection_heading(ui, s.source_section);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.draft.source_is_smb, true, s.smb_network);
                ui.radio_value(&mut self.draft.source_is_smb, false, s.local_path);
            });
            ui.add_space(4.0);
            egui::Grid::new("profile_source_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    if self.draft.source_is_smb {
                        labeled_text_row(
                            ui,
                            s.server_label,
                            &mut self.draft.smb_server,
                            field_w,
                            Some(s.server_hint),
                        );
                        labeled_text_row(
                            ui,
                            s.share_label,
                            &mut self.draft.smb_share,
                            field_w,
                            Some(s.share_hint),
                        );
                        labeled_text_row(
                            ui,
                            s.subpath_label,
                            &mut self.draft.smb_subpath,
                            field_w,
                            Some(s.subpath_hint),
                        );

                        ui.label("");
                        ui.checkbox(&mut self.draft.smb_auto_mount, s.auto_mount_chk);
                        ui.end_row();
                    } else {
                        labeled_text_row(
                            ui,
                            s.source_path_label,
                            &mut self.draft.local_source_path,
                            field_w,
                            Some(s.local_path_hint),
                        );
                    }
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            self.palette.subsection_heading(ui, s.dest_section);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.draft.dest_is_device, true, s.device_uuid_label);
                ui.radio_value(&mut self.draft.dest_is_device, false, s.direct_path_label);
            });
            ui.add_space(4.0);
            egui::Grid::new("profile_dest_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    if self.draft.dest_is_device {
                        labeled_text_row(ui, "UUID:", &mut self.draft.dest_uuid, field_w, None);
                        labeled_text_row(
                            ui,
                            s.label_field,
                            &mut self.draft.dest_label,
                            field_w,
                            None,
                        );
                        labeled_text_row(
                            ui,
                            s.subpath_label,
                            &mut self.draft.dest_subpath,
                            field_w,
                            None,
                        );
                        labeled_text_row(
                            ui,
                            s.fallback_field,
                            &mut self.draft.dest_fallback_path,
                            field_w,
                            None,
                        );
                    } else {
                        labeled_text_row(
                            ui,
                            s.dest_path_label,
                            &mut self.draft.dest_direct_path,
                            field_w,
                            None,
                        );
                    }
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            self.palette.subsection_heading(ui, s.rsync_section);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.draft.sync_update_only, s.update_only_chk);
                ui.checkbox(&mut self.draft.sync_delete, s.delete_profile_chk);
            });
            ui.add_space(4.0);
            egui::Grid::new("profile_rsync_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    let lbl = ui.label(s.modify_window_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.draft.sync_modify_window).range(0..=10),
                        )
                        .labelled_by(lbl.id);
                        ui.label(
                            RichText::new(s.modify_window_hint)
                                .size(11.5)
                                .color(self.palette.text_muted),
                        );
                    });
                    ui.end_row();

                    labeled_text_row(
                        ui,
                        s.excludes_label,
                        &mut self.draft.sync_excludes,
                        field_w,
                        None,
                    );
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            self.palette.subsection_heading(ui, s.playlists_section);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.draft.pl_enabled, s.enabled_chk);
                ui.add_space(8.0);
                ui.label(s.format_label);
                ui.radio_value(&mut self.draft.pl_format, PlaylistFormat::M3u8, ".m3u8");
                ui.radio_value(&mut self.draft.pl_format, PlaylistFormat::M3u, ".m3u");
                ui.checkbox(&mut self.draft.pl_extended_header, "#EXTM3U");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(s.types_label);
                ui.checkbox(&mut self.draft.pl_artist, s.artist_chk);
                ui.checkbox(&mut self.draft.pl_album, s.album_chk);
                ui.checkbox(&mut self.draft.pl_all, s.global_chk);
                ui.checkbox(&mut self.draft.pl_clean_existing, s.clean_prev_chk);
            });
            ui.add_space(4.0);
            egui::Grid::new("profile_playlist_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    labeled_text_row(
                        ui,
                        s.folder_label,
                        &mut self.draft.pl_directory,
                        field_w,
                        None,
                    );
                    labeled_text_row(
                        ui,
                        s.prefix_label,
                        &mut self.draft.pl_relative_prefix,
                        field_w,
                        None,
                    );
                    labeled_text_row(
                        ui,
                        s.global_name_label,
                        &mut self.draft.pl_all_name,
                        field_w,
                        None,
                    );
                    labeled_text_row(
                        ui,
                        s.extensions_label,
                        &mut self.draft.pl_extensions,
                        field_w,
                        None,
                    );
                });
        });

        if save_req {
            self.save_edited_profile();
        }
    }

    fn view_settings(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let s = i18n::strings(lang);

        // 1. Idioma y tema con ComboBox nativos compactos
        let mut next_lang: Option<LanguageMode> = None;
        let mut next_theme: Option<ThemeMode> = None;
        let mut detect_theme_now = false;

        let current_lang_label = match self.config.ui.language {
            LanguageMode::System => s.lang_system_title,
            LanguageMode::Es => s.lang_es_title,
            LanguageMode::En => s.lang_en_title,
        };
        let current_theme_label = match self.config.ui.theme {
            ThemeMode::System => s.theme_system_title,
            ThemeMode::Light => s.theme_light_title,
            ThemeMode::Dark => s.theme_dark_title,
        };

        egui::Grid::new("settings_general_grid")
            .num_columns(2)
            .spacing([16.0, 14.0])
            .show(ui, |ui| {
                let lang_lbl = self.palette.section_heading(ui, s.lang_heading);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let mut chosen = self.config.ui.language;
                        let combo = egui::ComboBox::from_id_salt("settings_language_combo")
                            .width(220.0)
                            .selected_text(current_lang_label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut chosen,
                                    LanguageMode::System,
                                    s.lang_system_title,
                                );
                                ui.selectable_value(&mut chosen, LanguageMode::Es, s.lang_es_title);
                                ui.selectable_value(&mut chosen, LanguageMode::En, s.lang_en_title);
                            });
                        combo.response.labelled_by(lang_lbl.id);
                        if chosen != self.config.ui.language {
                            next_lang = Some(chosen);
                        }

                        if self.config.ui.language == LanguageMode::System {
                            self.palette.status_badge(
                                ui,
                                &i18n::fmt_detected(lang, self.system_language.native_name()),
                                self.palette.semantic_info,
                            );
                        }
                    });
                    if self.config.ui.language == LanguageMode::System {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(s.lang_system_desc)
                                .size(11.5)
                                .color(self.palette.text_muted),
                        );
                    }
                });
                ui.end_row();

                let theme_lbl = self.palette.section_heading(ui, s.theme_heading);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let mut chosen = self.config.ui.theme;
                        let combo = egui::ComboBox::from_id_salt("settings_theme_combo")
                            .width(220.0)
                            .selected_text(current_theme_label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut chosen,
                                    ThemeMode::System,
                                    s.theme_system_title,
                                );
                                ui.selectable_value(
                                    &mut chosen,
                                    ThemeMode::Light,
                                    s.theme_light_title,
                                );
                                ui.selectable_value(
                                    &mut chosen,
                                    ThemeMode::Dark,
                                    s.theme_dark_title,
                                );
                            });
                        combo.response.labelled_by(theme_lbl.id);
                        if chosen != self.config.ui.theme {
                            next_theme = Some(chosen);
                        }

                        if self.config.ui.theme == ThemeMode::System {
                            self.palette.status_badge(
                                ui,
                                &i18n::fmt_detected(lang, self.system_theme.label_for(lang)),
                                self.palette.semantic_info,
                            );
                            if ui.button(s.detect_now_btn).clicked() {
                                detect_theme_now = true;
                            }
                        }
                    });
                    if self.config.ui.theme == ThemeMode::System {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(s.theme_system_desc)
                                .size(11.5)
                                .color(self.palette.text_muted),
                        );
                    }
                });
                ui.end_row();
            });

        let mut save_ui = false;
        if let Some(mode) = next_lang {
            self.config.ui.language = mode;
            self.recompute_language();
            save_ui = true;
        }
        if let Some(mode) = next_theme {
            self.config.ui.theme = mode;
            if mode == ThemeMode::System {
                detect_theme_now = true;
            }
            self.rebuild_palette();
            save_ui = true;
        }
        if detect_theme_now {
            self.spawn_system_theme_check();
        }
        if save_ui {
            self.save_ui_config();
        }

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(12.0);

        // 2. Color de acento
        let lang = self.lang;
        let s = i18n::strings(lang);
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

        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            let lbl = ui.label(
                RichText::new(s.custom_color_label)
                    .size(13.0)
                    .color(self.palette.text_secondary),
            );
            let picker_resp = egui::color_picker::color_edit_button_srgb(ui, &mut self.accent_rgb)
                .labelled_by(lbl.id)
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

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(10.0);

        // 3. Información de archivo config.toml y atajos de escritorio
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(s.config_file_label)
                    .size(12.0)
                    .strong()
                    .color(self.palette.text_secondary),
            );
            ui.label(
                RichText::new(self.config_path.display().to_string())
                    .monospace()
                    .size(12.0)
                    .color(self.palette.text_primary),
            );
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{}:", s.shortcuts_heading))
                    .size(12.0)
                    .strong()
                    .color(self.palette.text_secondary),
            );
            ui.label(
                RichText::new(s.shortcuts_summary)
                    .size(12.0)
                    .color(self.palette.text_muted),
            );
        });
    }

    fn render_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.pending_confirm.clone() else {
            return;
        };
        let lang = self.lang;
        let s = i18n::strings(lang);

        let mut close_only = false;
        let mut confirmed = false;

        let modal_resp = egui::Modal::new(egui::Id::unique("mixtape_confirm_modal"))
            .frame(
                egui::Frame::new()
                    .fill(self.palette.bg_card)
                    .stroke(Stroke::new(1.0, self.palette.border_active))
                    .corner_radius(RADIUS_CARD)
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                match &confirm {
                    PendingConfirm::Sync {
                        delete_mode,
                        deficit_bytes,
                    } => {
                        self.palette
                            .section_heading(ui, s.confirm_sync_delete_title);
                        ui.add_space(8.0);
                        let body = match deficit_bytes {
                            Some(def) => i18n::fmt_confirm_sync_space(
                                lang,
                                &format_bytes(*def),
                                *delete_mode,
                            ),
                            None => s.confirm_sync_delete_body.to_string(),
                        };
                        ui.label(
                            RichText::new(body)
                                .size(13.0)
                                .color(self.palette.text_primary),
                        );
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let btn = if *delete_mode {
                                        self.palette.danger_button(ui, s.confirm_sync_btn)
                                    } else {
                                        self.palette.accent_button(ui, s.confirm_sync_btn)
                                    };
                                    if btn.clicked() {
                                        confirmed = true;
                                    }
                                    if self.palette.secondary_button(ui, s.cancel_btn).clicked() {
                                        close_only = true;
                                    }
                                },
                            );
                        });
                    }
                    PendingConfirm::DeleteProfile(target) => {
                        self.palette
                            .section_heading(ui, s.confirm_delete_profile_title);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(i18n::fmt_confirm_delete_profile(lang, target))
                                .size(13.0)
                                .color(self.palette.text_primary),
                        );
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if self.palette.danger_button(ui, s.delete_btn).clicked() {
                                        confirmed = true;
                                    }
                                    if self.palette.secondary_button(ui, s.cancel_btn).clicked() {
                                        close_only = true;
                                    }
                                },
                            );
                        });
                    }
                    PendingConfirm::DiscardProfileEdits { .. } => {
                        self.palette.section_heading(ui, s.confirm_discard_title);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(s.confirm_discard_body)
                                .size(13.0)
                                .color(self.palette.text_primary),
                        );
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if self.palette.danger_button(ui, s.discard_btn).clicked() {
                                        confirmed = true;
                                    }
                                    if self
                                        .palette
                                        .secondary_button(ui, s.keep_editing_btn)
                                        .clicked()
                                    {
                                        close_only = true;
                                    }
                                },
                            );
                        });
                    }
                    PendingConfirm::ResetBrokenConfig => {
                        self.palette
                            .section_heading(ui, s.confirm_reset_config_title);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(s.confirm_reset_config_body)
                                .size(13.0)
                                .color(self.palette.text_primary),
                        );
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if self
                                        .palette
                                        .danger_button(ui, s.reset_default_btn)
                                        .clicked()
                                    {
                                        confirmed = true;
                                    }
                                    if self.palette.secondary_button(ui, s.cancel_btn).clicked() {
                                        close_only = true;
                                    }
                                },
                            );
                        });
                    }
                }
            });

        if confirmed {
            self.pending_confirm = None;
            match confirm {
                PendingConfirm::Sync { .. } => self.start_sync(false),
                PendingConfirm::DeleteProfile(target) => self.delete_profile_confirmed(&target),
                PendingConfirm::DiscardProfileEdits {
                    next_key,
                    also_activate,
                } => {
                    if let Some(p) = self.config.profiles.get(&next_key) {
                        self.editing_profile_key = next_key.clone();
                        self.draft = ProfileDraft::from_profile(&next_key, p);
                        if also_activate {
                            self.activate_profile(next_key);
                        }
                    }
                }
                PendingConfirm::ResetBrokenConfig => self.reset_config_to_default(),
            }
        } else if close_only || modal_resp.should_close() {
            self.pending_confirm = None;
        }
    }
}

enum ShortcutAction {
    CancelJob,
    CloseSourceEditor,
    Refresh,
    SaveProfile,
    SwitchView(View),
}

fn rebuild_filtered_indices_for(changes: &[FileChange], filter: ChangeFilter) -> Vec<usize> {
    changes
        .iter()
        .enumerate()
        .filter(|(_, ch)| filter.matches(ch.kind))
        .map(|(idx, _)| idx)
        .collect()
}

impl MixtapeApp {
    #[cfg(test)]
    fn new_for_test(ctx: egui::Context, config_path: PathBuf) -> Self {
        let config = MixtapeConfig::default();
        let active_name = config.active_profile.clone();
        let (k, p) = config
            .get_profile(Some(&active_name))
            .expect("default active profile exists");
        let (make_playlists, delete_mode, draft) = (
            p.playlists.enabled,
            p.sync.delete,
            ProfileDraft::from_profile(k, p),
        );
        let accent_rgb = config.ui.accent_rgb();
        let palette = Palette::for_theme(ResolvedTheme::Dark, accent_rgb);
        apply_palette(&ctx, &palette);
        let (tx, rx) = mpsc::channel();
        Self {
            ctx,
            view: View::Sync,
            cli_lang_override: None,
            config,
            config_path,
            config_load_error: None,
            config_write_locked: false,
            active_profile_name: active_name.clone(),
            make_playlists,
            delete_mode,
            env_refreshing: false,
            resolved_source: None,
            source_error: None,
            resolved_dest: None,
            dest_error: None,
            unmounted_dest_dev_path: None,
            devices: Vec::new(),
            devices_error: None,
            show_all_devices: false,
            active_job: None,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            progress: SyncProgress::default(),
            last_progress_frac: 0.0,
            changes: Vec::new(),
            filtered_indices: Vec::new(),
            live_added: 0,
            live_updated: 0,
            live_deleted: 0,
            change_filter: ChangeFilter::All,
            last_report: None,
            last_sync_error: None,
            last_playlist_report: None,
            last_preview_bytes: None,
            library_stats: None,
            source_editor: None,
            editing_profile_key: active_name,
            draft,
            new_profile_name: String::new(),
            pending_confirm: None,
            toast: None,
            last_ctx_system_theme: None,
            system_theme: ResolvedTheme::Dark,
            system_language: Language::En,
            lang: Language::En,
            palette,
            accent_rgb,
            palette_dirty: false,
            accent_save_pending: false,
            system_theme_inflight: false,
            tx,
            rx,
        }
    }

    fn render_ui(&mut self, ui: &mut egui::Ui) {
        let sidebar_resp = egui::Panel::left("sidebar")
            .exact_size(200.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(self.palette.bg_sidebar)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 18)),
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
            .exact_size(52.0)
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
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        self.render_config_error_banner(ui);
                        match self.view {
                            View::Sync => self.view_sync(ui),
                            View::Devices => self.view_devices(ui),
                            View::Library => self.view_library(ui),
                            View::Profiles => self.view_profiles(ui),
                            View::Settings => self.view_settings(ui),
                        }
                    });
            });

        self.render_confirm_modal(ui.ctx());
    }
}

impl eframe::App for MixtapeApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();
        self.handle_shortcuts(ctx);

        if self.config.ui.theme == ThemeMode::System {
            let sys = ctx.system_theme();
            if sys != self.last_ctx_system_theme {
                self.last_ctx_system_theme = sys;
                if let Some(t) = sys {
                    self.system_theme = match t {
                        egui::Theme::Light => ResolvedTheme::Light,
                        egui::Theme::Dark => ResolvedTheme::Dark,
                    };
                    self.rebuild_palette();
                }
                self.spawn_system_theme_check();
            }
        }

        if self.palette_dirty {
            apply_palette(ctx, &self.palette);
            self.palette_dirty = false;
        }

        if self.active_job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if let Some((_, _, at)) = &self.toast {
            let elapsed = at.elapsed();
            if elapsed < Duration::from_secs(8) {
                ctx.request_repaint_after(Duration::from_secs(8) - elapsed);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render_ui(ui);
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Mixtape")
        .with_inner_size([1160.0, 740.0])
        .with_min_inner_size([920.0, 580.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(WINDOW_ICON_PNG) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_draft_preserves_extra_args_and_roundtrips() {
        let mut cfg = MixtapeConfig::default();
        let (_, base) = cfg.get_profile_mut(None).unwrap();
        base.sync.extra_args = vec!["--bwlimit=5000".to_string()];
        let expected = base.clone();

        let mut draft = ProfileDraft::from_profile("microsd", &expected);
        assert_eq!(draft.to_profile(), expected);
        assert!(draft.validate(Language::En).is_none());

        draft.smb_server.clear();
        assert!(draft.validate(Language::En).is_some());
    }

    #[test]
    fn filtered_indices_and_cancellable_jobs_work() {
        let changes = vec![
            FileChange {
                kind: ChangeKind::Added,
                size_bytes: 100,
                rel_path: "a.flac".to_string(),
            },
            FileChange {
                kind: ChangeKind::Updated,
                size_bytes: 200,
                rel_path: "b.flac".to_string(),
            },
            FileChange {
                kind: ChangeKind::Deleted,
                size_bytes: 0,
                rel_path: "c.flac".to_string(),
            },
        ];
        assert_eq!(
            rebuild_filtered_indices_for(&changes, ChangeFilter::All),
            vec![0, 1, 2]
        );
        assert_eq!(
            rebuild_filtered_indices_for(&changes, ChangeFilter::Updated),
            vec![1]
        );
        assert!(ActiveJob::Sync.is_cancellable());
        assert!(ActiveJob::Preview.is_cancellable());
        assert!(ActiveJob::ScanLibrary.is_cancellable());
        assert!(!ActiveJob::Playlists.is_cancellable());
        assert!(!ActiveJob::Mount.is_cancellable());
    }

    #[test]
    fn source_editor_validates_applies_and_preserves_other_draft_fields() {
        let dir =
            std::env::temp_dir().join(format!("mixtape-gui-src-edit-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.toml");

        let ctx = egui::Context::default();
        let mut app = MixtapeApp::new_for_test(ctx, cfg_path.clone());
        app.draft.description = "Custom unsaved description".to_string();

        app.toggle_source_editor();
        assert!(app.source_editor.is_some());

        // Invalid SMB server stays open and surfaces error toast
        app.source_editor.as_mut().unwrap().server.clear();
        app.apply_source_editor();
        assert!(app.source_editor.is_some());
        assert!(app.toast.as_ref().is_some_and(|(_, is_err, _)| *is_err));

        // Invalid local path stays open and surfaces error toast
        {
            let ed = app.source_editor.as_mut().unwrap();
            ed.is_smb = false;
            ed.local_path = "   ".to_string();
        }
        app.apply_source_editor();
        assert!(app.source_editor.is_some());
        assert!(app.toast.as_ref().is_some_and(|(_, is_err, _)| *is_err));

        // Valid Local source saves, updates draft source fields only, closes editor
        {
            let ed = app.source_editor.as_mut().unwrap();
            ed.is_smb = false;
            ed.local_path = " /tmp/music_library ".to_string();
        }
        app.apply_source_editor();
        assert!(app.source_editor.is_none());
        assert_eq!(app.draft.description, "Custom unsaved description");
        assert!(!app.draft.source_is_smb);
        assert_eq!(app.draft.local_source_path, "/tmp/music_library");

        let (reloaded, _, _) = MixtapeConfig::load_or_default(Some(&cfg_path)).unwrap();
        let (_, prof) = reloaded.get_profile(None).unwrap();
        assert_eq!(
            prof.source,
            SourceConfig::Local {
                path: PathBuf::from("/tmp/music_library"),
            }
        );

        // Switch Local -> SMB persists and keeps draft description intact
        app.toggle_source_editor();
        {
            let ed = app.source_editor.as_mut().unwrap();
            ed.is_smb = true;
            ed.server = " 192.168.1.50 ".to_string();
            ed.share = " lossless ".to_string();
            ed.subpath = " FLAC ".to_string();
            ed.auto_mount = false;
        }
        app.apply_source_editor();
        assert!(app.source_editor.is_none());
        assert_eq!(app.draft.description, "Custom unsaved description");
        assert!(app.draft.source_is_smb);
        assert_eq!(app.draft.smb_server, "192.168.1.50");
        assert_eq!(app.draft.smb_share, "lossless");
        assert_eq!(app.draft.smb_subpath, "FLAC");
        assert!(!app.draft.smb_auto_mount);

        let (reloaded, _, _) = MixtapeConfig::load_or_default(Some(&cfg_path)).unwrap();
        let (_, prof) = reloaded.get_profile(None).unwrap();
        assert_eq!(
            prof.source,
            SourceConfig::Smb {
                server: "192.168.1.50".to_string(),
                share: "lossless".to_string(),
                subpath: "FLAC".to_string(),
                auto_mount: false,
            }
        );

        // Write-locked config blocks edits
        app.config_write_locked = true;
        app.toggle_source_editor();
        {
            let ed = app.source_editor.as_mut().unwrap();
            ed.is_smb = false;
            ed.local_path = "/tmp/blocked".to_string();
        }
        app.apply_source_editor();
        assert!(app.source_editor.is_some());
        assert!(app.toast.as_ref().is_some_and(|(_, is_err, _)| *is_err));
        assert!(matches!(
            app.current_profile().unwrap().source,
            SourceConfig::Smb { .. }
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn headless_layout_renders_all_views_and_settings_is_compact() {
        let dir =
            std::env::temp_dir().join(format!("mixtape-gui-layout-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.toml");

        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut app = MixtapeApp::new_for_test(ctx.clone(), cfg_path);

        let raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(920.0, 640.0))),
            ..Default::default()
        };

        let render_view = |app: &mut MixtapeApp, view: View| {
            app.view = view;
            for _ in 0..2 {
                let mut out = ctx.run_ui(raw_input.clone(), |ui| app.render_ui(ui));
                out.textures_delta.clear();
            }
        };

        render_view(&mut app, View::Sync);
        app.toggle_source_editor();
        render_view(&mut app, View::Sync);
        if let Some(ed) = app.source_editor.as_mut() {
            ed.is_smb = false;
            ed.local_path = "/tmp/music".to_string();
        }
        render_view(&mut app, View::Sync);
        render_view(&mut app, View::Devices);
        app.source_editor = None;
        render_view(&mut app, View::Library);
        render_view(&mut app, View::Profiles);
        render_view(&mut app, View::Settings);

        let measure_settings_h = |app: &mut MixtapeApp, height: f32| {
            let mut h = 0.0_f32;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(920.0, height))),
                ..Default::default()
            };
            app.view = View::Settings;
            for _ in 0..2 {
                let mut out = ctx.run_ui(input.clone(), |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink(false)
                            .show(ui, |ui| {
                                h = ui
                                    .vertical(|ui| app.view_settings(ui))
                                    .response
                                    .rect
                                    .height();
                            });
                    });
                });
                out.textures_delta.clear();
            }
            h
        };

        let settings_h_640 = measure_settings_h(&mut app, 640.0);
        let settings_h_900 = measure_settings_h(&mut app, 900.0);
        assert!(
            settings_h_640 > 40.0 && settings_h_640 < 420.0,
            "Settings view should stay compact vertically (got {settings_h_640})"
        );
        assert!(
            (settings_h_900 - settings_h_640).abs() < 2.0,
            "Settings view height should not stretch with viewport height (640 -> {settings_h_640}, 900 -> {settings_h_900})"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn embedded_window_icon_decodes_cleanly() {
        let icon = eframe::icon_data::from_png_bytes(WINDOW_ICON_PNG)
            .expect("embedded icon.png should decode cleanly");
        assert_eq!(icon.width, 256);
        assert_eq!(icon.height, 256);
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    }
}
