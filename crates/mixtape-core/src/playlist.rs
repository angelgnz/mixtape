//! Generación de listas de reproducción M3U y M3U8 con ordenamiento natural.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::Result;
use crate::config::{PlaylistFormat, PlaylistOptions};
use crate::format::{natural_cmp, sanitize_filename};

/// Categoría de lista generada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlaylistKind {
    All,
    Artist,
    Album,
}

/// Información de una lista de reproducción individual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedPlaylist {
    pub name: String,
    pub kind: PlaylistKind,
    pub path: PathBuf,
    pub track_count: usize,
}

/// Resultado de la generación (o simulación) de listas de reproducción.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistReport {
    pub output_dir: PathBuf,
    pub format: PlaylistFormat,
    pub dry_run: bool,
    pub playlists: Vec<GeneratedPlaylist>,
    pub total_tracks: usize,
    pub removed_old_count: usize,
}

/// Escanea `dest_root` y genera listas `.m3u`/`.m3u8` por Artista, Álbum y Global.
pub fn generate_playlists(
    dest_root: &Path,
    opts: &PlaylistOptions,
    dry_run: bool,
) -> Result<PlaylistReport> {
    let output_dir = dest_root.join(&opts.directory);
    let ext_set: HashSet<String> = opts
        .extensions
        .iter()
        .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .collect();

    let mut tracks: Vec<Vec<String>> = Vec::new();
    let playlist_dir_name = opts.directory.as_str();

    for entry in WalkDir::new(dest_root)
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
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let Some(ext) = entry.path().extension().and_then(|s| s.to_str()) else {
            continue;
        };
        if !ext_set.contains(&ext.to_ascii_lowercase()) {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(dest_root) else {
            continue;
        };
        let parts: Vec<String> = rel
            .components()
            .filter_map(|c| match c {
                std::path::Component::Normal(os) => Some(os.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        if !parts.is_empty() {
            tracks.push(parts);
        }
    }

    tracks.sort_by(|a, b| compare_components(a, b));

    let mut artist_groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut album_groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut all_tracks: Vec<String> = Vec::with_capacity(tracks.len());

    for parts in &tracks {
        let rel_joined = parts.join("/");
        all_tracks.push(rel_joined.clone());

        if parts.len() >= 3 {
            let artist = sanitize_filename(&parts[0]);
            let album = sanitize_filename(&parts[1]);
            if opts.generate_artist {
                artist_groups
                    .entry(artist.clone())
                    .or_default()
                    .push(rel_joined.clone());
            }
            if opts.generate_album {
                let album_key = format!("{artist} - {album}");
                album_groups.entry(album_key).or_default().push(rel_joined);
            }
        } else if parts.len() == 2 && opts.generate_artist {
            let artist = sanitize_filename(&parts[0]);
            artist_groups.entry(artist).or_default().push(rel_joined);
        }
    }

    let mut removed_old_count = 0usize;
    if !dry_run {
        fs::create_dir_all(&output_dir)?;
        if opts.clean_existing {
            for entry in fs::read_dir(&output_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file()
                    && let Some(ext) = path.extension().and_then(|s| s.to_str())
                {
                    let lower = ext.to_ascii_lowercase();
                    if lower == "m3u" || lower == "m3u8" {
                        fs::remove_file(&path)?;
                        removed_old_count += 1;
                    }
                }
            }
        }
    }

    let ext_out = opts.format.extension();
    let mut playlists = Vec::new();

    if opts.generate_all && !all_tracks.is_empty() {
        let name = sanitize_filename(&opts.all_tracks_name);
        let file_path = output_dir.join(format!("{name}.{ext_out}"));
        if !dry_run {
            write_playlist_file(&file_path, &all_tracks, opts)?;
        }
        playlists.push(GeneratedPlaylist {
            name,
            kind: PlaylistKind::All,
            path: file_path,
            track_count: all_tracks.len(),
        });
    }

    let mut artist_entries: Vec<(String, Vec<String>)> = artist_groups.into_iter().collect();
    artist_entries.sort_by(|(a, _), (b, _)| natural_cmp(a, b));
    for (name, items) in artist_entries {
        let file_path = output_dir.join(format!("{name}.{ext_out}"));
        if !dry_run {
            write_playlist_file(&file_path, &items, opts)?;
        }
        playlists.push(GeneratedPlaylist {
            name,
            kind: PlaylistKind::Artist,
            path: file_path,
            track_count: items.len(),
        });
    }

    let mut album_entries: Vec<(String, Vec<String>)> = album_groups.into_iter().collect();
    album_entries.sort_by(|(a, _), (b, _)| natural_cmp(a, b));
    for (name, items) in album_entries {
        let file_path = output_dir.join(format!("{name}.{ext_out}"));
        if !dry_run {
            write_playlist_file(&file_path, &items, opts)?;
        }
        playlists.push(GeneratedPlaylist {
            name,
            kind: PlaylistKind::Album,
            path: file_path,
            track_count: items.len(),
        });
    }

    Ok(PlaylistReport {
        output_dir,
        format: opts.format,
        dry_run,
        playlists,
        total_tracks: tracks.len(),
        removed_old_count,
    })
}

fn compare_components(a: &[String], b: &[String]) -> std::cmp::Ordering {
    for (ca, cb) in a.iter().zip(b.iter()) {
        let ord = natural_cmp(ca, cb);
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

fn write_playlist_file(path: &Path, tracks: &[String], opts: &PlaylistOptions) -> Result<()> {
    let mut out = String::new();
    if opts.extended_header {
        out.push_str("#EXTM3U\n");
    }
    for rel in tracks {
        out.push_str(&opts.relative_prefix);
        out.push_str(rel);
        out.push('\n');
    }
    fs::write(path, out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn touch(base: &Path, rel: &str) {
        let p = base.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"audio").unwrap();
    }

    #[test]
    fn generates_natural_sorted_sanitized_playlists() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        touch(root, "AC:DC/Back In Black/10 - Rock.mp3");
        touch(root, "AC:DC/Back In Black/2 - Shoot.mp3");
        touch(root, "AC:DC/Back In Black/1 - Hells Bells.mp3");
        touch(root, "Daft Punk/Alive/CD2/01 - Encore.flac");
        touch(root, "Daft Punk/Alive/CD1/01 - Intro.flac");
        touch(root, "SoloArtist/Single.ogg");
        touch(root, "._hidden.mp3");
        touch(root, "Daft Punk/cover.jpg");
        touch(root, "Playlists/old.m3u");

        let opts = PlaylistOptions::default();

        // Dry run no debe borrar ni escribir archivos
        let sim = generate_playlists(root, &opts, true).unwrap();
        assert!(sim.dry_run);
        assert_eq!(sim.total_tracks, 6);
        assert!(root.join("Playlists/old.m3u").exists());

        // Generación real
        let report = generate_playlists(root, &opts, false).unwrap();
        assert!(!report.dry_run);
        assert_eq!(report.total_tracks, 6);
        assert_eq!(report.removed_old_count, 1);
        assert!(!root.join("Playlists/old.m3u").exists());

        let acdc_album =
            fs::read_to_string(root.join("Playlists/AC_DC - Back In Black.m3u8")).unwrap();
        assert_eq!(
            acdc_album,
            "#EXTM3U\n\
             ../AC:DC/Back In Black/1 - Hells Bells.mp3\n\
             ../AC:DC/Back In Black/2 - Shoot.mp3\n\
             ../AC:DC/Back In Black/10 - Rock.mp3\n"
        );

        let daft_album = fs::read_to_string(root.join("Playlists/Daft Punk - Alive.m3u8")).unwrap();
        assert_eq!(
            daft_album,
            "#EXTM3U\n\
             ../Daft Punk/Alive/CD1/01 - Intro.flac\n\
             ../Daft Punk/Alive/CD2/01 - Encore.flac\n"
        );

        assert!(root.join("Playlists/SoloArtist.m3u8").exists());
        assert!(root.join("Playlists/_All Tracks.m3u8").exists());
    }
}
