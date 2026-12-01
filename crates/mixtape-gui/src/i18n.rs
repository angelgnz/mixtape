//! Cadenas localizadas (Español / Inglés) para `mixtape-gui`.

use mixtape_core::i18n::Language;

pub struct Strings {
    pub subtitle: &'static str,
    pub config_file_label: &'static str,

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

    // Banner de configuración rota
    pub config_err_title: &'static str,
    pub config_err_hint: &'static str,
    pub reload_btn: &'static str,
    pub reset_default_btn: &'static str,

    // Vista Sync
    pub source_heading: &'static str,
    pub disconnected: &'static str,
    pub checking_badge: &'static str,
    pub source_not_mounted: &'static str,
    pub mount_smb_btn: &'static str,
    pub dest_heading: &'static str,
    pub not_detected: &'static str,
    pub connect_sd_hint: &'static str,
    pub choose_device_btn: &'static str,
    pub edit_profile_btn: &'static str,
    pub mount_device_btn: &'static str,
    pub playlists_chk: &'static str,
    pub delete_chk: &'static str,
    pub delete_chk_tooltip: &'static str,
    pub delete_warn_badge: &'static str,
    pub sync_now_btn: &'static str,
    pub preview_btn: &'static str,
    pub playlists_only_btn: &'static str,
    pub connect_dest_tooltip: &'static str,
    pub progress_heading: &'static str,
    pub scanning_files: &'static str,
    pub sync_failed_heading: &'static str,
    pub dismiss_btn: &'static str,
    pub retry_btn: &'static str,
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
    pub devices_err_prefix: &'static str,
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
    pub endpoint_disconnected_tooltip: &'static str,
    pub kpi_tracks: &'static str,
    pub kpi_artists: &'static str,
    pub kpi_albums: &'static str,
    pub kpi_size: &'static str,
    pub kpi_playlists: &'static str,
    pub scan_hint: &'static str,
    pub library_disconnected_hint: &'static str,
    pub go_to_devices_btn: &'static str,
    pub format_dist_heading: &'static str,
    pub top_artists_heading: &'static str,

    // Vista Perfiles
    pub saved_profiles_heading: &'static str,
    pub activate_btn: &'static str,
    pub unsaved_badge: &'static str,
    pub create_duplicate_heading: &'static str,
    pub new_profile_hint: &'static str,
    pub create_btn: &'static str,
    pub duplicate_btn: &'static str,
    pub delete_btn: &'static str,
    pub save_config_btn: &'static str,
    pub description_label: &'static str,
    pub source_section: &'static str,
    pub dest_section: &'static str,
    pub rsync_section: &'static str,
    pub playlists_section: &'static str,
    pub smb_network: &'static str,
    pub local_path: &'static str,
    pub server_label: &'static str,
    pub share_label: &'static str,
    pub subpath_label: &'static str,
    pub auto_mount_chk: &'static str,
    pub source_path_label: &'static str,
    pub change_source_btn: &'static str,
    pub close_source_editor_btn: &'static str,
    pub apply_source_btn: &'static str,
    pub source_editor_heading: &'static str,
    pub server_hint: &'static str,
    pub share_hint: &'static str,
    pub subpath_hint: &'static str,
    pub local_path_hint: &'static str,
    pub device_uuid_label: &'static str,
    pub direct_path_label: &'static str,
    pub label_field: &'static str,
    pub fallback_field: &'static str,
    pub dest_path_label: &'static str,
    pub update_only_chk: &'static str,
    pub delete_profile_chk: &'static str,
    pub modify_window_label: &'static str,
    pub modify_window_hint: &'static str,
    pub excludes_label: &'static str,
    pub enabled_chk: &'static str,
    pub format_label: &'static str,
    pub types_label: &'static str,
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
    pub lang_en_title: &'static str,
    pub theme_heading: &'static str,
    pub detect_now_btn: &'static str,
    pub theme_system_title: &'static str,
    pub theme_system_desc: &'static str,
    pub theme_light_title: &'static str,
    pub theme_dark_title: &'static str,
    pub active_badge: &'static str,
    pub accent_heading: &'static str,
    pub custom_color_label: &'static str,
    pub custom_color_tooltip: &'static str,
    pub shortcuts_heading: &'static str,
    pub shortcuts_summary: &'static str,

    // Modales de confirmación
    pub confirm_sync_delete_title: &'static str,
    pub confirm_sync_delete_body: &'static str,
    pub confirm_sync_btn: &'static str,
    pub confirm_delete_profile_title: &'static str,
    pub confirm_discard_title: &'static str,
    pub confirm_discard_body: &'static str,
    pub discard_btn: &'static str,
    pub keep_editing_btn: &'static str,
    pub confirm_reset_config_title: &'static str,
    pub confirm_reset_config_body: &'static str,

    // Mensajes cortos / validaciones / errores / toasts
    pub toast_refreshing: &'static str,
    pub toast_no_active_profile: &'static str,
    pub toast_dest_disconnected: &'static str,
    pub toast_sync_cancelled: &'static str,
    pub toast_enter_profile_name: &'static str,
    pub toast_profile_invalid_smb: &'static str,
    pub toast_profile_invalid_local: &'static str,
    pub toast_profile_invalid_dest: &'static str,
    pub toast_config_locked: &'static str,
    pub toast_config_reloaded: &'static str,
    pub toast_config_reset: &'static str,
    pub err_saving_settings: &'static str,
    pub err_saving_config: &'static str,
    pub err_saving: &'static str,
    pub err_rsync: &'static str,
    pub err_generating_playlists: &'static str,
    pub err_scanning: &'static str,
    pub err_mounting: &'static str,
    pub err_playlist_after_sync: &'static str,
}

const ES: Strings = Strings {
    subtitle: "Sincronización y listas M3U",
    config_file_label: "Archivo de configuración:",

    nav_sync: "Sincronización",
    nav_devices: "Dispositivos",
    nav_library: "Biblioteca",
    nav_profiles: "Perfiles",
    nav_settings: "Ajustes",

    profile_label: "Perfil:",
    refresh_btn: "Refrescar",
    cancel_btn: "Cancelar",
    job_sync: "Sincronizando...",
    job_preview: "Vista previa...",
    job_playlists: "Generando listas...",
    job_scan: "Escaneando biblioteca...",
    job_mount: "Montando recurso...",

    config_err_title: "No se pudo leer el archivo de configuración",
    config_err_hint: "El guardado automático está bloqueado para no sobrescribir tus perfiles. Corrige el TOML o restablécelo.",
    reload_btn: "Recargar archivo",
    reset_default_btn: "Restablecer por defecto",

    source_heading: "Origen",
    disconnected: "Desconectado",
    checking_badge: "Comprobando...",
    source_not_mounted: "Recurso no montado todavía.",
    mount_smb_btn: "Montar recurso SMB",
    dest_heading: "Destino",
    not_detected: "No detectado",
    connect_sd_hint: "Conecta tu Micro SD o selecciona otro destino.",
    choose_device_btn: "Elegir dispositivo",
    edit_profile_btn: "Editar perfil",
    mount_device_btn: "Montar partición",
    playlists_chk: "Generar listas M3U/M3U8",
    delete_chk: "Espejo (borrar ausentes)",
    delete_chk_tooltip: "Elimina en el destino archivos que ya no existen en el origen (rsync --delete). Protege siempre la carpeta Playlists.",
    delete_warn_badge: "Borra ausentes en origen",
    sync_now_btn: "Sincronizar",
    preview_btn: "Vista previa",
    playlists_only_btn: "Solo listas",
    connect_dest_tooltip: "Conecta o monta el destino primero.",
    progress_heading: "Transferencia",
    scanning_files: "Analizando archivos...",
    sync_failed_heading: "Error durante la sincronización",
    dismiss_btn: "Ocultar",
    retry_btn: "Reintentar",
    preview_finished: "Vista previa completa",
    sync_finished: "Sincronización completa",
    waiting: "En espera",
    filter_all: "Todos",
    filter_added: "Nuevos",
    filter_updated: "Actualizados",
    filter_deleted: "Borrados",
    no_changes_yet: "No hay cambios en esta vista todavía.",
    kind_global: "GLOBAL",
    kind_artist: "ARTISTA",
    kind_album: "ÁLBUM",

    devices_heading: "Dispositivos de almacenamiento",
    show_all_disks: "Mostrar discos internos",
    detect_btn: "Detectar",
    devices_err_prefix: "No se pudieron listar los discos:",
    no_removable_devices: "No hay dispositivos extraíbles detectados. Activa 'Mostrar discos internos' para ver todas las particiones.",
    not_mounted: "No montado",
    use_as_dest_btn: "Usar como destino",
    mount_btn: "Montar",
    smb_heading: "Origen configurado del perfil activo",
    mounted: "Montado",
    unmounted: "Sin montar",
    local_source_prefix: "Origen local:",

    library_heading: "Biblioteca",
    scan_dest_btn: "Escanear destino",
    scan_source_btn: "Escanear origen",
    endpoint_disconnected_tooltip: "No está conectado o montado.",
    kpi_tracks: "Pistas",
    kpi_artists: "Artistas",
    kpi_albums: "Álbumes",
    kpi_size: "Tamaño",
    kpi_playlists: "Listas",
    scan_hint: "Pulsa Escanear destino o Escanear origen para contar pistas, formatos y artistas.",
    library_disconnected_hint: "Conecta el origen o la Micro SD antes de escanear la biblioteca.",
    go_to_devices_btn: "Ir a Dispositivos",
    format_dist_heading: "Formatos",
    top_artists_heading: "Artistas principales",

    saved_profiles_heading: "Perfiles",
    activate_btn: "Activar",
    unsaved_badge: "Sin guardar",
    create_duplicate_heading: "Nuevo perfil",
    new_profile_hint: "Nombre (p. ej. dap_viaje)",
    create_btn: "Crear",
    duplicate_btn: "Duplicar",
    delete_btn: "Eliminar",
    save_config_btn: "Guardar perfil",
    description_label: "Descripción:",
    source_section: "Origen",
    dest_section: "Destino",
    rsync_section: "Reglas de copia",
    playlists_section: "Listas M3U / M3U8",
    smb_network: "Red SMB",
    local_path: "Ruta local",
    server_label: "Servidor / IP:",
    share_label: "Carpeta / Recurso:",
    subpath_label: "Subcarpeta:",
    auto_mount_chk: "Montar automáticamente si está disponible",
    source_path_label: "Ruta origen:",
    change_source_btn: "Cambiar origen",
    close_source_editor_btn: "Cerrar",
    apply_source_btn: "Guardar origen",
    source_editor_heading: "Configurar origen del perfil activo",
    server_hint: "p. ej. 192.168.1.100 o servidor.local",
    share_hint: "p. ej. music",
    subpath_hint: "Opcional (p. ej. FLAC)",
    local_path_hint: "p. ej. /home/usuario/Musica",
    device_uuid_label: "Dispositivo (UUID/Etiqueta)",
    direct_path_label: "Ruta directa",
    label_field: "Etiqueta:",
    fallback_field: "Respaldo:",
    dest_path_label: "Ruta destino:",
    update_only_chk: "Solo actualizar archivos más recientes",
    delete_profile_chk: "Modo espejo (borrar en destino lo ausente en origen)",
    modify_window_label: "Tolerancia FAT32 (s):",
    modify_window_hint: "1 s recomendado para FAT32/exFAT",
    excludes_label: "Exclusiones:",
    enabled_chk: "Generar tras sincronizar",
    format_label: "Formato:",
    types_label: "Listas:",
    artist_chk: "Por artista",
    album_chk: "Por álbum",
    global_chk: "Global",
    clean_prev_chk: "Limpiar listas previas",
    folder_label: "Carpeta:",
    prefix_label: "Prefijo rutas:",
    global_name_label: "Lista global:",
    extensions_label: "Extensiones:",

    lang_heading: "Idioma",
    lang_system_title: "Seguir sistema",
    lang_system_desc: "Detecta la configuración regional del escritorio.",
    lang_es_title: "Español",
    lang_en_title: "English",
    theme_heading: "Tema",
    detect_now_btn: "Detectar ahora",
    theme_system_title: "Seguir sistema",
    theme_system_desc: "Sincroniza claro/oscuro con el escritorio Linux.",
    theme_light_title: "Claro",
    theme_dark_title: "Oscuro",
    active_badge: "Activo",
    accent_heading: "Color de acento",
    custom_color_label: "Color personalizado:",
    custom_color_tooltip: "Elegir color RGB personalizado",
    shortcuts_heading: "Atajos de teclado",
    shortcuts_summary: "Ctrl+1..5 cambiar vista  ·  F5 / Ctrl+R refrescar  ·  Ctrl+S guardar perfil  ·  Esc cancelar tarea",

    confirm_sync_delete_title: "Confirmar sincronización",
    confirm_sync_delete_body: "El modo espejo eliminará en el destino cualquier archivo que ya no esté en el origen (protegiendo Playlists). ¿Deseas continuar?",
    confirm_sync_btn: "Confirmar y sincronizar",
    confirm_delete_profile_title: "Eliminar perfil",
    confirm_discard_title: "Cambios sin guardar",
    confirm_discard_body: "Hay cambios sin guardar en el perfil actual. ¿Quieres descartarlos y cambiar de perfil?",
    discard_btn: "Descartar cambios",
    keep_editing_btn: "Seguir editando",
    confirm_reset_config_title: "Restablecer configuración",
    confirm_reset_config_body: "Se reemplazará el archivo config.toml actual con la plantilla inicial. ¿Continuar?",

    toast_refreshing: "Refrescando orígenes y dispositivos...",
    toast_no_active_profile: "No hay perfil activo.",
    toast_dest_disconnected: "Destino no conectado. Refresca primero.",
    toast_sync_cancelled: "Sincronización cancelada.",
    toast_enter_profile_name: "Escribe un nombre para el nuevo perfil.",
    toast_profile_invalid_smb: "Completa Servidor y Recurso para el origen SMB.",
    toast_profile_invalid_local: "Indica una ruta de origen local.",
    toast_profile_invalid_dest: "Indica un UUID, etiqueta o ruta para el destino.",
    toast_config_locked: "Corrige o restablece el config.toml roto antes de guardar.",
    toast_config_reloaded: "Configuración recargada desde disco.",
    toast_config_reset: "Configuración restablecida.",
    err_saving_settings: "Error guardando ajustes",
    err_saving_config: "Error guardando config",
    err_saving: "Error guardando",
    err_rsync: "Error de rsync",
    err_generating_playlists: "Error generando listas",
    err_scanning: "Error escaneando",
    err_mounting: "Error al montar",
    err_playlist_after_sync: "Error en listas",
};

const EN: Strings = Strings {
    subtitle: "Music & playlist sync",
    config_file_label: "Configuration file:",

    nav_sync: "Sync",
    nav_devices: "Devices",
    nav_library: "Library",
    nav_profiles: "Profiles",
    nav_settings: "Settings",

    profile_label: "Profile:",
    refresh_btn: "Refresh",
    cancel_btn: "Cancel",
    job_sync: "Syncing...",
    job_preview: "Previewing...",
    job_playlists: "Generating playlists...",
    job_scan: "Scanning library...",
    job_mount: "Mounting share...",

    config_err_title: "Could not read configuration file",
    config_err_hint: "Auto-saving is locked to protect your profiles. Fix the TOML file or reset it.",
    reload_btn: "Reload file",
    reset_default_btn: "Reset to defaults",

    source_heading: "Source",
    disconnected: "Disconnected",
    checking_badge: "Checking...",
    source_not_mounted: "Source is not mounted yet.",
    mount_smb_btn: "Mount SMB share",
    dest_heading: "Destination",
    not_detected: "Not detected",
    connect_sd_hint: "Connect your Micro SD or pick another destination.",
    choose_device_btn: "Choose device",
    edit_profile_btn: "Edit profile",
    mount_device_btn: "Mount partition",
    playlists_chk: "Generate M3U/M3U8 playlists",
    delete_chk: "Mirror (delete removed files)",
    delete_chk_tooltip: "Removes files on destination that are no longer in source (rsync --delete). Playlists folder is always protected.",
    delete_warn_badge: "Deletes files missing from source",
    sync_now_btn: "Sync now",
    preview_btn: "Preview",
    playlists_only_btn: "Playlists only",
    connect_dest_tooltip: "Connect or mount the destination first.",
    progress_heading: "Transfer",
    scanning_files: "Scanning files...",
    sync_failed_heading: "Sync failed",
    dismiss_btn: "Dismiss",
    retry_btn: "Retry",
    preview_finished: "Preview complete",
    sync_finished: "Sync complete",
    waiting: "Idle",
    filter_all: "All",
    filter_added: "Added",
    filter_updated: "Updated",
    filter_deleted: "Deleted",
    no_changes_yet: "No changes in this view yet.",
    kind_global: "GLOBAL",
    kind_artist: "ARTIST",
    kind_album: "ALBUM",

    devices_heading: "Storage devices",
    show_all_disks: "Show internal disks",
    detect_btn: "Detect",
    devices_err_prefix: "Could not list storage devices:",
    no_removable_devices: "No removable devices detected. Enable 'Show internal disks' to list all partitions.",
    not_mounted: "Not mounted",
    use_as_dest_btn: "Use as destination",
    mount_btn: "Mount",
    smb_heading: "Active profile music source",
    mounted: "Mounted",
    unmounted: "Unmounted",
    local_source_prefix: "Local source:",

    library_heading: "Library",
    scan_dest_btn: "Scan destination",
    scan_source_btn: "Scan source",
    endpoint_disconnected_tooltip: "Not connected or mounted.",
    kpi_tracks: "Tracks",
    kpi_artists: "Artists",
    kpi_albums: "Albums",
    kpi_size: "Size",
    kpi_playlists: "Playlists",
    scan_hint: "Choose Scan destination or Scan source to count tracks, formats, and artists.",
    library_disconnected_hint: "Connect a music source or Micro SD card before scanning.",
    go_to_devices_btn: "Go to Devices",
    format_dist_heading: "Formats",
    top_artists_heading: "Top artists",

    saved_profiles_heading: "Profiles",
    activate_btn: "Activate",
    unsaved_badge: "Unsaved",
    create_duplicate_heading: "New profile",
    new_profile_hint: "Name (e.g. travel_dap)",
    create_btn: "Create",
    duplicate_btn: "Duplicate",
    delete_btn: "Delete",
    save_config_btn: "Save profile",
    description_label: "Description:",
    source_section: "Source",
    dest_section: "Destination",
    rsync_section: "Copy rules",
    playlists_section: "M3U / M3U8 Playlists",
    smb_network: "SMB share",
    local_path: "Local path",
    server_label: "Server / IP:",
    share_label: "Share / Folder:",
    subpath_label: "Subfolder:",
    auto_mount_chk: "Auto-mount when available",
    source_path_label: "Source path:",
    change_source_btn: "Change source",
    close_source_editor_btn: "Close",
    apply_source_btn: "Save source",
    source_editor_heading: "Configure active profile source",
    server_hint: "e.g. 192.168.1.100 or nas.local",
    share_hint: "e.g. music",
    subpath_hint: "Optional (e.g. FLAC)",
    local_path_hint: "e.g. /home/user/Music",
    device_uuid_label: "Device (UUID/Label)",
    direct_path_label: "Direct path",
    label_field: "Label:",
    fallback_field: "Fallback:",
    dest_path_label: "Dest path:",
    update_only_chk: "Only update newer files",
    delete_profile_chk: "Mirror mode (delete destination files missing in source)",
    modify_window_label: "FAT32 tolerance (s):",
    modify_window_hint: "1 s recommended for FAT32/exFAT",
    excludes_label: "Excludes:",
    enabled_chk: "Generate after sync",
    format_label: "Format:",
    types_label: "Include:",
    artist_chk: "Artist",
    album_chk: "Album",
    global_chk: "Global",
    clean_prev_chk: "Clean previous",
    folder_label: "Folder:",
    prefix_label: "Path prefix:",
    global_name_label: "Global name:",
    extensions_label: "Extensions:",

    lang_heading: "Language",
    lang_system_title: "Follow system",
    lang_system_desc: "Uses your desktop locale.",
    lang_es_title: "Español",
    lang_en_title: "English",
    theme_heading: "Theme",
    detect_now_btn: "Detect now",
    theme_system_title: "Follow system",
    theme_system_desc: "Matches your Linux desktop appearance.",
    theme_light_title: "Light",
    theme_dark_title: "Dark",
    active_badge: "Active",
    accent_heading: "Accent color",
    custom_color_label: "Custom color:",
    custom_color_tooltip: "Choose custom RGB color",
    shortcuts_heading: "Keyboard shortcuts",
    shortcuts_summary: "Ctrl+1..5 switch view  ·  F5 / Ctrl+R refresh  ·  Ctrl+S save profile  ·  Esc cancel job",

    confirm_sync_delete_title: "Confirm sync",
    confirm_sync_delete_body: "Mirror mode will delete destination files that are missing from source (Playlists folder stays protected). Continue?",
    confirm_sync_btn: "Confirm and sync",
    confirm_delete_profile_title: "Delete profile",
    confirm_discard_title: "Unsaved changes",
    confirm_discard_body: "The current profile has unsaved edits. Discard them and switch profiles?",
    discard_btn: "Discard edits",
    keep_editing_btn: "Keep editing",
    confirm_reset_config_title: "Reset configuration",
    confirm_reset_config_body: "This replaces your current config.toml with the default template. Continue?",

    toast_refreshing: "Refreshing sources and devices...",
    toast_no_active_profile: "No active profile.",
    toast_dest_disconnected: "Destination not connected. Refresh first.",
    toast_sync_cancelled: "Sync cancelled.",
    toast_enter_profile_name: "Enter a name for the new profile.",
    toast_profile_invalid_smb: "Enter both Server and Share for an SMB source.",
    toast_profile_invalid_local: "Enter a local source path.",
    toast_profile_invalid_dest: "Enter a UUID, label, or path for destination.",
    toast_config_locked: "Fix or reset the broken config.toml before saving.",
    toast_config_reloaded: "Configuration reloaded from disk.",
    toast_config_reset: "Configuration reset to defaults.",
    err_saving_settings: "Error saving settings",
    err_saving_config: "Error saving config",
    err_saving: "Error saving",
    err_rsync: "rsync error",
    err_generating_playlists: "Error generating playlists",
    err_scanning: "Scan error",
    err_mounting: "Mount error",
    err_playlist_after_sync: "Playlist error",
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

pub fn fmt_storage_primary(lang: Language, avail: &str) -> String {
    match lang {
        Language::Es => format!("{avail} libres"),
        Language::En => format!("{avail} free"),
    }
}

pub fn fmt_storage_total(lang: Language, total: &str, used_pct: f32) -> String {
    match lang {
        Language::Es => format!("{total} totales ({used_pct:.0}% usado)"),
        Language::En => format!("{total} total ({used_pct:.0}% used)"),
    }
}

pub fn fmt_storage_delta(lang: Language, delta: &str) -> String {
    match lang {
        Language::Es => format!("+{delta} pendientes"),
        Language::En => format!("+{delta} pending"),
    }
}

pub fn fmt_device_free(lang: Language, avail: &str) -> String {
    match lang {
        Language::Es => format!("{avail} libres"),
        Language::En => format!("{avail} free"),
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
        Language::Es => format!("UUID: {uuid}  ·  Bus: {bus}  ·  Ruta: {path}"),
        Language::En => format!("UUID: {uuid}  ·  Bus: {bus}  ·  Path: {path}"),
    }
}

pub fn fmt_live_counts(lang: Language, added: usize, updated: usize, deleted: usize) -> String {
    match lang {
        Language::Es => format!("+{added} nuevos · ~{updated} act. · -{deleted} borrados"),
        Language::En => format!("+{added} added · ~{updated} upd. · -{deleted} deleted"),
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
            "+{added} nuevos ({added_bytes}) · ~{updated} act. ({updated_bytes}) · -{deleted} borrados · {dur}"
        ),
        Language::En => format!(
            "+{added} added ({added_bytes}) · ~{updated} upd. ({updated_bytes}) · -{deleted} deleted · {dur}"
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
        (Language::Es, Some((c, t))) => format!(" · {c}/{t} archivos"),
        (Language::En, Some((c, t))) => format!(" · {c}/{t} files"),
        (_, None) => String::new(),
    };
    format!("{pct:.0}% · {bytes} · {speed} · ETA {eta}{chk}")
}

pub fn fmt_cancelled_at(lang: Language, pct: f32) -> String {
    match lang {
        Language::Es => format!("Cancelado al {pct:.0}%"),
        Language::En => format!("Cancelled at {pct:.0}%"),
    }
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
        Language::Es => format!("Listas en {dir} ({count} listas, {tracks} pistas):"),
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
        Language::Es => format!("{albums} álb. · {tracks} pistas · {size}"),
        Language::En => format!("{albums} alb. · {tracks} tracks · {size}"),
    }
}

pub fn fmt_edit_profile(lang: Language, key: &str) -> String {
    match lang {
        Language::Es => format!("Editar '{key}'"),
        Language::En => format!("Edit '{key}'"),
    }
}

pub fn fmt_confirm_sync_space(lang: Language, deficit: &str, delete_mode: bool) -> String {
    match (lang, delete_mode) {
        (Language::Es, true) => format!(
            "La última vista previa detectó que faltan {deficit} de espacio y el modo espejo borrará archivos ausentes en origen. ¿Continuar?"
        ),
        (Language::Es, false) => format!(
            "La última vista previa detectó que faltan {deficit} de espacio en el destino. ¿Deseas intentar sincronizar de todas formas?"
        ),
        (Language::En, true) => format!(
            "The last preview showed the destination is {deficit} short of space and Mirror mode will delete removed files. Continue?"
        ),
        (Language::En, false) => format!(
            "The last preview showed the destination is {deficit} short of space. Sync anyway?"
        ),
    }
}

pub fn fmt_confirm_delete_profile(lang: Language, name: &str) -> String {
    match lang {
        Language::Es => format!(
            "¿Eliminar el perfil '{name}' de config.toml? Esta acción no se puede deshacer."
        ),
        Language::En => format!("Delete profile '{name}' from config.toml? This cannot be undone."),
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
        Language::Es => format!("Perfil '{name}' creado y guardado."),
        Language::En => format!("Profile '{name}' created and saved."),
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
        Language::Es => format!("Perfil duplicado y guardado como '{name}'."),
        Language::En => format!("Profile duplicated and saved as '{name}'."),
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
        Language::Es => format!("Dispositivo '{dev}' guardado en '{profile}'."),
        Language::En => format!("Device '{dev}' saved to '{profile}'."),
    }
}

pub fn fmt_toast_source_updated(lang: Language, profile: &str) -> String {
    match lang {
        Language::Es => format!("Origen actualizado para '{profile}'."),
        Language::En => format!("Source updated for '{profile}'."),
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
            "Vista previa: +{added} nuevos, ~{updated} act., -{deleted} borrados ({bytes})."
        ),
        Language::En => {
            format!("Preview: +{added} added, ~{updated} updated, -{deleted} deleted ({bytes}).")
        }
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
        Language::Es => format!("{base} {count} listas generadas."),
        Language::En => format!("{base} {count} playlists generated."),
    }
}

pub fn fmt_toast_playlists_done(lang: Language, count: usize, tracks: usize) -> String {
    match lang {
        Language::Es => format!("{count} listas generadas ({tracks} pistas)."),
        Language::En => format!("{count} playlists generated ({tracks} tracks)."),
    }
}

pub fn fmt_toast_stats_done(lang: Language, tracks: usize, bytes: &str) -> String {
    match lang {
        Language::Es => format!("Biblioteca escaneada: {tracks} pistas ({bytes})."),
        Language::En => format!("Library scanned: {tracks} tracks ({bytes})."),
    }
}
