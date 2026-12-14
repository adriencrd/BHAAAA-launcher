#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod detect;
mod discord;
mod engine;
mod game;
mod jobs;
mod paths;
mod selfupdate;
mod settings;
mod tools;

use detect::Gpu;
use jobs::Jobs;
use paths::Layout;
use settings::Settings;
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::{AppHandle, State};

struct App {
    layout: Layout,
    jobs: Jobs,
    discord: discord::Discord,
}

static GPU: OnceLock<Gpu> = OnceLock::new();
fn gpu() -> &'static Gpu {
    GPU.get_or_init(detect::gpu)
}

fn settings(l: &Layout) -> Settings {
    Settings::load(&l.settings_file())
}

fn game_path(l: &Layout, s: &Settings) -> Option<PathBuf> {
    if !s.game.is_empty() {
        let p = PathBuf::from(&s.game);
        if p.exists() {
            return Some(p);
        }
    }
    detect::find_game(&l.exe_dir, 2)
}

fn prepared_file(l: &Layout) -> PathBuf {
    l.run.join("prepared.txt")
}

#[derive(serde::Serialize)]
struct Status {
    folder: String,
    root: String,
    game: Option<String>,
    gpu: Gpu,
    tools: tools::Tools,
    source: bool,
    installed: Option<String>,
    runtimes: bool,
    prepared: bool,
    running: bool,
    job: Option<String>,
    settings: Settings,
    version: String,
}

#[tauri::command]
fn status(app: State<App>) -> Status {
    let l = &app.layout;
    let s = settings(l);
    let installed = engine::installed_version(l);
    let prepared = std::fs::read_to_string(prepared_file(l)).ok().map(|p| Some(p.trim().to_string()) == installed).unwrap_or(false);
    let busy = app.jobs.running();
    let running = game::is_running();
    app.discord.set_enabled(s.discord);
    app.discord.set(
        if running { "En jeu" } else if busy.is_some() { "Préparation" } else { "Dans le lanceur" },
        &if running {
            format!("{} · {}", if s.console == "series-x" { "Series X" } else { "Series S" },
                if s.frame_generation == "off" { "sans génération" } else { "génération x2" })
        } else {
            match busy.as_deref() {
                Some("compilation") => "Compilation du moteur".into(),
                Some("telechargement") => "Téléchargement du moteur".into(),
                Some("prechauffage") => "Préchauffage des shaders".into(),
                Some("runtimes") => "Téléchargement des runtimes".into(),
                Some("outils") => "Installation des outils".into(),
                _ => "Au repos".to_string(),
            }
        },
    );
    Status {
        folder: l.exe_dir.display().to_string(),
        root: l.root.display().to_string(),
        game: game_path(l, &s).map(|p| p.display().to_string()),
        gpu: gpu().clone(),
        tools: tools::check(),
        source: engine::has_source(l),
        installed,
        runtimes: engine::runtimes_ok(l, gpu().nvidia),
        prepared,
        running,
        job: busy,
        settings: s,
        version: env!("CARGO_PKG_VERSION").into(),
    }
}

#[tauri::command]
async fn remote_version() -> Option<String> {
    tauri::async_runtime::spawn_blocking(engine::remote_latest).await.ok().flatten()
}

#[tauri::command]
fn save_settings(app: State<App>, settings: Settings) -> Result<(), String> {
    settings.save(&app.layout.settings_file()).map_err(|e| e.to_string())
}

#[tauri::command]
fn preset(app: State<App>, name: String) -> Result<Settings, String> {
    let l = &app.layout;
    let s = settings(l).preset(&name).ok_or("Préréglage inconnu")?;
    s.save(&l.settings_file()).map_err(|e| e.to_string())?;
    Ok(s)
}

#[tauri::command]
fn set_game(app: State<App>, path: String) -> Result<String, String> {
    let l = &app.layout;
    let p = PathBuf::from(&path);
    let found = if p.is_dir() { detect::find_game(&p, 2) } else { Some(p).filter(|p| p.exists()) };
    let found = found.ok_or("Je ne trouve pas le fichier du jeu à cet endroit.")?;
    let mut s = settings(l);
    s.game = found.display().to_string();
    s.save(&l.settings_file()).map_err(|e| e.to_string())?;
    Ok(s.game)
}

fn log_for(l: &Layout, name: &str) -> PathBuf {
    let _ = std::fs::create_dir_all(&l.logs);
    l.logs.join(format!("{name}.log"))
}

#[tauri::command]
fn tools_install(app: State<App>, handle: AppHandle) -> Result<(), String> {
    let ids = tools::missing_ids(&tools::check());
    if ids.is_empty() {
        return Err("Tous les outils sont déjà installés.".into());
    }
    let l = &app.layout;
    app.jobs.start(Some(handle), "outils", log_for(l, "outils"), tools::install_cmd(&ids), |_| Ok(()))
}

#[tauri::command]
fn engine_download(app: State<App>, handle: AppHandle) -> Result<(), String> {
    if game::is_running() {
        return Err("Ferme le jeu avant de mettre à jour le moteur.".into());
    }
    let l = app.layout.clone();
    l.ensure().map_err(|e| e.to_string())?;
    let cmd = engine::download_cmd(&l)?;
    app.jobs.start(Some(handle), "telechargement", log_for(&l, "telechargement"), cmd, |ok| {
        if ok { Ok(()) } else { Err("Le téléchargement du moteur a échoué.".into()) }
    })
}

#[tauri::command]
fn engine_sync(app: State<App>, handle: AppHandle) -> Result<(), String> {
    let l = app.layout.clone();
    l.ensure().map_err(|e| e.to_string())?;
    let channel = settings(&l).channel;
    app.jobs.start(Some(handle), "telechargement", log_for(&l, "telechargement"), engine::sync_cmd(&l), move |ok| {
        if !ok {
            return Err("Téléchargement du moteur échoué (connexion ?)".into());
        }
        let rev = engine::target(&l, &channel);
        engine::checkout(&l, &rev)
    })
}

#[tauri::command]
fn engine_build(app: State<App>, handle: AppHandle) -> Result<(), String> {
    if game::is_running() {
        return Err("Ferme le jeu avant de mettre à jour le moteur.".into());
    }
    let l = app.layout.clone();
    if !engine::has_source(&l) {
        return Err("Télécharge d'abord le moteur.".into());
    }
    let h2 = handle.clone();
    app.jobs.start(Some(handle), "compilation", log_for(&l, "compilation"), engine::build_cmd(&l), move |ok| {
        if !ok {
            return Err("La compilation a échoué : regarde le journal.".into());
        }
        let msg = engine::install(&l)?;
        let _ = tauri::Emitter::emit(&h2, "job-line", jobs::Line { name: "compilation".into(), line: msg });
        Ok(())
    })
}

#[tauri::command]
fn runtimes_get(app: State<App>, handle: AppHandle) -> Result<(), String> {
    let l = app.layout.clone();
    std::fs::create_dir_all(&l.run).map_err(|e| e.to_string())?;
    let cmd = engine::runtimes_cmd(&l, gpu().nvidia)?;
    app.jobs.start(Some(handle), "runtimes", log_for(&l, "runtimes"), cmd, |ok| {
        if ok { Ok(()) } else { Err("Téléchargement des runtimes échoué.".into()) }
    })
}

#[tauri::command]
fn prepare(app: State<App>, handle: AppHandle) -> Result<(), String> {
    let l = app.layout.clone();
    let s = settings(&l);
    let g = game_path(&l, &s).ok_or("Jeu introuvable : choisis son dossier.")?;
    if !l.vodka_exe().exists() {
        return Err("Le moteur n'est pas encore compilé.".into());
    }
    if game::is_running() {
        return Err("Ferme le jeu avant le préchauffage.".into());
    }
    l.ensure().map_err(|e| e.to_string())?;
    let cmd = game::prepare_cmd(&l, &s, &g, gpu().nvidia);
    app.jobs.start(Some(handle), "prechauffage", log_for(&l, "prechauffage"), cmd, move |ok| {
        if !ok {
            return Err("Le préchauffage s'est arrêté avant la fin.".into());
        }
        let v = engine::installed_version(&l).unwrap_or_default();
        std::fs::write(prepared_file(&l), v).map_err(|e| e.to_string())
    })
}

#[tauri::command]
fn cancel(app: State<App>) {
    app.jobs.cancel();
}

#[tauri::command]
fn play(app: State<App>) -> Result<u32, String> {
    let l = &app.layout;
    if let Some(j) = app.jobs.running() {
        return Err(format!("Attends la fin de : {j}"));
    }
    let s = settings(l);
    let g = game_path(l, &s).ok_or("Jeu introuvable : choisis son dossier.")?;
    l.ensure().map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0).to_string();
    game::play_with(l, &s, &g, gpu().nvidia, game::is_running, &stamp)
}

#[tauri::command]
async fn stop() {
    let _ = tauri::async_runtime::spawn_blocking(game::stop).await;
}

#[tauri::command]
async fn nvprofile(app: State<'_, App>) -> Result<(), String> {
    let l = app.layout.clone();
    tauri::async_runtime::spawn_blocking(move || game::nvprofile(&l)).await.map_err(|e| e.to_string())?
}

/// Les dernières lignes du journal le plus récent, pour la vue « détails ».
#[tauri::command]
fn recent_log(app: State<App>) -> String {
    let l = &app.layout;
    let newest = std::fs::read_dir(&l.logs)
        .map(|rd| {
            let mut v: Vec<_> = rd.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "log"))
                .filter_map(|e| e.metadata().ok().and_then(|m| m.modified().ok()).map(|t| (t, e.path())))
                .collect();
            v.sort();
            v.pop().map(|(_, p)| p)
        })
        .ok()
        .flatten();
    let Some(path) = newest else { return String::new() };
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let tail = lines[lines.len().saturating_sub(400)..].join("\n");
    format!("— {} —\n{tail}", path.file_name().unwrap_or_default().to_string_lossy())
}

#[tauri::command]
fn open_folder(app: State<App>, which: String) {
    let l = &app.layout;
    let p = match which.as_str() {
        "logs" => l.logs.clone(),
        "run" => l.run.clone(),
        _ => l.root.clone(),
    };
    let _ = std::fs::create_dir_all(&p);
    let _ = std::process::Command::new("explorer").arg(p).spawn();
}

#[derive(serde::Serialize)]
struct LauncherUpdate {
    release: Option<selfupdate::Release>,
    newer: bool,
    current: String,
}

#[tauri::command]
async fn launcher_update_check() -> LauncherUpdate {
    let release = tauri::async_runtime::spawn_blocking(selfupdate::check).await.ok().flatten();
    let newer = release.as_ref().is_some_and(|r| selfupdate::newer(selfupdate::current(), &r.tag));
    LauncherUpdate { release, newer, current: selfupdate::current().into() }
}

#[tauri::command]
async fn launcher_update_apply(release: selfupdate::Release) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || selfupdate::apply(&release)).await.map_err(|e| e.to_string())?
}

fn main() {
    if let Ok(exe) = std::env::current_exe() {
        selfupdate::cleanup(&exe);
    }
    let layout = Layout::from_exe();
    let _ = layout.ensure();
    std::thread::spawn(|| {
        gpu();
    });
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(App { layout, jobs: Jobs::default(), discord: {
            let d = discord::Discord::default();
            d.start();
            d
        } })
        .invoke_handler(tauri::generate_handler![
            status,
            remote_version,
            save_settings,
            preset,
            set_game,
            tools_install,
            engine_download,
            engine_sync,
            engine_build,
            runtimes_get,
            prepare,
            cancel,
            play,
            stop,
            nvprofile,
            recent_log,
            open_folder,
            launcher_update_check,
            launcher_update_apply
        ])
        .run(tauri::generate_context!())
        .expect("BHAAAA n'a pas pu démarrer");
}
