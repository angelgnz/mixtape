//! Utilidades de formateo, ordenamiento natural y sanitización de nombres.

use std::cmp::Ordering;

/// Compara dos cadenas usando ordenamiento natural (insensible a mayúsculas ASCII).
///
/// Los bloques numéricos se comparan por su valor numérico (p. ej. `2` < `10`,
/// `CD2` < `CD10`), desempatando por cantidad de ceros a la izquierda si tienen
/// el mismo valor numérico (p. ej. `01` vs `1`).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let mut ia = 0;
    let mut ib = 0;

    while ia < ab.len() && ib < bb.len() {
        let ca = ab[ia];
        let cb = bb[ib];

        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let start_a = ia;
            while ia < ab.len() && ab[ia].is_ascii_digit() {
                ia += 1;
            }
            let start_b = ib;
            while ib < bb.len() && bb[ib].is_ascii_digit() {
                ib += 1;
            }

            let num_a = &ab[start_a..ia];
            let num_b = &bb[start_b..ib];

            let trimmed_a = trim_leading_zeros(num_a);
            let trimmed_b = trim_leading_zeros(num_b);

            match trimmed_a.len().cmp(&trimmed_b.len()) {
                Ordering::Equal => match trimmed_a.cmp(trimmed_b) {
                    Ordering::Equal => {
                        // Más ceros a la izquierda primero si el valor numérico coincide.
                        match num_b.len().cmp(&num_a.len()) {
                            Ordering::Equal => continue,
                            ord => return ord,
                        }
                    }
                    ord => return ord,
                },
                ord => return ord,
            }
        } else {
            let la = ca.to_ascii_lowercase();
            let lb = cb.to_ascii_lowercase();
            match la.cmp(&lb) {
                Ordering::Equal => {
                    ia += 1;
                    ib += 1;
                }
                ord => return ord,
            }
        }
    }

    ab.len().cmp(&bb.len())
}

fn trim_leading_zeros(digits: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < digits.len() && digits[i] == b'0' {
        i += 1;
    }
    &digits[i..]
}

/// Formatea una cantidad de bytes en unidades binarias legibles (`B`, `KiB`, `MiB`, `GiB`, `TiB`).
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;

    let b = bytes as f64;
    if b >= TIB {
        format!("{:.2} TiB", b / TIB)
    } else if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Formatea una duración en segundos de manera compacta (`12.4s`, `2m 15s`, `1h 04m`).
pub fn format_duration(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "0.0s".to_string();
    }
    if secs < 60.0 {
        return format!("{secs:.1}s");
    }
    let total = secs.round() as u64;
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let rem_secs = total % 60;
    if hours > 0 {
        format!("{hours}h {mins:02}m")
    } else {
        format!("{mins}m {rem_secs:02}s")
    }
}

/// Sanitiza un nombre de archivo para sistemas de archivos FAT32/exFAT/POSIX.
///
/// Reemplaza `/ \ : * ? " < > |` y caracteres de control por `_`, colapsa espacios
/// repetidos, recorta puntos y espacios al inicio y final, y devuelve `"Unknown"`
/// si el resultado queda vacío.
pub fn sanitize_filename(name: &str) -> String {
    let mut replaced = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_control()
            || matches!(
                ch,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
            )
        {
            replaced.push('_');
        } else {
            replaced.push(ch);
        }
    }

    let collapsed = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_matches(|c: char| c == '.' || c.is_whitespace());

    if trimmed.is_empty() {
        "Unknown".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort_tracks_and_discs() {
        let mut items = vec![
            "10 - Outro.flac",
            "2 - Second.flac",
            "1 - Intro.flac",
            "CD10/01 - Track.mp3",
            "CD2/01 - Track.mp3",
            "cd1/01 - Track.mp3",
        ];
        items.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            items,
            vec![
                "1 - Intro.flac",
                "2 - Second.flac",
                "10 - Outro.flac",
                "cd1/01 - Track.mp3",
                "CD2/01 - Track.mp3",
                "CD10/01 - Track.mp3",
            ]
        );
    }

    #[test]
    fn sanitize_fat32_unsafe_chars() {
        assert_eq!(
            sanitize_filename("AC/DC: Live? *Best* <2024>"),
            "AC_DC_ Live_ _Best_ _2024_"
        );
        assert_eq!(sanitize_filename("...   ..."), "Unknown");
        assert_eq!(sanitize_filename("  Björk   -   Homogenic. "), "Björk - Homogenic");
    }

    #[test]
    fn format_bytes_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(48 * 1024), "48 KiB");
        assert_eq!(format_bytes(340_262_912), "324.5 MiB");
        assert_eq!(format_bytes(1_524_713_390), "1.42 GiB");
    }

    #[test]
    fn format_duration_ranges() {
        assert_eq!(format_duration(12.44), "12.4s");
        assert_eq!(format_duration(135.0), "2m 15s");
        assert_eq!(format_duration(3840.0), "1h 04m");
    }
}
