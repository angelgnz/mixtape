//! Tablas de cadenas localizadas (ES / EN) y helpers de formato para la CLI y TUI.

use mixtape_core::i18n::Language;

/// Cadenas estáticas de la interfaz de línea de comandos y terminal.
pub struct Strings {
    // ── CLI ──────────────────────────────────────────────────────────────────
    pub cli_manual_tag: &'static str,
    pub cli_manual_path: &'static str,
    pub cli_profile_label: &'static str,
    pub cli_source_label: &'static str,
    pub cli_dest_label: &'static str,
    pub cli_checking_space: &'static str,
    pub cli_dry_run_banner: &'static str,
    pub cli_playlists_skipped_dry_run: &'static str,
    pub cli_group_added: &'static str,
    pub cli_group_updated: &'static str,
    pub cli_group_deleted: &'static str,
    pub cli_playlists_dry_run_note: &'static str,
    pub cli_tag_all: &'static str,
    pub cli_tag_artist: &'static str,
    pub cli_tag_album: &'static str,
    pub cli_tracks_word: &'static str,
    pub cli_devices_all: &'static str,
    pub cli_devices_removable: &'static str,
    pub cli_devices_none: &'static str,
    pub cli_col_device: &'static str,
    pub cli_col_label: &'static str,
    pub cli_col_uuid: &'static str,
    pub cli_col_size: &'static str,
    pub cli_col_free: &'static str,
    pub cli_col_mount: &'static str,
    pub cli_not_mounted: &'static str,
    pub cli_local_available: &'static str,
    pub cli_local_not_found: &'static str,
    pub cli_format_distribution: &'static str,
    pub cli_top_artists: &'static str,
    pub cli_col_artist: &'static str,
    pub cli_col_albums: &'static str,
    pub cli_col_tracks: &'static str,
    pub cli_cfg_saved: &'static str,
    pub cli_cfg_unsaved: &'static str,
    pub cli_profile_active_tag: &'static str,
    pub cli_serialize_err: &'static str,

    // ── TUI pestañas y tareas ────────────────────────────────────────────────
    pub tab_sync: &'static str,
    pub tab_devices: &'static str,
    pub tab_stats: &'static str,
    pub tab_profiles: &'static str,
    pub job_sync: &'static str,
    pub job_preview: &'static str,
    pub job_playlists: &'static str,
    pub job_scan_stats: &'static str,
    pub job_mount: &'static str,

    // ── TUI estado y acciones ────────────────────────────────────────────────
    pub tui_ready: &'static str,
    pub tui_busy_cancel_hint: &'static str,
    pub tui_no_valid_profile: &'static str,
    pub tui_running_dry_run: &'static str,
    pub tui_running_sync: &'static str,
    pub tui_busy: &'static str,
    pub tui_dest_unavailable: &'static str,
    pub tui_generating_playlists: &'static str,
    pub tui_target_unaccessible: &'static str,
    pub tui_local_profile_not_smb: &'static str,
    pub tui_sync_cancelled: &'static str,
    pub tui_cancelling: &'static str,
    pub tui_dry_run_on: &'static str,
    pub tui_dry_run_off: &'static str,
    pub tui_refreshing_paths: &'static str,
    pub tui_refreshing_devices: &'static str,

    // ── TUI cabecera y Sync ──────────────────────────────────────────────────
    pub hdr_theme: &'static str,
    pub hdr_profile: &'static str,
    pub card_source: &'static str,
    pub card_dest: &'static str,
    pub card_modes: &'static str,
    pub card_capacity: &'static str,
    pub card_progress: &'static str,
    pub src_connected: &'static str,
    pub src_unavailable: &'static str,
    pub src_checking: &'static str,
    pub dst_ready: &'static str,
    pub dst_unavailable: &'static str,
    pub dst_hint_connect: &'static str,
    pub dst_free_prefix: &'static str,
    pub dst_unknown_space: &'static str,
    pub dst_unmounted_gauge: &'static str,
    pub action_sync: &'static str,
    pub action_preview: &'static str,
    pub action_playlists: &'static str,
    pub tag_dry_run: &'static str,
    pub tag_done: &'static str,
    pub space_ok_tag: &'static str,
    pub file_label: &'static str,
    pub scanning_files: &'static str,
    pub idle: &'static str,
    pub no_changes_yet: &'static str,
    pub badge_new: &'static str,
    pub badge_update: &'static str,
    pub badge_delete: &'static str,

    // ── TUI Dispositivos ─────────────────────────────────────────────────────
    pub tbl_dev: &'static str,
    pub tbl_label: &'static str,
    pub tbl_uuid: &'static str,
    pub tbl_transp: &'static str,
    pub tbl_size: &'static str,
    pub tbl_free: &'static str,
    pub tbl_mount: &'static str,
    pub dev_only_removable: &'static str,
    pub dev_show_all: &'static str,
    pub card_smb_source: &'static str,
    pub smb_mounted: &'static str,
    pub smb_mounted_hint: &'static str,
    pub smb_disconnected: &'static str,
    pub smb_disconnected_hint: &'static str,
    pub no_active_profile: &'static str,

    // ── TUI Estadísticas ─────────────────────────────────────────────────────
    pub target_dest: &'static str,
    pub target_src: &'static str,
    pub stat_target: &'static str,
    pub stat_path: &'static str,
    pub stat_tracks: &'static str,
    pub stat_artists: &'static str,
    pub stat_albums: &'static str,
    pub stat_size: &'static str,
    pub stat_playlists: &'static str,
    pub stat_current_target: &'static str,
    pub stat_empty_hint: &'static str,
    pub card_library_summary: &'static str,
    pub card_audio_formats: &'static str,
    pub no_data_yet: &'static str,
    pub card_top_artists: &'static str,
    pub tbl_artist: &'static str,
    pub tbl_albums: &'static str,
    pub tbl_tracks: &'static str,

    // ── TUI Perfiles ─────────────────────────────────────────────────────────
    pub card_profiles: &'static str,
    pub card_profile_inspector: &'static str,
    pub prof_label: &'static str,
    pub prof_source: &'static str,
    pub prof_dest: &'static str,
    pub prof_playlist_opts_title: &'static str,
    pub prof_keys_hint: &'static str,
    pub no_profiles: &'static str,
    pub yes: &'static str,
    pub no: &'static str,

    // ── TUI Pie y Ayuda ──────────────────────────────────────────────────────
    pub footer_view: &'static str,
    pub footer_theme: &'static str,
    pub footer_accent: &'static str,
    pub footer_lang: &'static str,
    pub footer_profile: &'static str,
    pub footer_help: &'static str,
    pub footer_quit: &'static str,
    pub help_title: &'static str,
    pub help_heading: &'static str,
    pub help_general: &'static str,
    pub help_tabs: &'static str,
    pub help_profile_key: &'static str,
    pub help_theme_accent: &'static str,
    pub help_lang_key: &'static str,
    pub help_cancel: &'static str,
    pub help_toggle: &'static str,
    pub help_quit: &'static str,
    pub help_sync_section: &'static str,
    pub help_sync_toggles: &'static str,
    pub help_sync_run: &'static str,
    pub help_sync_preview: &'static str,
    pub help_sync_playlists: &'static str,
    pub help_sync_refresh: &'static str,
    pub help_dev_stats_section: &'static str,
    pub help_dev_keys: &'static str,
    pub help_stats_keys: &'static str,
}

static ES: Strings = Strings {
    cli_manual_tag: "(Manual)",
    cli_manual_path: "Ruta manual",
    cli_profile_label: "Perfil: ",
    cli_source_label: "Origen: ",
    cli_dest_label: "Destino:",
    cli_checking_space: "🔎 Verificando cambios pendientes y espacio en destino...",
    cli_dry_run_banner: "⚠️  Ejecutando en MODO SIMULACIÓN (--dry-run). No se modificará el destino.",
    cli_playlists_skipped_dry_run: "ℹ️  Las playlists no se escriben en modo simulación.",
    cli_group_added: "Nuevos",
    cli_group_updated: "Actualizados",
    cli_group_deleted: "Borrados",
    cli_playlists_dry_run_note: "(Simulación: no se escribieron archivos)",
    cli_tag_all: "GLOBAL ",
    cli_tag_artist: "ARTISTA",
    cli_tag_album: "ÁLBUM  ",
    cli_tracks_word: "pistas",
    cli_devices_all: "todos",
    cli_devices_removable: "extraíbles",
    cli_devices_none: "  (No se detectaron dispositivos extraíbles. Usa --all para ver discos internos.)",
    cli_col_device: "DISPOSITIVO",
    cli_col_label: "ETIQUETA",
    cli_col_uuid: "UUID",
    cli_col_size: "TAMAÑO",
    cli_col_free: "LIBRE",
    cli_col_mount: "MONTAJE",
    cli_not_mounted: "(no montado)",
    cli_local_available: "✅ disponible",
    cli_local_not_found: "❌ no encontrado",
    cli_format_distribution: "\nDistribución por formato:",
    cli_top_artists: "\nTop 15 artistas por tamaño:",
    cli_col_artist: "ARTISTA",
    cli_col_albums: "ÁLBUMES",
    cli_col_tracks: "PISTAS",
    cli_cfg_saved: "guardado",
    cli_cfg_unsaved: "por defecto sin guardar",
    cli_profile_active_tag: " [activo]",
    cli_serialize_err: "Error serializando perfil",

    tab_sync: "1 Sincronización",
    tab_devices: "2 Dispositivos",
    tab_stats: "3 Estadísticas",
    tab_profiles: "4 Perfiles",
    job_sync: "Sincronizando",
    job_preview: "Simulando",
    job_playlists: "Generando playlists",
    job_scan_stats: "Escaneando biblioteca",
    job_mount: "Montando recurso",

    tui_ready: "Listo. Pulsa ? para ver los atajos.",
    tui_busy_cancel_hint: "Ya hay una tarea en ejecución. Pulsa 'c' para cancelar.",
    tui_no_valid_profile: "No hay un perfil activo válido.",
    tui_running_dry_run: "Ejecutando simulación (--dry-run)...",
    tui_running_sync: "Sincronizando biblioteca con rsync...",
    tui_busy: "Ya hay una tarea en ejecución.",
    tui_dest_unavailable: "Destino no disponible. Conecta y refresca primero ('r').",
    tui_generating_playlists: "Generando listas M3U/M3U8...",
    tui_target_unaccessible: "La ruta seleccionada no está montada o accesible.",
    tui_local_profile_not_smb: "El perfil activo usa una ruta local, no SMB.",
    tui_sync_cancelled: "Sincronización cancelada por el usuario.",
    tui_cancelling: "Cancelando tarea en curso...",
    tui_dry_run_on: "Modo simulación (--dry-run) activado.",
    tui_dry_run_off: "Modo simulación desactivado.",
    tui_refreshing_paths: "Refrescando rutas y dispositivos...",
    tui_refreshing_devices: "Refrescando dispositivos lsblk...",

    hdr_theme: "Tema: ",
    hdr_profile: "  Perfil: ",
    card_source: "Origen Musical",
    card_dest: "Destino (SD / DAP)",
    card_modes: "Modos y Acciones",
    card_capacity: "Capacidad Destino",
    card_progress: "Progreso de Transferencia",
    src_connected: "● Conectado ",
    src_unavailable: "● Origen no disponible",
    src_checking: "Verificando...",
    dst_ready: "● Listo ",
    dst_unavailable: "● Destino no detectado",
    dst_hint_connect: "Conecta la Micro SD o pulsa 'r'",
    dst_free_prefix: "Libre: ",
    dst_unknown_space: "Espacio desconocido",
    dst_unmounted_gauge: "Sin destino montado",
    action_sync: " Sincronizar  ",
    action_preview: " Preview  ",
    action_playlists: " Playlists",
    tag_dry_run: "SIMULACIÓN: ",
    tag_done: "COMPLETO: ",
    space_ok_tag: "  [Espacio OK]",
    file_label: "Archivo: ",
    scanning_files: "Escaneando archivos...",
    idle: "En espera",
    no_changes_yet: "Sin cambios registrados todavía. Pulsa 'v' para simular o 's' para sincronizar.",
    badge_new: "+ NUEVO ",
    badge_update: "~ ACTUAL",
    badge_delete: "- BORRAR",

    tbl_dev: "Disp.",
    tbl_label: "Etiqueta",
    tbl_uuid: "UUID",
    tbl_transp: "Transp.",
    tbl_size: "Tamaño",
    tbl_free: "Libre",
    tbl_mount: "Montaje",
    dev_only_removable: "Solo extraíbles",
    dev_show_all: "Mostrar todos",
    card_smb_source: "Recurso SMB / Origen",
    smb_mounted: "SMB Montado: ",
    smb_mounted_hint: "Pulsa 'r' para refrescar o 'u' para intentar montar con gio.",
    smb_disconnected: "SMB Desconectado: ",
    smb_disconnected_hint: "Pulsa 'u' para montar vía gio mount o monta la carpeta en tu gestor de archivos.",
    no_active_profile: "Sin perfil activo",

    target_dest: "Destino (SD)",
    target_src: "Origen (SMB / Local)",
    stat_target: "Objetivo: ",
    stat_path: "  •  Ruta: ",
    stat_tracks: "Pistas: ",
    stat_artists: "   Artistas: ",
    stat_albums: "   Álbumes: ",
    stat_size: "   Tamaño: ",
    stat_playlists: "   Playlists: ",
    stat_current_target: "Objetivo actual: ",
    stat_empty_hint: "Pulsa 'r' o Enter para escanear la biblioteca, o 't' para cambiar Destino/Origen.",
    card_library_summary: "Resumen de Biblioteca ([t] Destino/Origen, [r] Escanear)",
    card_audio_formats: "Formatos de Audio",
    no_data_yet: "Sin datos aún.",
    card_top_artists: "Top Artistas",
    tbl_artist: "Artista",
    tbl_albums: "Álbumes",
    tbl_tracks: "Pistas",

    card_profiles: "Perfiles ([Enter] Activar)",
    card_profile_inspector: "Inspector y Edición de Perfil",
    prof_label: "Perfil: ",
    prof_source: "Origen:  ",
    prof_dest: "Destino: ",
    prof_playlist_opts_title: "Opciones rápidas de Playlists (edición en vivo):",
    prof_keys_hint: "[n] Clonar perfil   [w] Guardar config.toml",
    no_profiles: "No hay perfiles.",
    yes: "Sí",
    no: "No",

    footer_view: "Vista ",
    footer_theme: "Tema ",
    footer_accent: "Acento ",
    footer_lang: "Idioma ",
    footer_profile: "Perfil ",
    footer_help: "Ayuda ",
    footer_quit: "Salir ",
    help_title: " Ayuda (Esc o ? para cerrar) ",
    help_heading: "Atajos de teclado",
    help_general: "Generales:",
    help_tabs: "  Tab / Shift+Tab / 1-4   Cambiar de pestaña",
    help_profile_key: "  p                       Rotar perfil activo",
    help_theme_accent: "  T / A                   Rotar tema (Sistema/Claro/Oscuro) / Acento",
    help_lang_key: "  L                       Rotar idioma (Sistema/Español/English)",
    help_cancel: "  c                       Cancelar tarea en ejecución",
    help_toggle: "  ?                       Mostrar / ocultar esta ayuda",
    help_quit: "  q / Ctrl+C              Salir",
    help_sync_section: "Sincronización (Tab 1):",
    help_sync_toggles: "  d / m / x               Alternar Dry-Run / Playlists / --delete",
    help_sync_run: "  s / Enter               Ejecutar sincronización",
    help_sync_preview: "  v                       Vista previa (--dry-run)",
    help_sync_playlists: "  g                       Generar solo playlists",
    help_sync_refresh: "  r                       Refrescar rutas y SD",
    help_dev_stats_section: "Dispositivos (Tab 2) y Estadísticas (Tab 3):",
    help_dev_keys: "  a / o / u / Enter       Todos / Montar SD / Montar SMB / Asignar",
    help_stats_keys: "  t / r                   Alternar Destino/Origen y escanear",
};

static EN: Strings = Strings {
    cli_manual_tag: "(Manual)",
    cli_manual_path: "Manual path",
    cli_profile_label: "Profile:",
    cli_source_label: "Source: ",
    cli_dest_label: "Dest:   ",
    cli_checking_space: "🔎 Checking pending changes and destination space...",
    cli_dry_run_banner: "⚠️  Running in DRY-RUN MODE (--dry-run). Destination will not be modified.",
    cli_playlists_skipped_dry_run: "ℹ️  Playlists are not written in dry-run mode.",
    cli_group_added: "Added",
    cli_group_updated: "Updated",
    cli_group_deleted: "Deleted",
    cli_playlists_dry_run_note: "(Dry-run: no files were written)",
    cli_tag_all: "ALL    ",
    cli_tag_artist: "ARTIST ",
    cli_tag_album: "ALBUM  ",
    cli_tracks_word: "tracks",
    cli_devices_all: "all",
    cli_devices_removable: "removable",
    cli_devices_none: "  (No removable devices detected. Use --all to show internal drives.)",
    cli_col_device: "DEVICE",
    cli_col_label: "LABEL",
    cli_col_uuid: "UUID",
    cli_col_size: "SIZE",
    cli_col_free: "FREE",
    cli_col_mount: "MOUNT",
    cli_not_mounted: "(not mounted)",
    cli_local_available: "✅ available",
    cli_local_not_found: "❌ not found",
    cli_format_distribution: "\nFormat distribution:",
    cli_top_artists: "\nTop 15 artists by size:",
    cli_col_artist: "ARTIST",
    cli_col_albums: "ALBUMS",
    cli_col_tracks: "TRACKS",
    cli_cfg_saved: "saved",
    cli_cfg_unsaved: "default unsaved",
    cli_profile_active_tag: " [active]",
    cli_serialize_err: "Error serializing profile",

    tab_sync: "1 Sync",
    tab_devices: "2 Devices",
    tab_stats: "3 Stats",
    tab_profiles: "4 Profiles",
    job_sync: "Syncing",
    job_preview: "Simulating",
    job_playlists: "Generating playlists",
    job_scan_stats: "Scanning library",
    job_mount: "Mounting share",

    tui_ready: "Ready. Press ? for shortcuts.",
    tui_busy_cancel_hint: "A task is already running. Press 'c' to cancel.",
    tui_no_valid_profile: "No valid active profile.",
    tui_running_dry_run: "Running dry-run simulation (--dry-run)...",
    tui_running_sync: "Syncing library with rsync...",
    tui_busy: "A task is already running.",
    tui_dest_unavailable: "Destination unavailable. Connect and refresh first ('r').",
    tui_generating_playlists: "Generating M3U/M3U8 playlists...",
    tui_target_unaccessible: "Selected path is not mounted or accessible.",
    tui_local_profile_not_smb: "Active profile uses a local path, not SMB.",
    tui_sync_cancelled: "Sync cancelled by user.",
    tui_cancelling: "Cancelling active task...",
    tui_dry_run_on: "Dry-run mode (--dry-run) enabled.",
    tui_dry_run_off: "Dry-run mode disabled.",
    tui_refreshing_paths: "Refreshing paths and devices...",
    tui_refreshing_devices: "Refreshing lsblk devices...",

    hdr_theme: "Theme: ",
    hdr_profile: "  Profile: ",
    card_source: "Music Source",
    card_dest: "Destination (SD / DAP)",
    card_modes: "Modes & Actions",
    card_capacity: "Destination Capacity",
    card_progress: "Transfer Progress",
    src_connected: "● Connected ",
    src_unavailable: "● Source unavailable",
    src_checking: "Checking...",
    dst_ready: "● Ready ",
    dst_unavailable: "● Destination not detected",
    dst_hint_connect: "Connect Micro SD or press 'r'",
    dst_free_prefix: "Free: ",
    dst_unknown_space: "Unknown space",
    dst_unmounted_gauge: "No destination mounted",
    action_sync: " Sync  ",
    action_preview: " Preview  ",
    action_playlists: " Playlists",
    tag_dry_run: "DRY-RUN: ",
    tag_done: "COMPLETE: ",
    space_ok_tag: "  [Space OK]",
    file_label: "File: ",
    scanning_files: "Scanning files...",
    idle: "Idle",
    no_changes_yet: "No changes recorded yet. Press 'v' to preview or 's' to sync.",
    badge_new: "+ NEW   ",
    badge_update: "~ UPDATE",
    badge_delete: "- DELETE",

    tbl_dev: "Dev.",
    tbl_label: "Label",
    tbl_uuid: "UUID",
    tbl_transp: "Transp.",
    tbl_size: "Size",
    tbl_free: "Free",
    tbl_mount: "Mount",
    dev_only_removable: "Removable only",
    dev_show_all: "Show all",
    card_smb_source: "SMB Share / Source",
    smb_mounted: "SMB Mounted: ",
    smb_mounted_hint: "Press 'r' to refresh or 'u' to try mounting via gio.",
    smb_disconnected: "SMB Disconnected: ",
    smb_disconnected_hint: "Press 'u' to mount via gio mount or mount it in your file manager.",
    no_active_profile: "No active profile",

    target_dest: "Destination (SD)",
    target_src: "Source (SMB / Local)",
    stat_target: "Target: ",
    stat_path: "  •  Path: ",
    stat_tracks: "Tracks: ",
    stat_artists: "   Artists: ",
    stat_albums: "   Albums: ",
    stat_size: "   Size: ",
    stat_playlists: "   Playlists: ",
    stat_current_target: "Current target: ",
    stat_empty_hint: "Press 'r' or Enter to scan library, or 't' to switch Destination/Source.",
    card_library_summary: "Library Summary ([t] Dest/Source, [r] Scan)",
    card_audio_formats: "Audio Formats",
    no_data_yet: "No data yet.",
    card_top_artists: "Top Artists",
    tbl_artist: "Artist",
    tbl_albums: "Albums",
    tbl_tracks: "Tracks",

    card_profiles: "Profiles ([Enter] Activate)",
    card_profile_inspector: "Profile Inspector & Editor",
    prof_label: "Profile: ",
    prof_source: "Source:  ",
    prof_dest: "Dest:    ",
    prof_playlist_opts_title: "Quick Playlist Options (live edit):",
    prof_keys_hint: "[n] Clone profile   [w] Save config.toml",
    no_profiles: "No profiles.",
    yes: "Yes",
    no: "No",

    footer_view: "View ",
    footer_theme: "Theme ",
    footer_accent: "Accent ",
    footer_lang: "Lang ",
    footer_profile: "Profile ",
    footer_help: "Help ",
    footer_quit: "Quit ",
    help_title: " Help (Esc or ? to close) ",
    help_heading: "Keyboard shortcuts",
    help_general: "General:",
    help_tabs: "  Tab / Shift+Tab / 1-4   Switch tabs",
    help_profile_key: "  p                       Cycle active profile",
    help_theme_accent: "  T / A                   Cycle theme (System/Light/Dark) / Accent",
    help_lang_key: "  L                       Cycle language (System/Español/English)",
    help_cancel: "  c                       Cancel running task",
    help_toggle: "  ?                       Show / hide this help",
    help_quit: "  q / Ctrl+C              Quit",
    help_sync_section: "Sync (Tab 1):",
    help_sync_toggles: "  d / m / x               Toggle Dry-Run / Playlists / --delete",
    help_sync_run: "  s / Enter               Run sync",
    help_sync_preview: "  v                       Preview (--dry-run)",
    help_sync_playlists: "  g                       Generate playlists only",
    help_sync_refresh: "  r                       Refresh paths & SD",
    help_dev_stats_section: "Devices (Tab 2) & Stats (Tab 3):",
    help_dev_keys: "  a / o / u / Enter       All / Mount SD / Mount SMB / Assign",
    help_stats_keys: "  t / r                   Toggle Dest/Source and scan",
};

pub fn strings(lang: Language) -> &'static Strings {
    match lang {
        Language::Es => &ES,
        Language::En => &EN,
    }
}

pub fn yes_no(lang: Language, val: bool) -> &'static str {
    let s = strings(lang);
    if val { s.yes } else { s.no }
}

// ── Helpers CLI ──────────────────────────────────────────────────────────────

pub fn cli_space_line(lang: Language, avail: &str, total: &str, used_pct: f32) -> String {
    match lang {
        Language::Es => format!("Espacio: {avail} libres de {total} ({used_pct:.1}% usado)"),
        Language::En => format!("Space:   {avail} free of {total} ({used_pct:.1}% used)"),
    }
}

pub fn cli_low_space_warn(lang: Language, needed: &str, margin: &str) -> String {
    match lang {
        Language::Es => format!(
            "⚠️  Advertencia: espacio ajustado tras copiar {needed} (margen restante: {margin})."
        ),
        Language::En => {
            format!("⚠️  Warning: tight space after copying {needed} (remaining margin: {margin}).")
        }
    }
}

pub fn cli_insufficient_force(lang: Language, deficit: &str) -> String {
    match lang {
        Language::Es => {
            format!("⚠️  Espacio insuficiente (faltan {deficit}), continuando por --force...")
        }
        Language::En => {
            format!("⚠️  Insufficient space (short by {deficit}), continuing due to --force...")
        }
    }
}

pub fn cli_delete_warn(lang: Language, dir: &str) -> String {
    match lang {
        Language::Es => format!(
            "⚠️  --delete activo: los archivos ausentes en origen se eliminarán del destino (conservando {dir}/)."
        ),
        Language::En => format!(
            "⚠️  --delete active: files missing in source will be deleted from destination (keeping {dir}/)."
        ),
    }
}

pub fn cli_sync_summary(
    lang: Language,
    added: usize,
    added_bytes: &str,
    updated: usize,
    updated_bytes: &str,
    deleted: usize,
    duration: &str,
) -> String {
    match lang {
        Language::Es => format!(
            "Resumen: +{added} nuevos ({added_bytes}) | ~{updated} actualizados ({updated_bytes}) | -{deleted} borrados | {duration}"
        ),
        Language::En => format!(
            "Summary: +{added} added ({added_bytes}) | ~{updated} updated ({updated_bytes}) | -{deleted} deleted | {duration}"
        ),
    }
}

pub fn cli_generating_playlists_dir(lang: Language, ext_upper: &str, dir: &str) -> String {
    match lang {
        Language::Es => format!("🎵 Generando listas {ext_upper} en {dir}/..."),
        Language::En => format!("🎵 Generating {ext_upper} playlists in {dir}/..."),
    }
}

pub fn cli_playlists_done(lang: Language, count: usize, tracks: usize, removed: usize) -> String {
    match lang {
        Language::Es => format!(
            "✅ {count} listas generadas ({tracks} pistas indexadas, {removed} listas anteriores limpiadas)."
        ),
        Language::En => format!(
            "✅ {count} playlists generated ({tracks} tracks indexed, {removed} old playlists cleaned)."
        ),
    }
}

pub fn cli_preview_header(lang: Language, profile: &str) -> String {
    match lang {
        Language::Es => format!("Vista previa (simulación) — perfil '{profile}'"),
        Language::En => format!("Preview (dry-run) — profile '{profile}'"),
    }
}

pub fn cli_more_files(lang: Language, count: usize) -> String {
    match lang {
        Language::Es => format!("  ... y {count} archivos más"),
        Language::En => format!("  ... and {count} more files"),
    }
}

pub fn cli_preview_total(
    lang: Language,
    total_bytes: &str,
    added: usize,
    updated: usize,
    deleted: usize,
    duration: &str,
) -> String {
    match lang {
        Language::Es => format!(
            "Total estimado a transferir: {total_bytes} ({added} nuevos, {updated} actualizados, {deleted} borrados) en {duration}"
        ),
        Language::En => format!(
            "Estimated transfer total: {total_bytes} ({added} added, {updated} updated, {deleted} deleted) in {duration}"
        ),
    }
}

pub fn cli_space_ok(lang: Language, avail: &str, needed: &str) -> String {
    match lang {
        Language::Es => {
            format!("✅ Espacio disponible suficiente: {avail} libres (requerido {needed}).")
        }
        Language::En => {
            format!("✅ Enough free space: {avail} available (required {needed}).")
        }
    }
}

pub fn cli_space_low(lang: Language, margin: &str, needed: &str) -> String {
    match lang {
        Language::Es => {
            format!("⚠️  Espacio ajustado: quedarían {margin} libres después de copiar {needed}.")
        }
        Language::En => {
            format!("⚠️  Tight space: {margin} would remain free after copying {needed}.")
        }
    }
}

pub fn cli_space_insufficient(lang: Language, deficit: &str, avail: &str, needed: &str) -> String {
    match lang {
        Language::Es => {
            format!(
                "❌ Espacio insuficiente: faltan {deficit} (disponible {avail}, requerido {needed})."
            )
        }
        Language::En => {
            format!(
                "❌ Insufficient space: short by {deficit} (available {avail}, required {needed})."
            )
        }
    }
}

pub fn cli_playlists_cmd_banner(
    lang: Language,
    ext_upper: &str,
    dst: &str,
    desc: &str,
    profile: &str,
) -> String {
    match lang {
        Language::Es => {
            format!("Generando listas {ext_upper} en {dst} ({desc}, perfil '{profile}')...")
        }
        Language::En => {
            format!("Generating {ext_upper} playlists in {dst} ({desc}, profile '{profile}')...")
        }
    }
}

pub fn cli_playlists_summary_line(
    lang: Language,
    dir: &str,
    tracks: usize,
    total: usize,
    all: usize,
    artist: usize,
    album: usize,
) -> String {
    match lang {
        Language::Es => format!(
            "Carpeta: {dir} | Pistas indexadas: {tracks} | Listas: {total} (Global: {all}, Artista: {artist}, Álbum: {album})"
        ),
        Language::En => format!(
            "Folder: {dir} | Indexed tracks: {tracks} | Playlists: {total} (All: {all}, Artist: {artist}, Album: {album})"
        ),
    }
}

pub fn cli_more_playlists(lang: Language, count: usize) -> String {
    match lang {
        Language::Es => format!("  ... y {count} listas más"),
        Language::En => format!("  ... and {count} more playlists"),
    }
}

pub fn cli_devices_heading(lang: Language, filter: &str) -> String {
    match lang {
        Language::Es => format!("Dispositivos de almacenamiento ({filter}):"),
        Language::En => format!("Storage devices ({filter}):"),
    }
}

pub fn cli_source_status_heading(lang: Language, profile: &str) -> String {
    match lang {
        Language::Es => format!("\nEstado de origen del perfil '{profile}':"),
        Language::En => format!("\nSource status for profile '{profile}':"),
    }
}

pub fn cli_smb_mounted_line(
    lang: Language,
    server: &str,
    share: &str,
    method: &str,
    path: &str,
) -> String {
    match lang {
        Language::Es => format!("  ✅ SMB //{server}/{share} montado vía {method} en {path}"),
        Language::En => format!("  ✅ SMB //{server}/{share} mounted via {method} at {path}"),
    }
}

pub fn cli_smb_not_mounted_line(lang: Language, server: &str, share: &str) -> String {
    match lang {
        Language::Es => format!("  ⚠️  SMB //{server}/{share} no está montado actualmente."),
        Language::En => format!("  ⚠️  SMB //{server}/{share} is not currently mounted."),
    }
}

pub fn cli_configured_dest(lang: Language, profile: &str, uuid: &str, label: &str) -> String {
    match lang {
        Language::Es => {
            format!("Destino configurado en '{profile}': UUID={uuid}, Etiqueta={label}")
        }
        Language::En => {
            format!("Configured destination in '{profile}': UUID={uuid}, Label={label}")
        }
    }
}

pub fn cli_scanning_library(lang: Language, root: &str, profile: &str) -> String {
    match lang {
        Language::Es => format!("Escaneando biblioteca en {root} (perfil '{profile}')..."),
        Language::En => format!("Scanning library at {root} (profile '{profile}')..."),
    }
}

pub fn cli_stats_summary(
    lang: Language,
    tracks: usize,
    artists: usize,
    albums: usize,
    size: &str,
    playlists: usize,
) -> String {
    match lang {
        Language::Es => format!(
            "Pistas: {tracks} | Artistas: {artists} | Álbumes: {albums} | Tamaño: {size} | Playlists: {playlists}"
        ),
        Language::En => format!(
            "Tracks: {tracks} | Artists: {artists} | Albums: {albums} | Size: {size} | Playlists: {playlists}"
        ),
    }
}

pub fn cli_cfg_file_line(lang: Language, path: &str, state: &str) -> String {
    match lang {
        Language::Es => format!("Archivo de configuración: {path} ({state})"),
        Language::En => format!("Config file: {path} ({state})"),
    }
}

pub fn cli_profile_detail_header(lang: Language, name: &str, active: &str, path: &str) -> String {
    match lang {
        Language::Es => format!("Perfil '{name}'{active} ({path}):"),
        Language::En => format!("Profile '{name}'{active} ({path}):"),
    }
}

pub fn cli_profile_switched(lang: Language, name: &str, path: &str) -> String {
    match lang {
        Language::Es => format!("✅ Perfil activo cambiado a '{name}' en {path}"),
        Language::En => format!("✅ Active profile switched to '{name}' at {path}"),
    }
}

pub fn cli_init_exists_err(lang: Language, path: &str) -> String {
    match lang {
        Language::Es => {
            format!("El archivo {path} ya existe. Usa --force si deseas sobrescribirlo.")
        }
        Language::En => format!("File {path} already exists. Use --force to overwrite it."),
    }
}

pub fn cli_init_written(lang: Language, path: &str) -> String {
    match lang {
        Language::Es => format!("✅ Configuración inicial escrita en {path}"),
        Language::En => format!("✅ Initial config written to {path}"),
    }
}

// ── Helpers TUI ──────────────────────────────────────────────────────────────

pub fn tui_scanning_path(lang: Language, path: &str) -> String {
    match lang {
        Language::Es => format!("Escaneando {path}..."),
        Language::En => format!("Scanning {path}..."),
    }
}

pub fn tui_mounting_smb(lang: Language, server: &str, share: &str) -> String {
    match lang {
        Language::Es => format!("Montando //{server}/{share} con gio..."),
        Language::En => format!("Mounting //{server}/{share} via gio..."),
    }
}

pub fn tui_mounted_smb(lang: Language, server: &str, share: &str) -> String {
    match lang {
        Language::Es => format!("Recurso //{server}/{share} montado."),
        Language::En => format!("Share //{server}/{share} mounted."),
    }
}

pub fn tui_already_mounted(lang: Language, dev_name: &str) -> String {
    match lang {
        Language::Es => format!("{dev_name} ya está montado."),
        Language::En => format!("{dev_name} is already mounted."),
    }
}

pub fn tui_mounting_device(lang: Language, dev_path: &str) -> String {
    match lang {
        Language::Es => format!("Montando {dev_path}..."),
        Language::En => format!("Mounting {dev_path}..."),
    }
}

pub fn tui_err_saving_cfg(lang: Language, err: &str) -> String {
    match lang {
        Language::Es => format!("Error guardando config: {err}"),
        Language::En => format!("Error saving config: {err}"),
    }
}

pub fn tui_device_assigned(lang: Language, dev: &str, profile: &str) -> String {
    match lang {
        Language::Es => format!("Dispositivo '{dev}' asignado al perfil '{profile}'."),
        Language::En => format!("Device '{dev}' assigned to profile '{profile}'."),
    }
}

pub fn tui_dry_run_summary(
    lang: Language,
    added: usize,
    updated: usize,
    deleted: usize,
    bytes: &str,
) -> String {
    match lang {
        Language::Es => {
            format!(
                "Simulación lista: +{added} nuevos, ~{updated} act., -{deleted} borrados ({bytes})."
            )
        }
        Language::En => {
            format!("Dry-run ready: +{added} added, ~{updated} upd., -{deleted} del. ({bytes}).")
        }
    }
}

pub fn tui_sync_done_summary(
    lang: Language,
    duration: &str,
    added: usize,
    updated: usize,
    deleted: usize,
) -> String {
    match lang {
        Language::Es => format!(
            "Sincronización completa en {duration}: +{added} nuevos, ~{updated} act., -{deleted} borrados."
        ),
        Language::En => format!(
            "Sync completed in {duration}: +{added} added, ~{updated} upd., -{deleted} del."
        ),
    }
}

pub fn tui_sync_with_playlists(lang: Language, summary: &str, count: usize) -> String {
    match lang {
        Language::Es => format!("{summary} {count} listas generadas."),
        Language::En => format!("{summary} {count} playlists generated."),
    }
}

pub fn tui_sync_playlists_err(lang: Language, summary: &str, err: &str) -> String {
    match lang {
        Language::Es => format!("{summary} Error playlists: {err}"),
        Language::En => format!("{summary} Playlist error: {err}"),
    }
}

pub fn tui_rsync_err(lang: Language, err: &str) -> String {
    match lang {
        Language::Es => format!("Error en rsync: {err}"),
        Language::En => format!("Rsync error: {err}"),
    }
}

pub fn tui_playlists_processed(lang: Language, count: usize, tracks: usize) -> String {
    match lang {
        Language::Es => format!("{count} playlists procesadas ({tracks} pistas)."),
        Language::En => format!("{count} playlists processed ({tracks} tracks)."),
    }
}

pub fn tui_playlists_err(lang: Language, err: &str) -> String {
    match lang {
        Language::Es => format!("Error generando playlists: {err}"),
        Language::En => format!("Error generating playlists: {err}"),
    }
}

pub fn tui_scan_done(lang: Language, tracks: usize, bytes: &str) -> String {
    match lang {
        Language::Es => format!("Escaneo completo: {tracks} pistas en {bytes}."),
        Language::En => format!("Scan complete: {tracks} tracks in {bytes}."),
    }
}

pub fn tui_scan_err(lang: Language, err: &str) -> String {
    match lang {
        Language::Es => format!("Error escaneando biblioteca: {err}"),
        Language::En => format!("Error scanning library: {err}"),
    }
}

pub fn tui_mount_err(lang: Language, err: &str) -> String {
    match lang {
        Language::Es => format!("Error al montar: {err}"),
        Language::En => format!("Mount error: {err}"),
    }
}

pub fn tui_theme_save_err(lang: Language, label: &str, err: &str) -> String {
    match lang {
        Language::Es => format!("Tema {label} (error al guardar: {err})"),
        Language::En => format!("Theme {label} (save error: {err})"),
    }
}

pub fn tui_theme_changed(lang: Language, label: &str) -> String {
    match lang {
        Language::Es => format!("Tema cambiado a {label}."),
        Language::En => format!("Theme changed to {label}."),
    }
}

pub fn tui_accent_save_err(lang: Language, label: &str, err: &str) -> String {
    match lang {
        Language::Es => format!("Acento {label} (error al guardar: {err})"),
        Language::En => format!("Accent {label} (save error: {err})"),
    }
}

pub fn tui_accent_changed(lang: Language, label: &str, hex: &str) -> String {
    match lang {
        Language::Es => format!("Color de acento: {label} ({hex})."),
        Language::En => format!("Accent color: {label} ({hex})."),
    }
}

pub fn tui_lang_save_err(lang: Language, label: &str, err: &str) -> String {
    match lang {
        Language::Es => format!("Idioma {label} (error al guardar: {err})"),
        Language::En => format!("Language {label} (save error: {err})"),
    }
}

pub fn tui_lang_changed(lang: Language, label: &str) -> String {
    match lang {
        Language::Es => format!("Idioma cambiado a {label}."),
        Language::En => format!("Language changed to {label}."),
    }
}

pub fn tui_profile_activated(lang: Language, name: &str) -> String {
    match lang {
        Language::Es => format!("Perfil activo: '{name}'."),
        Language::En => format!("Active profile: '{name}'."),
    }
}

pub fn tui_format_changed(lang: Language, ext: &str) -> String {
    match lang {
        Language::Es => format!("Formato cambiado a .{ext} (pulsa 'w' para guardar)."),
        Language::En => format!("Format changed to .{ext} (press 'w' to save)."),
    }
}

pub fn tui_copy_of(lang: Language, base: &str) -> String {
    match lang {
        Language::Es => format!("Copia de {base}"),
        Language::En => format!("Copy of {base}"),
    }
}

pub fn tui_profile_created(lang: Language, name: &str) -> String {
    match lang {
        Language::Es => format!("Perfil '{name}' creado (pulsa 'w' para guardar)."),
        Language::En => format!("Profile '{name}' created (press 'w' to save)."),
    }
}

pub fn tui_cfg_save_err(lang: Language, path: &str, err: &str) -> String {
    match lang {
        Language::Es => format!("Error guardando {path}: {err}"),
        Language::En => format!("Error saving {path}: {err}"),
    }
}

pub fn tui_cfg_saved(lang: Language, path: &str) -> String {
    match lang {
        Language::Es => format!("Configuración guardada en {path}"),
        Language::En => format!("Configuration saved to {path}"),
    }
}

pub fn tui_space_used_suffix(lang: Language, total: &str, pct: f32) -> String {
    match lang {
        Language::Es => format!(" / {total} ({pct:.1}% usado)"),
        Language::En => format!(" / {total} ({pct:.1}% used)"),
    }
}

pub fn tui_space_gauge_label(lang: Language, avail: &str, total: &str) -> String {
    match lang {
        Language::Es => format!("{avail} libres / {total}"),
        Language::En => format!("{avail} free / {total}"),
    }
}

pub fn tui_report_counts(
    lang: Language,
    added: usize,
    added_bytes: &str,
    updated: usize,
    updated_bytes: &str,
    deleted: usize,
    duration: &str,
) -> String {
    match lang {
        Language::Es => format!(
            "+{added} nuevos ({added_bytes})  ~{updated} act. ({updated_bytes})  -{deleted} borrados  ({duration})"
        ),
        Language::En => format!(
            "+{added} added ({added_bytes})  ~{updated} upd. ({updated_bytes})  -{deleted} del.  ({duration})"
        ),
    }
}

pub fn tui_low_space_tag(lang: Language, margin: &str) -> String {
    match lang {
        Language::Es => format!("  [Espacio justo: {margin}]"),
        Language::En => format!("  [Tight space: {margin}]"),
    }
}

pub fn tui_short_space_tag(lang: Language, deficit: &str) -> String {
    match lang {
        Language::Es => format!("  [Faltan {deficit}]"),
        Language::En => format!("  [Short by {deficit}]"),
    }
}

pub fn tui_changes_title(lang: Language, total: usize) -> String {
    match lang {
        Language::Es => format!("Cambios ({total}) — j/k para desplazar"),
        Language::En => format!("Changes ({total}) — j/k to scroll"),
    }
}

pub fn tui_devices_title(lang: Language, count: usize, filter_btn: &str) -> String {
    match lang {
        Language::Es => {
            format!(
                "Dispositivos ({count}) — [a] {filter_btn} | [o] Montar | [Enter] Asignar al perfil"
            )
        }
        Language::En => {
            format!("Devices ({count}) — [a] {filter_btn} | [o] Mount | [Enter] Assign to profile")
        }
    }
}

pub fn tui_local_source_line(lang: Language, path: &str) -> String {
    match lang {
        Language::Es => format!("Origen local configurado: {path}"),
        Language::En => format!("Configured local source: {path}"),
    }
}

pub fn tui_device_spec(lang: Language, uuid: &str, label: &str, fallback: &str) -> String {
    match lang {
        Language::Es => format!("Dispositivo UUID={uuid}, Etiqueta={label}, Fallback={fallback}"),
        Language::En => format!("Device UUID={uuid}, Label={label}, Fallback={fallback}"),
    }
}

pub fn tui_path_spec(lang: Language, path: &str) -> String {
    match lang {
        Language::Es => format!("Ruta: {path}"),
        Language::En => format!("Path: {path}"),
    }
}

pub fn tui_playlist_fmt_line(lang: Language, ext: &str, extm3u: &str) -> String {
    match lang {
        Language::Es => format!("  [f] Formato: .{ext}   [e] #EXTM3U: {extm3u}"),
        Language::En => format!("  [f] Format: .{ext}   [e] #EXTM3U: {extm3u}"),
    }
}

pub fn tui_playlist_toggles_line(lang: Language, artist: &str, album: &str, all: &str) -> String {
    match lang {
        Language::Es => format!("  [1] Artista: {artist}   [2] Álbum: {album}   [3] Global: {all}"),
        Language::En => format!("  [1] Artist: {artist}   [2] Album: {album}   [3] All: {all}"),
    }
}

pub fn tui_playlist_dir_line(lang: Language, dir: &str, prefix: &str) -> String {
    match lang {
        Language::Es => format!("  Carpeta: {dir}/   Prefijo relativo: '{prefix}'"),
        Language::En => format!("  Folder: {dir}/   Relative prefix: '{prefix}'"),
    }
}

pub fn tui_file_line(lang: Language, path: &str) -> String {
    match lang {
        Language::Es => format!("Archivo: {path}"),
        Language::En => format!("File: {path}"),
    }
}
