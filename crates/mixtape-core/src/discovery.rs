//! Descubrimiento de montajes SMB (GVFS / KIO-FUSE), dispositivos de almacenamiento (`lsblk`)
//! y cálculo de espacio libre en disco.

use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Deserializer};

use crate::config::{DestinationConfig, SourceConfig};
use crate::i18n::Language;
use crate::{MixtapeError, Result};

/// Método mediante el cual se resolvió el origen musical.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceMethod {
    Local,
    Gvfs,
    KioFuse,
    GvfsAutoMounted,
}

impl SourceMethod {
    pub fn label(self) -> &'static str {
        self.label_for(Language::Es)
    }

    pub fn label_for(self, lang: Language) -> &'static str {
        match (self, lang) {
            (SourceMethod::Local, _) => "Local",
            (SourceMethod::Gvfs, _) => "GVFS",
            (SourceMethod::KioFuse, _) => "KIO-FUSE",
            (SourceMethod::GvfsAutoMounted, Language::Es) => "GVFS (automontado)",
            (SourceMethod::GvfsAutoMounted, Language::En) => "GVFS (auto-mounted)",
        }
    }
}

/// Origen resuelto y verificado en disco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSource {
    pub path: PathBuf,
    pub method: SourceMethod,
    pub display: String,
}

/// Dispositivo o partición de almacenamiento detectado vía `lsblk`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageDevice {
    pub name: String,
    pub dev_path: String,
    pub label: Option<String>,
    pub uuid: Option<String>,
    pub mountpoint: Option<PathBuf>,
    pub size_bytes: u64,
    pub fs_size_bytes: Option<u64>,
    pub fs_avail_bytes: Option<u64>,
    pub removable: bool,
    pub transport: Option<String>,
    pub model: Option<String>,
}

/// Información de capacidad de un sistema de archivos montado.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiskSpace {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub used_percent: f32,
}

/// Estado de disponibilidad de espacio frente a una transferencia estimada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceStatus {
    Ok,
    LowSpace { margin_bytes: u64 },
    Insufficient { deficit_bytes: u64 },
}

/// Criterio con el que se resolvió el destino configurado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DestinationMatchKind {
    DirectPath,
    Uuid(String),
    Label(String),
    FallbackPath,
}

/// Destino resuelto con posible dispositivo y espacio disponible asociados.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedDestination {
    pub path: PathBuf,
    pub device: Option<StorageDevice>,
    pub space: Option<DiskSpace>,
    pub matched_by: String,
    pub match_kind: DestinationMatchKind,
}

impl ResolvedDestination {
    /// Descripción localizada del criterio de coincidencia del destino.
    pub fn matched_by_for(&self, lang: Language) -> String {
        match (&self.match_kind, lang) {
            (DestinationMatchKind::DirectPath, Language::Es) => "Ruta directa".to_string(),
            (DestinationMatchKind::DirectPath, Language::En) => "Direct path".to_string(),
            (DestinationMatchKind::Uuid(u), _) => format!("UUID {u}"),
            (DestinationMatchKind::Label(l), Language::Es) => format!("Etiqueta '{l}'"),
            (DestinationMatchKind::Label(l), Language::En) => format!("Label '{l}'"),
            (DestinationMatchKind::FallbackPath, Language::Es) => "Ruta alternativa".to_string(),
            (DestinationMatchKind::FallbackPath, Language::En) => "Fallback path".to_string(),
        }
    }
}

const SAFETY_MARGIN_BYTES: u64 = 32 * 1024 * 1024;
const LOW_SPACE_WARN_BYTES: u64 = 128 * 1024 * 1024;

/// Devuelve el directorio `/run/user/<uid>` del usuario actual.
pub fn current_run_user_dir() -> PathBuf {
    // SAFETY: `geteuid()` es una llamada POSIX sin estado mutable ni punteros.
    let uid = unsafe { libc::geteuid() };
    PathBuf::from(format!("/run/user/{uid}"))
}

/// Busca un recurso SMB ya montado en GVFS o KIO-FUSE dentro de `run_user_dir`.
pub fn find_smb_mount_in(
    run_user_dir: &Path,
    server: &str,
    share: &str,
) -> Option<(PathBuf, SourceMethod)> {
    let gvfs_dir = run_user_dir.join("gvfs");
    if gvfs_dir.is_dir() {
        let exact = gvfs_dir.join(format!("smb-share:server={server},share={share}"));
        if exact.is_dir() {
            return Some((exact, SourceMethod::Gvfs));
        }

        if let Ok(entries) = fs::read_dir(&gvfs_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let fname = entry.file_name();
                let name = fname.to_string_lossy();
                if let Some(rest) = name.strip_prefix("smb-share:") {
                    let mut matched_server = false;
                    let mut matched_share = false;
                    for kv in rest.split(',') {
                        if let Some((k, v)) = kv.split_once('=') {
                            if k.eq_ignore_ascii_case("server") && v.eq_ignore_ascii_case(server) {
                                matched_server = true;
                            } else if k.eq_ignore_ascii_case("share")
                                && v.eq_ignore_ascii_case(share)
                            {
                                matched_share = true;
                            }
                        }
                    }
                    if matched_server && matched_share {
                        return Some((path, SourceMethod::Gvfs));
                    }
                }
            }
        }
    }

    if let Ok(entries) = fs::read_dir(run_user_dir) {
        let server_lower = server.to_ascii_lowercase();
        for entry in entries.flatten() {
            let fname = entry.file_name();
            let name = fname.to_string_lossy();
            if !name.starts_with("kio-fuse-") {
                continue;
            }
            let smb_root = entry.path().join("smb");
            if !smb_root.is_dir() {
                continue;
            }
            if let Ok(hosts) = fs::read_dir(&smb_root) {
                for host_entry in hosts.flatten() {
                    let host_name = host_entry
                        .file_name()
                        .to_string_lossy()
                        .to_ascii_lowercase();
                    if host_name == server_lower || host_name.ends_with(&server_lower) {
                        let direct_share = host_entry.path().join(share);
                        if direct_share.is_dir() {
                            return Some((direct_share, SourceMethod::KioFuse));
                        }
                        if let Ok(shares) = fs::read_dir(host_entry.path()) {
                            for share_entry in shares.flatten() {
                                if share_entry
                                    .file_name()
                                    .to_string_lossy()
                                    .eq_ignore_ascii_case(share)
                                    && share_entry.path().is_dir()
                                {
                                    return Some((share_entry.path(), SourceMethod::KioFuse));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

/// Intenta montar un recurso SMB utilizando `gio mount smb://<server>/<share>`.
pub fn mount_smb_gio(server: &str, share: &str) -> Result<()> {
    let uri = format!("smb://{server}/{share}");
    let output = Command::new("gio").args(["mount", &uri]).output()?;
    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let msg = if !stderr.is_empty() {
        stderr
    } else if !stdout.is_empty() {
        stdout
    } else {
        "gio mount devolvió un error sin mensaje".to_string()
    };

    Err(MixtapeError::CommandFailed {
        command: format!("gio mount {uri}"),
        code: output.status.code(),
        message: msg,
    })
}

/// Resuelve un `SourceConfig` verificando que el directorio exista.
pub fn resolve_source(src: &SourceConfig, allow_auto_mount: bool) -> Result<ResolvedSource> {
    match src {
        SourceConfig::Local { path } => {
            if !path.is_dir() {
                return Err(MixtapeError::SourceNotFound(path.clone()));
            }
            Ok(ResolvedSource {
                path: path.clone(),
                method: SourceMethod::Local,
                display: path.display().to_string(),
            })
        }
        SourceConfig::Smb {
            server,
            share,
            subpath,
            auto_mount,
        } => {
            let run_user = current_run_user_dir();
            let (base_path, method) = match find_smb_mount_in(&run_user, server, share) {
                Some(found) => found,
                None if *auto_mount && allow_auto_mount => {
                    mount_smb_gio(server, share)?;
                    let (mounted_path, _) = find_smb_mount_in(&run_user, server, share)
                        .ok_or_else(|| MixtapeError::SmbNotMounted {
                            server: server.clone(),
                            share: share.clone(),
                        })?;
                    (mounted_path, SourceMethod::GvfsAutoMounted)
                }
                None => {
                    return Err(MixtapeError::SmbNotMounted {
                        server: server.clone(),
                        share: share.clone(),
                    });
                }
            };

            let clean_sub = subpath.trim().trim_matches('/');
            let final_path = if clean_sub.is_empty() {
                base_path
            } else {
                base_path.join(clean_sub)
            };

            if !final_path.is_dir() {
                return Err(MixtapeError::SourceNotFound(final_path));
            }

            let display = if clean_sub.is_empty() {
                format!("//{server}/{share}")
            } else {
                format!("//{server}/{share}/{clean_sub}")
            };

            Ok(ResolvedSource {
                path: final_path,
                method,
                display,
            })
        }
    }
}

/// Ejecuta `lsblk --json -b` y devuelve la lista aplanada de dispositivos/particiones.
pub fn discover_devices() -> Result<Vec<StorageDevice>> {
    let output = Command::new("lsblk")
        .args([
            "--json",
            "-b",
            "-o",
            "NAME,PATH,LABEL,UUID,MOUNTPOINT,SIZE,FSAVAIL,FSSIZE,RM,TRAN,TYPE,MODEL",
        ])
        .output()?;

    if !output.status.success() {
        return Err(MixtapeError::CommandFailed {
            command: "lsblk".to_string(),
            code: output.status.code(),
            message: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }

    let json = String::from_utf8_lossy(&output.stdout);
    parse_lsblk_json(&json)
}

#[derive(Debug, Deserialize)]
struct LsblkRoot {
    #[serde(default)]
    blockdevices: Vec<LsblkNode>,
}

#[derive(Debug, Deserialize)]
struct LsblkNode {
    name: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    uuid: Option<String>,
    #[serde(default)]
    mountpoint: Option<String>,
    #[serde(default, deserialize_with = "de_opt_u64")]
    size: Option<u64>,
    #[serde(default, deserialize_with = "de_opt_u64")]
    fsavail: Option<u64>,
    #[serde(default, deserialize_with = "de_opt_u64")]
    fssize: Option<u64>,
    #[serde(default, deserialize_with = "de_opt_bool")]
    rm: Option<bool>,
    #[serde(default)]
    tran: Option<String>,
    #[serde(rename = "type", default)]
    dev_type: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    children: Vec<LsblkNode>,
}

fn de_opt_u64<'de, D>(deserializer: D) -> std::result::Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::Number(n) => Ok(n.as_u64()),
        serde_json::Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                Ok(None)
            } else {
                t.parse::<u64>().map(Some).map_err(serde::de::Error::custom)
            }
        }
        _ => Ok(None),
    }
}

fn de_opt_bool<'de, D>(deserializer: D) -> std::result::Result<Option<bool>, D::Error>
where
    D: Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::Bool(b) => Ok(Some(b)),
        serde_json::Value::Number(n) => Ok(n.as_u64().map(|v| v != 0)),
        serde_json::Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" => Ok(Some(true)),
            "0" | "false" | "no" | "" => Ok(Some(false)),
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

/// Parsea la salida JSON de `lsblk` heredando metadatos del disco padre en sus particiones.
pub fn parse_lsblk_json(json: &str) -> Result<Vec<StorageDevice>> {
    let root: LsblkRoot = serde_json::from_str(json)
        .map_err(|e| MixtapeError::InvalidInput(format!("JSON inválido de lsblk: {e}")))?;

    let mut out = Vec::new();
    for node in &root.blockdevices {
        collect_lsblk_node(node, false, None, None, &mut out);
    }
    Ok(out)
}

fn clean_opt_str(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|t| !t.is_empty())
        .map(ToOwned::to_owned)
}

fn collect_lsblk_node(
    node: &LsblkNode,
    parent_rm: bool,
    parent_tran: Option<&str>,
    parent_model: Option<&str>,
    out: &mut Vec<StorageDevice>,
) {
    let dev_type = node.dev_type.as_deref().unwrap_or("");
    if dev_type == "loop" || node.name.starts_with("zram") {
        return;
    }

    let own_rm = node.rm.unwrap_or(parent_rm);
    let own_tran =
        clean_opt_str(node.tran.as_deref()).or_else(|| parent_tran.map(ToOwned::to_owned));
    let own_model =
        clean_opt_str(node.model.as_deref()).or_else(|| parent_model.map(ToOwned::to_owned));

    if !node.children.is_empty() {
        for child in &node.children {
            collect_lsblk_node(
                child,
                own_rm,
                own_tran.as_deref(),
                own_model.as_deref(),
                out,
            );
        }
        // Solo incluimos el disco padre si además está montado directamente.
        if node
            .mountpoint
            .as_deref()
            .is_none_or(|m| m.trim().is_empty() || m == "[SWAP]")
        {
            return;
        }
    }

    let mount_str = clean_opt_str(node.mountpoint.as_deref());
    if mount_str.as_deref() == Some("[SWAP]") {
        return;
    }

    let mountpoint = mount_str.map(PathBuf::from);
    let tran_is_removable = own_tran
        .as_deref()
        .is_some_and(|t| matches!(t.to_ascii_lowercase().as_str(), "usb" | "mmc" | "sd"));
    let mount_is_media = mountpoint
        .as_deref()
        .is_some_and(|p| p.starts_with("/run/media") || p.starts_with("/media"));
    let removable = own_rm || tran_is_removable || mount_is_media;

    let dev_path =
        clean_opt_str(node.path.as_deref()).unwrap_or_else(|| format!("/dev/{}", node.name));

    out.push(StorageDevice {
        name: node.name.clone(),
        dev_path,
        label: clean_opt_str(node.label.as_deref()),
        uuid: clean_opt_str(node.uuid.as_deref()),
        mountpoint,
        size_bytes: node.size.unwrap_or(0),
        fs_size_bytes: node.fssize,
        fs_avail_bytes: node.fsavail,
        removable,
        transport: own_tran,
        model: own_model,
    });
}

/// Intenta montar un dispositivo de bloques usando `udisksctl` (o `gio mount -d`).
pub fn mount_block_device(dev_path: &str) -> Result<String> {
    let udisks = Command::new("udisksctl")
        .args(["mount", "-b", dev_path, "--no-user-interaction"])
        .output();

    if let Ok(out) = udisks {
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
        }
        let gio = Command::new("gio").args(["mount", "-d", dev_path]).output();
        if let Ok(gio_out) = gio
            && gio_out.status.success()
        {
            return Ok(String::from_utf8_lossy(&gio_out.stdout).trim().to_string());
        }
        return Err(MixtapeError::CommandFailed {
            command: format!("udisksctl mount -b {dev_path}"),
            code: out.status.code(),
            message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }

    let gio_out = Command::new("gio")
        .args(["mount", "-d", dev_path])
        .output()?;
    if gio_out.status.success() {
        Ok(String::from_utf8_lossy(&gio_out.stdout).trim().to_string())
    } else {
        Err(MixtapeError::CommandFailed {
            command: format!("gio mount -d {dev_path}"),
            code: gio_out.status.code(),
            message: String::from_utf8_lossy(&gio_out.stderr).trim().to_string(),
        })
    }
}

/// Consulta el espacio total y disponible en el sistema de archivos de `path` usando `statvfs`.
pub fn disk_space(path: &Path) -> Result<DiskSpace> {
    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| MixtapeError::InvalidInput("La ruta contiene un byte nulo".to_string()))?;

    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c_path` es un CString válido terminado en NUL y `stat` es memoria inicializada.
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return Err(MixtapeError::Io(std::io::Error::last_os_error()));
    }

    let frsize = if stat.f_frsize > 0 {
        stat.f_frsize as u64
    } else {
        stat.f_bsize as u64
    };
    let total_bytes = (stat.f_blocks as u64).saturating_mul(frsize);
    let available_bytes = (stat.f_bavail as u64).saturating_mul(frsize);
    let free_root_bytes = (stat.f_bfree as u64).saturating_mul(frsize);
    let used_bytes = total_bytes.saturating_sub(free_root_bytes);
    let used_percent = if total_bytes > 0 {
        (used_bytes as f64 / total_bytes as f64 * 100.0) as f32
    } else {
        0.0
    };

    Ok(DiskSpace {
        total_bytes,
        available_bytes,
        used_bytes,
        used_percent,
    })
}

/// Evalúa si el espacio disponible alcanza para copiar `needed_bytes` dejando margen de seguridad.
pub fn check_space(space: &DiskSpace, needed_bytes: u64) -> SpaceStatus {
    let required = needed_bytes.saturating_add(SAFETY_MARGIN_BYTES);
    if space.available_bytes < required {
        SpaceStatus::Insufficient {
            deficit_bytes: required.saturating_sub(space.available_bytes),
        }
    } else {
        let margin_bytes = space.available_bytes.saturating_sub(required);
        if margin_bytes < LOW_SPACE_WARN_BYTES {
            SpaceStatus::LowSpace { margin_bytes }
        } else {
            SpaceStatus::Ok
        }
    }
}

/// Resuelve un `DestinationConfig` contra los dispositivos detectados por `lsblk`.
pub fn resolve_destination(
    dest: &DestinationConfig,
    devices: &[StorageDevice],
) -> Result<ResolvedDestination> {
    match dest {
        DestinationConfig::Path { path } => {
            if !path.is_dir() {
                return Err(MixtapeError::DestinationNotFound(
                    path.display().to_string(),
                ));
            }
            let matched_dev = devices
                .iter()
                .find(|d| {
                    d.mountpoint
                        .as_deref()
                        .is_some_and(|mp| path.starts_with(mp))
                })
                .cloned();
            let space = disk_space(path).ok();
            Ok(ResolvedDestination {
                path: path.clone(),
                device: matched_dev,
                space,
                matched_by: "Ruta directa".to_string(),
                match_kind: DestinationMatchKind::DirectPath,
            })
        }
        DestinationConfig::Device {
            uuid,
            label,
            subpath,
            fallback_path,
        } => {
            let uuid_clean = uuid.as_deref().map(str::trim).filter(|s| !s.is_empty());
            let label_clean = label.as_deref().map(str::trim).filter(|s| !s.is_empty());

            let by_uuid = uuid_clean.and_then(|u| {
                devices.iter().find(|d| {
                    d.uuid
                        .as_deref()
                        .is_some_and(|du| du.eq_ignore_ascii_case(u))
                })
            });
            let (matched, matched_label, match_kind) = if let Some(dev) = by_uuid {
                let u = uuid_clean.unwrap_or_default().to_string();
                (
                    Some(dev),
                    format!("UUID {u}"),
                    DestinationMatchKind::Uuid(u),
                )
            } else if let Some(lbl) = label_clean {
                let dev = devices.iter().find(|d| {
                    d.label
                        .as_deref()
                        .is_some_and(|dl| dl.eq_ignore_ascii_case(lbl))
                });
                (
                    dev,
                    format!("Etiqueta '{lbl}'"),
                    DestinationMatchKind::Label(lbl.to_string()),
                )
            } else {
                (None, String::new(), DestinationMatchKind::FallbackPath)
            };

            if let Some(dev) = matched {
                let Some(mp) = &dev.mountpoint else {
                    return Err(MixtapeError::DeviceNotMounted {
                        label_or_uuid: dev
                            .label
                            .clone()
                            .or_else(|| dev.uuid.clone())
                            .unwrap_or_else(|| dev.name.clone()),
                        dev_path: dev.dev_path.clone(),
                    });
                };

                let clean_sub = subpath.as_deref().unwrap_or("").trim().trim_matches('/');
                let final_path = if clean_sub.is_empty() {
                    mp.clone()
                } else {
                    mp.join(clean_sub)
                };

                if !final_path.is_dir() {
                    return Err(MixtapeError::DestinationNotFound(
                        final_path.display().to_string(),
                    ));
                }

                let space = disk_space(&final_path).ok();
                return Ok(ResolvedDestination {
                    path: final_path,
                    device: Some(dev.clone()),
                    space,
                    matched_by: matched_label,
                    match_kind,
                });
            }

            if let Some(fb) = fallback_path
                && fb.is_dir()
            {
                let space = disk_space(fb).ok();
                return Ok(ResolvedDestination {
                    path: fb.clone(),
                    device: None,
                    space,
                    matched_by: "Ruta alternativa (fallback)".to_string(),
                    match_kind: DestinationMatchKind::FallbackPath,
                });
            }

            let desc = uuid_clean
                .map(|u| format!("UUID {u}"))
                .or_else(|| label_clean.map(|l| format!("'{l}'")))
                .or_else(|| fallback_path.as_ref().map(|p| p.display().to_string()))
                .unwrap_or_else(|| "-".to_string());
            Err(MixtapeError::DestinationNotFound(desc))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn finds_gvfs_and_kio_mounts() {
        let dir = tempdir().unwrap();
        let run_user = dir.path();

        // GVFS exacto
        let gvfs_exact = run_user.join("gvfs/smb-share:server=192.168.1.100,share=music");
        fs::create_dir_all(&gvfs_exact).unwrap();
        let found = find_smb_mount_in(run_user, "192.168.1.100", "music").unwrap();
        assert_eq!(found, (gvfs_exact.clone(), SourceMethod::Gvfs));
        fs::remove_dir_all(run_user.join("gvfs")).unwrap();

        // GVFS con usuario/dominio extra
        let gvfs_user = run_user
            .join("gvfs/smb-share:domain=WORKGROUP,server=192.168.1.100,share=music,user=demo");
        fs::create_dir_all(&gvfs_user).unwrap();
        let found = find_smb_mount_in(run_user, "192.168.1.100", "music").unwrap();
        assert_eq!(found, (gvfs_user, SourceMethod::Gvfs));
        fs::remove_dir_all(run_user.join("gvfs")).unwrap();

        // KIO-FUSE
        let kio = run_user.join("kio-fuse-abc123/smb/demo@192.168.1.100/music");
        fs::create_dir_all(&kio).unwrap();
        let found = find_smb_mount_in(run_user, "192.168.1.100", "music").unwrap();
        assert_eq!(found, (kio, SourceMethod::KioFuse));

        assert!(find_smb_mount_in(run_user, "10.0.0.1", "other").is_none());
    }

    #[test]
    fn parses_lsblk_json_with_parent_inheritance() {
        let sample = r#"{
            "blockdevices": [
                {
                    "name": "mmcblk0",
                    "path": "/dev/mmcblk0",
                    "label": null,
                    "uuid": null,
                    "mountpoint": null,
                    "size": 128000000000,
                    "fsavail": null,
                    "fssize": null,
                    "rm": true,
                    "tran": "mmc",
                    "type": "disk",
                    "model": "SD128G",
                    "children": [
                        {
                            "name": "mmcblk0p1",
                            "path": "/dev/mmcblk0p1",
                            "label": "DAP_SD",
                            "uuid": "1234-ABCD",
                            "mountpoint": "/run/media/user/DAP_SD",
                            "size": "127990000000",
                            "fsavail": 42000000000,
                            "fssize": 127900000000,
                            "rm": null,
                            "tran": null,
                            "type": "part",
                            "model": null
                        }
                    ]
                },
                {
                    "name": "nvme0n1",
                    "path": "/dev/nvme0n1",
                    "label": null,
                    "uuid": null,
                    "mountpoint": null,
                    "size": 1000203091968,
                    "fsavail": null,
                    "fssize": null,
                    "rm": false,
                    "tran": "nvme",
                    "type": "disk",
                    "model": "KINGSTON",
                    "children": [
                        {
                            "name": "nvme0n1p1",
                            "path": "/dev/nvme0n1p1",
                            "label": "SYSTEM",
                            "uuid": "1111-2222",
                            "mountpoint": "/",
                            "size": 1000000000000,
                            "fsavail": 50000000000,
                            "fssize": 1000000000000,
                            "rm": false,
                            "tran": null,
                            "type": "part",
                            "model": null
                        }
                    ]
                }
            ]
        }"#;

        let devices = parse_lsblk_json(sample).unwrap();
        assert_eq!(devices.len(), 2);

        let sd = &devices[0];
        assert_eq!(sd.name, "mmcblk0p1");
        assert!(sd.removable);
        assert_eq!(sd.transport.as_deref(), Some("mmc"));
        assert_eq!(sd.model.as_deref(), Some("SD128G"));
        assert_eq!(sd.uuid.as_deref(), Some("1234-ABCD"));
        assert_eq!(sd.size_bytes, 127990000000);

        let nvme = &devices[1];
        assert!(!nvme.removable);
        assert_eq!(nvme.transport.as_deref(), Some("nvme"));
        assert_eq!(nvme.model.as_deref(), Some("KINGSTON"));
    }

    #[test]
    fn disk_space_and_check_work_on_temp_dir() {
        let dir = tempdir().unwrap();
        let space = disk_space(dir.path()).unwrap();
        assert!(space.total_bytes > 0);
        assert_eq!(check_space(&space, 0), SpaceStatus::Ok);
        assert!(matches!(
            check_space(&space, space.available_bytes),
            SpaceStatus::Insufficient { .. }
        ));
    }

    #[test]
    fn formats_destination_match_kind_for_es_and_en() {
        let dir = tempdir().unwrap();
        let res = resolve_destination(
            &DestinationConfig::Path {
                path: dir.path().to_path_buf(),
            },
            &[],
        )
        .unwrap();
        assert_eq!(res.match_kind, DestinationMatchKind::DirectPath);
        assert_eq!(res.matched_by_for(Language::Es), "Ruta directa");
        assert_eq!(res.matched_by_for(Language::En), "Direct path");
    }
}
