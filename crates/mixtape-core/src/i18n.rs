//! Localización (Español / Inglés) y detección del idioma del sistema.

use serde::{Deserialize, Serialize};

/// Idioma efectivo de la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    Es,
    En,
}

impl Language {
    /// Código corto ISO (`"es"`, `"en"`).
    pub fn code(self) -> &'static str {
        match self {
            Language::Es => "es",
            Language::En => "en",
        }
    }

    /// Nombre nativo del idioma.
    pub fn native_name(self) -> &'static str {
        match self {
            Language::Es => "Español",
            Language::En => "English",
        }
    }
}

/// Preferencia de idioma guardada en `[ui]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageMode {
    #[default]
    System,
    Es,
    En,
}

impl LanguageMode {
    /// Rota al siguiente modo (`Sistema` -> `Español` -> `English` -> `Sistema`).
    pub fn next(self) -> Self {
        match self {
            LanguageMode::System => LanguageMode::Es,
            LanguageMode::Es => LanguageMode::En,
            LanguageMode::En => LanguageMode::System,
        }
    }

    /// Etiqueta localizada según el idioma activo `lang`.
    pub fn label(self, lang: Language) -> &'static str {
        match (self, lang) {
            (LanguageMode::System, Language::Es) => "Sistema",
            (LanguageMode::System, Language::En) => "System",
            (LanguageMode::Es, _) => "Español",
            (LanguageMode::En, _) => "English",
        }
    }
}

/// Parsea cadenas POSIX/BCP47 (`es_MX.UTF-8`, `en_US.UTF-8`, `es:en`, etc.).
pub fn parse_locale_language(raw: &str) -> Option<Language> {
    for part in raw.split(':') {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        let base = token
            .split(['.', '@', '_', '-'])
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        match base.as_str() {
            "es" => return Some(Language::Es),
            "en" => return Some(Language::En),
            "c" | "posix" => continue,
            _ => continue,
        }
    }
    None
}

/// Detecta el idioma del entorno consultando `LC_ALL`, `LC_MESSAGES`, `LANGUAGE` y `LANG`.
pub fn detect_system_language() -> Language {
    for var in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(val) = std::env::var(var)
            && let Some(lang) = parse_locale_language(&val)
        {
            return lang;
        }
    }
    Language::En
}

/// Resuelve `LanguageMode` aplicando la pista del sistema cuando corresponde.
pub fn resolve_language(mode: LanguageMode, system_hint: Option<Language>) -> Language {
    match mode {
        LanguageMode::Es => Language::Es,
        LanguageMode::En => Language::En,
        LanguageMode::System => system_hint.unwrap_or_else(detect_system_language),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_posix_and_language_lists() {
        assert_eq!(parse_locale_language("es_MX.UTF-8"), Some(Language::Es));
        assert_eq!(parse_locale_language("en_US.UTF-8"), Some(Language::En));
        assert_eq!(parse_locale_language("es-419"), Some(Language::Es));
        assert_eq!(
            parse_locale_language("C.UTF-8:es_ES:en"),
            Some(Language::Es)
        );
        assert_eq!(parse_locale_language("fr_FR.UTF-8"), None);
        assert_eq!(parse_locale_language("C"), None);
    }

    #[test]
    fn resolves_language_modes() {
        assert_eq!(
            resolve_language(LanguageMode::Es, Some(Language::En)),
            Language::Es
        );
        assert_eq!(
            resolve_language(LanguageMode::En, Some(Language::Es)),
            Language::En
        );
        assert_eq!(
            resolve_language(LanguageMode::System, Some(Language::Es)),
            Language::Es
        );
        assert_eq!(
            resolve_language(LanguageMode::System, Some(Language::En)),
            Language::En
        );
    }
}
