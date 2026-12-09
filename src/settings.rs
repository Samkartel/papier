//! Réglages persistants : un petit fichier texte lisible dans `%APPDATA%\Papier`.
//! Aucune dépendance de sérialisation, aucun réseau : six lignes `cle=valeur`.

use crate::i18n::Lang;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Output {
    /// Demander où enregistrer, à chaque opération.
    Ask,
    /// À côté du PDF d'origine.
    Same,
    /// Toujours dans le dossier choisi.
    Fixed,
}

impl Output {
    pub fn code(self) -> &'static str {
        match self {
            Output::Ask => "ask",
            Output::Same => "same",
            Output::Fixed => "fixed",
        }
    }

    fn from_code(code: &str) -> Output {
        match code.trim().to_lowercase().as_str() {
            "same" => Output::Same,
            "fixed" => Output::Fixed,
            _ => Output::Ask,
        }
    }
}

/// Tailles d'interface proposées, en pourcentage.
pub const SCALES: [u16; 4] = [90, 100, 115, 130];

#[derive(Clone, Debug)]
pub struct Settings {
    pub lang: Lang,
    pub auto_open: bool,
    pub keep_list: bool,
    pub output: Output,
    pub folder: Option<PathBuf>,
    pub scale: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: system_lang(),
            auto_open: true,
            keep_list: true,
            output: Output::Ask,
            folder: None,
            scale: 100,
        }
    }
}

impl Settings {
    /// Réglages d'origine, en gardant la langue : on ne veut pas rendre l'écran illisible.
    pub fn reset_keeping_lang(&self) -> Settings {
        Settings {
            lang: self.lang,
            ..Settings::default()
        }
    }

    pub fn zoom(&self) -> f32 {
        self.scale as f32 / 100.0
    }

    pub fn load() -> Settings {
        let mut settings = Settings::default();

        if let Some(text) = dir_file("reglages.txt").and_then(|p| std::fs::read_to_string(p).ok()) {
            for line in text.lines() {
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                let value = value.trim();
                match key.trim() {
                    "lang" => settings.lang = Lang::from_code(value),
                    "auto_open" => settings.auto_open = value != "0",
                    "keep_list" => settings.keep_list = value != "0",
                    "output" => settings.output = Output::from_code(value),
                    "folder" => {
                        if !value.is_empty() {
                            settings.folder = Some(PathBuf::from(value));
                        }
                    }
                    "scale" => {
                        if let Ok(scale) = value.parse::<u16>() {
                            if (80..=150).contains(&scale) {
                                settings.scale = scale;
                            }
                        }
                    }
                    _ => {}
                }
            }
        } else if let Some(text) = dir_file("langue.txt").and_then(|p| std::fs::read_to_string(p).ok()) {
            // Version précédente : le fichier ne contenait que la langue.
            if !text.trim().is_empty() {
                settings.lang = Lang::from_code(&text);
            }
        }

        settings
    }

    pub fn save(&self) {
        let Some(path) = dir_file("reglages.txt") else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let folder = self
            .folder
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let text = format!(
            "lang={}\nauto_open={}\nkeep_list={}\noutput={}\nfolder={}\nscale={}\n",
            self.lang.code(),
            self.auto_open as u8,
            self.keep_list as u8,
            self.output.code(),
            folder,
            self.scale,
        );
        let _ = std::fs::write(path, text);
    }
}

/// `%APPDATA%\Papier\<nom>`, ou `~/.config/papier/<nom>` hors Windows.
pub fn dir_file(name: &str) -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("Papier").join(name))
}

/// Langue du système, quand elle est visible dans l'environnement.
/// Windows ne l'expose pas : on retombe sur le français, langue du projet.
fn system_lang() -> Lang {
    for key in ["LANG", "LANGUAGE", "LC_ALL"] {
        if let Ok(value) = std::env::var(key) {
            let code = value.split(['_', '.', '-']).next().unwrap_or("");
            if !code.is_empty() {
                return Lang::from_code(code);
            }
        }
    }
    Lang::Fr
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_aller_retour() {
        for output in [Output::Ask, Output::Same, Output::Fixed] {
            assert_eq!(Output::from_code(output.code()), output);
        }
        assert_eq!(Output::from_code("n'importe quoi"), Output::Ask);
    }

    #[test]
    fn zoom_lisible() {
        let mut settings = Settings::default();
        settings.scale = 130;
        assert!((settings.zoom() - 1.3).abs() < f32::EPSILON);
    }
}
