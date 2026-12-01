//! Cadenas localizadas (Español / Inglés) para `mixtape-gui`.

use mixtape_core::i18n::Language;

pub struct Strings {
    pub subtitle: &'static str,
    pub config_label: &'static str,

    // Navegación
    pub nav_sync: &'static str,
    pub nav_devices: &'static str,
    pub nav_library: &'static str,
    pub nav_profiles: &'static str,
    pub nav_settings: &'static str,

    // Barra superior y trabajos activos
    pub profile_label: &'static str,
    pub refresh_btn: &'static str,
    pub cancel_btn: &'static str,
    pub job_sync: &'static str,
    pub job_preview: &'static str,
    pub job_playlists: &'static str,
    pub job_scan: &'static str,
    pub job_mount: &'static str,

    // Vista Sync
    pub source_heading: &'static str,
    pub disconnected: &'static str,
    pub source_not_mounted: &'static str,
    pub mount_smb_btn: &'static str,
    pub dest_heading: &'static str,
    pub not_detected: &'static str,
    pub connect_sd_hint: &'static str,
    pub dry_run_chk: &'static str,
    pub playlists_chk: &'static str,
    pub delete_chk: &'static str,
    pub delete_warn_badge: &'static str,
    pub simulate_btn: &'static str,
    pub sync_now_btn: &'static str,
    pub preview_btn: &'static str,
    pub playlists_only_btn: &'static str,
    pub progress_heading: &'static str,
    pub scanning_files: &'static str,
    pub cancelled: &'static str,
    pub preview_finished: &'static str,
    pub sync_finished: &'static str,
    pub waiting: &'static str,
    pub filter_all: &'static str,
    pub filter_added: &'static str,
    pub filter_updated: &'static str,
    pub filter_deleted: &'static str,
    pub no_changes_yet: &'static str,
    pub kind_global: &'static str,
    pub kind_artist: &'static str,
    pub kind_album: &'static str,

    // Vista Dispositivos
    pub devices_heading: &'static str,
    pub show_all_disks: &'static str,
    pub detect_btn: &'static str,
    pub no_removable_devices: &'static str,
    pub not_mounted: &'static str,
    pub use_as_dest_btn: &'static str,
    pub mount_btn: &'static str,
    pub smb_heading: &'static str,
    pub mounted: &'static str,
    pub unmounted: &'static str,
    pub local_source_prefix: &'static str,

    // Vista Biblioteca
    pub library_heading: &'static str,
    pub scan_dest_btn: &'static str,
    pub scan_source_btn: &'static str,
    pub kpi_tracks: &'static str,
    pub kpi_artists: &'static str,
    pub kpi_albums: &'static str,
    pub kpi_size: &'static str,
    pub kpi_playlists: &'static str,
    pub scan_hint: &'static str,
    pub format_dist_heading: &'static str,
    pub top_artists_heading: &'static str,

    // Vista Perfiles
    pub saved_profiles_heading: &'static str,
    pub activate_btn: &'static str,
    pub create_duplicate_heading: &'static str,
    pub create_btn: &'static str,
    pub duplicate_btn: &'static str,
    pub delete_btn: &'static str,
    pub save_config_btn: &'static str,
    pub description_label: &'static str,
    pub source_section: &'static str,
    pub dest_section: &'static str,
    pub smb_network: &'static str,
    pub local_path: &'static str,
    pub server_label: &'static str,
    pub share_label: &'static str,
    pub subpath_label: &'static str,
    pub auto_mount_chk: &'static str,
    pub source_path_label: &'static str,
    pub device_uuid_label: &'static str,
    pub direct_path_label: &'static str,
    pub label_field: &'static str,
    pub fallback_field: &'static str,
    pub dest_path_label: &'static str,
    pub update_only_chk: &'static str,
    pub excludes_label: &'static str,
    pub enabled_chk: &'static str,
    pub artist_chk: &'static str,
    pub album_chk: &'static str,
    pub global_chk: &'static str,
    pub clean_prev_chk: &'static str,
    pub folder_label: &'static str,
    pub prefix_label: &'static str,
    pub global_name_label: &'static str,
    pub extensions_label: &'static str,

    // Vista Ajustes
    pub lang_heading: &'static str,
    pub lang_system_title: &'static str,
    pub lang_system_desc: &'static str,
    pub lang_es_title: &'static str,
    pub lang_es_desc: &'static str,
    pub lang_en_title: &'static str,
    pub lang_en_desc: &'static str,
    pub theme_heading: &'static str,
    pub detect_now_btn: &'static str,
    pub theme_system_title: &'static str,
    pub theme_system_desc: &'static str,
    pub theme_light_title: &'static str,
    pub theme_light_desc: &'static str,
    pub theme_dark_title: &'static str,
    pub theme_dark_desc: &'static str,
    pub active_badge: &'static str,
    pub accent_heading: &'static str,
    pub custom_color_label: &'static str,
    pub custom_color_tooltip: &'static str,
    pub preview_heading: &'static str,
    pub preview_connected: &'static str,
    pub preview_low_space: &'static str,
    pub preview_error: &'static str,

    // Mensajes cortos de estado / toasts
    pub toast_refreshing: &'static str,
    pub toast_no_active_profile: &'static str,
    pub toast_dest_disconnected: &'static str,
    pub toast_sync_cancelled: &'static str,
    pub toast_enter_profile_name: &'static str,
}

const ES: Strings = Strings {
    subtitle: "Sincronizador de Música",
    config_label: "Configuración:",

    nav_sync: "Sincronización",
    nav_devices: "Dispositivos",
    nav_library: "Biblioteca",
    nav_profiles: "Perfiles",
    nav_settings: "Ajustes",

    profile_label: "Perfil:",
    refresh_btn: "↻ Refrescar",
    cancel_btn: "Cancelar",
    job_sync: "Sincronizando...",
    job_preview: "Simulando...",
    job_playlists: "Generando playlists...",
    job_scan: "Escaneando biblioteca...",
    job_mount: "Montando recurso...",

    source_heading: "Origen Musical",
    disconnected: "Desconectado",
    source_not_mounted: "Recurso no montado todavía.",
    mount_smb_btn: "Montar SMB (gio)",
    dest_heading: "Destino (Micro SD / DAP)",
    not_detected: "No detectado",
    connect_sd_hint: "Conecta tu Micro SD para continuar.",
    dry_run_chk: "Simulación (--dry-run)",
    playlists_chk: "Generar Playlists M3U/M3U8",
    delete_chk: "Espejo (--delete)",
    delete_warn_badge: "Borra archivos ausentes en origen",
    simulate_btn: "Simular Sincronización",
    sync_now_btn: "Sincronizar Ahora",
    preview_btn: "Vista Previa",
    playlists_only_btn: "Solo Playlists",
    progress_heading: "Estado y Progreso",
    scanning_files: "Escaneando archivos...",
    cancelled: "Cancelado",
    preview_finished: "Simulación finalizada",
    sync_finished: "Sincronización finalizada",
    waiting: "En espera",
    filter_all: "Todos",
    filter_added: "Nuevos",
    filter_updated: "Actualizados",
    filter_deleted: "Borrados",
    no_changes_yet: "No hay cambios en esta vista todavía.",
    kind_global: "GLOBAL",
    kind_artist: "ARTISTA",
    kind_album: "ÁLBUM",

    devices_heading: "Dispositivos de Almacenamiento (lsblk)",
    show_all_disks: "Mostrar todos los discos",
    detect_btn: "↻ Detectar",
    no_removable_devices: "No se detectaron dispositivos extraíbles. Activa 'Mostrar todos los discos' para ver particiones internas.",
    not_mounted: "No montado",
    use_as_dest_btn: "Usar como destino",
    mount_btn: "Montar",
    smb_heading: "Recurso de Red SMB del Perfil Activo",
    mounted: "Montado",
    unmounted: "Sin montar",
    local_source_prefix: "Origen local:",

    library_heading: "Análisis de Biblioteca",
    scan_dest_btn: "Escanear Destino (SD)",
    scan_source_btn: "Escanear Origen",
    kpi_tracks: "Pistas",
    kpi_artists: "Artistas",
    kpi_albums: "Álbumes",
    kpi_size: "Tamaño",
    kpi_playlists: "Playlists",
    scan_hint: "Pulsa 'Escanear Destino (SD)' o 'Escanear Origen' para indexar pistas y formatos.",
    format_dist_heading: "Distribución por Formato",
    top_artists_heading: "Top Artistas",

    saved_profiles_heading: "Perfiles Guardados",
    activate_btn: "Activar",
    create_duplicate_heading: "Crear / Duplicar perfil",
    create_btn: "Crear",
    duplicate_btn: "Duplicar seleccionado",
    delete_btn: "Eliminar seleccionado",
    save_config_btn: "Guardar config.toml",
    description_label: "Descripción:",
    source_section: "Origen",
    dest_section: "Destino",
    smb_network: "Red SMB",
    local_path: "Ruta Local",
    server_label: "Servidor:",
    share_label: "Recurso:",
    subpath_label: "Subcarpeta:",
    auto_mount_chk: "Montar automáticamente con gio",
    source_path_label: "Ruta origen:",
    device_uuid_label: "Dispositivo (UUID/Etiqueta)",
    direct_path_label: "Ruta Directa",
    label_field: "Etiqueta:",
    fallback_field: "Fallback:",
    dest_path_label: "Ruta destino:",
    update_only_chk: "Solo actualizar más nuevos (-u)",
    excludes_label: "Exclusiones (separadas por coma):",
    enabled_chk: "Habilitadas",
    artist_chk: "Artista",
    album_chk: "Álbum",
    global_chk: "Global",
    clean_prev_chk: "Limpiar previas",
    folder_label: "Carpeta:",
    prefix_label: "Prefijo:",
    global_name_label: "Nombre global:",
    extensions_label: "Extensiones de audio (coma):",

    lang_heading: "Idioma de la Interfaz",
    lang_system_title: "Seguir sistema",
    lang_system_desc: "Usa el idioma configurado en tu sistema operativo.",
    lang_es_title: "Español",
    lang_es_desc: "Interfaz completa en español.",
    lang_en_title: "English",
    lang_en_desc: "Full interface in English.",
    theme_heading: "Tema de la Interfaz",
    detect_now_btn: "Detectar ahora",
    theme_system_title: "Seguir sistema",
    theme_system_desc: "Adapta automáticamente el tema según el escritorio Linux.",
    theme_light_title: "Tema claro",
    theme_light_desc: "Superficies claras y texto oscuro de alto contraste.",
    theme_dark_title: "Tema oscuro",
    theme_dark_desc: "Superficies oscuras diseñadas para sesiones nocturnas.",
    active_badge: "Activo",
    accent_heading: "Color de Acento",
    custom_color_label: "Color personalizado:",
    custom_color_tooltip: "Elegir color RGB personalizado",
    preview_heading: "Vista Previa",
    preview_connected: "Conectado",
    preview_low_space: "Espacio justo",
    preview_error: "Error",

    toast_refreshing: "Refrescando orígenes y dispositivos...",
    toast_no_active_profile: "No hay perfil activo.",
    toast_dest_disconnected: "Destino no conectado. Refresca primero.",
    toast_sync_cancelled: "Sincronización cancelada.",
    toast_enter_profile_name: "Escribe un nombre para el nuevo perfil.",
};

const EN: Strings = Strings {
    subtitle: "Music Sync & Playlists",
    config_label: "Configuration:",

    nav_sync: "Sync",
    nav_devices: "Devices",
    nav_library: "Library",
    nav_profiles: "Profiles",
    nav_settings: "Settings",

    profile_label: "Profile:",
    refresh_btn: "↻ Refresh",
    cancel_btn: "Cancel",
    job_sync: "Syncing...",
    job_preview: "Previewing...",
    job_playlists: "Generating playlists...",
    job_scan: "Scanning library...",
    job_mount: "Mounting share...",

    source_heading: "Music Source",
    disconnected: "Disconnected",
    source_not_mounted: "Source is not mounted yet.",
    mount_smb_btn: "Mount SMB (gio)",
    dest_heading: "Destination (Micro SD / DAP)",
    not_detected: "Not detected",
    connect_sd_hint: "Connect your Micro SD to continue.",
    dry_run_chk: "Dry-run (--dry-run)",
    playlists_chk: "Generate M3U/M3U8 Playlists",
    delete_chk: "Mirror (--delete)",
    delete_warn_badge: "Deletes files missing from source",
    simulate_btn: "Run Dry-Run",
    sync_now_btn: "Sync Now",
    preview_btn: "Preview",
    playlists_only_btn: "Playlists Only",
    progress_heading: "Status & Progress",
    scanning_files: "Scanning files...",
    cancelled: "Cancelled",
    preview_finished: "Preview finished",
    sync_finished: "Sync finished",
    waiting: "Idle",
    filter_all: "All",
    filter_added: "Added",
    filter_updated: "Updated",
    filter_deleted: "Deleted",
    no_changes_yet: "No changes in this view yet.",
    kind_global: "GLOBAL",
    kind_artist: "ARTIST",
    kind_album: "ALBUM",

    devices_heading: "Storage Devices (lsblk)",
    show_all_disks: "Show all disks",
    detect_btn: "↻ Detect",
    no_removable_devices: "No removable devices detected. Enable 'Show all disks' to view internal partitions.",
    not_mounted: "Not mounted",
    use_as_dest_btn: "Use as destination",
    mount_btn: "Mount",
    smb_heading: "Active Profile SMB Network Share",
    mounted: "Mounted",
    unmounted: "Unmounted",
    local_source_prefix: "Local source:",

    library_heading: "Library Analysis",
    scan_dest_btn: "Scan Destination (SD)",
    scan_source_btn: "Scan Source",
    kpi_tracks: "Tracks",
    kpi_artists: "Artists",
    kpi_albums: "Albums",
    kpi_size: "Size",
    kpi_playlists: "Playlists",
    scan_hint: "Click 'Scan Destination (SD)' or 'Scan Source' to index tracks and formats.",
    format_dist_heading: "Format Distribution",
    top_artists_heading: "Top Artists",

    saved_profiles_heading: "Saved Profiles",
    activate_btn: "Activate",
    create_duplicate_heading: "Create / Duplicate profile",
    create_btn: "Create",
    duplicate_btn: "Duplicate selected",
    delete_btn: "Delete selected",
    save_config_btn: "Save config.toml",
    description_label: "Description:",
    source_section: "Source",
    dest_section: "Destination",
    smb_network: "SMB Share",
    local_path: "Local Path",
    server_label: "Server:",
    share_label: "Share:",
    subpath_label: "Subfolder:",
    auto_mount_chk: "Auto-mount via gio",
    source_path_label: "Source path:",
    device_uuid_label: "Device (UUID/Label)",
    direct_path_label: "Direct Path",
    label_field: "Label:",
    fallback_field: "Fallback:",
    dest_path_label: "Dest path:",
    update_only_chk: "Update newer only (-u)",
    excludes_label: "Excludes (comma separated):",
    enabled_chk: "Enabled",
    artist_chk: "Artist",
    album_chk: "Album",
    global_chk: "Global",
    clean_prev_chk: "Clean previous",
    folder_label: "Folder:",
    prefix_label: "Prefix:",
    global_name_label: "Global name:",
    extensions_label: "Audio extensions (comma):",

    lang_heading: "Interface Language",
    lang_system_title: "Follow system",
    lang_system_desc: "Uses your operating system locale.",
    lang_es_title: "Español",
    lang_es_desc: "Interfaz completa en español.",
    lang_en_title: "English",
    lang_en_desc: "Full interface in English.",
    theme_heading: "Interface Theme",
    detect_now_btn: "Detect now",
    theme_system_title: "Follow system",
    theme_system_desc: "Automatically adapts to your Linux desktop theme.",
    theme_light_title: "Light theme",
    theme_light_desc: "Bright surfaces with high-contrast dark text.",
    theme_dark_title: "Dark theme",
    theme_dark_desc: "Dark surfaces tuned for low-light sessions.",
    active_badge: "Active",
    accent_heading: "Accent Color",
    custom_color_label: "Custom color:",
    custom_color_tooltip: "Choose custom RGB color",
    preview_heading: "Preview",
    preview_connected: "Connected",
    preview_low_space: "Low space",
    preview_error: "Error",

    toast_refreshing: "Refreshing sources and devices...",
    toast_no_active_profile: "No active profile.",
    toast_dest_disconnected: "Destination not connected. Refresh first.",
    toast_sync_cancelled: "Sync cancelled.",
    toast_enter_profile_name: "Enter a name for the new profile.",
};

pub fn strings(lang: Language) -> &'static Strings {
    match lang {
        Language::Es => &ES,
        Language::En => &EN,
    }
}

pub fn fmt_detected(lang: Language, value: &str) -> String {
    match lang {
        Language::Es => format!("Detectado: {value}"),
        Language::En => format!("Detected: {value}"),
    }
}

pub fn fmt_reset_accent(lang: Language, hex: &str) -> String {
    match lang {
        Language::Es => format!("Restablecer ({hex})"),
        Language::En => format!("Reset ({hex})"),
    }
}

pub fn fmt_free_of(lang: Language, avail: &str, total: &str, used_pct: f32) -> String {
    match lang {
        Language::Es => format!("{avail} libres de {total} ({used_pct:.1}% usado)"),
        Language::En => format!("{avail} free of {total} ({used_pct:.1}% used)"),
    }
}

pub fn fmt_device_free(lang: Language, avail: &str, total: &str) -> String {
    match lang {
        Language::Es => format!("{avail} libres de {total}"),
        Language::En => format!("{avail} free of {total}"),
    }
}

pub fn fmt_device_capacity(lang: Language, total: &str) -> String {
    match lang {
        Language::Es => format!("Capacidad: {total}"),
        Language::En => format!("Capacity: {total}"),
    }
}

pub fn fmt_device_meta(lang: Language, uuid: &str, bus: &str, path: &str) -> String {
    match lang {
        Language::Es => format!("UUID: {uuid}  •  Bus: {bus}  •  Ruta: {path}"),
        Language::En => format!("UUID: {uuid}  •  Bus: {bus}  •  Path: {path}"),
    }
}

pub fn fmt_live_counts(lang: Language, added: usize, updated: usize, deleted: usize) -> String {
    match lang {
        Language::Es => format!("+{added} nuevos • ~{updated} act. • -{deleted} borrados"),
        Language::En => format!("+{added} added • ~{updated} upd. • -{deleted} deleted"),
    }
}

pub fn fmt_report_summary(
    lang: Language,
    added: usize,
    added_bytes: &str,
    updated: usize,
    updated_bytes: &str,
    deleted: usize,
    dur: &str,
) -> String {
    match lang {
        Language::Es => format!(
            "+{added} nuevos ({added_bytes}) • ~{updated} act. ({updated_bytes}) • -{deleted} borrados • {dur}"
        ),
        Language::En => format!(
            "+{added} added ({added_bytes}) • ~{updated} upd. ({updated_bytes}) • -{deleted} deleted • {dur}"
        ),
    }
}

pub fn fmt_progress_bar(
    lang: Language,
    pct: f32,
    bytes: &str,
    speed: &str,
    eta: &str,
    checked: Option<(u64, u64)>,
) -> String {
    let chk = match (lang, checked) {
        (Language::Es, Some((c, t))) => format!(" • {c}/{t} archivos"),
        (Language::En, Some((c, t))) => format!(" • {c}/{t} files"),
        (_, None) => String::new(),
    };
    format!("{pct:.0}% • {bytes} • {speed} • ETA {eta}{chk}")
}

pub fn fmt_current_file(lang: Language, file: &str) -> String {
    match lang {
        Language::Es => format!("Archivo: {file}"),
        Language::En => format!("File: {file}"),
    }
}

pub fn fmt_space_ok(lang: Language, needed: &str, avail: &str) -> String {
    match lang {
        Language::Es => format!("Espacio suficiente: {needed} requeridos / {avail} libres"),
        Language::En => format!("Sufficient space: {needed} required / {avail} free"),
    }
}

pub fn fmt_space_low(lang: Language, margin: &str) -> String {
    match lang {
        Language::Es => format!("Espacio justo: quedarían {margin}"),
        Language::En => format!("Low space: {margin} would remain"),
    }
}

pub fn fmt_space_insufficient(lang: Language, deficit: &str) -> String {
    match lang {
        Language::Es => format!("Espacio insuficiente: faltan {deficit}"),
        Language::En => format!("Insufficient space: {deficit} short"),
    }
}

pub fn fmt_changes_heading(lang: Language, count: usize) -> String {
    match lang {
        Language::Es => format!("Cambios ({count})"),
        Language::En => format!("Changes ({count})"),
    }
}

pub fn fmt_playlists_header(lang: Language, dir: &str, count: usize, tracks: usize) -> String {
    match lang {
        Language::Es => format!("Playlists en {dir} ({count} listas, {tracks} pistas):"),
        Language::En => format!("Playlists in {dir} ({count} playlists, {tracks} tracks):"),
    }
}

pub fn fmt_playlist_item(lang: Language, name: &str, tracks: usize) -> String {
    match lang {
        Language::Es => format!("{name} ({tracks} pistas)"),
        Language::En => format!("{name} ({tracks} tracks)"),
    }
}

pub fn fmt_scanned_path(lang: Language, path: &str) -> String {
    match lang {
        Language::Es => format!("Ruta analizada: {path}"),
        Language::En => format!("Scanned path: {path}"),
    }
}

pub fn fmt_artist_stats(lang: Language, albums: usize, tracks: usize, size: &str) -> String {
    match lang {
        Language::Es => format!("{albums} álb. • {tracks} pistas • {size}"),
        Language::En => format!("{albums} alb. • {tracks} tracks • {size}"),
    }
}

pub fn fmt_edit_profile(lang: Language, key: &str) -> String {
    match lang {
        Language::Es => format!("Editar '{key}'"),
        Language::En => format!("Edit '{key}'"),
    }
}

pub fn fmt_change_tag(lang: Language, kind: mixtape_core::sync::ChangeKind) -> &'static str {
    use mixtape_core::sync::ChangeKind;
    match (lang, kind) {
        (Language::Es, ChangeKind::Added) => "+ NUEVO",
        (Language::En, ChangeKind::Added) => "+ ADDED",
        (Language::Es, ChangeKind::Updated) => "~ ACT  ",
        (Language::En, ChangeKind::Updated) => "~ UPD  ",
        (Language::Es, ChangeKind::Deleted) => "- BORR ",
        (Language::En, ChangeKind::Deleted) => "- DEL  ",
        (Language::Es, _) => "  OTRO ",
        (Language::En, _) => "  OTHER",
    }
}

pub fn fmt_toast_profile_active(lang: Language, name: &str) -> String {
    match lang {
        Language::Es => format!("Perfil activo: '{name}'."),
        Language::En => format!("Active profile: '{name}'."),
    }
}

pub fn fmt_toast_profile_created(lang: Language, name: &str) -> String {
    match lang {
        Language::Es => format!("Perfil '{name}' creado."),
        Language::En => format!("Profile '{name}' created."),
    }
}

pub fn fmt_toast_profile_exists(lang: Language, name: &str) -> String {
    match lang {
        Language::Es => format!("El perfil '{name}' ya existe."),
        Language::En => format!("Profile '{name}' already exists."),
    }
}

pub fn fmt_toast_profile_duplicated(lang: Language, name: &str) -> String {
    match lang {
        Language::Es => format!("Perfil duplicado como '{name}'."),
        Language::En => format!("Profile duplicated as '{name}'."),
    }
}

pub fn fmt_toast_profile_deleted(lang: Language, name: &str) -> String {
    match lang {
        Language::Es => format!("Perfil '{name}' eliminado."),
        Language::En => format!("Profile '{name}' deleted."),
    }
}

pub fn fmt_toast_saved(lang: Language, path: &str) -> String {
    match lang {
        Language::Es => format!("Guardado en {path}"),
        Language::En => format!("Saved to {path}"),
    }
}

pub fn fmt_toast_device_assigned(lang: Language, dev: &str, profile: &str) -> String {
    match lang {
        Language::Es => format!("Dispositivo '{dev}' guardado en perfil '{profile}'."),
        Language::En => format!("Device '{dev}' saved to profile '{profile}'."),
    }
}

pub fn fmt_toast_smb_mounted(lang: Language, server: &str, share: &str) -> String {
    match lang {
        Language::Es => format!("Recurso //{server}/{share} montado."),
        Language::En => format!("Share //{server}/{share} mounted."),
    }
}

pub fn fmt_toast_preview_done(
    lang: Language,
    added: usize,
    updated: usize,
    deleted: usize,
    bytes: &str,
) -> String {
    match lang {
        Language::Es => format!(
            "Simulación completa: +{added} nuevos, ~{updated} act., -{deleted} borrados ({bytes})."
        ),
        Language::En => format!(
            "Preview complete: +{added} added, ~{updated} updated, -{deleted} deleted ({bytes})."
        ),
    }
}

pub fn fmt_toast_sync_done(
    lang: Language,
    dur: &str,
    added: usize,
    updated: usize,
    deleted: usize,
) -> String {
    match lang {
        Language::Es => {
            format!("Sincronizado en {dur}: +{added} nuevos, ~{updated} act., -{deleted} borrados.")
        }
        Language::En => {
            format!("Synced in {dur}: +{added} added, ~{updated} updated, -{deleted} deleted.")
        }
    }
}

pub fn fmt_toast_playlists_created(lang: Language, base: &str, count: usize) -> String {
    match lang {
        Language::Es => format!("{base} {count} playlists creadas."),
        Language::En => format!("{base} {count} playlists created."),
    }
}

pub fn fmt_toast_playlists_done(lang: Language, count: usize, tracks: usize) -> String {
    match lang {
        Language::Es => format!("{count} playlists procesadas ({tracks} pistas)."),
        Language::En => format!("{count} playlists processed ({tracks} tracks)."),
    }
}

pub fn fmt_toast_stats_done(lang: Language, tracks: usize, bytes: &str) -> String {
    match lang {
        Language::Es => format!("Biblioteca escaneada: {tracks} pistas ({bytes})."),
        Language::En => format!("Library scanned: {tracks} tracks ({bytes})."),
    }
}

pub fn fmt_toast_error(lang: Language, prefix_es: &str, prefix_en: &str, err: &str) -> String {
    match lang {
        Language::Es => format!("{prefix_es}: {err}"),
        Language::En => format!("{prefix_en}: {err}"),
    }
}
