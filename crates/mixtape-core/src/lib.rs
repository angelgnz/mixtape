//! Motor compartido de `mixtape`: configuración, detección de dispositivos/SMB,
//! sincronización con `rsync`, generación de listas M3U/M3U8 y estadísticas.

pub mod config;
pub mod discovery;
pub mod format;
pub mod i18n;
pub mod playlist;
pub mod stats;
pub mod sync;
pub mod theme;

use std::path::PathBuf;
use thiserror::Error;

/// Tipo de resultado estándar de `mixtape-core`.
pub type Result<T> = std::result::Result<T, MixtapeError>;

/// Errores del núcleo de `mixtape`.
#[derive(Debug, Error)]
pub enum MixtapeError {
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),

    #[error("No se pudo leer la configuración TOML: {0}")]
    ConfigParse(#[from] toml::de::Error),

    #[error("No se pudo serializar la configuración TOML: {0}")]
    ConfigSerialize(#[from] toml::ser::Error),

    #[error("El perfil '{0}' no existe en la configuración")]
    ProfileNotFound(String),

    #[error("No se encontró el recurso SMB montado para //{server}/{share}")]
    SmbNotMounted { server: String, share: String },

    #[error("La ruta de origen no existe o no es un directorio: {0}")]
    SourceNotFound(PathBuf),

    #[error("No se encontró el destino configurado: {0}")]
    DestinationNotFound(String),

    #[error("El dispositivo '{label_or_uuid}' ({dev_path}) está conectado pero no montado")]
    DeviceNotMounted {
        label_or_uuid: String,
        dev_path: String,
    },

    #[error("El comando '{command}' falló (código {code:?}): {message}")]
    CommandFailed {
        command: String,
        code: Option<i32>,
        message: String,
    },

    #[error(
        "Espacio insuficiente en el destino: faltan {deficit} (disponible {available}, requerido {required})"
    )]
    InsufficientSpace {
        deficit: String,
        available: String,
        required: String,
    },

    #[error("Entrada inválida: {0}")]
    InvalidInput(String),
}
