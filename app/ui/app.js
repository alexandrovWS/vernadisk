// Vernadisk — interfaz. Sin frameworks ni compilación: HTML, CSS y JS.
// El motor (Rust) se llama con invoke(); si no hay motor (vista previa en
// navegador), se usa mock.js con datos de ejemplo.

"use strict";

const TAURI = window.__TAURI__;
// ?shot: modo captura para la documentación (oculta el aviso de datos de ejemplo).
const SHOT = new URLSearchParams(location.search).has("shot");
const THEME = new URLSearchParams(location.search).get("theme");
if (THEME === "light") document.documentElement.dataset.theme = "light";
const api = TAURI
  ? { invoke: TAURI.core.invoke, listen: TAURI.event.listen }
  : window.VERNADISK_MOCK;

// ── Estado ─────────────────────────────────────────
const S = {
  lang: "es",
  info: { version: "", os: "macos", home: "" },
  view: "home",
  health: null,
  removables: [],
  trash: null,
  scanLabel: "",
  phase: "idle", // idle | scanning | results | cleaning | done
  volumes: [],
  report: null,
  sel: new Map(), // findingId → { all: bool, paths: Set }
  open: new Set(),
  progress: null,
  result: null,
  config: null,
  perm: null,
};

// ── Utilidades ─────────────────────────────────────
const $ = (s, r = document) => r.querySelector(s);
const esc = (v) => String(v ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

function t(key, vars = {}) {
  const dict = window.I18N[S.lang] || window.I18N.es;
  let v = dict[key] ?? window.I18N.es[key] ?? key;
  if (typeof v === "string") v = v.replace(/\{(\w+)\}/g, (_, k) => (vars[k] ?? `{${k}}`));
  return v;
}

function size(bytes) {
  const u = ["B", "KB", "MB", "GB", "TB"];
  let v = bytes, i = 0;
  while (v >= 1000 && i < u.length - 1) { v /= 1000; i++; }
  const digits = i === 0 ? 0 : v >= 100 ? 0 : 1;
  return `${v.toLocaleString(S.lang, { maximumFractionDigits: digits, minimumFractionDigits: digits })} ${u[i]}`;
}

function nice(path) {
  if (S.info.home && path.startsWith(S.info.home)) return "~" + path.slice(S.info.home.length);
  return path;
}

function splitPath(p) {
  const i = Math.max(p.lastIndexOf("/"), p.lastIndexOf("\\"));
  return { name: p.slice(i + 1), dir: nice(p.slice(0, i)) };
}

function fmtDate(secs) {
  return new Date(secs * 1000).toLocaleString(S.lang, { dateStyle: "medium", timeStyle: "short" });
}

const ICON = {
  chevron: '<svg viewBox="0 0 16 16"><path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  reveal: '<svg viewBox="0 0 16 16"><path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h3l1.5 1.5h4.5A1.5 1.5 0 0 1 14 6v5.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5z" fill="none" stroke="currentColor" stroke-width="1.4"/></svg>',
  shield: '<svg viewBox="0 0 16 16"><path d="M8 1.5l5 2v4c0 3.2-2.2 5.6-5 7-2.8-1.4-5-3.8-5-7v-4z" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M5.6 8l1.7 1.7L10.6 6.4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  warn: '<svg viewBox="0 0 16 16" width="14" height="14"><path d="M8 2l6.5 11.5h-13z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M8 6.5v3.2M8 11.6v.1" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>',
};

const SPROUT = `<svg class="sprout-anim" viewBox="0 0 72 72" aria-hidden="true">
  <circle cx="36" cy="50" r="18" fill="var(--cream)" stroke="var(--line)"/>
  <circle cx="36" cy="50" r="3.5" fill="var(--brand-strong)"/>
  <path d="M36 47 C36 38 37 30 36.5 24" stroke="var(--brand-strong)" stroke-width="3" fill="none" stroke-linecap="round"/>
  <path class="leaf" d="M37 27 C41 19 48 18 53 18.5 C51 25 46 29 37.5 28.5Z" fill="var(--leaf)"/>
  <path class="leaf l2" d="M36 30 C32.5 24 27 23.5 23 24 C25 29 29 32 36 31.5Z" fill="var(--leaf-2)"/>
</svg>`;

// ── Arranque ───────────────────────────────────────
async function boot() {
  try { S.info = await api.invoke("app_info"); } catch {}
  // Versión MAYOR.MENOR.PARCHE[-beta.N]: la etiqueta solo se ve en versiones de prueba.
  const pre = (S.info.version || "").split("-")[1];
  $("#beta-tag").hidden = !pre;
  if (pre) $("#beta-tag").title = `Vernadisk ${S.info.version}`;
  try { S.config = await api.invoke("get_config"); } catch { S.config = {}; }
  const pref = S.config.language || (navigator.language || "es").slice(0, 2);
  S.lang = window.I18N[pref] ? pref : "es";
  document.documentElement.lang = S.lang;
  translateStatic();

  document.querySelectorAll(".tab").forEach((b) => b.addEventListener("click", () => go(b.dataset.view)));
  $("#settings-btn").addEventListener("click", openSettings);
  $("#credit-link").addEventListener("click", () => api.invoke("open_url", { url: "https://arcaylabs.com/" }).catch(() => {}));

  await api.listen("scan-progress", (e) => { S.progress = e.payload; if (S.phase === "scanning") paintProgress(); });
  await api.listen("scan-done", (e) => onScanDone(e.payload));
  await api.listen("clean-progress", (e) => { if (S.phase === "cleaning") paintCleanProgress(e.payload); });

  S.volumes = await api.invoke("get_volumes");
  await refreshPermissions();
  // Al volver de Ajustes del sistema, revisa si ya se dio el permiso.
  window.addEventListener("focus", async () => {
    const before = JSON.stringify(S.perm);
    await refreshPermissions();
    if (JSON.stringify(S.perm) !== before && S.view === "home") renderHome();
  });
  // Arrastrar un .toml a la ventana: instalarlo o publicarlo.
  api.listen("tauri://drag-drop", (e) => {
    const f = (e.payload.paths || []).find((p) => p.toLowerCase().endsWith(".toml"));
    if (f) { S.pluginTab = "publish"; S.droppedFile = f; go("plugins"); }
  });
  S.removables = await api.invoke("list_removables").catch(() => []);
  setInterval(pollRemovables, 3000);
  // Abrir una sección con #disks, #plugins, #history o #results (útil para capturas y enlaces).
  const route = location.hash.slice(1);
  go(["clean", "disks", "plugins", "history"].includes(route) ? route : "home");
  if (route === "results") startScan();
  loadHomeData();
}

async function loadHomeData() {
  api.invoke("get_health").then((h) => { S.health = h; if (S.view === "home") renderHome(); }).catch(() => {});
  api.invoke("trash_size").then((t) => { S.trash = t; if (S.view === "home") renderHome(); }).catch(() => {});
}

// Detecta memorias USB y tarjetas que se conectan o desconectan.
async function pollRemovables() {
  let now;
  try { now = await api.invoke("list_removables"); } catch { return; }
  const before = new Set(S.removables.map((v) => v.mount));
  const added = now.filter((v) => !before.has(v.mount));
  const changed = now.length !== S.removables.length || added.length;
  S.removables = now;
  if (added.length) toast(t("usb.connected", { name: esc(added[0].name || added[0].mount), size: size(added[0].total) }), [
    [t("usb.scan"), () => startScan({ volume: added[0].mount }, added[0].name || added[0].mount)],
  ]);
  if (changed) {
    S.volumes = await api.invoke("get_volumes").catch(() => S.volumes);
    if (S.view === "home") renderHome();
    if (S.view === "disks") renderDisks();
  }
}

async function refreshPermissions() {
  try { S.perm = await api.invoke("permission_status"); } catch { S.perm = null; }
}

function permissionHtml() {
  const p = S.perm;
  if (!p) return "";
  if (p.os === "macos" && p.full_disk_access === false) {
    return `<div class="card perm">
      <div class="perm-icon">${ICON.shield}</div>
      <div class="grow"><h2>${t("perm.macTitle")}</h2>
        <p class="muted">${t("perm.macBody")}</p>
        <ol class="perm-steps"><li>${t("perm.macStep1")}</li><li>${t("perm.macStep2")}</li><li>${t("perm.macStep3")}</li></ol></div>
      <button class="btn btn-primary" data-act="perm">${t("perm.macButton")}</button></div>`;
  }
  if (p.os === "windows" && p.elevated === false) {
    return `<div class="card perm"><div class="perm-icon">${ICON.shield}</div>
      <div class="grow"><h2>${t("perm.winTitle")}</h2><p class="muted">${t("perm.winBody")}</p></div></div>`;
  }
  return "";
}

function translateStatic() {
  document.querySelectorAll("[data-i18n]").forEach((el) => (el.textContent = t(el.dataset.i18n)));
  document.querySelectorAll("[data-i18n-title]").forEach((el) => (el.title = t(el.dataset.i18nTitle)));
}

function go(view) {
  S.view = view;
  document.querySelectorAll(".tab").forEach((b) => b.setAttribute("aria-selected", String(b.dataset.view === view)));
  document.querySelectorAll(".view").forEach((v) => (v.hidden = v.id !== `view-${view}`));
  $("#footer-bar").hidden = !(view === "clean" && S.phase === "results");
  if (view === "home") renderHome();
  if (view === "clean") renderClean();
  if (view === "disks") renderDisks();
  if (view === "plugins") renderPlugins();
  if (view === "history") renderHistory();
  window.scrollTo({ top: 0 });
}

// ── Limpiar ────────────────────────────────────────
function renderClean() {
  const el = $("#view-clean");
  $("#footer-bar").hidden = S.phase !== "results" || S.view !== "clean";
  if (S.phase === "idle") el.innerHTML = cleanIdleHtml();
  if (S.phase === "scanning") { el.innerHTML = scanningHtml(); paintProgress(); }
  if (S.phase === "results") { el.innerHTML = resultsHtml(); bindResults(); paintFooter(); }
  if (S.phase === "cleaning") el.innerHTML = cleaningHtml();
  if (S.phase === "done") el.innerHTML = doneHtml();
  el.querySelectorAll("[data-act=scan]").forEach((b) => b.addEventListener("click", () => startScan()));
  el.querySelectorAll("[data-scan-only]").forEach((b) => b.addEventListener("click", () => startScan({ only: b.dataset.scanOnly.split(",") }, b.dataset.label)));
  el.querySelector("[data-act=cancel]")?.addEventListener("click", () => api.invoke("cancel_scan"));
  el.querySelector("[data-act=perm]")?.addEventListener("click", () => api.invoke("open_permission_settings").catch(toastError));
  if (!TAURI && !SHOT && !el.querySelector(".demo-note")) el.insertAdjacentHTML("afterbegin", `<p class="callout demo-note small">${t("demo")}</p>`);
}

function gaugeHtml(v) {
  const used = v.total - v.available, pct = used / v.total;
  const r = 84, c = 2 * Math.PI * r;
  const color = pct > 0.9 ? "var(--danger)" : pct > 0.75 ? "var(--review)" : "var(--brand)";
  return `<div class="gauge">
    <svg viewBox="0 0 200 200"><circle class="track" cx="100" cy="100" r="${r}" fill="none" stroke-width="16"/>
    <circle class="fill" cx="100" cy="100" r="${r}" fill="none" stroke="${color}" stroke-width="16" stroke-linecap="round"
      stroke-dasharray="${c}" stroke-dashoffset="${c * (1 - pct)}"/></svg>
    <div class="gauge-label"><strong class="num">${Math.round(pct * 100)}%</strong><span>${t("home.used")}</span></div>
  </div>`;
}

// ── Inicio ─────────────────────────────────────────
const TILE_ICON = {
  quick: '<path d="M13 2 4 14h7l-1 8 9-12h-7z"/>',
  full: '<circle cx="11" cy="11" r="7"/><path d="m20 20-4-4"/>',
  dup: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/>',
  big: '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5M9 14h6M9 17h4"/>',
  film: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M7 5v14M17 5v14M3 9h4M3 15h4M17 9h4M17 15h4"/>',
  apps: '<rect x="4" y="4" width="6" height="6" rx="1.5"/><rect x="14" y="4" width="6" height="6" rx="1.5"/><rect x="4" y="14" width="6" height="6" rx="1.5"/><rect x="14" y="14" width="6" height="6" rx="1.5"/>',
  trash: '<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>',
  health: '<path d="M3 12h4l2-5 4 10 2-5h6"/>',
  usb: '<path d="M12 2v14M8 6l4-4 4 4M7 12h2v3M17 10h-2v4"/><circle cx="12" cy="19" r="3"/>',
  plugin: '<path d="M21 8 12 3 3 8l9 5 9-5z"/><path d="M3 8v8l9 5 9-5V8M12 13v8"/>',
};
const ico = (k) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${TILE_ICON[k]}</svg>`;

function renderHome() {
  const el = $("#view-home");
  const sys = S.volumes.find((v) => v.is_system) || S.volumes[0];
  let hero = "";
  if (sys) {
    const used = sys.total - sys.available, pct = used / sys.total;
    const head = pct > 0.9 ? t("home.full") : pct > 0.75 ? t("home.filling") : t("home.healthy");
    const r = 104, c = 2 * Math.PI * r;
    const color = pct > 0.9 ? "var(--danger)" : pct > 0.75 ? "var(--review)" : "var(--brand)";
    const h = (S.health || []).find((d) => d.ssd !== false) || (S.health || [])[0];
    const healthChip = h ? `<button class="health-chip ${h.status}" data-go="disks">
        <span class="dot"></span>${t("health.chip", { status: t("health." + h.status) })}
        ${h.temperature_c != null ? ` · ${Math.round(h.temperature_c)} °C` : ""}
        ${h.life_left_pct != null ? ` · ${t("health.lifeShort", { n: Math.round(h.life_left_pct) })}` : ""}</button>` : "";
    hero = `<button class="big-gauge" data-act="scan" aria-label="${t("home.scan")}">
        <svg viewBox="0 0 240 240"><circle class="track" cx="120" cy="120" r="${r}" fill="none" stroke-width="18"/>
        <circle class="fill" cx="120" cy="120" r="${r}" fill="none" stroke="${color}" stroke-width="18" stroke-linecap="round"
          stroke-dasharray="${c}" stroke-dashoffset="${c * (1 - pct)}"/></svg>
        <span class="bg-label"><strong class="num">${Math.round(pct * 100)}%</strong><span>${t("home.used")}</span>
        <em>${t("home.tap")}</em></span></button>
      <div class="dash-text">
        <h1>${head}</h1>
        <p class="lead num">${t("home.usage", { used: size(used), total: size(sys.total), free: size(sys.available) })}</p>
        ${healthChip}
        <div class="actions">
          <button class="btn btn-primary btn-lg" data-quick>${ico("quick")}${t("tile.quick")}</button>
          <button class="btn btn-lg" data-act="scan">${t("tile.full")}</button>
        </div>
        <span class="reassure">${ICON.shield}${t("home.reassure")}</span>
      </div>`;
  }
  const usb = S.removables.map((v) => {
    const pct = (v.total - v.available) / v.total;
    return `<div class="card usb-banner">${ico("usb")}
      <div class="grow"><strong>${esc(v.name || v.mount)}</strong>
        <div class="bar ${pct > 0.9 ? "full" : pct > 0.75 ? "warn" : ""}"><span style="width:${pct * 100}%"></span></div>
        <span class="muted small num">${t("home.free", { free: size(v.available) })} · ${size(v.total)} · ${esc(v.fs)}</span></div>
      <button class="btn" data-usb-scan="${esc(v.mount)}" data-label="${esc(v.name || v.mount)}">${t("usb.scan")}</button>
      <button class="btn btn-ghost" data-eject="${esc(v.mount)}">${t("usb.eject")}</button></div>`;
  }).join("");
  const tiles = [
    ["quick", "tile.quick", "tile.quickSub", "data-quick"],
    ["full", "tile.full", "tile.fullSub", 'data-act="scan"'],
    ["dup", "tile.dup", "tile.dupSub", 'data-scan-only="duplicates" data-label="' + t("tile.dup") + '"'],
    ["big", "tile.big", "tile.bigSub", 'data-scan-only="big-files" data-label="' + t("tile.big") + '"'],
    ["film", "tile.clips", "tile.clipsSub", 'data-scan-only="media-projects" data-label="' + t("tile.clips") + '"'],
    ["apps", "tile.apps", "tile.appsSub", 'data-scan-only="unused-apps" data-label="' + t("tile.apps") + '"'],
    ["trash", "tile.trash", S.trash != null ? null : "tile.trashSub", "data-empty-trash", S.trash != null ? t("tile.trashSize", { size: size(S.trash) }) : null],
    ["health", "tile.health", "tile.healthSub", 'data-go="disks"'],
    ["usb", "tile.usb", "tile.usbSub", 'data-go="disks"', S.removables.length ? t("tile.usbCount", { n: S.removables.length }) : null],
    ["plugin", "tile.store", "tile.storeSub", 'data-go="plugins"'],
  ].map(([icon, title, sub, attr, dyn]) => `<button class="tile" ${attr}><span class="tile-icon">${ico(icon)}</span>
      <span class="tile-title">${t(title)}</span><span class="tile-sub">${dyn || t(sub)}</span></button>`).join("");
  el.innerHTML = `${!TAURI && !SHOT ? `<p class="callout demo-note small">${t("demo")}</p>` : ""}
    <div class="card dash-hero">${hero}</div>
    <div class="home-alerts">${SHOT ? "" : permissionHtml()}${usb}</div>
    <h2 class="panel-title">${t("home.panel")}</h2><div class="tiles">${tiles}</div>`;
  bindActions(el);
}

/** Botones comunes del Inicio y otras vistas. */
function bindActions(el) {
  el.querySelectorAll("[data-act=scan]").forEach((b) => (b.onclick = () => startScan()));
  el.querySelectorAll("[data-quick]").forEach((b) => (b.onclick = () => startScan({ only: ["recipes"] }, t("tile.quick"))));
  el.querySelectorAll("[data-scan-only]").forEach((b) => (b.onclick = () => startScan({ only: b.dataset.scanOnly.split(",") }, b.dataset.label)));
  el.querySelectorAll("[data-go]").forEach((b) => (b.onclick = () => go(b.dataset.go)));
  el.querySelectorAll("[data-usb-scan]").forEach((b) => (b.onclick = () => startScan({ volume: b.dataset.usbScan }, b.dataset.label)));
  el.querySelectorAll("[data-eject]").forEach((b) => (b.onclick = () => ejectVolume(b.dataset.eject)));
  el.querySelectorAll("[data-empty-trash]").forEach((b) => (b.onclick = confirmEmptyTrash));
  el.querySelector("[data-act=perm]")?.addEventListener("click", () => api.invoke("open_permission_settings").catch(toastError));
}

async function ejectVolume(mount) {
  try {
    await api.invoke("eject_volume", { mount });
    toast(t("usb.ejected"));
    await pollRemovables();
  } catch (e) { toastError(e); }
}

function confirmEmptyTrash() {
  modal(`<h2>${t("trash.title")}</h2><p class="muted">${t("trash.body", { size: S.trash != null ? size(S.trash) : "" })}</p>
    <div class="modal-actions"><button class="btn" data-close>${t("confirm.no")}</button>
    <button class="btn btn-primary" id="do-trash">${t("trash.yes")}</button></div>`);
  $("#do-trash").onclick = async () => {
    closeModal();
    try {
      const freed = await api.invoke("empty_trash");
      toast(t("trash.done", { size: size(freed) }));
      S.trash = await api.invoke("trash_size").catch(() => null);
      S.volumes = await api.invoke("get_volumes");
      renderHome();
    } catch (e) { toastError(e); }
  };
}

function cleanIdleHtml() {
  return `<div class="card hero-simple"><h1>${t("clean.idleTitle")}</h1><p class="lead">${t("clean.idleBody")}</p>
    <div class="actions"><button class="btn btn-primary btn-lg" data-act="scan">${t("home.scan")}</button>
    <span class="reassure">${ICON.shield}${t("home.reassure")}</span></div>
    <div class="looks-for">${t("home.chips").map((c) => `<span class="chip">${esc(c)}</span>`).join("")}</div></div>`;
}

// Avisos breves abajo a la derecha.
function toast(html, actions = []) {
  let root = $("#toasts");
  if (!root) { document.body.insertAdjacentHTML("beforeend", '<div id="toasts" class="toasts" aria-live="polite"></div>'); root = $("#toasts"); }
  const node = document.createElement("div");
  node.className = "toast card";
  node.innerHTML = `<span>${html}</span>${actions.map((a, i) => `<button class="btn" data-i="${i}">${esc(a[0])}</button>`).join("")}<button class="toast-x" aria-label="OK">×</button>`;
  node.onclick = (e) => {
    const b = e.target.closest("[data-i]");
    if (b) actions[+b.dataset.i][1]();
    if (b || e.target.closest(".toast-x")) node.remove();
  };
  root.appendChild(node);
  setTimeout(() => node.remove(), 9000);
}

async function startScan(options = null, label = "") {
  S.phase = "scanning";
  S.progress = null;
  S.scanLabel = label;
  go("clean");
  try { await api.invoke("start_scan", { options }); }
  catch (e) { S.phase = "idle"; renderClean(); toastError(e); }
}

function scanningHtml() {
  return `<div class="card scanning">${SPROUT}
    ${S.scanLabel ? `<p class="muted" style="margin:0">${esc(S.scanLabel)}</p>` : ""}<h1 id="scan-stage">${t("scan.title")}</h1>
    <div class="progress"><span id="scan-bar"></span></div>
    <p class="muted num" id="scan-files"></p>
    <p class="scan-detail" id="scan-detail"></p>
    <button class="btn btn-ghost" data-act="cancel" style="margin-top:14px">${t("scan.cancel")}</button></div>`;
}

function paintProgress() {
  const p = S.progress;
  if (!p) return;
  const bar = $("#scan-bar");
  if (!bar) return;
  bar.style.width = `${Math.round(p.fraction * 100)}%`;
  $("#scan-stage").textContent = p.stage || t("scan.title");
  $("#scan-files").textContent = t("scan.files", { n: p.files_seen.toLocaleString(S.lang) });
  $("#scan-detail").textContent = p.detail ? nice(p.detail) : "";
}

function onScanDone(report) {
  S.report = report;
  S.sel = new Map();
  S.open = new Set();
  for (const f of report.findings) {
    if (f.preselected && f.action !== "none") S.sel.set(f.id, { all: true, paths: new Set(f.items.map((i) => i.path)) });
  }
  S.phase = "results";
  renderClean();
}

const SECTIONS = [
  ["safe", "res.safe", "res.safeDesc"],
  ["review", "res.review", () => (S.config.use_trash ? "res.reviewDescTrash" : "res.reviewDesc")],
  ["info", "res.info", "res.infoDesc"],
];

function resultsHtml() {
  const r = S.report;
  const actionable = r.findings.filter((f) => f.action !== "none");
  const total = actionable.reduce((a, f) => a + f.size, 0);
  const pre = actionable.filter((f) => f.preselected).reduce((a, f) => a + f.size, 0);
  if (!r.findings.length) {
    return `<div class="card done"><div class="bloom">${SPROUT}</div><h1>${t("res.nothing")}</h1>
      <button class="btn" data-act="scan" style="margin-top:12px">${t("res.rescan")}</button></div>`;
  }
  let html = `<div class="summary"><div><p class="muted" style="margin:0">${t("res.canFree")}</p>
      <h1 class="big num">${size(total)}</h1>
      <p class="lead">${t("res.preselected", { size: size(pre) })}</p></div>
      <button class="btn btn-ghost" data-act="scan">${t("res.rescan")}</button></div>`;
  if (r.cancelled) html += `<p class="callout">${t("res.cancelled")}</p>`;
  for (const [key, title, desc] of SECTIONS) {
    const fs = r.findings.filter((f) => f.safety === key);
    if (!fs.length) continue;
    const sum = fs.reduce((a, f) => a + f.size, 0);
    const toggle = key === "info" ? "" : `<button class="btn-link small" data-section="${key}">${t("res.selectAll")}</button>`;
    html += `<div class="section"><div class="section-head"><span class="dot ${key}"></span>
      <div class="grow"><h2>${t(title)}</h2><p>${t(typeof desc === "function" ? desc() : desc)}</p></div>
      <span class="section-total num">${size(sum)}</span>${toggle}</div>
      ${fs.map(findingHtml).join("")}</div>`;
  }
  return html;
}

function findingHtml(f) {
  const sel = S.sel.get(f.id);
  const actionable = f.action !== "none";
  const checked = sel && (sel.all || sel.paths.size === f.item_count);
  const partial = sel && !checked && sel.paths.size > 0;
  const open = S.open.has(f.id);
  const warns = f.warnings.map((w) => `<div class="warn-pill">${ICON.warn}<span>${esc(w)}</span></div>`).join("");
  const box = actionable
    ? `<input type="checkbox" class="check" data-finding="${esc(f.id)}" ${checked ? "checked" : ""} ${partial ? "data-partial" : ""} aria-label="${esc(f.title)}">`
    : `<span class="check-spacer"></span>`;
  return `<div class="card finding ${open ? "open" : ""}" data-id="${esc(f.id)}">
    <div class="finding-row">${box}
      <div><div class="title">${esc(f.title)}</div><div class="desc">${esc(f.description)}</div>${warns}</div>
      <span class="finding-size num">${size(f.size)}</span>
      <button class="expand" data-expand="${esc(f.id)}" aria-expanded="${open}" title="${t("res.items", { n: f.item_count })}">${ICON.chevron}</button>
    </div>
    ${open ? itemsHtml(f) : ""}
  </div>`;
}

function itemsHtml(f) {
  const sel = S.sel.get(f.id);
  const actionable = f.action !== "none";
  const rows = f.items.map((it) => {
    const { name, dir } = splitPath(it.path);
    const on = sel && (sel.all || sel.paths.has(it.path));
    const box = actionable
      ? `<input type="checkbox" class="check" data-item="${esc(it.path)}" data-of="${esc(f.id)}" ${on ? "checked" : ""} aria-label="${esc(name)}">`
      : `<span class="check-spacer"></span>`;
    return `<div class="item">${box}
      <div style="min-width:0"><div class="name" title="${esc(it.path)}">${esc(name)}</div>
        <div class="path">${esc(dir)}</div>${it.note ? `<div class="note">${esc(S.info.home ? it.note.split(S.info.home).join("~") : it.note)}</div>` : ""}</div>
      <span class="item-size num">${size(it.size)}</span>
      <button class="reveal" data-reveal="${esc(it.path)}" title="${t("res.reveal")}">${ICON.reveal}</button></div>`;
  }).join("");
  const more = f.item_count > f.items.length ? `<div class="more-items">${t("res.more", { n: (f.item_count - f.items.length).toLocaleString(S.lang) })}</div>` : "";
  return `<div class="items">${rows}${more}</div>`;
}

function bindResults() {
  const el = $("#view-clean");
  el.querySelectorAll("input[data-partial]").forEach((c) => (c.indeterminate = true));
  el.onclick = (e) => {
    const x = e.target.closest("[data-expand]");
    if (x) {
      const id = x.dataset.expand;
      S.open.has(id) ? S.open.delete(id) : S.open.add(id);
      rerenderFinding(id);
      return;
    }
    const rv = e.target.closest("[data-reveal]");
    if (rv) { api.invoke("reveal", { path: rv.dataset.reveal }).catch(toastError); return; }
    const sec = e.target.closest("[data-section]");
    if (sec) {
      const fs = S.report.findings.filter((f) => f.safety === sec.dataset.section && f.action !== "none");
      const allOn = fs.every((f) => S.sel.get(f.id)?.all);
      for (const f of fs) allOn ? S.sel.delete(f.id) : S.sel.set(f.id, { all: true, paths: new Set(f.items.map((i) => i.path)) });
      renderClean();
    }
  };
  el.onchange = (e) => {
    const c = e.target;
    if (c.dataset.finding) {
      const f = S.report.findings.find((x) => x.id === c.dataset.finding);
      c.checked ? S.sel.set(f.id, { all: true, paths: new Set(f.items.map((i) => i.path)) }) : S.sel.delete(f.id);
      rerenderFinding(f.id);
    } else if (c.dataset.item) {
      const f = S.report.findings.find((x) => x.id === c.dataset.of);
      let s = S.sel.get(f.id);
      if (!s) { s = { all: false, paths: new Set() }; S.sel.set(f.id, s); }
      s.all = false;
      c.checked ? s.paths.add(c.dataset.item) : s.paths.delete(c.dataset.item);
      if (s.paths.size === f.item_count) s.all = true;
      if (!s.paths.size) S.sel.delete(f.id);
      rerenderFinding(f.id);
    }
  };
}

function rerenderFinding(id) {
  const f = S.report.findings.find((x) => x.id === id);
  const node = $(`.finding[data-id="${CSS.escape(id)}"]`);
  if (!f || !node) return;
  const scroll = node.querySelector(".items")?.scrollTop;
  node.outerHTML = findingHtml(f);
  const fresh = $(`.finding[data-id="${CSS.escape(id)}"]`);
  fresh.querySelectorAll("input[data-partial]").forEach((c) => (c.indeterminate = true));
  if (scroll) fresh.querySelector(".items").scrollTop = scroll;
  paintFooter();
}

function selectionSummary() {
  let bytes = 0, deleted = 0, trashed = 0, groups = 0, review = false;
  const apps = new Set();
  for (const [id, s] of S.sel) {
    const f = S.report.findings.find((x) => x.id === id);
    if (!f) continue;
    const b = s.all ? f.size : f.items.filter((i) => s.paths.has(i.path)).reduce((a, i) => a + i.size, 0);
    if (!b) continue;
    groups++;
    bytes += b;
    f.action === "trash" && S.config.use_trash ? (trashed += b) : (deleted += b);
    if (f.origin === "user-file") review = true;
    f.warnings.filter((w) => /Cierra|Close/.test(w)).forEach(() => f.processes.forEach((p) => apps.add(p)));
  }
  return { bytes, deleted, trashed, groups, review, apps: [...apps] };
}

function paintFooter() {
  const bar = $("#footer-bar");
  const s = selectionSummary();
  bar.hidden = S.view !== "clean" || S.phase !== "results";
  bar.innerHTML = `<span class="sel">${t("res.selected")} <strong class="num">${size(s.bytes)}</strong> · ${t("res.groups", { n: s.groups })}</span>
    <button class="btn btn-primary btn-lg" id="free-btn" ${s.bytes ? "" : "disabled"}>${t("res.free", { size: size(s.bytes) })}</button>`;
  $("#free-btn").onclick = confirmClean;
}

function confirmClean() {
  const s = selectionSummary();
  const rows = [
    s.deleted ? `<div class="row"><span><strong>${t("confirm.deleted")}</strong><br><span class="muted small">${t("confirm.deletedHint")}</span></span><strong class="num">${size(s.deleted)}</strong></div>` : "",
    s.trashed ? `<div class="row"><span><strong>${t("confirm.trashed")}</strong><br><span class="muted small">${t("confirm.trashedHint")}</span></span><strong class="num">${size(s.trashed)}</strong></div>` : "",
  ].join("");
  const warn = (s.review ? `<p class="callout">${t(S.config.use_trash ? "confirm.reviewWarnTrash" : "confirm.reviewWarn")}</p>` : "") +
    (s.apps.length ? `<p class="callout">${t("confirm.closeApps", { apps: esc(s.apps.join(", ")) })}</p>` : "");
  modal(`<h2>${t("confirm.title", { size: size(s.bytes) })}</h2>${rows}${warn}
    <div class="modal-actions"><button class="btn" data-close>${t("confirm.no")}</button>
    <button class="btn btn-primary" id="do-clean">${t("confirm.yes")}</button></div>`);
  $("#do-clean").onclick = () => { closeModal(); doClean(); };
}

async function doClean() {
  const selection = [...S.sel].map(([finding_id, s]) => ({ finding_id, paths: s.all ? null : [...s.paths] }));
  S.phase = "cleaning";
  renderClean();
  try {
    S.result = await api.invoke("clean_selected", { selection });
    S.volumes = await api.invoke("get_volumes");
    S.phase = "done";
  } catch (e) {
    S.phase = "results";
    toastError(e);
  }
  renderClean();
}

function cleaningHtml() {
  return `<div class="card scanning">${SPROUT}<h1>${t("clean.title")}</h1>
    <div class="progress"><span id="clean-bar"></span></div><p class="scan-detail" id="clean-detail"></p></div>`;
}

function paintCleanProgress(p) {
  const bar = $("#clean-bar");
  if (!bar) return;
  bar.style.width = `${Math.round(p.fraction * 100)}%`;
  $("#clean-detail").textContent = nice(p.path);
}

function doneHtml() {
  const r = S.result;
  const freed = r.deleted_bytes + r.trashed_bytes;
  const skipped = r.skipped.length
    ? `<details style="margin-top:16px;text-align:left"><summary class="muted">${t("done.skipped", { n: r.skipped.length })}</summary>
       <ul class="small muted">${r.skipped.slice(0, 50).map((s) => `<li>${esc(nice(s.path))} — ${esc(s.reason)}</li>`).join("")}</ul></details>`
    : "";
  return `<div class="card done">
    <svg class="bloom" viewBox="0 0 84 84" aria-hidden="true">
      ${[0, 72, 144, 216, 288].map((a) => `<ellipse cx="42" cy="24" rx="11" ry="17" fill="var(--blossom)" opacity=".85" transform="rotate(${a} 42 42)"/>`).join("")}
      <circle cx="42" cy="42" r="10" fill="#ffd678"/></svg>
    <h1 class="num">${t("done.title", { size: size(freed) })}</h1>
    ${r.trashed_bytes ? `<p class="lead">${t("done.trash", { size: size(r.trashed_bytes) })}</p>` : ""}
    ${skipped}
    <button class="btn btn-primary" data-act="scan" style="margin-top:22px">${t("done.again")}</button></div>`;
}

// ── Discos ─────────────────────────────────────────
const PCOLORS = ["#7aa6d8", "var(--brand)", "var(--blossom)", "var(--review)", "#b49be0", "var(--leaf-2)", "var(--info)"];

async function renderDisks() {
  const el = $("#view-disks");
  const vols = S.volumes = await api.invoke("get_volumes");
  const internal = vols.filter((v) => !S.removables.some((r) => r.mount === v.mount));
  const volHtml = internal.map((v) => {
    const used = v.total - v.available, pct = used / v.total;
    return `<div class="card vol"><div class="vol-head"><strong>${esc(v.name || v.mount)}</strong>
      <span>${v.is_system ? `<span class="badge brand">${t("disks.system")}</span>` : ""}
      ${v.kind !== "unknown" ? `<span class="badge">${v.kind.toUpperCase()}</span>` : ""}</span></div>
      <div class="bar ${pct > 0.9 ? "full" : pct > 0.75 ? "warn" : ""}"><span style="width:${pct * 100}%"></span></div>
      <div class="muted small num">${size(used)} / ${size(v.total)} · ${t("home.free", { free: size(v.available) })}</div>
      <div class="muted small">${esc(v.mount)} · ${esc(v.fs)}</div></div>`;
  }).join("");
  const usbHtml = S.removables.length ? S.removables.map((v) => {
    const used = v.total - v.available, pct = used / v.total;
    return `<div class="card vol usb"><div class="vol-head"><strong>${ico("usb")} ${esc(v.name || v.mount)}</strong>
      <span><span class="badge">${esc(v.fs)}</span></span></div>
      <div class="bar ${pct > 0.9 ? "full" : pct > 0.75 ? "warn" : ""}"><span style="width:${pct * 100}%"></span></div>
      <div class="muted small num">${size(used)} / ${size(v.total)} · ${t("home.free", { free: size(v.available) })}</div>
      <div class="vol-actions"><button class="btn" data-usb-scan="${esc(v.mount)}" data-label="${esc(v.name || v.mount)}">${t("usb.scan")}</button>
      <button class="btn btn-ghost" data-eject="${esc(v.mount)}">${t("usb.eject")}</button></div></div>`;
  }).join("") : `<div class="card empty-usb">${ico("usb")}<span>${t("usb.empty")}</span></div>`;
  const tool = t("disks.openTool")[S.info.os] || t("disks.openTool").linux;
  el.innerHTML = `<h1>${t("disks.title")}</h1><p class="lead">${t("disks.lead")}</p>
    <h2 class="panel-title">${t("health.title")}</h2><div id="health"><p class="muted">${t("disks.loading")}</p></div>
    <h2 class="panel-title" id="removables">${t("usb.title")}</h2><div class="vol-grid">${usbHtml}</div>
    <h2 class="panel-title">${t("disks.volumes")}</h2><div class="vol-grid">${volHtml}</div>
    <h2 class="panel-title">${t("disks.physical")}</h2><div id="pdisks"><p class="muted">${t("disks.loading")}</p></div>
    <div class="card" style="padding:18px;margin-top:20px"><h2>${t("disks.partTitle")}</h2>
      <p class="muted" style="margin:6px 0 14px">${t("disks.partBody")}</p>
      <button class="btn" id="part-tool">${esc(tool)}</button></div>`;
  bindActions(el);
  $("#part-tool").onclick = () => api.invoke("open_partition_tool").catch(toastError);
  api.invoke("get_health").then((h) => { S.health = h; const n = $("#health"); if (n) n.innerHTML = h.map(healthHtml).join("") || `<p class="muted">—</p>`; })
    .catch((e) => { const n = $("#health"); if (n) n.innerHTML = `<p class="callout">${esc(e)}</p>`; });
  try {
    const ds = await api.invoke("get_physical_disks");
    $("#pdisks").innerHTML = ds.map(pdiskHtml).join("") || `<p class="muted">—</p>`;
  } catch (e) {
    $("#pdisks").innerHTML = `<p class="callout">${t("disks.error", { e: esc(e) })}</p>`;
  }
}

/** Tarjeta de salud al estilo CrystalDiskInfo. */
function healthHtml(d) {
  const fmtH = (h) => (h >= 48 ? t("health.hoursDays", { h: h.toLocaleString(S.lang), d: Math.round(h / 24).toLocaleString(S.lang) }) : t("health.hours", { h }));
  const metric = (label, value, cls = "") => value == null ? "" : `<div class="metric ${cls}"><span>${label}</span><strong class="num">${value}</strong></div>`;
  const temp = d.temperature_c;
  const tempCls = temp == null ? "" : temp >= 70 ? "bad" : temp >= 55 ? "caution" : "good";
  const life = d.life_left_pct;
  const lifeCls = life == null ? "" : life <= 10 ? "bad" : life <= 30 ? "caution" : "good";
  return `<div class="card health ${d.status}">
    <div class="health-top">
      <div class="health-status"><span class="hs-label">${t("health.status")}</span>
        <strong>${t("health." + d.status)}</strong>${life != null ? `<span class="num">${Math.round(life)}%</span>` : ""}</div>
      <div class="health-temp ${tempCls}"><span class="hs-label">${t("health.temp")}</span>
        <strong class="num">${temp != null ? Math.round(temp) + " °C" : "—"}</strong></div>
      <div class="health-id"><strong>${esc(d.model)}</strong>
        <span class="muted small">${[d.interface, d.capacity ? size(d.capacity) : null, d.firmware ? "FW " + esc(d.firmware) : null].filter(Boolean).join(" · ")}</span>
        ${d.serial ? `<span class="muted small">${t("health.serial")}: ${esc(d.serial)}</span>` : ""}</div>
    </div>
    ${d.reasons.length ? `<ul class="health-reasons">${d.reasons.map((r) => `<li>${esc(r)}</li>`).join("")}</ul>` : ""}
    <div class="metrics">
      ${metric(t("health.life"), life != null ? Math.round(life) + "%" : null, lifeCls)}
      ${metric(t("health.spare"), d.available_spare_pct != null ? Math.round(d.available_spare_pct) + "%" : null)}
      ${metric(t("health.powerOn"), d.power_on_hours != null ? fmtH(d.power_on_hours) : null)}
      ${metric(t("health.cycles"), d.power_cycles != null ? d.power_cycles.toLocaleString(S.lang) : null)}
      ${metric(t("health.written"), d.data_written_bytes != null ? size(d.data_written_bytes) : null)}
      ${metric(t("health.read"), d.data_read_bytes != null ? size(d.data_read_bytes) : null)}
      ${metric(t("health.errors"), d.media_errors != null ? d.media_errors.toLocaleString(S.lang) : null, d.media_errors ? "caution" : "")}
      ${metric(t("health.unsafe"), d.unsafe_shutdowns != null ? d.unsafe_shutdowns.toLocaleString(S.lang) : null)}
      ${metric("TRIM", d.trim != null ? (d.trim ? t("health.yes") : t("health.no")) : null)}
    </div>
    ${d.source === "basic" ? `<p class="muted small" style="margin:10px 0 0">${t("health.basic")}</p>` : ""}
  </div>`;
}

function pdiskHtml(d) {
  const total = d.partitions.reduce((a, p) => a + p.size, 0) || d.size || 1;
  const health = d.health ? `<span class="badge ${/verified|healthy/i.test(d.health) ? "safe" : "review"}">${t("disks.health", { h: esc(d.health) })}</span>` : "";
  const bar = d.partitions.map((p, i) => `<span title="${esc(p.label || p.kind)} · ${size(p.size)}" style="flex:${Math.max(p.size / total, 0.004)};background:${PCOLORS[i % PCOLORS.length]}"></span>`).join("");
  const rows = d.partitions.map((p, i) => `<tr><td><span class="swatch" style="background:${PCOLORS[i % PCOLORS.length]}"></span>${esc(p.label || p.id)}</td>
    <td>${esc(p.kind)}${p.fs ? ` · ${esc(p.fs)}` : ""}</td><td class="num">${size(p.size)}</td><td class="muted">${esc(p.mount || "")}</td></tr>`).join("");
  return `<div class="card pdisk"><div class="vol-head"><strong>${esc(d.name)}</strong>
    <span>${d.ssd ? `<span class="badge">SSD</span>` : ""} ${health} <span class="badge num">${size(d.size)}</span></span></div>
    <div class="pbar">${bar}</div>
    <div class="table-wrap"><table class="ptable"><thead><tr><th>${t("disks.name")}</th><th>${t("disks.type")}</th><th>${t("disks.size")}</th><th></th></tr></thead><tbody>${rows}</tbody></table></div></div>`;
}

// ── Recetas ────────────────────────────────────────
// ── Plugins: tienda, instalados y publicar ─────────
S.pluginTab = "store";
let storeQuery = "";

async function renderPlugins() {
  const el = $("#view-plugins");
  const tabs = ["store", "installed", "publish"].map((k) => `<button class="filter" data-ptab="${k}" aria-pressed="${S.pluginTab === k}">${t("plug.tab." + k)}</button>`).join("");
  el.innerHTML = `<h1>${t("plug.title")}</h1><p class="lead">${t("plug.lead")}</p>
    <div class="toolbar"><div class="filters">${tabs}</div></div><div id="ptab"><p class="muted">${t("disks.loading")}</p></div>`;
  el.querySelectorAll("[data-ptab]").forEach((b) => (b.onclick = () => { S.pluginTab = b.dataset.ptab; renderPlugins(); }));
  if (S.pluginTab === "store") await renderStore();
  if (S.pluginTab === "installed") await renderInstalled();
  if (S.pluginTab === "publish") renderPublish();
}

const OSN = { macos: "macOS", windows: "Windows", linux: "Linux" };
const osBadges = (os) => (os.length ? os : ["macos", "windows", "linux"]).map((o) => `<span class="badge">${OSN[o]}</span>`).join("");

async function renderStore() {
  const box = $("#ptab");
  const v = await api.invoke("get_store");
  if (!v.online) {
    const inst = await api.invoke("list_recipes");
    const mine = inst.recipes.filter((r) => r.community);
    box.innerHTML = `<div class="card offline">${ico("plugin")}<div><strong>${t("store.offline")}</strong>
        <p class="muted small" style="margin:4px 0 0">${t("store.offlineBody")}</p></div>
        <button class="btn" id="store-retry">${t("store.retry")}</button></div>
      <h2 class="panel-title">${t("store.yours")}</h2>
      ${mine.length ? mine.map((r) => recipeRow(r, true)).join("") : `<div class="empty">${t("store.noneInstalled")}</div>`}`;
    $("#store-retry").onclick = renderPlugins;
    bindRecipeRows(box);
    return;
  }
  const q = storeQuery.toLowerCase();
  const list = v.published.filter((p) => !q || (p.name + " " + p.description + " " + (p.author || "")).toLowerCase().includes(q));
  box.innerHTML = `<input class="search" id="store-q" type="search" placeholder="${t("store.search")}" value="${esc(storeQuery)}">
    <p class="muted small">${t("store.count", { n: v.published.length })}</p>
    <div class="store-grid">${list.map(storeCard).join("") || `<div class="empty">${t("store.noResults")}</div>`}</div>`;
  const qi = $("#store-q");
  qi.oninput = () => { storeQuery = qi.value; clearTimeout(qi._t); qi._t = setTimeout(async () => { await renderStore(); const n = $("#store-q"); n.focus(); n.setSelectionRange(n.value.length, n.value.length); }, 200); };
  box.querySelectorAll("[data-install]").forEach((b) => (b.onclick = () => pluginAction("install_plugin", b.dataset.install, b, t("store.installed"))));
  box.querySelectorAll("[data-uninstall]").forEach((b) => (b.onclick = () => pluginAction("uninstall_plugin", b.dataset.uninstall, b, t("store.removed"))));
}

function storeCard(p) {
  let btn;
  if (p.builtin) btn = `<span class="badge brand">${t("store.builtin")}</span>`;
  else if (p.update_available) btn = `<button class="btn btn-primary" data-install="${esc(p.id)}">${t("store.update")}</button>`;
  else if (p.installed) btn = `<button class="btn" data-uninstall="${esc(p.id)}">${t("store.remove")}</button>`;
  else btn = `<button class="btn btn-primary" data-install="${esc(p.id)}" ${p.applies ? "" : "disabled"}>${t("store.install")}</button>`;
  return `<div class="card store-card ${p.applies ? "" : "na"}">
    <div class="store-head"><strong>${esc(p.name)}</strong>${p.installed && !p.update_available ? `<span class="badge safe">✓ ${t("store.isInstalled")}</span>` : ""}</div>
    <p class="muted small">${esc(p.description)}</p>
    <div class="meta"><span class="badge ${p.safety}">${t("safety." + p.safety)}</span>${osBadges(p.os)}
      ${p.author ? `<span class="muted small">${t("rec.by", { a: esc(p.author) })}</span>` : ""}</div>
    <details class="paths"><summary class="small muted">${t("store.paths")}</summary>
      <ul>${p.paths.map((x) => `<li><code>${esc(x)}</code></li>`).join("")}</ul></details>
    <div class="store-foot">${btn}${p.applies ? "" : `<span class="muted small">${t("rec.na")}</span>`}</div></div>`;
}

async function pluginAction(cmd, id, btn, okMsg) {
  btn.disabled = true;
  try { await api.invoke(cmd, { id }); toast(okMsg); await renderPlugins(); }
  catch (e) { btn.disabled = false; toastError(e); }
}

async function renderInstalled() {
  const box = $("#ptab");
  const v = await api.invoke("list_recipes");
  const errs = v.errors.length
    ? `<div class="card errbox"><strong>${t("rec.errors")}</strong><ul>${v.errors.map((e) => `<li><code>${esc(nice(e.file))}</code> — ${esc(e.error)}</li>`).join("")}</ul></div>` : "";
  const mine = v.recipes.filter((r) => r.community), builtin = v.recipes.filter((r) => !r.community);
  box.innerHTML = `${errs}<div class="toolbar"><span class="muted small" style="margin-right:auto">${t("plug.installedLead")}</span>
    <button class="btn" id="rec-folder">${t("rec.openFolder")}</button></div>
    ${mine.length ? `<h2 class="panel-title">${t("rec.community")}</h2>${mine.map((r) => recipeRow(r, true)).join("")}` : ""}
    <h2 class="panel-title">${t("rec.builtin")}</h2>${builtin.map((r) => recipeRow(r, false)).join("")}`;
  $("#rec-folder").onclick = () => api.invoke("open_recipes_folder").catch(toastError);
  bindRecipeRows(box);
}

function recipeRow(r, removable) {
  return `<div class="card recipe ${r.applies ? "" : "na"}">
    <label class="switch"><input type="checkbox" data-recipe="${esc(r.id)}" ${r.enabled ? "checked" : ""} ${r.applies ? "" : "disabled"} aria-label="${esc(r.name)}"></label>
    <div><strong>${esc(r.name)}</strong><div class="muted small">${esc(r.description)}</div>
      <div class="meta"><span class="badge ${r.safety}">${t("safety." + r.safety)}</span>
        <span class="badge ${r.community ? "review" : "brand"}">${r.community ? t("rec.community") : t("rec.builtin")}</span>${osBadges(r.os)}
        ${r.author ? `<span class="muted small">${t("rec.by", { a: esc(r.author) })}</span>` : ""}
        ${r.applies ? "" : `<span class="muted small">${t("rec.na")}</span>`}
        ${removable ? `<button class="btn-link small" data-remove="${esc(r.id)}">${t("store.remove")}</button>` : ""}</div></div></div>`;
}

function bindRecipeRows(box) {
  box.querySelectorAll("[data-recipe]").forEach((c) => (c.onchange = () => api.invoke("set_recipe_enabled", { id: c.dataset.recipe, enabled: c.checked }).catch(toastError)));
  box.querySelectorAll("[data-remove]").forEach((b) => (b.onclick = () => pluginAction("uninstall_plugin", b.dataset.remove, b, t("store.removed"))));
}

function renderPublish() {
  const box = $("#ptab");
  const f = S.droppedFile;
  box.innerHTML = `<div class="card publish">
      <div class="drop ${f ? "has" : ""}" id="drop">${ico("plugin")}
        <strong>${f ? esc(splitPath(f).name) : t("pub.drop")}</strong>
        <span class="muted small" id="drop-msg">${f ? t("pub.checking") : t("pub.dropHint")}</span></div>
      <div class="pub-actions" id="pub-actions" hidden>
        <button class="btn" id="pub-install">${t("pub.install")}</button>
        <button class="btn btn-primary" id="pub-go">${t("pub.publish")}</button></div>
    </div>
    <div class="card how"><h2>${t("pub.howTitle")}</h2><ol class="steps">
      <li>${t("pub.step1")}</li><li>${t("pub.step2")}</li><li>${t("pub.step3")}</li><li>${t("pub.step4")}</li></ol>
      <p class="muted small">${t("pub.noGit")}</p>
      <div class="toolbar"><button class="btn" id="pub-example">${t("rec.howTo")}</button><button class="btn" id="pub-guide">${t("pub.guide")}</button></div></div>`;
  $("#pub-example").onclick = showRecipeHowTo;
  $("#pub-guide").onclick = () => api.invoke("open_url", { url: "https://github.com/alexandrovWS/vernadisk/blob/main/docs/recetas.md" }).catch(toastError);
  if (!f) return;
  api.invoke("check_plugin_file", { path: f }).then((name) => {
    $("#drop-msg").innerHTML = `<span class="ok-text">✓ ${t("pub.valid", { name: esc(name) })}</span>`;
    $("#pub-actions").hidden = false;
    $("#pub-install").onclick = async () => { try { await api.invoke("install_plugin_file", { path: f }); toast(t("store.installed")); } catch (e) { toastError(e); } };
    $("#pub-go").onclick = () => api.invoke("publish_plugin", { path: f }).then(() => toast(t("pub.opened"))).catch(toastError);
  }).catch((e) => { $("#drop-msg").innerHTML = `<span class="err-text">✗ ${esc(e)}</span>`; });
}

function showRecipeHowTo() {
  const sample = `id = "mi-app-cache"
name = "Caché de Mi App"
description = "Imágenes temporales. Mi App las vuelve a descargar."
category = "cache"        # cache, logs, old-versions, dev, installers, other
safety = "safe"           # safe = seguro · review = que la persona decida
processes = ["Mi App"]    # se pide cerrarla antes de limpiar
author = "Tu nombre"

[[target]]
os = ["macos"]
path = "~/Library/Caches/com.miapp"

[[target]]
os = ["windows"]
path = "%LOCALAPPDATA%/MiApp/Cache"

[[target]]
os = ["linux"]
path = "$XDG_CACHE_HOME/miapp"`;
  modal(`<h2>${t("rec.howTitle")}</h2><p class="muted">${t("rec.howBody")}</p>
    <pre class="code">${esc(sample)}</pre><p class="muted small">${t("rec.howDocs")}</p>
    <div class="modal-actions"><button class="btn" data-close>${t("set.close")}</button>
    <button class="btn btn-primary" id="how-folder">${t("rec.openFolder")}</button></div>`);
  $("#how-folder").onclick = () => api.invoke("open_recipes_folder").catch(toastError);
}

// ── Historial ──────────────────────────────────────
async function renderHistory() {
  const h = await api.invoke("get_history");
  $("#view-history").innerHTML = `<h1>${t("hist.title")}</h1><p class="lead" style="margin-bottom:18px">${t("hist.lead")}</p>
    ${h.length ? h.map((e) => `<div class="card hist"><div><strong class="num">${t("hist.freed", { size: size(e.freed) })}</strong>
      <div class="muted small">${esc(e.findings.join(" · "))}</div></div><span class="muted small num">${fmtDate(e.at)}</span></div>`).join("")
      : `<div class="empty">${t("hist.empty")}</div>`}`;
}

// ── Ajustes ────────────────────────────────────────
function openSettings() {
  const c = S.config;
  const opt = (vals, cur, fmt) => vals.map((v) => `<option value="${v}" ${v === cur ? "selected" : ""}>${fmt(v)}</option>`).join("");
  const dets = ["duplicates", "big-files", "media-projects", "installers", "unused-apps"];
  modal(`<h2>${t("settings.title")}</h2>
    <div class="field"><label for="s-lang">${t("set.language")}</label>
      <select id="s-lang">${Object.keys(window.I18N).map((l) => `<option value="${l}" ${l === S.lang ? "selected" : ""}>${{ es: "Español", en: "English" }[l] || l}</option>`).join("")}</select></div>
    <div class="field"><label for="s-big">${t("set.bigFile")}</label>
      <select id="s-big">${opt([250, 500, 1000, 2000, 5000], c.big_file_mb, (v) => size(v * 1e6))}</select></div>
    <div class="field"><label for="s-inst">${t("set.installer")}</label>
      <select id="s-inst">${opt([0, 7, 14, 30, 90], c.installer_min_age_days, (v) => t("set.days", { n: v }))}</select></div>
    <div class="field"><label for="s-proj">${t("set.project")}</label>
      <select id="s-proj">${opt([7, 14, 30, 60, 90], c.project_idle_days, (v) => t("set.days", { n: v }))}</select></div>
    <div class="field"><label>${t("set.deleteMode")}</label>
      <label style="display:flex;gap:10px;align-items:flex-start;font-weight:400"><input type="checkbox" class="check" id="s-trash" ${c.use_trash ? "checked" : ""}>
        <span>${t("set.useTrash")}<br><span class="muted small">${t("set.useTrashHint")}</span></span></label></div>
    <div class="field"><label>${t("set.detectors")}</label>
      ${dets.map((d) => `<label style="display:flex;gap:10px;align-items:center;font-weight:400"><input type="checkbox" class="check" data-det="${d}" ${(c.disabled_detectors || []).includes(d) ? "" : "checked"}>${t("set.det." + d)}</label>`).join("")}</div>
    <p class="muted small">${t("set.about", { v: esc(S.info.version) })}</p>
    <div class="modal-actions"><button class="btn" data-close>${t("set.close")}</button><button class="btn btn-primary" id="s-save">${t("set.save")}</button></div>`);
  $("#s-save").onclick = async () => {
    const cfg = {
      ...c,
      language: $("#s-lang").value,
      big_file_mb: +$("#s-big").value,
      installer_min_age_days: +$("#s-inst").value,
      project_idle_days: +$("#s-proj").value,
      disabled_detectors: dets.filter((d) => !$(`[data-det="${d}"]`).checked),
      use_trash: $("#s-trash").checked,
    };
    try {
      await api.invoke("save_config", { config: cfg });
      S.config = cfg;
      S.lang = cfg.language;
      document.documentElement.lang = S.lang;
      translateStatic();
      closeModal();
      go(S.view);
    } catch (e) { toastError(e); }
  };
}

// ── Modal y errores ────────────────────────────────
function modal(inner) {
  $("#modal-root").innerHTML = `<div class="modal-back"><div class="card modal" role="dialog" aria-modal="true">${inner}</div></div>`;
  const back = $(".modal-back");
  back.addEventListener("click", (e) => { if (e.target === back || e.target.closest("[data-close]")) closeModal(); });
  document.addEventListener("keydown", escClose);
  back.querySelector(".btn-primary, .btn")?.focus();
}
function escClose(e) { if (e.key === "Escape") closeModal(); }
function closeModal() { $("#modal-root").innerHTML = ""; document.removeEventListener("keydown", escClose); }

function toastError(e) {
  modal(`<h2>${t("err.generic", { e: "" })}</h2><p class="muted">${esc(e)}</p>
    <div class="modal-actions"><button class="btn btn-primary" data-close>OK</button></div>`);
}

boot();
