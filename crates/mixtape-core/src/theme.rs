//! Configuración de tema (Sistema / Claro / Oscuro), colores de acento y detección
//! del tema del sistema en Linux.

use std::fs;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::i18n::{Language, LanguageMode};

/// Preferencia de tema elegida por el usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// Etiqueta legible en español.
    pub fn label(self) -> &'static str {
        self.label_for(Language::Es)
    }

    /// Etiqueta localizada según el idioma indicado.
    pub fn label_for(self, lang: Language) -> &'static str {
        match (self, lang) {
            (ThemeMode::System, Language::Es) => "Sistema",
            (ThemeMode::System, Language::En) => "System",
            (ThemeMode::Light, Language::Es) => "Claro",
            (ThemeMode::Light, Language::En) => "Light",
            (ThemeMode::Dark, Language::Es) => "Oscuro",
            (ThemeMode::Dark, Language::En) => "Dark",
        }
    }

    /// Rota al siguiente modo de tema (`Sistema` -> `Claro` -> `Oscuro` -> `Sistema`).
    pub fn next(self) -> Self {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }
}

/// Tema efectivo aplicado tras resolver `ThemeMode::System`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

impl ResolvedTheme {
    pub fn label(self) -> &'static str {
        self.label_for(Language::Es)
    }

    pub fn label_for(self, lang: Language) -> &'static str {
        match (self, lang) {
            (ResolvedTheme::Light, Language::Es) => "Claro",
            (ResolvedTheme::Light, Language::En) => "Light",
            (ResolvedTheme::Dark, Language::Es) => "Oscuro",
            (ResolvedTheme::Dark, Language::En) => "Dark",
        }
    }
}

/// Color de acento predefinido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub label_en: &'static str,
    pub hex: &'static str,
    pub rgb: [u8; 3],
}

impl AccentPreset {
    /// Nombre del color de acento según el idioma activo.
    pub fn label_for(&self, lang: Language) -> &'static str {
        match lang {
            Language::Es => self.label,
            Language::En => self.label_en,
        }
    }
}

/// Paleta curada de acentos disponibles en GUI y TUI.
pub const ACCENT_PRESETS: &[AccentPreset] = &[
    AccentPreset {
        id: "oxide",
        label: "Terracota",
        label_en: "Oxide",
        hex: "#C85A32",
        rgb: [0xC8, 0x5A, 0x32],
    },
    AccentPreset {
        id: "amber",
        label: "Ámbar",
        label_en: "Amber",
        hex: "#E59A3C",
        rgb: [0xE5, 0x9A, 0x3C],
    },
    AccentPreset {
        id: "cobalt",
        label: "Azul",
        label_en: "Blue",
        hex: "#4A8FE7",
        rgb: [0x4A, 0x8F, 0xE7],
    },
    AccentPreset {
        id: "emerald",
        label: "Esmeralda",
        label_en: "Emerald",
        hex: "#2FB578",
        rgb: [0x2F, 0xB5, 0x78],
    },
    AccentPreset {
        id: "coral",
        label: "Coral",
        label_en: "Coral",
        hex: "#E05A52",
        rgb: [0xE0, 0x5A, 0x52],
    },
    AccentPreset {
        id: "violet",
        label: "Violeta",
        label_en: "Violet",
        hex: "#8B6CE8",
        rgb: [0x8B, 0x6C, 0xE8],
    },
    AccentPreset {
        id: "rose",
        label: "Rosa",
        label_en: "Rose",
        hex: "#D95B96",
        rgb: [0xD9, 0x5B, 0x96],
    },
    AccentPreset {
        id: "teal",
        label: "Turquesa",
        label_en: "Teal",
        hex: "#29A3A3",
        rgb: [0x29, 0xA3, 0xA3],
    },
];

pub const DEFAULT_ACCENT_HEX: &str = "#C85A32";

/// Preferencias visuales persistidas en `[ui]` dentro de `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: ThemeMode,
    pub accent: String,
    pub language: LanguageMode,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            accent: DEFAULT_ACCENT_HEX.to_string(),
            language: LanguageMode::System,
        }
    }
}

impl UiConfig {
    /// Resuelve el color de acento configurado a `[r, g, b]`.
    pub fn accent_rgb(&self) -> [u8; 3] {
        resolve_accent_rgb(&self.accent)
    }
}

/// Parsea un color hexadecimal (`#RRGGBB` o `RRGGBB`).
pub fn parse_hex_rgb(raw: &str) -> Option<[u8; 3]> {
    let trimmed = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if trimmed.len() != 6 || !trimmed.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&trimmed[0..2], 16).ok()?;
    let g = u8::from_str_radix(&trimmed[2..4], 16).ok()?;
    let b = u8::from_str_radix(&trimmed[4..6], 16).ok()?;
    Some([r, g, b])
}

/// Formatea `[r, g, b]` como `#RRGGBB` en mayúsculas.
pub fn format_hex_rgb(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Resuelve un nombre de preset (`"amber"`, `"cobalt"`, etc.) o un hexadecimal `#RRGGBB`,
/// cayendo en el color por defecto si no es válido.
pub fn resolve_accent_rgb(raw: &str) -> [u8; 3] {
    let trimmed = raw.trim();
    if let Some(preset) = ACCENT_PRESETS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(trimmed) || p.label.eq_ignore_ascii_case(trimmed))
    {
        return preset.rgb;
    }
    parse_hex_rgb(trimmed).unwrap_or(ACCENT_PRESETS[0].rgb)
}

/// Devuelve el siguiente preset de acento respecto a `current_rgb`.
pub fn next_accent_preset(current_rgb: [u8; 3]) -> &'static AccentPreset {
    if let Some(idx) = ACCENT_PRESETS.iter().position(|p| p.rgb == current_rgb) {
        &ACCENT_PRESETS[(idx + 1) % ACCENT_PRESETS.len()]
    } else {
        &ACCENT_PRESETS[0]
    }
}

/// Resuelve `ThemeMode` a `ResolvedTheme` usando una pista opcional del sistema.
pub fn resolve_theme_mode(mode: ThemeMode, system_hint: Option<ResolvedTheme>) -> ResolvedTheme {
    match mode {
        ThemeMode::Light => ResolvedTheme::Light,
        ThemeMode::Dark => ResolvedTheme::Dark,
        ThemeMode::System => system_hint.unwrap_or(ResolvedTheme::Dark),
    }
}

/// Parsea la respuesta de `org.freedesktop.portal.Settings.Read` para `color-scheme`.
/// (`1` = PreferDark, `2` = PreferLight).
pub fn parse_portal_color_scheme(output: &str) -> Option<ResolvedTheme> {
    let lower = output.to_ascii_lowercase();
    if lower.contains("uint32 1") {
        Some(ResolvedTheme::Dark)
    } else if lower.contains("uint32 2") {
        Some(ResolvedTheme::Light)
    } else {
        None
    }
}

/// Parsea la salida de `gsettings get org.gnome.desktop.interface color-scheme`.
pub fn parse_gsettings_color_scheme(output: &str) -> Option<ResolvedTheme> {
    let lower = output.to_ascii_lowercase();
    if lower.contains("prefer-dark") {
        Some(ResolvedTheme::Dark)
    } else if lower.contains("prefer-light") {
        Some(ResolvedTheme::Light)
    } else {
        None
    }
}

/// Parsea `settings.ini` de GTK3/GTK4 buscando `gtk-application-prefer-dark-theme` o `gtk-theme-name`.
pub fn parse_gtk_settings_ini(content: &str) -> Option<ResolvedTheme> {
    let mut theme_name_hint = None;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('[') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key.eq_ignore_ascii_case("gtk-application-prefer-dark-theme") {
            let lower = val.to_ascii_lowercase();
            if matches!(lower.as_str(), "1" | "true" | "yes") {
                return Some(ResolvedTheme::Dark);
            }
            if matches!(lower.as_str(), "0" | "false" | "no") {
                return Some(ResolvedTheme::Light);
            }
        } else if key.eq_ignore_ascii_case("gtk-theme-name") {
            let lower = val.to_ascii_lowercase();
            if lower.contains("dark") || lower.contains("dracula") {
                theme_name_hint = Some(ResolvedTheme::Dark);
            } else if !lower.is_empty() {
                theme_name_hint = Some(ResolvedTheme::Light);
            }
        }
    }
    theme_name_hint
}

/// Parsea `~/.config/kdeglobals` buscando `ColorScheme=...`.
pub fn parse_kdeglobals(content: &str) -> Option<ResolvedTheme> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('[') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        if k.trim().eq_ignore_ascii_case("ColorScheme") {
            let val = v.trim();
            if val.is_empty() {
                continue;
            }
            if val.to_ascii_lowercase().contains("dark") {
                return Some(ResolvedTheme::Dark);
            }
            return Some(ResolvedTheme::Light);
        }
    }
    None
}

/// Detecta el tema claro/oscuro del escritorio Linux actual consultando Portal XDG,
/// `gsettings`, `settings.ini` de GTK4/GTK3 y `kdeglobals`.
pub fn detect_system_theme() -> ResolvedTheme {
    if let Ok(out) = Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply=literal",
            "--dest=org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings.Read",
            "string:org.freedesktop.appearance",
            "string:color-scheme",
        ])
        .output()
        && out.status.success()
        && let Some(theme) = parse_portal_color_scheme(&String::from_utf8_lossy(&out.stdout))
    {
        return theme;
    }

    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
        && out.status.success()
        && let Some(theme) = parse_gsettings_color_scheme(&String::from_utf8_lossy(&out.stdout))
    {
        return theme;
    }

    if let Some(cfg_dir) = dirs::config_dir() {
        for rel in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
            let p = cfg_dir.join(rel);
            if let Ok(content) = fs::read_to_string(&p)
                && let Some(theme) = parse_gtk_settings_ini(&content)
            {
                return theme;
            }
        }

        let kde = cfg_dir.join("kdeglobals");
        if let Ok(content) = fs::read_to_string(&kde)
            && let Some(theme) = parse_kdeglobals(&content)
        {
            return theme;
        }
    }

    ResolvedTheme::Dark
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_preset_accents() {
        assert_eq!(DEFAULT_ACCENT_HEX, "#C85A32");
        assert_eq!(resolve_accent_rgb("oxide"), [0xC8, 0x5A, 0x32]);
        assert_eq!(parse_hex_rgb("#E59A3C"), Some([0xE5, 0x9A, 0x3C]));
        assert_eq!(parse_hex_rgb("4a8fe7"), Some([0x4A, 0x8F, 0xE7]));
        assert_eq!(parse_hex_rgb("invalid"), None);
        assert_eq!(format_hex_rgb([0x2f, 0xb5, 0x78]), "#2FB578");
        assert_eq!(resolve_accent_rgb("emerald"), [0x2F, 0xB5, 0x78]);
        assert_eq!(resolve_accent_rgb("#112233"), [0x11, 0x22, 0x33]);
        assert_eq!(resolve_accent_rgb("bogus"), ACCENT_PRESETS[0].rgb);
    }

    #[test]
    fn parses_linux_system_theme_sources() {
        assert_eq!(
            parse_portal_color_scheme("   variant       variant          uint32 1\n"),
            Some(ResolvedTheme::Dark)
        );
        assert_eq!(
            parse_portal_color_scheme("   variant       variant          uint32 2\n"),
            Some(ResolvedTheme::Light)
        );
        assert_eq!(parse_portal_color_scheme("uint32 0"), None);

        assert_eq!(
            parse_gsettings_color_scheme("'prefer-dark'\n"),
            Some(ResolvedTheme::Dark)
        );
        assert_eq!(
            parse_gsettings_color_scheme("'prefer-light'\n"),
            Some(ResolvedTheme::Light)
        );
        assert_eq!(parse_gsettings_color_scheme("'default'\n"), None);

        assert_eq!(
            parse_gtk_settings_ini(
                "[Settings]\ngtk-theme-name=Adwaita\ngtk-application-prefer-dark-theme=1\n"
            ),
            Some(ResolvedTheme::Dark)
        );
        assert_eq!(
            parse_gtk_settings_ini(
                "[Settings]\ngtk-theme-name=Adwaita\ngtk-application-prefer-dark-theme=0\n"
            ),
            Some(ResolvedTheme::Light)
        );
        assert_eq!(
            parse_gtk_settings_ini("[Settings]\ngtk-theme-name=Dracula\n"),
            Some(ResolvedTheme::Dark)
        );

        assert_eq!(
            parse_kdeglobals("[General]\nColorScheme=BreezeDark\n"),
            Some(ResolvedTheme::Dark)
        );
        assert_eq!(
            parse_kdeglobals("[General]\nColorScheme=BreezeLight\n"),
            Some(ResolvedTheme::Light)
        );
        assert_eq!(parse_kdeglobals("[General]\nColorScheme=\n"), None);
    }

    #[test]
    fn resolves_theme_modes() {
        assert_eq!(
            resolve_theme_mode(ThemeMode::Light, Some(ResolvedTheme::Dark)),
            ResolvedTheme::Light
        );
        assert_eq!(
            resolve_theme_mode(ThemeMode::Dark, Some(ResolvedTheme::Light)),
            ResolvedTheme::Dark
        );
        assert_eq!(
            resolve_theme_mode(ThemeMode::System, Some(ResolvedTheme::Light)),
            ResolvedTheme::Light
        );
        assert_eq!(
            resolve_theme_mode(ThemeMode::System, None),
            ResolvedTheme::Dark
        );
    }
}
