//! Outils de compilation : Git, Rust (rustup), Visual Studio Build Tools (MSVC + SDK Windows / dxc).
//! On les cherche aussi à leurs emplacements habituels, car le PATH du lanceur
//! ne voit pas ce qui vient d'être installé.

use crate::jobs::hidden;
use std::path::PathBuf;
use std::process::Command;

fn env_path(var: &str) -> PathBuf {
    PathBuf::from(std::env::var(var).unwrap_or_default())
}

fn on_path(exe: &str) -> Option<PathBuf> {
    let out = hidden("where").arg(exe).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).lines().next().map(|l| PathBuf::from(l.trim()))
}

pub fn git_exe() -> Option<PathBuf> {
    on_path("git.exe").or_else(|| {
        [env_path("ProgramFiles").join("Git\\cmd\\git.exe"), env_path("LOCALAPPDATA").join("Programs\\Git\\cmd\\git.exe")]
            .into_iter()
            .find(|p| p.exists())
    })
}

pub fn cargo_bin() -> PathBuf {
    env_path("USERPROFILE").join(".cargo\\bin")
}

pub fn rustup_exe() -> Option<PathBuf> {
    on_path("rustup.exe").or_else(|| Some(cargo_bin().join("rustup.exe")).filter(|p| p.exists()))
}

fn vswhere() -> PathBuf {
    env_path("ProgramFiles(x86)").join("Microsoft Visual Studio\\Installer\\vswhere.exe")
}

pub fn msvc() -> bool {
    let vw = vswhere();
    if !vw.exists() {
        return false;
    }
    hidden(&vw.display().to_string())
        .args(["-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"])
        .output()
        .map(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty())
        .unwrap_or(false)
}

pub fn dxc() -> bool {
    let bin = env_path("ProgramFiles(x86)").join("Windows Kits\\10\\bin");
    std::fs::read_dir(bin)
        .map(|rd| rd.flatten().any(|e| e.path().join("x64\\dxc.exe").exists()))
        .unwrap_or(false)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Tools {
    pub git: bool,
    pub rustup: bool,
    pub msvc: bool,
    pub dxc: bool,
    pub winget: bool,
}

impl Tools {
    pub fn ready(&self) -> bool {
        self.git && self.rustup && self.msvc && self.dxc
    }
}

pub fn check() -> Tools {
    Tools {
        git: git_exe().is_some(),
        rustup: rustup_exe().is_some(),
        msvc: msvc(),
        dxc: dxc(),
        winget: on_path("winget.exe").is_some(),
    }
}

/// Les identifiants winget des outils manquants.
pub fn missing_ids(t: &Tools) -> Vec<&'static str> {
    let mut v = Vec::new();
    if !t.git {
        v.push("Git.Git");
    }
    if !t.rustup {
        v.push("Rustlang.Rustup");
    }
    if !t.msvc || !t.dxc {
        v.push("Microsoft.VisualStudio.2022.BuildTools");
    }
    v
}

const VS_OVERRIDE: &str = "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --add Microsoft.VisualStudio.Component.Windows11SDK.26100 --includeRecommended";

/// Une seule commande `cmd /c` qui installe tout ce qui manque, l'un après l'autre.
pub fn install_cmd(ids: &[&str]) -> Command {
    let parts: Vec<String> = ids
        .iter()
        .map(|id| {
            let mut s = format!("winget install -e --id {id} --accept-package-agreements --accept-source-agreements --disable-interactivity");
            if *id == "Microsoft.VisualStudio.2022.BuildTools" {
                s.push_str(&format!(" --override \"{VS_OVERRIDE}\""));
            }
            s
        })
        .collect();
    let mut c = Command::new("cmd");
    c.arg("/c").arg(parts.join(" & "));
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_ids_maps_tools() {
        let t = Tools { git: false, rustup: true, msvc: true, dxc: false, winget: true };
        assert_eq!(missing_ids(&t), vec!["Git.Git", "Microsoft.VisualStudio.2022.BuildTools"]);
        let all = Tools { git: true, rustup: true, msvc: true, dxc: true, winget: true };
        assert!(missing_ids(&all).is_empty() && all.ready());
    }
}
