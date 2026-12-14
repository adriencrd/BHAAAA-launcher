//! Statut Discord (Rich Presence), par le tube local de l'application Discord.
//! Facultatif : si Discord n'est pas lancé, le lanceur fonctionne normalement.

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const CLIENT_ID: &str = "1582130372416897085";

/// Ce que le lanceur affiche sur Discord.
#[derive(Clone, PartialEq, Debug)]
pub struct Presence {
    pub details: String,
    pub state: String,
}

struct Pipe(std::fs::File);

impl Pipe {
    fn open() -> Option<Pipe> {
        for i in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{i}");
            if let Ok(f) = OpenOptions::new().read(true).write(true).open(&path) {
                return Some(Pipe(f));
            }
        }
        None
    }

    fn send(&mut self, opcode: u32, payload: &str) -> std::io::Result<()> {
        let bytes = payload.as_bytes();
        let mut frame = Vec::with_capacity(8 + bytes.len());
        frame.extend_from_slice(&opcode.to_le_bytes());
        frame.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        frame.extend_from_slice(bytes);
        self.0.write_all(&frame)?;
        self.0.flush()
    }

    /// Lit une réponse et l'ignore : le tube resterait sinon plein.
    fn drain(&mut self) {
        let mut head = [0u8; 8];
        if self.0.read_exact(&mut head).is_ok() {
            let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
            let mut body = vec![0u8; len.min(64 * 1024)];
            let _ = self.0.read_exact(&mut body);
        }
    }

    fn handshake(&mut self) -> std::io::Result<()> {
        self.send(0, &format!(r#"{{"v":1,"client_id":"{CLIENT_ID}"}}"#))?;
        self.drain();
        Ok(())
    }

    fn activity(&mut self, p: &Presence, start: u64) -> std::io::Result<()> {
        let esc = |s: &str| s.replace('\\', r"\\").replace('"', r#"\""#);
        let payload = format!(
            r#"{{"cmd":"SET_ACTIVITY","nonce":"{start}","args":{{"pid":{pid},"activity":{{"details":"{d}","state":"{s}","timestamps":{{"start":{start}}},"assets":{{"large_image":"icon","large_text":"BHAAAA launcher"}}}}}}}}"#,
            pid = std::process::id(),
            d = esc(&p.details),
            s = esc(&p.state),
        );
        self.send(1, &payload)?;
        self.drain();
        Ok(())
    }
}

#[derive(Clone)]
pub struct Discord {
    wanted: Arc<Mutex<Option<Presence>>>,
    enabled: Arc<AtomicBool>,
}

impl Default for Discord {
    fn default() -> Self {
        Discord { wanted: Arc::new(Mutex::new(None)), enabled: Arc::new(AtomicBool::new(true)) }
    }
}

impl Discord {
    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub fn set(&self, details: &str, state: &str) {
        *self.wanted.lock().unwrap() = Some(Presence { details: details.into(), state: state.into() });
    }

    /// Tâche de fond : se connecte quand Discord est là, renvoie le statut quand il change.
    pub fn start(&self) {
        let wanted = self.wanted.clone();
        let enabled = self.enabled.clone();
        std::thread::spawn(move || {
            let start = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let mut pipe: Option<Pipe> = None;
            let mut shown: Option<Presence> = None;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if !enabled.load(Ordering::Relaxed) {
                    pipe = None;
                    shown = None;
                    continue;
                }
                let want = wanted.lock().unwrap().clone();
                let Some(want) = want else { continue };
                if pipe.is_none() {
                    pipe = Pipe::open();
                    if let Some(p) = pipe.as_mut() {
                        if p.handshake().is_err() {
                            pipe = None;
                            continue;
                        }
                        shown = None;
                    }
                }
                if shown.as_ref() == Some(&want) {
                    continue;
                }
                if let Some(p) = pipe.as_mut() {
                    match p.activity(&want, start) {
                        Ok(()) => shown = Some(want),
                        Err(_) => {
                            pipe = None;
                            shown = None;
                        }
                    }
                }
            }
        });
    }
}
