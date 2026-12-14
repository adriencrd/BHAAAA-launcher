const T = window.__TAURI__;
const invoke = T.core.invoke;
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

let st = null;      // dernier état renvoyé par `status`
let chain = [];     // opérations à enchaîner après le job en cours

const JOB_NAMES = {
  outils: "Installation des outils",
  telechargement: "Téléchargement du moteur",
  compilation: "Compilation du moteur",
  runtimes: "Téléchargement des runtimes",
  prechauffage: "Préchauffage des shaders",
};

// Le nom du moteur n'apparaît jamais dans l'interface.
const clean = (s) => String(s).replace(/vodka/gi, "moteur");

const ICONS = {
  game: '<svg viewBox="0 0 24 24"><path d="M6 9h12a3 3 0 0 1 3 3v3a3 3 0 0 1-5.2 2L14 15h-4l-1.8 2A3 3 0 0 1 3 15v-3a3 3 0 0 1 3-3z"/><path d="M8 11v3M6.5 12.5h3M16 12h.01M18 14h.01"/></svg>',
  tools: '<svg viewBox="0 0 24 24"><path d="M14.7 6.3a4 4 0 0 0 5 5L21 13l-8 8-3-3 8-8-1.3-1.3a4 4 0 0 1-5-5z"/><path d="M3 21l6-6"/></svg>',
  engine: '<svg viewBox="0 0 24 24"><rect x="5" y="5" width="14" height="14" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3"/></svg>',
  box: '<svg viewBox="0 0 24 24"><path d="M21 8l-9-5-9 5 9 5 9-5z"/><path d="M3 8v8l9 5 9-5V8M12 13v8"/></svg>',
  fire: '<svg viewBox="0 0 24 24"><path d="M12 3c2 3 5 5 5 9a5 5 0 0 1-10 0c0-2 1-3.5 2-4.5 0 2 1 3 2 3 0-3-1-5 1-7.5z"/></svg>',
  check: '<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
};

// ---------- fenêtre ----------
const win = T.window.getCurrentWindow();
$("#wmin").onclick = () => win.minimize();
$("#wmax").onclick = () => win.toggleMaximize();
$("#wclose").onclick = () => win.close();
$(".titlebar").addEventListener("dblclick", (e) => { if (!e.target.closest("button")) win.toggleMaximize(); });

// ---------- navigation ----------
function show(page) {
  $$("nav button").forEach((b) => b.classList.toggle("on", b.dataset.page === page));
  $$(".page").forEach((p) => p.classList.toggle("on", p.id === page));
}
$$("nav button").forEach((b) => (b.onclick = () => show(b.dataset.page)));

// ---------- notifications ----------
function toast(text, kind = "") {
  const t = document.createElement("div");
  t.className = "toast " + kind;
  t.textContent = clean(text);
  $("#toasts").appendChild(t);
  setTimeout(() => t.remove(), 6000);
}

// ---------- progression ----------
const logEl = $("#log");

// Phrases affichées pendant les opérations. Rien de technique.
const FUN = {
  outils: ["Le chat installe des outils…", "On déballe les tournevis…", "Windows va demander la permission…", "Ça prend un bon moment, c'est normal."],
  telechargement: ["Le chat part chercher le colis…", "Ça télécharge…", "On vérifie que le colis est bien scellé…", "Presque là…"],
  compilation: ["Le chat compile, ne le dérange pas…", "On assemble des milliers de petits morceaux…", "Ça chauffe, c'est bon signe…", "Patience, c'est la partie longue…", "Le chat a renversé un seau de polygones…"],
  runtimes: ["Le chat récupère des pièces chez NVIDIA…", "On vérifie chaque pièce…", "Déballage en cours…"],
  prechauffage: ["Le chat prépare les shaders…", "On met les pixels au chaud…", "Ça évite les saccades plus tard…", "Le chat souffle sur la carte graphique…", "Encore un peu…"],
};
const DONE_FUN = ["C'est fait ✔", "Nickel ✔", "Le chat est content ✔"];

let fun = { timer: null, i: 0, name: null, pct: 0, count: 0 };

function setProgress(pct, indet) {
  fun.pct = pct;
  for (const [bar, prog, el] of [["#jobBar", "#jobProg", "#jobPct"], ["#prepBar", "#prepProg", "#prepPct"]]) {
    $(prog).classList.toggle("indet", !!indet);
    $(bar).style.width = (indet ? 0 : Math.min(100, Math.max(0, pct))) + "%";
    $(el).textContent = indet || pct <= 0 ? "" : Math.round(pct) + " %";
  }
}
function setFun(text, step) {
  $("#jobFun").textContent = text;
  $("#prepFun").textContent = text;
  if (step !== undefined) { $("#jobStep").textContent = step; $("#prepStep").textContent = step; }
}

function startFun(name) {
  stopFun();
  fun.name = name; fun.i = 0; fun.count = 0;
  $("#jobSpin").classList.remove("idle");
  const lines = FUN[name] || ["Ça travaille…"];
  setFun(lines[0], JOB_NAMES[name] || "Opération en cours");
  setProgress(0, true);
  fun.timer = setInterval(() => {
    fun.i = (fun.i + 1) % lines.length;
    setFun(lines[fun.i]);
  }, 5000);
}
function stopFun(ok) {
  clearInterval(fun.timer); fun.timer = null; fun.name = null;
  $("#jobSpin").classList.add("idle");
  if (ok === true) { setProgress(100, false); setFun(DONE_FUN[Math.floor(Math.random() * DONE_FUN.length)], "Tu peux passer à la suite."); }
  else if (ok === false) { setProgress(0, false); setFun("Ça n'a pas marché", "Ouvre les détails pour comprendre, ou réessaie."); }
  else { setProgress(0, false); setFun("Rien en cours", "Tout est calme. Le chat dort."); }
}

// Avancement déduit des étapes connues de chaque opération.
const MILESTONES = {
  telechargement: [[/Recherche de la derniere/i, 5], [/Version trouvee/i, 12], [/empreintes/i, 20],
    [/Telechargement du moteur/i, 30], [/Verification de l'empreinte/i, 72], [/Empreinte conforme/i, 80],
    [/Installation/i, 90], [/installe\./i, 100], [/Receiving objects|Resolving deltas/i, 45]],
  runtimes: [[/script officiel/i, 8], [/Composants/i, 12], [/Runtimes en place/i, 100]],
  prechauffage: [[/termine|fini/i, 100]],
};

function progressFromLine(name, line) {
  if (name === "compilation") {
    if (/^\s*Compiling /.test(line)) { fun.count++; setProgress(Math.min(94, 4 + (fun.count / 430) * 90), false); }
    else if (/Finished/.test(line)) setProgress(96, false);
    else if (/install/i.test(line)) setProgress(100, false);
    return;
  }
  if (name === "prechauffage") {
    const p = line.match(/PROGRESS\s+(\d+)\s*\/\s*(\d+)/i);
    if (p) { setProgress((+p[1] / Math.max(1, +p[2])) * 100, false); return; }
    const m = line.match(/(\d{1,3}(?:\.\d+)?)\s?%/);
    if (m) { setProgress(parseFloat(m[1]), false); return; }
  }
  if (name === "runtimes" && /Downloading/i.test(line)) { fun.count++; setProgress(Math.min(92, 12 + fun.count * 13), false); return; }
  for (const [re, pct] of MILESTONES[name] || []) {
    if (re.test(line) && pct > fun.pct) setProgress(pct, false);
  }
}

function appendLog(line) {
  logEl.textContent += clean(line) + "\n";
  if (logEl.textContent.length > 400000) logEl.textContent = logEl.textContent.slice(-300000);
  logEl.scrollTop = logEl.scrollHeight;
}

$("#logToggle").onclick = async () => {
  const hidden = logEl.classList.toggle("hidden");
  $("#logToggle").textContent = hidden ? "Afficher les détails" : "Masquer les détails";
  if (!hidden && !logEl.textContent.trim()) {
    logEl.textContent = "Chargement…";
    const txt = await invoke("recent_log");
    logEl.textContent = txt ? clean(txt) : "Rien à afficher pour l'instant.";
    logEl.scrollTop = logEl.scrollHeight;
  }
};

T.event.listen("job-line", (e) => {
  appendLog(e.payload.line);
  progressFromLine(e.payload.name, e.payload.line);
});

T.event.listen("job-end", async (e) => {
  const { name, ok } = e.payload;
  const label = JOB_NAMES[name] || name;
  appendLog(ok ? `✔ ${label} : terminé` : `✖ ${label} : échec`);
  stopFun(ok);
  await refresh();
  if (ok && chain.length) {
    const next = chain.shift();
    await run(next.cmd, next.label);
  } else if (ok) {
    toast(label + " : terminé ✔", "ok");
  } else {
    chain = [];
    toast(label + " : échec — ouvre les détails", "err");
    show("journal");
  }
});

const CMD_JOB = { tools_install: "outils", engine_sync: "telechargement", engine_download: "telechargement", engine_build: "compilation", runtimes_get: "runtimes", prepare: "prechauffage" };

async function run(cmd, label) {
  try {
    if (label) appendLog(`— ${label} —`);
    startFun(CMD_JOB[cmd] || "telechargement");
    await invoke(cmd);
    await refresh();
  } catch (err) {
    chain = [];
    stopFun();
    appendLog("⚠ " + err);
    toast(String(err), "err");
  }
}

// Mise à jour du moteur : téléchargement direct, ou sources + compilation.
async function fullUpdate() {
  const build = st.settings.install_mode === "build";
  chain = st.runtimes ? [] : [{ cmd: "runtimes_get", label: "Runtimes" }];
  show("journal");
  if (build) {
    chain.unshift({ cmd: "engine_build", label: "Compilation (patience…)" });
    await run("engine_sync", "Téléchargement des sources");
  } else {
    await run("engine_download", "Téléchargement du moteur (vérification de l'empreinte)");
  }
}

// ---------- état ----------
const toolsReady = (t) => t.git && t.rustup && t.msvc && t.dxc;

function stepsModel(s) {
  const tr = toolsReady(s.tools);
  const build = s.settings.install_mode === "build";
  const steps = [
    { ok: !!s.game, icon: "game", title: "Le jeu",
      text: s.game ? s.game : "Fichier du jeu introuvable à côté du lanceur",
      btn: s.game ? null : ["Choisir le dossier du jeu", pickGame] },
  ];
  if (build) {
    steps.push({ ok: tr, icon: "tools", title: "Outils de compilation",
      text: tr ? "Git, Rust et Visual Studio Build Tools sont prêts"
        : "Manque : " + [!s.tools.git && "Git", !s.tools.rustup && "Rust", (!s.tools.msvc || !s.tools.dxc) && "Visual Studio Build Tools"].filter(Boolean).join(", "),
      btn: tr ? null : ["Installer (≈ 8 Go)", () => { show("journal"); run("tools_install", "Installation des outils (Windows va demander l'autorisation)"); }] });
  }
  steps.push(
    { ok: !!s.installed, icon: "engine", title: "Moteur",
      text: s.installed ? "Version " + clean(s.installed)
        : build ? "À télécharger et compiler (30–60 min la première fois)"
        : "À télécharger (environ 2 minutes, empreinte vérifiée)",
      btn: s.installed ? null : [build ? "Télécharger et compiler" : "Télécharger le moteur", fullUpdate] },
    { ok: s.runtimes, icon: "box", title: "Runtimes " + (s.gpu.nvidia ? "D3D12 · DLSS" : "D3D12 · FSR"),
      text: s.runtimes ? "Présents et vérifiés" : "À télécharger depuis les sources officielles",
      btn: s.runtimes ? null : ["Télécharger", () => { show("journal"); run("runtimes_get", "Runtimes"); }] },
    { ok: s.prepared, icon: "fire", title: "Préchauffage des shaders",
      text: s.prepared ? "Fait pour cette version" : "Conseillé : moins de saccades en jeu",
      btn: s.prepared ? null : ["Préchauffer", () => { show("prechauffage"); run("prepare", "Préchauffage"); }] },
  );
  return steps;
}

function modeLabel(m) { return { quality: "Qualité", balanced: "Équilibré", performance: "Performance" }[m] || m; }

function chips(s) {
  const c = s.settings;
  const out = [[c.console === "series-x" ? "Series X" : "Series S", "g"]];
  if (c.upscaler !== "off") out.push([(c.upscaler === "dlss" && s.gpu.nvidia ? "DLSS " : "FSR ") + modeLabel(c.mode), ""]);
  if (c.frame_generation !== "off") out.push(["Génération x2", ""]);
  out.push([c.frame_rate === "0" ? "Sans limite" : c.frame_rate + " i/s", ""]);
  out.push([c.controls === "pad" ? "Manette" : "Clavier/souris", ""]);
  return out;
}

function render() {
  const s = st;
  $("#ver").textContent = "BHAAAA v" + s.version;
  $("#gpuname").textContent = s.gpu.name.replace(/^NVIDIA /, "");
  const busy = !!s.job;
  $("#jobbadge").classList.toggle("hidden", !busy);
  if (busy) $("#jobtext").textContent = (JOB_NAMES[s.job] || s.job) + "…";

  // étapes
  const steps = stepsModel(s);
  const done = steps.filter((m) => m.ok).length;
  $("#ring").style.setProperty("--p", (done / steps.length) * 100);
  $("#ringtext").textContent = `${done}/${steps.length}`;
  $("#steps").innerHTML = "";
  for (const m of steps) {
    const d = document.createElement("div");
    d.className = "step " + (m.ok ? "ok" : "todo");
    d.innerHTML = `<div class="ico">${m.ok ? ICONS.check : ICONS[m.icon]}</div><div><b></b><small></small></div>`;
    d.querySelector("b").textContent = m.title;
    d.querySelector("small").textContent = clean(m.text);
    if (m.btn) {
      const b = document.createElement("button");
      b.className = "btn small primary";
      b.textContent = m.btn[0];
      b.disabled = busy && m.icon !== "game";
      b.onclick = m.btn[1];
      d.lastChild.appendChild(b);
    } else {
      const t = document.createElement("span");
      t.className = "tag"; t.textContent = "PRÊT";
      d.lastChild.appendChild(t);
    }
    $("#steps").appendChild(d);
  }

  // hero
  const ready = !!(s.game && s.installed && s.runtimes);
  const play = $("#play");
  play.disabled = !ready || s.running || busy;
  play.classList.toggle("running", s.running);
  play.querySelector("span").textContent = s.running ? "EN JEU" : "JOUER";
  $("#stopgame").classList.toggle("hidden", !s.running);
  $("#eyebrow").textContent = s.running ? "EN COURS" : ready ? "TOUT EST PRÊT" : "PREMIÈRE CONFIGURATION";
  $("#herosub").textContent = s.running ? "Le jeu tourne. Bon jeu !"
    : busy ? (JOB_NAMES[s.job] || s.job) + " en cours…"
    : ready ? (s.prepared ? "Clique sur JOUER." : "Tu peux jouer. Un préchauffage réduira les saccades.")
    : `Encore ${steps.length - done} étape${steps.length - done > 1 ? "s" : ""} et c'est parti.`;
  $("#chips").innerHTML = "";
  for (const [txt, cls] of chips(s)) {
    const c = document.createElement("span");
    c.className = "chip " + cls; c.textContent = txt;
    $("#chips").appendChild(c);
  }

  // moteur
  $("#engInstalled").textContent = s.installed ? clean(s.installed) : "Rien";
  const blocked = busy || s.running;
  ["#engUpdate", "#engRuntimes", "#engTools", "#prepGo"].forEach((id) => ($(id).disabled = blocked));

  // Préchauffage : rien à faire s'il est déjà fait pour cette version.
  $("#prepGo").disabled = blocked || s.prepared;
  $("#prepGo").textContent = s.prepared ? "Déjà préchauffé ✔" : "Lancer le préchauffage";
  $("#prepIntro").textContent = s.prepared
    ? "C'est déjà fait pour cette version. Ce sera à refaire après une mise à jour du moteur ou un changement de console."
    : "Prépare les shaders avant de jouer pour éviter les saccades. À refaire après chaque mise à jour du moteur ou changement de console.";

  // Moteur : rien à faire si la version installée est la dernière publiée.
  const upToDate = !!(s.installed && remote && !engineUpdateAvailable());
  $("#engUpdate").disabled = blocked || upToDate;
  $("#engUpdate").textContent = upToDate ? "Moteur à jour ✔" : build ? "Mettre à jour et compiler" : "Mettre à jour le moteur";
  $("#engRuntimes").disabled = blocked || s.runtimes;
  $("#engRuntimes").textContent = s.runtimes ? "Runtimes présents ✔" : "Télécharger les runtimes";
  const build = s.settings.install_mode === "build";
  $("#engTools").classList.toggle("hidden", !build || toolsReady(s.tools));
  $("#engTools2").textContent = build ? (toolsReady(s.tools) ? "Prêts" : "Incomplets") : "Pas nécessaires";
  $("#engIntro").textContent = build
    ? "Les sources sont téléchargées puis compilées sur ton PC."
    : "Le moteur est téléchargé déjà compilé, et son empreinte est vérifiée avant installation.";
  $("#engHint").textContent = build
    ? "La première compilation prend 30 à 60 minutes (et environ 8 Go d'outils). Les suivantes, environ 5 minutes."
    : "Environ 2 minutes. Tu peux passer à la compilation depuis les Réglages si tu préfères.";
  $("#nvprof").disabled = !s.gpu.nvidia || !s.installed;

  $("#dataPath").textContent = "Fichiers du lanceur : " + s.root;
  if (document.activeElement?.form !== $("#form")) fillForm(s.settings);
  renderEngineUpdate();
}

async function refresh() {
  try { st = await invoke("status"); render(); } catch (e) { appendLog("⚠ " + e); }
}

// ---------- réglages ----------
function fillForm(c) {
  const f = $("#form");
  for (const [k, v] of Object.entries(c)) {
    const el = f.elements[k];
    if (!el) continue;
    if (el.type === "checkbox") el.checked = !!v; else el.value = v;
  }
}
function readForm() {
  const out = { ...st.settings };
  for (const el of $("#form").elements) {
    if (!el.name) continue;
    out[el.name] = el.type === "checkbox" ? el.checked : el.value;
  }
  return out;
}
$("#form").addEventListener("change", async () => {
  try { await invoke("save_settings", { settings: readForm() }); toast("Réglages enregistrés ✔", "ok"); await refresh(); }
  catch (e) { toast(String(e), "err"); }
});
$$("[data-preset]").forEach((b) => (b.onclick = async () => {
  const s = await invoke("preset", { name: b.dataset.preset });
  fillForm(s); toast("Préréglage « " + b.querySelector("b").textContent + " » appliqué", "ok"); refresh();
}));

async function pickGame() {
  const dir = await T.dialog.open({ directory: true, title: "Dossier du jeu" });
  if (!dir) return;
  try { await invoke("set_game", { path: dir }); toast("Jeu trouvé ✔", "ok"); await refresh(); }
  catch (e) { toast(String(e), "err"); }
}
$("#pickGame").onclick = pickGame;

// ---------- boutons ----------
$("#play").onclick = async () => {
  $("#play").disabled = true;
  try { await invoke("play"); toast("Lancement… le premier chargement peut être long.", "ok"); }
  catch (e) { toast(String(e), "err"); }
  setTimeout(refresh, 3000);
};
$("#stopgame").onclick = async () => { $("#stopgame").disabled = true; await invoke("stop"); $("#stopgame").disabled = false; refresh(); };
$("#engUpdate").onclick = fullUpdate;
$("#engRuntimes").onclick = () => { show("journal"); run("runtimes_get", "Runtimes"); };
$("#engTools").onclick = () => { show("journal"); run("tools_install", "Installation des outils"); };
$("#prepGo").onclick = () => run("prepare", "Préchauffage");
$("#prepCancel").onclick = () => invoke("cancel");
$("#logCancel").onclick = () => { chain = []; invoke("cancel"); };
$("#logFolder").onclick = () => invoke("open_folder", { which: "logs" });
$("#openData").onclick = () => invoke("open_folder", { which: "root" });
$("#nvprof").onclick = async () => {
  toast("Confirme la demande de Windows…");
  try { await invoke("nvprofile"); toast("Profil NVIDIA appliqué ✔", "ok"); }
  catch (e) { toast(String(e), "err"); }
};

// ---------- mises à jour du moteur ----------
let remote = null;      // dernière version publiée du moteur

function engineUpdateAvailable() {
  return !!(remote && st && st.installed && !st.installed.startsWith(remote));
}

let asked = null;
function renderEngineUpdate() {
  const avail = engineUpdateAvailable();
  if (avail && asked !== remote && !st.job && !st.running) {
    asked = remote;
    askUpdate("Mise à jour du moteur", "La version " + remote + " est disponible (tu es en " + clean(st.installed) + ").", fullUpdate);
  }
  $("#navdot").classList.toggle("hidden", !avail);
  $("#engbanner").classList.toggle("hidden", !avail);
  if (!avail) return;
  $("#engbantext").textContent = "Mise à jour du moteur : " + remote;
  $("#engbansub").textContent = "Tu es en " + clean(st.installed) + ". La compilation prend environ 5 minutes.";
  $("#engInstalled").textContent = clean(st.installed) + " → " + remote + " dispo";
}

async function checkEngine(manual) {
  if (manual) { $("#engCheck").disabled = true; $("#engRemote").textContent = "Vérification…"; }
  remote = await invoke("remote_version");
  $("#engRemote").textContent = remote || "Hors ligne";
  if (manual) {
    $("#engCheck").disabled = false;
    toast(engineUpdateAvailable() ? "Mise à jour disponible : " + remote
      : remote ? "Le moteur est à jour ✔" : "Impossible de vérifier (connexion ?)", engineUpdateAvailable() ? "" : "ok");
  }
  renderEngineUpdate();
}

$("#engCheck").onclick = () => checkEngine(true);
$("#engbango").onclick = fullUpdate;

// ---------- fenêtre de mise à jour ----------
let modalQueue = [];
function askUpdate(title, text, action) {
  modalQueue.push({ title, text, action });
  if (modalQueue.length === 1) showModal();
}
function showModal() {
  const m = modalQueue[0];
  if (!m) { $("#modal").classList.add("hidden"); return; }
  $("#modalTitle").textContent = m.title;
  $("#modalText").textContent = m.text;
  $("#modal").classList.remove("hidden");
}
function closeModal() { modalQueue.shift(); showModal(); }
$("#modalLater").onclick = closeModal;
$("#modalGo").onclick = () => { const m = modalQueue[0]; closeModal(); if (m) m.action(); };

// ---------- lanceur ----------
let selfRel = null;
async function checkSelf(manual) {
  if (manual) { $("#selfCheck").disabled = true; $("#selfText").textContent = "Vérification…"; }
  const u = await invoke("launcher_update_check");
  selfRel = u.release;
  $("#selfCheck").disabled = false;
  if (!u.release) {
    $("#selfText").textContent = "Version " + u.current + " · aucune version publiée pour l'instant.";
    $("#selfCheck").textContent = "Vérifier";
    if (manual) toast("Aucune version publiée pour l'instant.");
    return;
  }
  if (u.newer) {
    $("#selfText").textContent = "Version " + u.current + " · mise à jour disponible : " + u.release.tag;
    $("#selfCheck").textContent = "Mettre à jour";
    $("#updtag").textContent = u.release.tag;
    $("#update").classList.remove("hidden");
    askUpdate("Mise à jour du lanceur", "La version " + u.release.tag + " est disponible. Le lanceur se met à jour puis redémarre.", applySelf);
  } else {
    $("#selfText").textContent = "Version " + u.current + " · à jour (dernière publiée : " + u.release.tag + ")";
    $("#selfCheck").textContent = "Réinstaller";
    if (manual) toast("Le lanceur est à jour ✔", "ok");
  }
}
async function applySelf() {
  if (!selfRel) return;
  toast("Téléchargement du lanceur…");
  try { await invoke("launcher_update_apply", { release: selfRel }); }
  catch (e) { toast(String(e), "err"); }
}
$("#selfCheck").onclick = () => { if (selfRel && $("#selfCheck").textContent !== "Vérifier") applySelf(); else checkSelf(true); };
$("#updgo").onclick = applySelf;

// Premier lancement : si le jeu est là et que rien n'est installé, on démarre tout seul.
async function firstRun() {
  if (!st || st.job || st.running) return;
  if (st.settings.install_mode === "build") return;   // jamais une compilation d'une heure sans accord
  if (!st.game) return;
  if (st.installed && st.runtimes) return;
  toast("Premier lancement : installation automatique du moteur.");
  await fullUpdate();
}

// ---------- démarrage ----------
(async () => {
  await refresh();
  firstRun();
  checkEngine(false);
  setInterval(() => checkEngine(false), 30 * 60 * 1000);   // revérifie toutes les 30 min
  checkSelf(false);
  setInterval(refresh, 5000);
})();
