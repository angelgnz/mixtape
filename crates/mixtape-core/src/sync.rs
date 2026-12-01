//! Ejecución de `rsync`, streaming de progreso en tiempo real y análisis de cambios.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::SyncOptions;
use crate::i18n::Language;
use crate::{MixtapeError, Result};

/// Tipo de cambio detectado por `rsync --itemize-changes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Updated,
    Deleted,
    MetadataOnly,
    Directory,
}

impl ChangeKind {
    pub fn label(self) -> &'static str {
        self.label_for(Language::Es)
    }

    pub fn label_for(self, lang: Language) -> &'static str {
        match (self, lang) {
            (ChangeKind::Added, Language::Es) => "Nuevo",
            (ChangeKind::Added, Language::En) => "Added",
            (ChangeKind::Updated, Language::Es) => "Actualizado",
            (ChangeKind::Updated, Language::En) => "Updated",
            (ChangeKind::Deleted, Language::Es) => "Borrado",
            (ChangeKind::Deleted, Language::En) => "Deleted",
            (ChangeKind::MetadataOnly, Language::Es) => "Metadatos",
            (ChangeKind::MetadataOnly, Language::En) => "Metadata",
            (ChangeKind::Directory, Language::Es) => "Carpeta",
            (ChangeKind::Directory, Language::En) => "Folder",
        }
    }
}

/// Elemento cambiado reportado durante la sincronización o simulación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub kind: ChangeKind,
    pub size_bytes: u64,
    pub rel_path: String,
}

/// Estado instantáneo parseado desde `rsync --info=progress2`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncProgress {
    pub bytes_transferred: u64,
    pub percent: u8,
    pub speed: String,
    pub eta: String,
    pub files_transferred: u64,
    pub remaining_checks: Option<(u64, u64)>,
    pub current_file: Option<String>,
}

impl SyncProgress {
    /// Devuelve `(verificados, total)` a partir de `to-chk`/`ir-chk` cuando `total > 0`.
    pub fn checked_files(&self) -> Option<(u64, u64)> {
        let (rem, total) = self.remaining_checks?;
        if total == 0 {
            return None;
        }
        Some((total.saturating_sub(rem), total))
    }

    /// Calcula el porcentaje efectivo combinando el `%` global de rsync, el progreso por bytes
    /// esperados (útil en actualizaciones pequeñas dentro de bibliotecas grandes) y archivos verificados.
    pub fn effective_percent(&self, expected_transfer_bytes: Option<u64>) -> f32 {
        if let Some(exp) = expected_transfer_bytes
            && exp > 0
            && self.bytes_transferred > 0
        {
            let delta_pct = (self.bytes_transferred as f32 / exp as f32 * 100.0).min(100.0);
            let mut pct = delta_pct.max(self.percent as f32);
            if let Some((rem, _)) = self.remaining_checks
                && rem > 0
            {
                pct = pct.min(99.0);
            }
            return pct.clamp(0.0, 100.0);
        }

        if let Some((checked, total)) = self.checked_files() {
            return (self.percent as f32)
                .max(checked as f32 / total as f32 * 100.0)
                .clamp(0.0, 100.0);
        }

        (self.percent as f32).clamp(0.0, 100.0)
    }
}

/// Resumen completo al finalizar una ejecución de `rsync`.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncReport {
    pub dry_run: bool,
    pub cancelled: bool,
    pub exit_code: Option<i32>,
    pub duration_secs: f64,
    pub changes: Vec<FileChange>,
    pub added_count: usize,
    pub added_bytes: u64,
    pub updated_count: usize,
    pub updated_bytes: u64,
    pub deleted_count: usize,
    pub total_transferred_bytes: u64,
    pub total_source_bytes: Option<u64>,
    pub stderr_lines: Vec<String>,
}

impl SyncReport {
    /// Bytes netos estimados a transferir según los cambios detectados.
    pub fn pending_transfer_bytes(&self) -> u64 {
        self.added_bytes.saturating_add(self.updated_bytes)
    }
}

/// Eventos en vivo emitidos por `run_sync`.
#[derive(Debug, Clone)]
pub enum SyncEvent {
    Started {
        command_preview: String,
        dry_run: bool,
    },
    Progress(SyncProgress),
    FileChanged(FileChange),
    LogLine(String),
    Finished(SyncReport),
}

/// Parámetros de una ejecución de `rsync`.
#[derive(Debug, Clone)]
pub struct SyncRequest {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub options: SyncOptions,
    pub dry_run: bool,
    pub protected_dirs: Vec<String>,
}

fn ensure_trailing_slash(path: &Path) -> String {
    let s = path.to_string_lossy();
    if s.ends_with('/') {
        s.into_owned()
    } else {
        format!("{s}/")
    }
}

/// Construye la lista exacta de argumentos para invocar `rsync`.
pub fn build_rsync_args(req: &SyncRequest) -> Vec<String> {
    let mut args = vec![
        "-rt".to_string(),
        format!("--modify-window={}", req.options.modify_window),
        "--itemize-changes".to_string(),
        "--out-format=%i|%l|%n".to_string(),
        "--stats".to_string(),
        "--no-inc-recursive".to_string(),
        "--info=progress2".to_string(),
    ];

    if req.options.update_only {
        args.push("-u".to_string());
    }
    if req.options.delete {
        args.push("--delete".to_string());
    }
    if req.dry_run {
        args.push("--dry-run".to_string());
    }

    for pattern in &req.options.exclude {
        let trimmed = pattern.trim();
        if !trimmed.is_empty() {
            args.push(format!("--exclude={trimmed}"));
        }
    }
    for dir in &req.protected_dirs {
        let clean = dir.trim().trim_matches('/');
        if !clean.is_empty() {
            args.push(format!("--exclude=/{clean}/"));
        }
    }

    for extra in &req.options.extra_args {
        let trimmed = extra.trim();
        if !trimmed.is_empty() {
            args.push(trimmed.to_string());
        }
    }

    args.push(ensure_trailing_slash(&req.source));
    args.push(ensure_trailing_slash(&req.destination));
    args
}

/// Parsea una línea emitida por `--out-format=%i|%l|%n`.
pub fn parse_out_format_line(line: &str) -> Option<FileChange> {
    let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
    if trimmed.is_empty() {
        return None;
    }

    if let Some((code, rest)) = trimmed.split_once('|')
        && let Some((size_str, rel_path)) = rest.split_once('|')
    {
        let size_bytes = size_str.trim().replace(',', "").parse::<u64>().unwrap_or(0);
        let code_trim = code.trim();
        let path_clean = rel_path.trim().to_string();
        if path_clean.is_empty() {
            return None;
        }

        if code_trim.starts_with("*deleting") {
            return Some(FileChange {
                kind: ChangeKind::Deleted,
                size_bytes,
                rel_path: path_clean,
            });
        }

        if code_trim.len() < 2 {
            return None;
        }

        let bytes = code_trim.as_bytes();
        let kind = if bytes.get(1) == Some(&b'd') {
            ChangeKind::Directory
        } else if code_trim.starts_with(">f+++++++++")
            || code_trim.starts_with("cf+++++++++")
            || code_trim.starts_with("<f+++++++++")
        {
            ChangeKind::Added
        } else if code_trim.starts_with(">f")
            || code_trim.starts_with("cf")
            || code_trim.starts_with("<f")
        {
            ChangeKind::Updated
        } else if code_trim.starts_with(".f") {
            ChangeKind::MetadataOnly
        } else {
            return None;
        };

        return Some(FileChange {
            kind,
            size_bytes,
            rel_path: path_clean,
        });
    }

    // Respaldo en caso de que rsync imprima `*deleting   ruta/archivo` sin delimitadores `|`.
    if let Some(rest) = trimmed.strip_prefix("*deleting") {
        let path_clean = rest.trim().to_string();
        if !path_clean.is_empty() {
            return Some(FileChange {
                kind: ChangeKind::Deleted,
                size_bytes: 0,
                rel_path: path_clean,
            });
        }
    }

    None
}

/// Parsea un contador de bytes de `--info=progress2` (entero plano, sufijo `B` de rsync 3.5+ o unidades K/M/G/T).
pub fn parse_progress2_bytes(token: &str) -> Option<u64> {
    let cleaned = token.trim().replace(',', "");
    if cleaned.is_empty() {
        return None;
    }

    let split_idx = cleaned
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(cleaned.len());
    let (num_part, unit_part) = cleaned.split_at(split_idx);
    if num_part.is_empty() || num_part == "." {
        return None;
    }

    let unit = unit_part.trim().to_ascii_lowercase();
    if unit.is_empty() || unit == "b" {
        if let Ok(exact) = num_part.parse::<u64>() {
            return Some(exact);
        }
        let val = num_part.parse::<f64>().ok()?;
        return Some(val.max(0.0).round() as u64);
    }

    let mult: f64 = match unit.as_str() {
        "k" | "kb" => 1_000.0,
        "kib" => 1_024.0,
        "m" | "mb" => 1_000_000.0,
        "mib" => 1_048_576.0,
        "g" | "gb" => 1_000_000_000.0,
        "gib" => 1_073_741_824.0,
        "t" | "tb" => 1_000_000_000_000.0,
        "tib" => 1_099_511_627_776.0,
        _ => return None,
    };

    let val = num_part.parse::<f64>().ok()?;
    if !val.is_finite() || val < 0.0 {
        return None;
    }
    Some((val * mult).round() as u64)
}

/// Parsea una línea de progreso emitida por `rsync --info=progress2`.
pub fn parse_progress2_line(line: &str) -> Option<SyncProgress> {
    let trimmed = line.trim();
    if trimmed.is_empty() || !trimmed.contains('%') {
        return None;
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() < 3 {
        return None;
    }

    let percent_idx = tokens.iter().position(|t| t.ends_with('%'))?;
    if percent_idx == 0 {
        return None;
    }

    let bytes_transferred = parse_progress2_bytes(tokens[percent_idx - 1])?;
    let pct_str = tokens[percent_idx].trim_end_matches('%');
    let percent = pct_str.parse::<u8>().ok()?.min(100);

    let mut speed = String::new();
    let mut eta = String::new();
    for tok in tokens.iter().skip(percent_idx + 1) {
        if tok.ends_with("/s") && speed.is_empty() {
            speed = (*tok).to_string();
        } else if eta.is_empty()
            && tok.contains(':')
            && tok.chars().all(|c| c.is_ascii_digit() || c == ':')
        {
            eta = (*tok).to_string();
        }
    }

    if speed.is_empty() && eta.is_empty() {
        return None;
    }

    let mut files_transferred = 0u64;
    let mut remaining_checks = None;
    if let Some(open) = trimmed.find('(')
        && let Some(close) = trimmed[open..].find(')')
    {
        let inner = &trimmed[open + 1..open + close];
        for part in inner.split(',') {
            let p = part.trim();
            if let Some(num) = p.strip_prefix("xfr#") {
                files_transferred = num.trim().parse::<u64>().unwrap_or(0);
            } else if let Some(chk) = p
                .strip_prefix("to-chk=")
                .or_else(|| p.strip_prefix("ir-chk="))
                && let Some((rem_s, tot_s)) = chk.split_once('/')
                && let (Ok(rem), Ok(tot)) =
                    (rem_s.trim().parse::<u64>(), tot_s.trim().parse::<u64>())
            {
                remaining_checks = Some((rem, tot));
            }
        }
    }

    Some(SyncProgress {
        bytes_transferred,
        percent,
        speed,
        eta,
        files_transferred,
        remaining_checks,
        current_file: None,
    })
}

/// Parsea líneas resumen de `--stats` para poblar totales de tamaño.
pub fn parse_stats_line(line: &str, report: &mut SyncReport) {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("Total file size:") {
        if let Some(val) = parse_rsync_stat_bytes(rest) {
            report.total_source_bytes = Some(val);
        }
    } else if let Some(rest) = trimmed.strip_prefix("Total transferred file size:")
        && let Some(val) = parse_rsync_stat_bytes(rest)
    {
        report.total_transferred_bytes = val;
    }
}

fn parse_rsync_stat_bytes(raw: &str) -> Option<u64> {
    let token = raw.split_whitespace().next()?;
    token.replace(',', "").parse::<u64>().ok()
}

/// Ejecuta `rsync` en streaming emitiendo eventos de progreso, cambios y resumen final.
pub fn run_sync<F: FnMut(SyncEvent)>(
    req: &SyncRequest,
    cancel: Arc<AtomicBool>,
    mut on_event: F,
) -> Result<SyncReport> {
    if !req.source.is_dir() {
        return Err(MixtapeError::SourceNotFound(req.source.clone()));
    }
    if !req.destination.is_dir() {
        return Err(MixtapeError::DestinationNotFound(
            req.destination.display().to_string(),
        ));
    }

    let args = build_rsync_args(req);
    let command_preview = format!("rsync {}", args.join(" "));
    on_event(SyncEvent::Started {
        command_preview,
        dry_run: req.dry_run,
    });

    let started = Instant::now();
    let mut child = Command::new("rsync")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                MixtapeError::CommandFailed {
                    command: "rsync".to_string(),
                    code: None,
                    message: "No se encontró el ejecutable `rsync` en PATH".to_string(),
                }
            } else {
                MixtapeError::Io(e)
            }
        })?;

    let child_pid = child.id();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let stderr_handle = thread::spawn(move || {
        let mut lines = Vec::new();
        if let Some(mut err) = stderr {
            let mut buf = String::new();
            let _ = err.read_to_string(&mut buf);
            for line in buf.lines() {
                let t = line.trim();
                if !t.is_empty() {
                    lines.push(t.to_string());
                }
            }
        }
        lines
    });

    let done_flag = Arc::new(AtomicBool::new(false));
    let cancel_watch = Arc::clone(&cancel);
    let done_watch = Arc::clone(&done_flag);
    let cancel_thread = thread::spawn(move || {
        while !done_watch.load(Ordering::Relaxed) {
            if cancel_watch.load(Ordering::Relaxed) {
                // SAFETY: `child_pid` corresponde al subproceso `rsync` vivo mientras `done_watch` sea false.
                unsafe {
                    libc::kill(child_pid as libc::pid_t, libc::SIGTERM);
                }
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    });

    let mut report = SyncReport {
        dry_run: req.dry_run,
        cancelled: false,
        exit_code: None,
        duration_secs: 0.0,
        changes: Vec::new(),
        added_count: 0,
        added_bytes: 0,
        updated_count: 0,
        updated_bytes: 0,
        deleted_count: 0,
        total_transferred_bytes: 0,
        total_source_bytes: None,
        stderr_lines: Vec::new(),
    };

    let mut last_file: Option<String> = None;
    let mut last_progress = SyncProgress::default();

    if let Some(mut out) = stdout {
        let mut chunk = [0u8; 4096];
        let mut pending = Vec::new();

        loop {
            if cancel.load(Ordering::Relaxed) {
                report.cancelled = true;
                break;
            }
            let n = out.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            for &b in &chunk[..n] {
                if b == b'\n' || b == b'\r' {
                    if !pending.is_empty() {
                        let line = String::from_utf8_lossy(&pending).into_owned();
                        pending.clear();
                        handle_stdout_line(
                            &line,
                            &mut report,
                            &mut last_file,
                            &mut last_progress,
                            &mut on_event,
                        );
                    }
                } else {
                    pending.push(b);
                }
            }
        }

        if !pending.is_empty() {
            let line = String::from_utf8_lossy(&pending).into_owned();
            handle_stdout_line(
                &line,
                &mut report,
                &mut last_file,
                &mut last_progress,
                &mut on_event,
            );
        }
    }

    let status = child.wait()?;
    done_flag.store(true, Ordering::Relaxed);
    let _ = cancel_thread.join();
    report.stderr_lines = stderr_handle.join().unwrap_or_default();
    report.exit_code = status.code();
    report.duration_secs = started.elapsed().as_secs_f64();

    if cancel.load(Ordering::Relaxed) {
        report.cancelled = true;
    }

    for change in &report.changes {
        match change.kind {
            ChangeKind::Added => {
                report.added_count += 1;
                report.added_bytes = report.added_bytes.saturating_add(change.size_bytes);
            }
            ChangeKind::Updated => {
                report.updated_count += 1;
                report.updated_bytes = report.updated_bytes.saturating_add(change.size_bytes);
            }
            ChangeKind::Deleted => {
                report.deleted_count += 1;
            }
            ChangeKind::MetadataOnly | ChangeKind::Directory => {}
        }
    }

    if !report.cancelled && !status.success() {
        let detail = if report.stderr_lines.is_empty() {
            format!("rsync finalizó con código {:?}", report.exit_code)
        } else {
            report.stderr_lines.join(" | ")
        };
        return Err(MixtapeError::CommandFailed {
            command: "rsync".to_string(),
            code: report.exit_code,
            message: detail,
        });
    }

    on_event(SyncEvent::Finished(report.clone()));
    Ok(report)
}

fn handle_stdout_line<F: FnMut(SyncEvent)>(
    line: &str,
    report: &mut SyncReport,
    last_file: &mut Option<String>,
    last_progress: &mut SyncProgress,
    on_event: &mut F,
) {
    if let Some(mut prog) = parse_progress2_line(line) {
        if prog.current_file.is_none() {
            prog.current_file = last_file.clone();
        }
        if prog.files_transferred == 0 && last_progress.files_transferred > 0 {
            prog.files_transferred = last_progress.files_transferred;
        }
        if prog.remaining_checks.is_none() {
            prog.remaining_checks = last_progress.remaining_checks;
        }
        *last_progress = prog.clone();
        on_event(SyncEvent::Progress(prog));
        return;
    }

    if let Some(change) = parse_out_format_line(line) {
        if matches!(
            change.kind,
            ChangeKind::Added | ChangeKind::Updated | ChangeKind::Deleted
        ) {
            *last_file = Some(change.rel_path.clone());
        }
        on_event(SyncEvent::FileChanged(change.clone()));
        report.changes.push(change);
        return;
    }

    parse_stats_line(line, report);
    let trimmed = line.trim();
    if !trimmed.is_empty() {
        on_event(SyncEvent::LogLine(trimmed.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn parses_progress2_and_out_format_lines() {
        let prog = parse_progress2_line(
            "     12,582,912  45%   24.50MB/s    0:00:03 (xfr#4, to-chk=12/20)",
        )
        .expect("valid progress2");
        assert_eq!(prog.bytes_transferred, 12_582_912);
        assert_eq!(prog.percent, 45);
        assert_eq!(prog.speed, "24.50MB/s");
        assert_eq!(prog.eta, "0:00:03");
        assert_eq!(prog.files_transferred, 4);
        assert_eq!(prog.remaining_checks, Some((12, 20)));
        assert_eq!(prog.checked_files(), Some((8, 20)));

        // Formato rsync 3.5.2 con sufijo 'B' y línea intermedia sin paréntesis
        let prog35 =
            parse_progress2_line("         82,054B 100%   82.1MB/s    0:00:00 (xfr#7, to-chk=0/8)")
                .expect("rsync 3.5.2 progress2");
        assert_eq!(prog35.bytes_transferred, 82_054);
        assert_eq!(prog35.percent, 100);
        assert_eq!(prog35.files_transferred, 7);
        assert_eq!(prog35.remaining_checks, Some((0, 8)));

        let prog0 =
            parse_progress2_line("              0B   0%       0B/s    0:00:00 (xfr#0, to-chk=0/8)")
                .expect("rsync 3.5.2 zero line");
        assert_eq!(prog0.bytes_transferred, 0);
        assert_eq!(prog0.percent, 0);

        let prog_large = parse_progress2_line(
            "  3,555,685,515B  93%   3.56TB/s    0:00:00 (xfr#6140, to-chk=0/6864)",
        )
        .expect("rsync 3.5.2 large line");
        assert_eq!(prog_large.bytes_transferred, 3_555_685_515);
        assert_eq!(prog_large.percent, 93);

        let prog_human = parse_progress2_line("  45.5M  22%   12.00MB/s    0:00:04")
            .expect("human readable mid-file line");
        assert_eq!(prog_human.bytes_transferred, 45_500_000);
        assert_eq!(prog_human.percent, 22);
        assert_eq!(prog_human.remaining_checks, None);

        let added = parse_out_format_line(">f+++++++++|4096|Daft Punk/Track.flac").unwrap();
        assert_eq!(added.kind, ChangeKind::Added);
        assert_eq!(added.size_bytes, 4096);
        assert_eq!(added.rel_path, "Daft Punk/Track.flac");

        let updated = parse_out_format_line(">f.st......|8192|Daft Punk/Track2.flac").unwrap();
        assert_eq!(updated.kind, ChangeKind::Updated);

        let updated_recv = parse_out_format_line("<f.st......|8192|Daft Punk/Track3.flac").unwrap();
        assert_eq!(updated_recv.kind, ChangeKind::Updated);

        let deleted = parse_out_format_line("*deleting  |0|Old/Track.mp3").unwrap();
        assert_eq!(deleted.kind, ChangeKind::Deleted);
        assert_eq!(deleted.rel_path, "Old/Track.mp3");
    }

    #[test]
    fn effective_percent_handles_small_updates_and_expected_bytes() {
        let p = SyncProgress {
            bytes_transferred: 500_000,
            percent: 0,
            speed: "10.0MB/s".to_string(),
            eta: "0:00:01".to_string(),
            files_transferred: 1,
            remaining_checks: Some((2, 10)),
            current_file: None,
        };
        assert_eq!(p.effective_percent(None), 80.0);
        assert_eq!(p.effective_percent(Some(1_000_000)), 50.0);

        let p_over = SyncProgress {
            bytes_transferred: 1_200_000,
            remaining_checks: Some((1, 10)),
            ..p
        };
        assert_eq!(p_over.effective_percent(Some(1_000_000)), 99.0);
    }

    #[test]
    fn end_to_end_rsync_dry_run_sync_and_delete_preserves_playlists() {
        let src_dir = tempdir().unwrap();
        let dst_dir = tempdir().unwrap();

        let track1 = src_dir.path().join("Artist/Album/01.mp3");
        let track2 = src_dir.path().join("Artist/Album/02.mp3");
        fs::create_dir_all(track1.parent().unwrap()).unwrap();
        fs::write(&track1, b"1111111111").unwrap();
        fs::write(&track2, b"2222222222").unwrap();

        let playlist_file = dst_dir.path().join("Playlists/Artist.m3u8");
        fs::create_dir_all(playlist_file.parent().unwrap()).unwrap();
        fs::write(&playlist_file, b"#EXTM3U\n../Artist/Album/01.mp3\n").unwrap();

        let cancel = Arc::new(AtomicBool::new(false));

        // 1. Dry-run no modifica destino
        let dry_req = SyncRequest {
            source: src_dir.path().to_path_buf(),
            destination: dst_dir.path().to_path_buf(),
            options: SyncOptions::default(),
            dry_run: true,
            protected_dirs: vec!["Playlists".to_string()],
        };
        let dry_rep = run_sync(&dry_req, Arc::clone(&cancel), |_| {}).unwrap();
        assert!(dry_rep.dry_run);
        assert_eq!(dry_rep.added_count, 2);
        assert_eq!(dry_rep.added_bytes, 20);
        assert!(!dst_dir.path().join("Artist/Album/01.mp3").exists());

        // 2. Sincronización real y emisión de progreso
        let real_req = SyncRequest {
            dry_run: false,
            ..dry_req.clone()
        };
        let mut add_progress = Vec::new();
        let real_rep = run_sync(&real_req, Arc::clone(&cancel), |ev| {
            if let SyncEvent::Progress(p) = ev {
                add_progress.push(p);
            }
        })
        .unwrap();
        assert!(!real_rep.dry_run);
        assert_eq!(real_rep.added_count, 2);
        assert!(
            !add_progress.is_empty(),
            "rsync debe emitir eventos de progreso"
        );
        assert!(
            add_progress
                .iter()
                .any(|p| p.effective_percent(Some(20)) > 0.0)
        );
        assert!(dst_dir.path().join("Artist/Album/01.mp3").exists());
        assert!(dst_dir.path().join("Artist/Album/02.mp3").exists());

        // 3. Actualizar track1 con contenido nuevo y mtime posterior -> debe emitir progreso > 0%
        std::thread::sleep(Duration::from_millis(1200));
        fs::write(&track1, b"1111111111_UPDATED_BYTES").unwrap();
        let mut update_progress = Vec::new();
        let upd_rep = run_sync(&real_req, Arc::clone(&cancel), |ev| {
            if let SyncEvent::Progress(p) = ev {
                update_progress.push(p);
            }
        })
        .unwrap();
        assert_eq!(upd_rep.updated_count, 1);
        assert!(
            !update_progress.is_empty(),
            "actualización debe emitir progreso"
        );
        assert!(
            update_progress
                .iter()
                .any(|p| p.effective_percent(Some(upd_rep.updated_bytes)) > 0.0)
        );

        // 4. Borrar track2 en origen y sincronizar con --delete (Playlists debe sobrevivir)
        fs::remove_file(&track2).unwrap();
        let del_opts = SyncOptions {
            delete: true,
            ..Default::default()
        };
        let del_req = SyncRequest {
            source: src_dir.path().to_path_buf(),
            destination: dst_dir.path().to_path_buf(),
            options: del_opts,
            dry_run: false,
            protected_dirs: vec!["Playlists".to_string()],
        };
        let del_rep = run_sync(&del_req, Arc::clone(&cancel), |_| {}).unwrap();
        assert_eq!(del_rep.deleted_count, 1);
        assert!(!dst_dir.path().join("Artist/Album/02.mp3").exists());
        assert!(playlist_file.exists());
    }
}
