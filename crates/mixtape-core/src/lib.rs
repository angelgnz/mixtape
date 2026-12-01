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

impl MixtapeError {
    /// Formatea el error en el idioma indicado (`Es` o `En`).
    pub fn display_for(&self, lang: i18n::Language) -> String {
        if lang == i18n::Language::Es {
            return self.to_string();
        }
        match self {
            MixtapeError::Io(e) => format!("I/O error: {e}"),
            MixtapeError::ConfigParse(e) => format!("Could not read TOML configuration: {e}"),
            MixtapeError::ConfigSerialize(e) => {
                format!("Could not serialize TOML configuration: {e}")
            }
            MixtapeError::ProfileNotFound(name) => {
                format!("Profile '{name}' does not exist in configuration")
            }
            MixtapeError::SmbNotMounted { server, share } => {
                format!("SMB share //{server}/{share} is not mounted")
            }
            MixtapeError::SourceNotFound(p) => {
                format!(
                    "Source path does not exist or is not a directory: {}",
                    p.display()
                )
            }
            MixtapeError::DestinationNotFound(d) => {
                format!("Configured destination not found: {d}")
            }
            MixtapeError::DeviceNotMounted {
                label_or_uuid,
                dev_path,
            } => format!("Device '{label_or_uuid}' ({dev_path}) is connected but not mounted"),
            MixtapeError::CommandFailed {
                command,
                code,
                message,
            } => format!("Command '{command}' failed (code {code:?}): {message}"),
            MixtapeError::InsufficientSpace {
                deficit,
                available,
                required,
            } => format!(
                "Insufficient space on destination: {deficit} short ({available} available, {required} required)"
            ),
            MixtapeError::InvalidInput(msg) => format!("Invalid input: {msg}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;

    #[test]
    fn formats_errors_in_es_and_en() {
        let err = MixtapeError::DeviceNotMounted {
            label_or_uuid: "DAP_SD".to_string(),
            dev_path: "/dev/mmcblk0p1".to_string(),
        };
        assert!(err.display_for(Language::Es).contains("no montado"));
        assert_eq!(
            err.display_for(Language::En),
            "Device 'DAP_SD' (/dev/mmcblk0p1) is connected but not mounted"
        );

        let smb = MixtapeError::SmbNotMounted {
            server: "nas".to_string(),
            share: "music".to_string(),
        };
        assert!(smb.display_for(Language::Es).contains("recurso SMB"));
        assert_eq!(
            smb.display_for(Language::En),
            "SMB share //nas/music is not mounted"
        );
    }
}
