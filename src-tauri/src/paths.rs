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
        let root = exe_dir.join("BHAAAA");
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

    pub fn from_exe() -> Layout {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("BHAAAA.exe"));
        let dir = exe.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        Layout::new(&dir)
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
