//! Mise à jour du lanceur depuis les Releases GitHub de `adriencrd/BHAAAA-launcher`.
//! La Release doit contenir `BHAAAA.exe` et `SHA256SUMS.txt`.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

pub const API: &str = "https://api.github.com/repos/adriencrd/BHAAAA-launcher/releases/latest";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Release {
    pub tag: String,
    pub exe_url: String,
    pub sums_url: String,
}

fn parse(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split('-').next().unwrap_or("").split('.').filter_map(|p| p.parse().ok()).collect()
}

pub fn newer(current: &str, latest: &str) -> bool {
    parse(latest) > parse(current)
}

/// Cherche la ligne `<sha256>  <fichier>` (format sha256sum, `*` binaire accepté).
pub fn parse_sums(text: &str, file: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        let hash = it.next()?;
        let name = it.next()?.trim_start_matches('*');
        (name.eq_ignore_ascii_case(file) && hash.len() == 64).then(|| hash.to_lowercase())
    })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).user_agent("BHAAAA-launcher").build()
}

pub fn check_at(url: &str) -> Option<Release> {
    let body: serde_json::Value = agent().get(url).call().ok()?.into_json().ok()?;
    let tag = body["tag_name"].as_str()?.to_string();
    let assets = body["assets"].as_array()?;
    let find = |n: &str| {
        assets.iter().find(|a| a["name"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(n)))?["browser_download_url"].as_str().map(str::to_string)
    };
    Some(Release { tag, exe_url: find("BHAAAA.exe")?, sums_url: find("SHA256SUMS.txt")? })
}

pub fn check() -> Option<Release> {
    check_at(API)
}

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    agent().get(url).call().map_err(|e| e.to_string())?.into_reader().take(200 << 20).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

/// Télécharge, vérifie l'empreinte, remplace l'exe en cours (renommé en `.old`) et relance.
pub fn apply(r: &Release) -> Result<(), String> {
    let sums = String::from_utf8(download(&r.sums_url)?).map_err(|e| e.to_string())?;
    let want = parse_sums(&sums, "BHAAAA.exe").ok_or("Empreinte absente de SHA256SUMS.txt")?;
    let bytes = download(&r.exe_url)?;
    let got = format!("{:x}", Sha256::digest(&bytes));
    if got != want {
        return Err("Le fichier téléchargé ne correspond pas à son empreinte : mise à jour annulée.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let old = exe.with_extension("old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::write(&exe, &bytes) {
        let _ = std::fs::rename(&old, &exe);
        return Err(e.to_string());
    }
    std::process::Command::new(&exe).spawn().map_err(|e| e.to_string())?;
    std::process::exit(0);
}

/// Au démarrage : supprime l'ancien exe laissé par une mise à jour.
pub fn cleanup(exe: &Path) {
    let _ = std::fs::remove_file(exe.with_extension("old"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_semver() {
        assert!(newer("0.1.0", "v0.1.1"));
        assert!(newer("0.1.9", "v0.1.10"));
        assert!(!newer("0.2.0", "v0.1.10"));
        assert!(!newer("0.1.0", "v0.1.0"));
    }

    #[test]
    fn parse_sums_finds_exe() {
        let h = "a".repeat(64);
        let t = format!("{}  other.zip\n{h} *BHAAAA.exe\n", "b".repeat(64));
        assert_eq!(parse_sums(&t, "BHAAAA.exe"), Some(h));
        assert_eq!(parse_sums("", "BHAAAA.exe"), None);
    }

    #[test]
    fn no_release_is_none() {
        assert!(check_at("http://127.0.0.1:9/nope").is_none());
    }
}
