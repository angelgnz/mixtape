//! Configuración TOML y perfiles de sincronización para `mixtape`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::theme::UiConfig;
use crate::{MixtapeError, Result};

/// Devuelve la ruta por defecto de `config.toml` (`~/.config/mixtape/config.toml`),
/// respetando la variable de entorno `MIXTAPE_CONFIG` si está definida.
pub fn default_config_path() -> PathBuf {
    if let Ok(env_path) = std::env::var("MIXTAPE_CONFIG") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("~/.config"));
    base.join("mixtape").join("config.toml")
}

/// Configuración raíz de `mixtape`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixtapeConfig {
    pub active_profile: String,
    #[serde(default)]
    pub ui: UiConfig,
    pub profiles: BTreeMap<String, Profile>,
}

/// Perfil individual con origen, destino y políticas de sincronización y playlists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub description: String,
    pub source: SourceConfig,
    pub destination: DestinationConfig,
    #[serde(default)]
    pub sync: SyncOptions,
    #[serde(default)]
    pub playlists: PlaylistOptions,
}

/// Origen de la biblioteca musical.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceConfig {
    Smb {
        server: String,
        share: String,
        #[serde(default)]
        subpath: String,
        #[serde(default = "default_true")]
        auto_mount: bool,
    },
    Local {
        path: PathBuf,
    },
}

/// Destino de sincronización (dispositivo extraíble o ruta directa).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DestinationConfig {
    Device {
        #[serde(default)]
        uuid: Option<String>,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        subpath: Option<String>,
        #[serde(default)]
        fallback_path: Option<PathBuf>,
    },
    Path {
        path: PathBuf,
    },
}

/// Opciones pasadas a `rsync`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncOptions {
    pub delete: bool,
    pub modify_window: u32,
    pub update_only: bool,
    pub exclude: Vec<String>,
    pub extra_args: Vec<String>,
}

impl Default for SyncOptions {
    fn default() -> Self {
        Self {
            delete: false,
            modify_window: 1,
            update_only: true,
            exclude: vec![
                ".Trash-*".to_string(),
                "System Volume Information/".to_string(),
                "$RECYCLE.BIN/".to_string(),
                "*.tmp".to_string(),
                "._*".to_string(),
                ".DS_Store".to_string(),
            ],
            extra_args: Vec::new(),
        }
    }
}

/// Formato de archivo de listas de reproducción.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaylistFormat {
    M3u,
    #[default]
    M3u8,
}

impl PlaylistFormat {
    /// Extensión sin punto correspondiente al formato.
    pub fn extension(self) -> &'static str {
        match self {
            PlaylistFormat::M3u => "m3u",
            PlaylistFormat::M3u8 => "m3u8",
        }
    }
}

/// Configuración del generador de listas M3U/M3U8.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistOptions {
    pub enabled: bool,
    pub format: PlaylistFormat,
    pub directory: String,
    pub extended_header: bool,
    pub relative_prefix: String,
    pub generate_artist: bool,
    pub generate_album: bool,
    pub generate_all: bool,
    pub all_tracks_name: String,
    pub clean_existing: bool,
    pub extensions: Vec<String>,
}

impl Default for PlaylistOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            format: PlaylistFormat::M3u8,
            directory: "Playlists".to_string(),
            extended_header: true,
            relative_prefix: "../".to_string(),
            generate_artist: true,
            generate_album: true,
            generate_all: true,
            all_tracks_name: "_All Tracks".to_string(),
            clean_existing: true,
            extensions: vec![
                "mp3".to_string(),
                "flac".to_string(),
                "m4a".to_string(),
                "wav".to_string(),
                "ogg".to_string(),
                "opus".to_string(),
                "aac".to_string(),
                "alac".to_string(),
                "wma".to_string(),
            ],
        }
    }
}

fn default_true() -> bool {
    true
}

impl Default for MixtapeConfig {
    fn default() -> Self {
        let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
        let fallback = PathBuf::from(format!("/run/media/{user}/MUSIC_SD"));

        let microsd = Profile {
            description: "Micro SD principal desde servidor SMB local".to_string(),
            source: SourceConfig::Smb {
                server: "192.168.1.100".to_string(),
                share: "music".to_string(),
                subpath: String::new(),
                auto_mount: true,
            },
            destination: DestinationConfig::Device {
                uuid: Some("XXXX-XXXX".to_string()),
                label: None,
                subpath: None,
                fallback_path: Some(fallback),
            },
            sync: SyncOptions::default(),
            playlists: PlaylistOptions::default(),
        };

        let mut profiles = BTreeMap::new();
        profiles.insert("microsd".to_string(), microsd);

        Self {
            active_profile: "microsd".to_string(),
            ui: UiConfig::default(),
            profiles,
        }
    }
}

impl MixtapeConfig {
    /// Carga la configuración desde `path_override` (o ruta por defecto).
    /// Devuelve `(config, ruta_resuelta, existía_en_disco)`.
    pub fn load_or_default(path_override: Option<&Path>) -> Result<(Self, PathBuf, bool)> {
        let path = path_override
            .map(Path::to_path_buf)
            .unwrap_or_else(default_config_path);

        if path.exists() {
            let content = fs::read_to_string(&path)?;
            let parsed: Self = toml::from_str(&content)?;
            Ok((parsed, path, true))
        } else {
            Ok((Self::default(), path, false))
        }
    }

    /// Serializa la configuración en TOML legible.
    pub fn to_toml_pretty(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Guarda la configuración en disco, creando los directorios padres si faltan.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let body = self.to_toml_pretty()?;
        fs::write(path, body)?;
        Ok(())
    }

    /// Obtiene un perfil por nombre explícito o el perfil activo.
    pub fn get_profile<'a>(&'a self, name: Option<&str>) -> Result<(&'a str, &'a Profile)> {
        let target = name.unwrap_or(&self.active_profile);
        let (key, profile) = self
            .profiles
            .get_key_value(target)
            .ok_or_else(|| MixtapeError::ProfileNotFound(target.to_string()))?;
        Ok((key.as_str(), profile))
    }

    /// Obtiene una referencia mutable a un perfil.
    pub fn get_profile_mut(&mut self, name: Option<&str>) -> Result<(String, &mut Profile)> {
        let target = name.unwrap_or(&self.active_profile).to_string();
        let profile = self
            .profiles
            .get_mut(&target)
            .ok_or_else(|| MixtapeError::ProfileNotFound(target.clone()))?;
        Ok((target, profile))
    }

    /// Cambia el perfil activo validando que exista.
    pub fn set_active_profile(&mut self, name: &str) -> Result<()> {
        if !self.profiles.contains_key(name) {
            return Err(MixtapeError::ProfileNotFound(name.to_string()));
        }
        self.active_profile = name.to_string();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn default_profile_has_valid_template() {
        let cfg = MixtapeConfig::default();
        assert_eq!(cfg.active_profile, "microsd");
        let (name, profile) = cfg.get_profile(None).expect("microsd exists");
        assert_eq!(name, "microsd");
        match &profile.source {
            SourceConfig::Smb {
                server,
                share,
                auto_mount,
                ..
            } => {
                assert_eq!(server, "192.168.1.100");
                assert_eq!(share, "music");
                assert!(*auto_mount);
            }
            _ => panic!("expected SMB source"),
        }
        match &profile.destination {
            DestinationConfig::Device {
                uuid,
                fallback_path,
                ..
            } => {
                assert_eq!(uuid.as_deref(), Some("XXXX-XXXX"));
                assert!(fallback_path.is_some());
            }
            _ => panic!("expected Device destination"),
        }
        assert_eq!(profile.sync.modify_window, 1);
        assert!(profile.sync.update_only);
        assert!(!profile.sync.delete);
    }

    #[test]
    fn toml_round_trip_and_profile_switch() {
        let dir = tempdir().unwrap();
        let cfg_path = dir.path().join("mixtape").join("config.toml");

        let mut cfg = MixtapeConfig::default();
        cfg.profiles.insert(
            "dap".to_string(),
            Profile {
                description: "Reproductor portátil".to_string(),
                source: SourceConfig::Local {
                    path: PathBuf::from("/mnt/music"),
                },
                destination: DestinationConfig::Path {
                    path: PathBuf::from("/run/media/user/DAP"),
                },
                sync: SyncOptions::default(),
                playlists: PlaylistOptions {
                    format: PlaylistFormat::M3u,
                    ..Default::default()
                },
            },
        );
        cfg.set_active_profile("dap").unwrap();
        assert!(cfg.set_active_profile("inexistente").is_err());

        cfg.save(&cfg_path).unwrap();
        let (loaded, loaded_path, existed) =
            MixtapeConfig::load_or_default(Some(&cfg_path)).unwrap();
        assert!(existed);
        assert_eq!(loaded_path, cfg_path);
        assert_eq!(loaded, cfg);
    }

    #[test]
    fn loads_legacy_toml_without_ui_section_and_roundtrips_custom_ui() {
        use crate::i18n::LanguageMode;
        use crate::theme::ThemeMode;

        let legacy = r#"
active_profile = "microsd"

[profiles.microsd]
description = "Demo"

[profiles.microsd.source]
kind = "local"
path = "/tmp/src"

[profiles.microsd.destination]
kind = "path"
path = "/tmp/dst"
"#;
        let parsed: MixtapeConfig = toml::from_str(legacy).unwrap();
        assert_eq!(parsed.ui, UiConfig::default());
        assert_eq!(parsed.ui.language, LanguageMode::System);

        let dir = tempdir().unwrap();
        let cfg_path = dir.path().join("config.toml");
        let mut custom = parsed;
        custom.ui = UiConfig {
            theme: ThemeMode::Light,
            accent: "#2FB578".to_string(),
            language: LanguageMode::En,
        };
        custom.save(&cfg_path).unwrap();

        let (reloaded, _, _) = MixtapeConfig::load_or_default(Some(&cfg_path)).unwrap();
        assert_eq!(reloaded.ui.theme, ThemeMode::Light);
        assert_eq!(reloaded.ui.accent, "#2FB578");
        assert_eq!(reloaded.ui.language, LanguageMode::En);
    }
}
