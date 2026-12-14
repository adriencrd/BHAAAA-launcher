//! Les longues opérations (compilation, préchauffage…) : un processus enfant à la fois,
//! chaque ligne envoyée à l'interface et écrite dans `logs\<nom>.log`.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Une commande sans fenêtre de console.
pub fn hidden(program: &str) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

#[derive(Clone, serde::Serialize)]
pub struct Line {
    pub name: String,
    pub line: String,
}

#[derive(Clone, serde::Serialize)]
pub struct End {
    pub name: String,
    pub ok: bool,
    pub code: i32,
}

#[derive(Default, Clone)]
pub struct Jobs {
    inner: Arc<Mutex<Option<(String, u32)>>>,
}

/// Retire les codes de couleur ANSI des sorties de cargo et de VODKA.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl Jobs {
    pub fn running(&self) -> Option<String> {
        self.inner.lock().unwrap().as_ref().map(|(n, _)| n.clone())
    }

    /// Lance `cmd` ; `on_end` s'exécute après la fin (succès ou non) avant l'événement `job-end`.
    pub fn start<F>(&self, app: Option<AppHandle>, name: &str, log: PathBuf, mut cmd: Command, on_end: F) -> Result<(), String>
    where
        F: FnOnce(bool) -> Result<(), String> + Send + 'static,
    {
        let mut slot = self.inner.lock().unwrap();
        if let Some((other, _)) = slot.as_ref() {
            return Err(format!("Une autre opération est en cours : {other}"));
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
        cmd.creation_flags(CREATE_NO_WINDOW);
        let mut child = cmd.spawn().map_err(|e| format!("Impossible de lancer la commande : {e}"))?;
        *slot = Some((name.to_string(), child.id()));
        drop(slot);

        let file = Arc::new(Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&log).ok()));
        let emit = {
            let app = app.clone();
            let name = name.to_string();
            let file = file.clone();
            move |line: String| {
                let line = strip_ansi(&line);
                if let Some(f) = file.lock().unwrap().as_mut() {
                    let _ = writeln!(f, "{line}");
                }
                if let Some(a) = &app {
                    let _ = a.emit("job-line", Line { name: name.clone(), line });
                }
            }
        };
        let pipe = |r: Box<dyn Read + Send>, emit: Box<dyn Fn(String) + Send>| {
            std::thread::spawn(move || {
                for line in BufReader::new(r).split(b'\n').flatten() {
                    let s = String::from_utf8_lossy(&line).trim_end_matches('\r').to_string();
                    // Les barres de progression de cargo utilisent \r : on garde la dernière portion.
                    let s = s.rsplit('\r').next().unwrap_or("").to_string();
                    emit(s);
                }
            })
        };
        let e1 = emit.clone();
        let t1 = pipe(Box::new(child.stdout.take().unwrap()), Box::new(e1));
        let t2 = pipe(Box::new(child.stderr.take().unwrap()), Box::new(emit.clone()));

        let inner = self.inner.clone();
        let name = name.to_string();
        std::thread::spawn(move || {
            let status = child.wait();
            let _ = t1.join();
            let _ = t2.join();
            let code = status.as_ref().ok().and_then(|s| s.code()).unwrap_or(-1);
            let mut ok = status.map(|s| s.success()).unwrap_or(false);
            if let Err(msg) = on_end(ok) {
                emit(format!("ERREUR : {msg}"));
                ok = false;
            }
            *inner.lock().unwrap() = None;
            if let Some(a) = app {
                let _ = a.emit("job-end", End { name, ok, code });
            }
        });
        Ok(())
    }

    pub fn cancel(&self) {
        if let Some((_, pid)) = self.inner.lock().unwrap().as_ref() {
            let _ = hidden("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).status();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_job_refused() {
        let jobs = Jobs::default();
        let log = std::env::temp_dir().join("bhaaaa-test-job.log");
        let mut c = Command::new("cmd");
        c.args(["/c", "ping", "-n", "3", "127.0.0.1"]);
        jobs.start(None, "un", log.clone(), c, |_| Ok(())).unwrap();
        let mut c2 = Command::new("cmd");
        c2.args(["/c", "echo", "x"]);
        assert!(jobs.start(None, "deux", log, c2, |_| Ok(())).is_err());
        jobs.cancel();
    }

    #[test]
    fn strip_ansi_removes_colors() {
        assert_eq!(strip_ansi("\u{1b}[32m INFO\u{1b}[0m ok"), " INFO ok");
    }
}
