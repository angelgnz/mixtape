//! Estadísticas de biblioteca musical (pistas, álbumes, artistas, formatos y tamaño).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use walkdir::WalkDir;

use crate::config::PlaylistOptions;
use crate::format::natural_cmp;
use crate::{MixtapeError, Result};

/// Estadísticas agregadas por formato de audio.
#[derive(Debug, Clone, PartialEq)]
pub struct FormatStat {
    pub extension: String,
    pub count: usize,
    pub bytes: u64,
    pub percent_tracks: f32,
}

/// Estadísticas agregadas por artista (carpeta de primer nivel).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistStat {
    pub name: String,
    pub tracks: usize,
    pub albums: usize,
    pub bytes: u64,
}

/// Resumen completo de una biblioteca musical escaneada.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryStats {
    pub root: PathBuf,
    pub total_tracks: usize,
    pub total_bytes: u64,
    pub artists_count: usize,
    pub albums_count: usize,
    pub playlist_count: usize,
    pub formats: Vec<FormatStat>,
    pub top_artists: Vec<ArtistStat>,
}

/// Escanea `root` para recopilar estadísticas de pistas, artistas, álbumes y formatos.
pub fn scan_library(
    root: &Path,
    opts: &PlaylistOptions,
    cancel: Option<&AtomicBool>,
) -> Result<LibraryStats> {
    if !root.is_dir() {
        return Err(MixtapeError::SourceNotFound(root.to_path_buf()));
    }

    let ext_set: HashSet<String> = opts
        .extensions
        .iter()
        .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .collect();

    let playlist_dir = root.join(&opts.directory);
    let mut playlist_count = 0usize;
    if playlist_dir.is_dir()
        && let Ok(entries) = std::fs::read_dir(&playlist_dir)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && let Some(ext) = p.extension().and_then(|s| s.to_str())
            {
                let lower = ext.to_ascii_lowercase();
                if lower == "m3u" || lower == "m3u8" {
                    playlist_count += 1;
                }
            }
        }
    }

    let playlist_dir_name = opts.directory.as_str();
    let mut total_tracks = 0usize;
    let mut total_bytes = 0u64;
    let mut format_map: HashMap<String, (usize, u64)> = HashMap::new();
    let mut artist_map: HashMap<String, (usize, u64, HashSet<String>)> = HashMap::new();
    let mut album_set: HashSet<(String, String)> = HashSet::new();

    for entry in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            let name = e.file_name().to_string_lossy();
            if name.starts_with('.') {
                return false;
            }
            if name.eq_ignore_ascii_case("System Volume Information")
                || name.eq_ignore_ascii_case("$RECYCLE.BIN")
            {
                return false;
            }
            if e.depth() == 1 && e.file_type().is_dir() && name == playlist_dir_name {
                return false;
            }
            true
        })
    {
        if let Some(flag) = cancel
            && flag.load(Ordering::Relaxed)
        {
            break;
        }

        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let Some(ext_raw) = entry.path().extension().and_then(|s| s.to_str()) else {
            continue;
        };
        let ext = ext_raw.to_ascii_lowercase();
        if !ext_set.contains(&ext) {
            continue;
        }

        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        total_tracks += 1;
        total_bytes = total_bytes.saturating_add(size);

        let f_entry = format_map.entry(ext).or_insert((0, 0));
        f_entry.0 += 1;
        f_entry.1 = f_entry.1.saturating_add(size);

        let Ok(rel) = entry.path().strip_prefix(root) else {
            continue;
        };
        let parts: Vec<String> = rel
            .components()
            .filter_map(|c| match c {
                std::path::Component::Normal(os) => Some(os.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();

        if parts.len() >= 2 {
            let artist = parts[0].clone();
            let a_entry = artist_map
                .entry(artist.clone())
                .or_insert_with(|| (0, 0, HashSet::new()));
            a_entry.0 += 1;
            a_entry.1 = a_entry.1.saturating_add(size);

            if parts.len() >= 3 {
                let album = parts[1].clone();
                a_entry.2.insert(album.clone());
                album_set.insert((artist, album));
            }
        }
    }

    let mut formats: Vec<FormatStat> = format_map
        .into_iter()
        .map(|(extension, (count, bytes))| FormatStat {
            extension: extension.to_ascii_uppercase(),
            count,
            bytes,
            percent_tracks: if total_tracks > 0 {
                count as f32 / total_tracks as f32 * 100.0
            } else {
                0.0
            },
        })
        .collect();
    formats.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| b.bytes.cmp(&a.bytes))
            .then_with(|| a.extension.cmp(&b.extension))
    });

    let artists_count = artist_map.len();
    let albums_count = album_set.len();

    let mut top_artists: Vec<ArtistStat> = artist_map
        .into_iter()
        .map(|(name, (tracks, bytes, albums))| ArtistStat {
            name,
            tracks,
            albums: albums.len(),
            bytes,
        })
        .collect();
    top_artists.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| b.tracks.cmp(&a.tracks))
            .then_with(|| natural_cmp(&a.name, &b.name))
    });

    Ok(LibraryStats {
        root: root.to_path_buf(),
        total_tracks,
        total_bytes,
        artists_count,
        albums_count,
        playlist_count,
        formats,
        top_artists,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn scans_library_counts_formats_and_ignores_metadata() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        let files = [
            ("Artist A/Album 1/01.flac", 1000usize),
            ("Artist A/Album 1/02.flac", 1500),
            ("Artist A/Album 2/01.mp3", 400),
            ("Artist B/Single.ogg", 300),
            ("Playlists/Artist A.m3u8", 120),
            ("._ghost.mp3", 999),
            (".Trash-1000/deleted.flac", 5000),
        ];
        for (rel, sz) in files {
            let p = root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, vec![b'x'; sz]).unwrap();
        }

        let stats = scan_library(root, &PlaylistOptions::default(), None).unwrap();
        assert_eq!(stats.total_tracks, 4);
        assert_eq!(stats.total_bytes, 3200);
        assert_eq!(stats.artists_count, 2);
        assert_eq!(stats.albums_count, 2);
        assert_eq!(stats.playlist_count, 1);

        assert_eq!(stats.formats[0].extension, "FLAC");
        assert_eq!(stats.formats[0].count, 2);
        assert_eq!(stats.top_artists[0].name, "Artist A");
        assert_eq!(stats.top_artists[0].albums, 2);
        assert_eq!(stats.top_artists[0].tracks, 3);
    }
}
