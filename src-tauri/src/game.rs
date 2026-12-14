//! Préchauffage, JOUER, arrêt du jeu et profil NVIDIA.

use crate::jobs::hidden;
use crate::paths::Layout;
use crate::settings::Settings;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

fn with_env(c: &mut Command, l: &Layout, s: &Settings, nvidia: bool) {
    for (k, v) in s.env(l, nvidia) {
        c.env(k, v);
    }
    c.current_dir(&l.run);
}

/// `vodka.exe prepare-shaders --prepare-mode balanced <dossier du jeu>` avec les réglages de jeu.
pub fn prepare_cmd(l: &Layout, s: &Settings, game: &Path, nvidia: bool) -> Command {
    let mut c = Command::new(l.vodka_exe());
    c.args(["prepare-shaders", "--prepare-mode", "balanced"]).arg(game.parent().unwrap_or(game));
    with_env(&mut c, l, s, nvidia);
    c
}

pub fn pids() -> Vec<u32> {
    let out = hidden("tasklist").args(["/FI", "IMAGENAME eq vodka.exe", "/FO", "CSV", "/NH"]).output();
    out.map(|o| {
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter_map(|l| l.split("\",\"").nth(1).and_then(|p| p.trim_matches('"').parse().ok()))
            .collect()
    })
    .unwrap_or_default()
}

pub fn is_running() -> bool {
    !pids().is_empty()
}

/// Lance le jeu dans un processus indépendant du lanceur. `running` est injecté pour les tests.
pub fn play_with(l: &Layout, s: &Settings, game: &Path, nvidia: bool, running: impl Fn() -> bool, stamp: &str) -> Result<u32, String> {
    if running() {
        return Err("Le jeu est déjà lancé.".into());
    }
    if !l.vodka_exe().exists() {
        return Err("Le moteur n'est pas encore compilé.".into());
    }
    if !game.exists() {
        return Err("Le jeu est introuvable.".into());
    }
    std::fs::create_dir_all(&l.logs).map_err(|e| e.to_string())?;
    let log = std::fs::File::create(l.logs.join(format!("jeu-{stamp}.log"))).map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let mut c = Command::new(l.vodka_exe());
    c.arg("run").arg(game).args(["--execute", "--console", &s.console]);
    with_env(&mut c, l, s, nvidia);
    c.stdin(Stdio::null()).stdout(log).stderr(err);
    c.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    let child = c.spawn().map_err(|e| format!("Lancement impossible : {e}"))?;
    Ok(child.id())
}

/// Fermeture propre, puis forcée au bout de 15 s.
pub fn stop() {
    for pid in pids() {
        let _ = hidden("taskkill").args(["/PID", &pid.to_string()]).status();
    }
    for _ in 0..30 {
        if !is_running() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    for pid in pids() {
        let _ = hidden("taskkill").args(["/F", "/PID", &pid.to_string()]).status();
    }
}

/// `vodka.exe nvprofile` en administrateur (fenêtre de confirmation Windows).
pub fn nvprofile(l: &Layout) -> Result<(), String> {
    let exe = l.vodka_exe();
    if !exe.exists() {
        return Err("Le moteur n'est pas encore compilé.".into());
    }
    let ps = format!(
        "$p = Start-Process -FilePath '{}' -ArgumentList 'nvprofile' -Verb RunAs -Wait -PassThru -WindowStyle Hidden; exit $p.ExitCode",
        exe.display().to_string().replace('\'', "''")
    );
    let st = hidden("powershell").args(["-NoProfile", "-Command", &ps]).status().map_err(|e| e.to_string())?;
    match st.code() {
        Some(0) | Some(3) => Ok(()),
        Some(2) => Err("Il faut accepter la demande administrateur.".into()),
        _ => Err("Le profil NVIDIA n'a pas pu être appliqué (refus ou erreur).".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_refuses_when_running() {
        let l = Layout::new(Path::new("C:\\nope"));
        let r = play_with(&l, &Settings::default(), Path::new("C:\\nope\\g.exe"), true, || true, "t");
        assert_eq!(r.unwrap_err(), "Le jeu est déjà lancé.");
    }

    #[test]
    fn play_needs_engine() {
        let l = Layout::new(Path::new("C:\\nope"));
        let r = play_with(&l, &Settings::default(), Path::new("C:\\nope\\g.exe"), true, || false, "t");
        assert_eq!(r.unwrap_err(), "Le moteur n'est pas encore compilé.");
    }
}
