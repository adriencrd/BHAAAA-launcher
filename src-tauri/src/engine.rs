//! Le moteur VODKA : récupérer les sources, choisir la version, compiler, installer.

use crate::jobs::hidden;
use crate::paths::Layout;
use crate::tools;
use std::path::Path;
use std::process::Command;

pub const REPO: &str = "https://github.com/skuza-oss/vodka";
pub const SLUG: &str = "skuza-oss/vodka";
const INSTALL_PS: &str = include_str!("../scripts/install-engine.ps1");
const RUNTIMES_PS: &str = include_str!("../scripts/get-runtimes.ps1");

/// Ecrit un script fourni avec le lanceur dans `BHAAAA\` et renvoie son chemin.
fn script(l: &Layout, name: &str, body: &str) -> Result<std::path::PathBuf, String> {
    std::fs::create_dir_all(&l.root).map_err(|e| e.to_string())?;
    let p = l.root.join(name);
    std::fs::write(&p, body).map_err(|e| format!("Ecriture de {name} impossible : {e}"))?;
    Ok(p)
}

fn powershell(file: &std::path::Path) -> Command {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(file);
    c
}

/// Telecharge le moteur deja compile et verifie son empreinte officielle.
pub fn download_cmd(l: &Layout) -> Result<Command, String> {
    let s = script(l, "installer-moteur.ps1", INSTALL_PS)?;
    let mut c = powershell(&s);
    c.arg("-Destination").arg(&l.run).arg("-Repo").arg(SLUG);
    Ok(c)
}
const API_TAGS: &str = "https://api.github.com/repos/skuza-oss/vodka/tags?per_page=100";
const RUSTFLAGS: &str = "-C target-cpu=x86-64-v3";
const TARGET: &str = "x86_64-pc-windows-msvc";

fn parse_version(tag: &str) -> Option<Vec<u64>> {
    let v = tag.strip_prefix('v')?;
    if v.contains('-') {
        return None; // préversion ignorée
    }
    v.split('.').map(|p| p.parse().ok()).collect()
}

/// La plus haute étiquette `vX.Y.Z` (tri numérique, préversions ignorées).
pub fn latest_tag(tags: &[String]) -> Option<String> {
    tags.iter().filter_map(|t| parse_version(t.trim()).map(|v| (v, t.trim().to_string()))).max().map(|(_, t)| t)
}

fn git(l: &Layout) -> Command {
    let mut c = hidden(&tools::git_exe().map(|p| p.display().to_string()).unwrap_or_else(|| "git".into()));
    c.arg("-C").arg(&l.vodka);
    c
}

fn git_out(l: &Layout, args: &[&str]) -> Option<String> {
    let o = git(l).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

pub fn has_source(l: &Layout) -> bool {
    l.vodka.join(".git").exists()
}

/// Commande de récupération : clone la première fois, sinon fetch des étiquettes et de main.
pub fn sync_cmd(l: &Layout) -> Command {
    let git_exe = tools::git_exe().map(|p| p.display().to_string()).unwrap_or_else(|| "git".into());
    let mut c = Command::new(git_exe);
    if has_source(l) {
        c.arg("-C").arg(&l.vodka).args(["fetch", "--tags", "--force", "--progress", "origin"]);
    } else {
        c.args(["clone", "--progress", REPO]).arg(&l.vodka);
    }
    c
}

pub fn local_tags(l: &Layout) -> Vec<String> {
    git_out(l, &["tag", "-l", "v*"]).map(|s| s.lines().map(str::to_string).collect()).unwrap_or_default()
}

/// Version cible : dernière étiquette, ou `origin/main`.
pub fn target(l: &Layout, channel: &str) -> String {
    if channel == "main" {
        return "origin/main".into();
    }
    latest_tag(&local_tags(l)).unwrap_or_else(|| "origin/main".into())
}

pub fn checkout(l: &Layout, rev: &str) -> Result<(), String> {
    let ok = git(l).args(["-c", "advice.detachedHead=false", "checkout", "--force", rev]).status().map(|s| s.success()).unwrap_or(false);
    if ok { Ok(()) } else { Err(format!("Impossible de passer sur {rev}")) }
}

/// Description lisible de ce que contient le dossier source (étiquette ou commit court).
pub fn describe(l: &Layout) -> Option<String> {
    git_out(l, &["describe", "--tags", "--always"])
}

/// Dernière version publiée, sans rien télécharger : via l'API GitHub,
/// et sinon via git (utile si l'API est bloquée).
pub fn remote_latest() -> Option<String> {
    remote_latest_api().or_else(remote_latest_git)
}

fn remote_latest_api() -> Option<String> {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(12)).user_agent("BHAAAA-launcher").build();
    let body: serde_json::Value = agent.get(API_TAGS).call().ok()?.into_json().ok()?;
    let tags: Vec<String> = body.as_array()?.iter().filter_map(|t| t["name"].as_str().map(str::to_string)).collect();
    latest_tag(&tags)
}

fn remote_latest_git() -> Option<String> {
    let git_exe = tools::git_exe()?;
    let o = hidden(&git_exe.display().to_string()).args(["ls-remote", "--tags", "--refs", REPO, "v*"]).output().ok()?;
    let tags: Vec<String> = String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| l.split("refs/tags/").nth(1).map(str::to_string))
        .collect();
    latest_tag(&tags)
}

/// Compilation : installe la chaîne Rust du dépôt, puis `cargo build` comme le script officiel.
pub fn build_cmd(l: &Layout) -> Command {
    let bin = tools::cargo_bin();
    let mut c = Command::new("cmd");
    c.arg("/c").arg(format!("rustup toolchain install && cargo build --release --locked -p larp --target {TARGET}"));
    c.current_dir(&l.vodka);
    c.env("RUSTFLAGS", RUSTFLAGS);
    let path = std::env::var("PATH").unwrap_or_default();
    c.env("PATH", format!("{};{path}", bin.display()));
    c.env("CARGO_TERM_COLOR", "never");
    c
}

/// Fichiers compilés de `shader-replace` sans source `.hlsl` dans `shaders\replace` : des shaders périmés.
pub fn stale_shaders(built: &Path, sources: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(built)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| match n.rsplit_once('.') {
                    Some((stem, _)) => !sources.join(format!("{stem}.hlsl")).exists(),
                    None => true,
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn copy_dir_filtered(from: &Path, to: &Path, skip: &[String]) -> std::io::Result<usize> {
    std::fs::create_dir_all(to)?;
    let mut n = 0;
    for e in std::fs::read_dir(from)?.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if e.path().is_file() && !skip.contains(&name) {
            std::fs::copy(e.path(), to.join(&name))?;
            n += 1;
        }
    }
    Ok(n)
}

/// Installe le résultat de la compilation dans `run\`. Renvoie un résumé lisible.
pub fn install(l: &Layout) -> Result<String, String> {
    let built_exe = l.vodka.join("target").join(TARGET).join("release").join("vodka.exe");
    let built_shaders = l.vodka.join("target").join("shader-replace");
    if !built_exe.exists() {
        return Err("Le moteur compilé est introuvable".into());
    }
    std::fs::create_dir_all(&l.run).map_err(|e| e.to_string())?;
    let exe = l.vodka_exe();
    if exe.exists() {
        std::fs::copy(&exe, l.run.join("vodka.prev.exe")).map_err(|e| format!("Sauvegarde impossible : {e}"))?;
    }
    std::fs::copy(&built_exe, &exe).map_err(|e| format!("Copie du moteur impossible (le jeu est-il ouvert ?) : {e}"))?;
    let stale = stale_shaders(&built_shaders, &l.vodka.join("shaders").join("replace"));
    let dest = l.run.join("shader-replace");
    if dest.exists() {
        std::fs::remove_dir_all(&dest).map_err(|e| format!("Nettoyage de shader-replace impossible : {e}"))?;
    }
    let n = copy_dir_filtered(&built_shaders, &dest, &stale).map_err(|e| e.to_string())?;
    let version = describe(l).unwrap_or_else(|| "inconnue".into());
    let _ = std::fs::write(l.run.join("version.txt"), &version);
    Ok(format!("Moteur {version} installé : {n} fichiers de shaders, {} périmé(s) écarté(s)", stale.len()))
}

pub fn installed_version(l: &Layout) -> Option<String> {
    std::fs::read_to_string(l.run.join("version.txt")).ok().map(|s| s.trim_start_matches('\u{feff}').trim().to_string()).filter(|s| !s.is_empty())
}

/// Runtimes officiels (empreintes epinglees par leurs auteurs). Jamais MFG.
pub fn runtimes_cmd(l: &Layout, nvidia: bool) -> Result<Command, String> {
    let comps = if nvidia { "D3D12,DLSS,Streamline,SDL3" } else { "D3D12,FSR,SDL3" };
    let s = script(l, "runtimes.ps1", RUNTIMES_PS)?;
    let mut c = powershell(&s);
    c.arg("-Destination").arg(&l.run).arg("-Components").arg(comps).arg("-Repo").arg(SLUG);
    if has_source(l) {
        c.arg("-Source").arg(&l.vodka);
    }
    if let Some(tag) = installed_version(l).filter(|v| v.starts_with('v')) {
        c.arg("-Tag").arg(tag);
    }
    Ok(c)
}

pub fn runtimes_ok(l: &Layout, nvidia: bool) -> bool {
    let d3d = l.run.join("D3D12").join("D3D12Core.dll").exists();
    let up = if nvidia { l.run.join("streamline").exists() && l.run.join("dlss").exists() } else { l.run.join("fsr").exists() };
    d3d && up
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_tag_numeric() {
        let tags: Vec<String> = ["v0.7.9", "v0.7.10", "v0.8.0-rc1", "v0.6.99", "junk"].iter().map(|s| s.to_string()).collect();
        assert_eq!(latest_tag(&tags).as_deref(), Some("v0.7.10"));
    }

    #[test]
    fn stale_dxil_is_reported() {
        let t = tempfile::tempdir().unwrap();
        let built = t.path().join("built");
        let src = t.path().join("src");
        std::fs::create_dir_all(&built).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        for f in ["aa.compute.dxil", "aa.compute.views", "bb.pixel.dxil"] {
            std::fs::write(built.join(f), b"x").unwrap();
        }
        std::fs::write(src.join("aa.compute.hlsl"), b"x").unwrap();
        assert_eq!(stale_shaders(&built, &src), vec!["bb.pixel.dxil".to_string()]);
    }
}
