//! Trouver le jeu et reconnaître la carte graphique.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

pub const GAME_EXE: &str = "game_scarlett_master.exe";

/// Cherche le jeu en largeur d'abord, jusqu'à `depth` niveaux, sans entrer dans `BHAAAA`.
pub fn find_game(dir: &Path, depth: u32) -> Option<PathBuf> {
    let mut queue = VecDeque::from([(dir.to_path_buf(), 0u32)]);
    while let Some((d, level)) = queue.pop_front() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        let mut subdirs = Vec::new();
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let path = e.path();
            if path.is_dir() {
                if !name.eq_ignore_ascii_case("BHAAAA") && !name.starts_with('.') {
                    subdirs.push(path);
                }
            } else if name.eq_ignore_ascii_case(GAME_EXE) {
                return Some(path);
            }
        }
        if level < depth {
            subdirs.sort();
            queue.extend(subdirs.into_iter().map(|p| (p, level + 1)));
        }
    }
    None
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Gpu {
    pub name: String,
    pub nvidia: bool,
}

pub fn gpu() -> Gpu {
    let out = crate::jobs::hidden("powershell")
        .args(["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController).Name"])
        .output();
    let names: Vec<String> = out
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default();
    let pick = names
        .iter()
        .find(|n| n.to_lowercase().contains("nvidia"))
        .or_else(|| names.iter().find(|n| { let l = n.to_lowercase(); l.contains("radeon") || l.contains("arc") }))
        .or(names.first())
        .cloned()
        .unwrap_or_else(|| "Carte inconnue".into());
    Gpu { nvidia: pick.to_lowercase().contains("nvidia"), name: pick }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"x").unwrap();
    }

    #[test]
    fn find_game_at_root() {
        let t = tempfile::tempdir().unwrap();
        touch(&t.path().join(GAME_EXE));
        assert_eq!(find_game(t.path(), 2), Some(t.path().join(GAME_EXE)));
    }

    #[test]
    fn find_game_in_subdir() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("GTA").join("Game_Scarlett_Master.EXE");
        touch(&p);
        assert_eq!(find_game(t.path(), 2), Some(p));
    }

    #[test]
    fn find_game_handles_spaces() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("Mes jeux é").join(GAME_EXE);
        touch(&p);
        assert_eq!(find_game(t.path(), 2), Some(p));
    }

    #[test]
    fn find_game_skips_bhaaaa_dir() {
        let t = tempfile::tempdir().unwrap();
        touch(&t.path().join("BHAAAA").join(GAME_EXE));
        assert_eq!(find_game(t.path(), 2), None);
    }

    #[test]
    fn find_game_respects_depth() {
        let t = tempfile::tempdir().unwrap();
        touch(&t.path().join("a").join("b").join("c").join(GAME_EXE));
        assert_eq!(find_game(t.path(), 2), None);
    }
}
