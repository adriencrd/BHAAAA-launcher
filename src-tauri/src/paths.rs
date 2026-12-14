//! Où le lanceur range tout : `<dossier de l'exe>\BHAAAA\`.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, serde::Serialize)]
pub struct Layout {
    pub exe_dir: PathBuf,
    pub root: PathBuf,
    pub vodka: PathBuf,
    pub run: PathBuf,
    pub cache: PathBuf,
    pub data: PathBuf,
    pub logs: PathBuf,
}

impl Layout {
    pub fn new(exe_dir: &Path) -> Layout {
        Layout::with_root(exe_dir, &exe_dir.join("BHAAAA"))
    }

    pub fn with_root(exe_dir: &Path, root: &Path) -> Layout {
        let root = root.to_path_buf();
        Layout {
            exe_dir: exe_dir.to_path_buf(),
            vodka: root.join("moteur"),
            run: root.join("run"),
            cache: root.join("cache"),
            data: root.join("data"),
            logs: root.join("logs"),
            root,
        }
    }

    /// Les fichiers du lanceur sont rangés dans les données d'application,
    /// jamais à côté de l'exécutable. Un dossier laissé par une version
    /// précédente est déplacé une fois, pour ne rien réinstaller.
    pub fn from_exe() -> Layout {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("BHAAAA.exe"));
        let dir = exe.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        let beside = dir.join("BHAAAA");
        let Some(local) = std::env::var_os("LOCALAPPDATA") else {
            return Layout::with_root(&dir, &beside);
        };
        let root = PathBuf::from(local).join("BHAAAA");
        if beside.exists() && !root.exists() {
            if let Some(parent) = root.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            // Même disque : le déplacement est immédiat. S'il échoue, on garde l'ancien dossier.
            if std::fs::rename(&beside, &root).is_err() {
                return Layout::with_root(&dir, &beside);
            }
        }
        Layout::with_root(&dir, &root)
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for d in [&self.root, &self.run, &self.cache, &self.data, &self.logs] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    pub fn vodka_exe(&self) -> PathBuf {
        self.run.join("vodka.exe")
    }
}
