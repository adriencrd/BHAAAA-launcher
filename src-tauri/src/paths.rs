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

    /// Les fichiers sont rangés à côté du lanceur quand il est posé dans le dossier du jeu.
    /// Ailleurs (sur le Bureau, par exemple), ils vont dans les données d'application,
    /// pour ne rien encombrer.
    pub fn from_exe() -> Layout {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("BHAAAA.exe"));
        let dir = exe.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        let beside = dir.join("BHAAAA");
        let game_here = dir.join(crate::detect::GAME_EXE).exists();
        if beside.exists() || game_here {
            return Layout::with_root(&dir, &beside);
        }
        match std::env::var_os("LOCALAPPDATA") {
            Some(local) => Layout::with_root(&dir, &PathBuf::from(local).join("BHAAAA")),
            None => Layout::with_root(&dir, &beside),
        }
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
