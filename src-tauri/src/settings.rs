//! Réglages de lancement, en français dans l'interface, en variables LARP_* pour VODKA.

use crate::paths::Layout;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Chemin du jeu choisi à la main (vide = détection automatique).
    pub game: String,
    /// "series-s" ou "series-x".
    pub console: String,
    /// "" = auto (taille de l'écran), sinon "2560x1440", "3440x1440"…
    pub resolution: String,
    /// "dlss", "fsr" ou "off".
    pub upscaler: String,
    /// "quality", "balanced" ou "performance".
    pub mode: String,
    pub dlss_preset: String,
    /// "off" ou "2x".
    pub frame_generation: String,
    /// "30", "40", "60" ou "0" (illimité).
    pub frame_rate: String,
    /// "borderless" ou "fullscreen".
    pub display_mode: String,
    /// "xbox", "playstation" ou "keyboard".
    pub prompts: String,
    /// "pad" ou "mnk".
    pub controls: String,
    pub skip_intro: bool,
    /// "main" ou "tag" (dernière version publiée).
    pub channel: String,
    /// "download" (moteur déjà compilé, vérifié) ou "build" (compilation locale).
    pub install_mode: String,
    /// Afficher le statut sur Discord.
    pub discord: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            game: String::new(),
            console: "series-s".into(),
            resolution: String::new(),
            upscaler: "dlss".into(),
            mode: "quality".into(),
            dlss_preset: "K".into(),
            frame_generation: "2x".into(),
            frame_rate: "60".into(),
            display_mode: "borderless".into(),
            prompts: "xbox".into(),
            controls: "pad".into(),
            skip_intro: true,
            channel: "tag".into(),
            install_mode: "download".into(),
            discord: true,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap())
    }

    /// Préréglages en un clic. Ils gardent le jeu et le canal déjà choisis.
    pub fn preset(&self, name: &str) -> Option<Settings> {
        let base = Settings { game: self.game.clone(), channel: self.channel.clone(), install_mode: self.install_mode.clone(), ..Settings::default() };
        match name {
            "qualite" => Some(base),
            "fluide" => Some(Settings { mode: "balanced".into(), ..base }),
            _ => None,
        }
    }

    pub fn scale(&self) -> &'static str {
        match self.mode.as_str() {
            "balanced" => "0.58",
            "performance" => "0.5",
            _ => "0.6667",
        }
    }

    pub fn env(&self, l: &Layout, nvidia: bool) -> Vec<(String, String)> {
        let mut upscaler = self.upscaler.clone();
        if upscaler == "dlss" && !nvidia {
            upscaler = "fsr".into();
        }
        let mut v: Vec<(String, String)> = vec![
            ("LARP_DATA_DIR".into(), l.data.display().to_string()),
            ("LARP_CACHE_DIR".into(), l.cache.display().to_string()),
            ("LARP_SHADER_REPLACE".into(), l.run.join("shader-replace").display().to_string()),
            ("LARP_DLSS_PATH".into(), l.run.join("dlss").display().to_string()),
            ("LARP_STREAMLINE_DIR".into(), l.run.join("streamline").display().to_string()),
            ("LARP_FSR_PATH".into(), l.run.join("fsr").display().to_string()),
            ("LARP_UPSCALER".into(), upscaler.clone()),
            ("LARP_FRAME_RATE".into(), self.frame_rate.clone()),
            ("LARP_PROMPTS".into(), self.prompts.clone()),
            ("LARP_CONTROLS".into(), self.controls.clone()),
            ("LARP_DISPLAY_MODE".into(), self.display_mode.clone()),
            ("LARP_SKIP_INTRO".into(), if self.skip_intro { "1" } else { "0" }.into()),
        ];
        if upscaler != "off" {
            v.push(("LARP_UPSCALER_SCALE".into(), self.scale().into()));
        }
        if upscaler == "dlss" {
            v.push(("LARP_DLSS_PRESET".into(), self.dlss_preset.clone()));
        }
        if self.frame_generation != "off" {
            v.push(("LARP_FRAME_GENERATION".into(), self.frame_generation.clone()));
            let gen = if upscaler == "dlss" { "dlss" } else { "fsr" };
            v.push(("LARP_FRAME_GENERATOR".into(), gen.into()));
        }
        if !self.resolution.is_empty() {
            v.push(("LARP_RESOLUTION".into(), self.resolution.clone()));
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get<'a>(v: &'a [(String, String)], k: &str) -> Option<&'a str> {
        v.iter().find(|(a, _)| a == k).map(|(_, b)| b.as_str())
    }

    #[test]
    fn env_maps_quality() {
        let l = Layout::new(Path::new("D:\\Jeux\\Mon jeu"));
        let v = Settings::default().env(&l, true);
        assert_eq!(get(&v, "LARP_UPSCALER"), Some("dlss"));
        assert_eq!(get(&v, "LARP_UPSCALER_SCALE"), Some("0.6667"));
        assert_eq!(get(&v, "LARP_DLSS_PRESET"), Some("K"));
        assert_eq!(get(&v, "LARP_FRAME_GENERATION"), Some("2x"));
        assert_eq!(get(&v, "LARP_FRAME_GENERATOR"), Some("dlss"));
        assert_eq!(get(&v, "LARP_SHADER_REPLACE"), Some("D:\\Jeux\\Mon jeu\\BHAAAA\\run\\shader-replace"));
        assert_eq!(get(&v, "LARP_RESOLUTION"), None);
    }

    #[test]
    fn env_non_nvidia_uses_fsr() {
        let l = Layout::new(Path::new("C:\\g"));
        let v = Settings::default().env(&l, false);
        assert_eq!(get(&v, "LARP_UPSCALER"), Some("fsr"));
        assert_eq!(get(&v, "LARP_FRAME_GENERATOR"), Some("fsr"));
        assert_eq!(get(&v, "LARP_DLSS_PRESET"), None);
    }

    #[test]
    fn load_missing_gives_default() {
        assert_eq!(Settings::load(Path::new("Z:\\nope\\settings.json")), Settings::default());
    }

    #[test]
    fn preset_fluide_is_balanced() {
        let s = Settings { game: "x".into(), ..Settings::default() };
        let f = s.preset("fluide").unwrap();
        assert_eq!(f.mode, "balanced");
        assert_eq!(f.game, "x");
    }
}
