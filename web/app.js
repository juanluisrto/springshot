// springshot playground. Plain ES modules, no build step: the page edits a
// scene (JSON text is the single source of truth), a Web Worker renders it.

import { examples as repoExamples } from "./examples.js";

const STARTER = {
  name: "starter",
  title: "Starter",
  assets: {},
  scene: `{
  "device": "iphone-17-pro",
  "appearance": "light",
  "style": "ios26",
  "now": "2026-06-09T09:41:00",
  "wallpaper": { "preset": "aurora" },
  "items": [
    { "widget": { "kind": "calendar" }, "size": "small" },
    { "widget": { "kind": "weather" }, "size": "small" },
    { "app": "photos" },
    { "app": "camera" },
    { "app": "maps" },
    { "app": "messages", "badge": 3 },
    { "app": "notes" },
    { "app": "reminders" },
    { "app": "clock" },
    { "app": "settings" }
  ],
  "dock": ["phone", "safari", "mail", "music"],
  "frame": false
}
`,
};

const EXAMPLES = [STARTER, ...repoExamples.filter((e) => e && e.name !== STARTER.name)];
const DEFAULT_EXAMPLE =
  repoExamples.find((e) => /^(home|hero|default|showcase)/i.test(e.name)) || STARTER;

const STORE_KEY = "springshot.playground.v1";
const DEFAULT_NOW = "2026-06-09T09:41";
const DOCK_MAX = 4;
const RENDER_DEBOUNCE_MS = 140;
const FULL_RENDER_DELAY_MS = 260;
const PREVIEW_SCALE = 1;
const FONT_EXT = /\.(otf|ttf|ttc)$/i;

const $ = (id) => document.getElementById(id);
const el = {
  version: $("version"),
  example: $("example"),
  reset: $("reset"),
  controls: $("controls"),
  device: $("device"),
  wallpaper: $("wallpaper"),
  now: $("now"),
  frame: $("frame"),
  dockChips: $("dock-chips"),
  dockAdd: $("dock-add"),
  apps: $("apps"),
  drop: $("drop"),
  file: $("file"),
  assetList: $("asset-list"),
  status: $("status"),
  format: $("format"),
  scene: $("scene"),
  problem: $("problem"),
  readout: $("readout"),
  downloadPng: $("download-png"),
  copySvg: $("copy-svg"),
  downloadSvg: $("download-svg"),
  flatten: $("flatten"),
  stage: $("stage"),
  shot: $("shot"),
  placeholder: $("placeholder"),
  warnings: $("warnings"),
  dropveil: $("dropveil"),
};

const state = {
  worker: null,
  ready: false,
  info: null,
  example: DEFAULT_EXAMPLE.name,
  assets: new Map(), // name -> { bytes, url, kind, origin: "user" | "example" }
  fonts: [], // { name, bytes }
  parsed: null, // the scene object when the text is valid JSON
  problem: null, // { source, message, line, col }
  seq: 0,
  inFlight: null,
  queued: null,
  timer: 0,
  fullTimer: 0,
  shown: "", // object URL of the image on screen (preview or full size)
  good: "", // the last scene text that rendered without an error
  last: null, // the last full-size render: { scene, blob, url, pixelWidth, pixelHeight, width, height, scale, ms, warnings }
  renders: 0, // full-size renders painted
  previews: 0,
  svgWaiters: new Map(),
};

// Read by web/test/smoke.mjs.
window.__springshot = {
  get renders() {
    return state.renders;
  },
  get previews() {
    return state.previews;
  },
  get last() {
    return state.last;
  },
  get info() {
    return state.info;
  },
  get problem() {
    return state.problem;
  },
};

// ---------------------------------------------------------------- JSON ----

/** Strict JSON checker that reports where the text stops being JSON. */
function locateJsonError(text) {
  let i = 0;
  const fail = (message, at = i) => {
    throw { message, at };
  };
  const ws = () => {
    while (i < text.length && " \t\n\r".includes(text[i])) i++;
  };
  const found = () => (i >= text.length ? "the end of the text" : JSON.stringify(text[i]));
  function value() {
    ws();
    const c = text[i];
    if (c === "{") return object();
    if (c === "[") return array();
    if (c === '"') return string();
    if (c === "-" || (c >= "0" && c <= "9")) return number();
    for (const word of ["true", "false", "null"]) {
      if (text.startsWith(word, i)) {
        i += word.length;
        return;
      }
    }
    if (c === "'") fail("Strings need double quotes");
    if (c === "/") fail("Comments are not allowed in JSON");
    fail(`Expected a value, found ${found()}`);
  }
  function object() {
    i++;
    ws();
    if (text[i] === "}") return void i++;
    for (;;) {
      ws();
      if (text[i] === "}") fail("Trailing comma before }");
      if (text[i] !== '"') fail(`Expected a "key" in double quotes, found ${found()}`);
      string();
      ws();
      if (text[i] !== ":") fail(`Expected : after the key, found ${found()}`);
      i++;
      value();
      ws();
      if (text[i] === ",") {
        i++;
        continue;
      }
      if (text[i] === "}") return void i++;
      fail(`Expected , or } but found ${found()}`);
    }
  }
  function array() {
    i++;
    ws();
    if (text[i] === "]") return void i++;
    for (;;) {
      ws();
      if (text[i] === "]") fail("Trailing comma before ]");
      value();
      ws();
      if (text[i] === ",") {
        i++;
        continue;
      }
      if (text[i] === "]") return void i++;
      fail(`Expected , or ] but found ${found()}`);
    }
  }
  function string() {
    const start = i++;
    for (; i < text.length; i++) {
      const c = text[i];
      if (c === '"') return void i++;
      if (c === "\\") i++;
      else if (c === "\n") fail("Unterminated string", start);
    }
    fail("Unterminated string", start);
  }
  function number() {
    const m = /^-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?/.exec(text.slice(i, i + 64));
    if (!m) fail("Malformed number");
    i += m[0].length;
  }
  try {
    value();
    ws();
    if (i < text.length) fail(`Unexpected ${found()} after the end of the scene`);
    return null;
  } catch (e) {
    if (typeof e.at !== "number") throw e;
    return e;
  }
}

function lineCol(text, index) {
  const before = text.slice(0, Math.min(index, text.length));
  const line = before.split("\n").length;
  const col = before.length - before.lastIndexOf("\n");
  return { line, col };
}

function indexOf(text, line, col) {
  let index = 0;
  for (let l = 1; l < line; l++) {
    const next = text.indexOf("\n", index);
    if (next < 0) break;
    index = next + 1;
  }
  return Math.min(text.length, index + Math.max(0, col - 1));
}

function parseScene(text) {
  if (!text.trim()) return { problem: { source: "JSON", message: "The scene is empty" } };
  let value;
  try {
    value = JSON.parse(text);
  } catch (e) {
    const where = locateJsonError(text);
    if (where) return { problem: { source: "JSON", message: where.message, ...lineCol(text, where.at) } };
    return { problem: { source: "JSON", message: String(e.message || e) } };
  }
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    return { problem: { source: "JSON", message: "The scene must be an object: { ... }" } };
  }
  return { value };
}

function inline(v) {
  if (v === null || typeof v !== "object") return JSON.stringify(v);
  if (Array.isArray(v)) return v.length ? "[" + v.map(inline).join(", ") + "]" : "[]";
  const keys = Object.keys(v);
  return keys.length ? "{ " + keys.map((k) => JSON.stringify(k) + ": " + inline(v[k])).join(", ") + " }" : "{}";
}

/** Pretty JSON that keeps short arrays and objects on one line. */
function pretty(v, depth = 0, lead = 0) {
  if (v === null || typeof v !== "object") return JSON.stringify(v);
  const pad = "  ".repeat(depth);
  const one = inline(v);
  if (depth > 0 && pad.length + lead + one.length <= 80) return one;
  if (Array.isArray(v)) {
    if (!v.length) return "[]";
    return "[\n" + v.map((x) => pad + "  " + pretty(x, depth + 1)).join(",\n") + "\n" + pad + "]";
  }
  const keys = Object.keys(v);
  if (!keys.length) return "{}";
  return (
    "{\n" +
    keys
      .map((k) => {
        const key = JSON.stringify(k) + ": ";
        return pad + "  " + key + pretty(v[k], depth + 1, key.length);
      })
      .join(",\n") +
    "\n" +
    pad +
    "}"
  );
}

// -------------------------------------------------------------- worker ----
//
// One worker owns the WebAssembly module. Every edit is rendered twice: a
// quick preview at 1 px per point, then, once the editor has been quiet for a
// moment, the real thing at the device scale (3x, a couple of seconds). A
// full-size render that is still running when the scene changes is cancelled
// by replacing the worker; the compiled module is shared, so that is cheap.

const WASM_URL = new URL("./pkg/springshot_wasm_bg.wasm", import.meta.url);

async function compileModule() {
  try {
    return await WebAssembly.compileStreaming(fetch(WASM_URL));
  } catch {
    try {
      // Hosts that serve .wasm with the wrong MIME type.
      return await WebAssembly.compile(await (await fetch(WASM_URL)).arrayBuffer());
    } catch {
      return null; // The worker loads it by URL and reports what went wrong.
    }
  }
}

const wasmModule = compileModule();

function startWorker() {
  const worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
  state.worker = worker;
  state.ready = false;
  state.inFlight = null;

  wasmModule.then((module) => {
    if (state.worker !== worker) return;
    try {
      worker.postMessage({ type: "init", module });
    } catch {
      worker.postMessage({ type: "init", module: null });
    }
  });
  // These wait in the worker until it is initialised.
  for (const [name, a] of state.assets) worker.postMessage({ type: "asset", name, bytes: a.bytes });
  for (const f of state.fonts) worker.postMessage({ type: "font", bytes: f.bytes });

  worker.onmessage = (ev) => {
    if (state.worker !== worker) return;
    const msg = ev.data;
    if (msg.type === "ready") onReady(msg.info);
    else if (msg.type === "rendered") onRendered(msg);
    else if (msg.type === "svg") {
      const waiter = state.svgWaiters.get(msg.id);
      state.svgWaiters.delete(msg.id);
      if (waiter) msg.ok ? waiter.resolve(msg.svg) : waiter.reject(new Error(msg.error));
    } else if (msg.type === "crashed") onCrashed(msg.error);
    else if (msg.type === "fatal") onFatal(msg.error);
  };
  worker.onerror = (ev) => {
    if (state.worker !== worker) return;
    ev.preventDefault();
    onFatal(ev.message || "the render worker failed to start");
  };
}

function restartWorker() {
  const pending = [...state.svgWaiters.values()];
  state.svgWaiters.clear();
  state.worker.onmessage = state.worker.onerror = null;
  state.worker.terminate();
  startWorker();
  // SVG exports that were waiting behind the cancelled render start over.
  for (const w of pending) postSvgRequest(w);
}

function onFatal(error) {
  state.ready = false;
  setProblem({ source: "Renderer", message: `Could not load the WebAssembly module: ${error}` });
  el.placeholder.textContent = "The renderer could not be loaded";
  el.readout.textContent = "Renderer unavailable";
}

function onCrashed(error) {
  // The module trapped (a bug in the renderer). Start clean and tell the user.
  const failed = state.inFlight;
  for (const w of state.svgWaiters.values()) w.reject(new Error("the renderer crashed"));
  state.svgWaiters.clear();
  state.worker.onmessage = state.worker.onerror = null;
  state.worker.terminate();
  startWorker();
  if (failed) {
    showRenderError(`The renderer crashed on this scene (${error}). Please report it with the scene JSON.`, "Renderer");
  }
}

function onReady(info) {
  const first = !state.info;
  state.info = info;
  state.ready = true;
  if (first) {
    el.version.textContent = `v${info.version}`;
    fillStaticOptions();
    el.controls.disabled = !state.parsed;
    if (state.parsed) {
      syncControls(state.parsed);
      scheduleRender(0);
    }
  }
  pump();
}

/** Asks for a render of the current text: preview first, full size after. */
function scheduleRender(delay = RENDER_DEBOUNCE_MS) {
  clearTimeout(state.timer);
  clearTimeout(state.fullTimer);
  const go = () => {
    if (!state.parsed) return;
    state.queued = { id: ++state.seq, scene: el.scene.value, phase: "preview" };
    pump();
  };
  if (delay <= 0) go();
  else state.timer = setTimeout(go, delay);
}

function pump() {
  if (!state.queued) return;
  if (state.inFlight && state.inFlight.phase === "full" && state.queued.phase === "preview") {
    restartWorker(); // Cancel the slow render; the queued one runs when the new worker is up.
    return;
  }
  if (!state.ready || state.inFlight) return;
  state.inFlight = state.queued;
  state.queued = null;
  setStatus("busy", "Rendering");
  const { id, scene, phase } = state.inFlight;
  state.worker.postMessage({ type: "render", id, scene, scale: phase === "preview" ? PREVIEW_SCALE : null });
}

function onRendered(msg) {
  const request = state.inFlight;
  if (!request || request.id !== msg.id) return;
  state.inFlight = null;
  // A newer edit is already waiting: do not paint this one (unless nothing is showing yet).
  const superseded = !!state.queued;
  if (!msg.ok) {
    if (!superseded) showRenderError(msg.error, "Scene");
  } else if (request.phase === "preview") {
    if (!superseded || !state.shown) showPreview(request, msg);
    if (!superseded) {
      clearTimeout(state.fullTimer);
      state.fullTimer = setTimeout(() => {
        if (state.queued || state.inFlight || el.scene.value !== request.scene) return;
        state.queued = { id: ++state.seq, scene: request.scene, phase: "full", previewMs: msg.ms };
        pump();
      }, FULL_RENDER_DELAY_MS);
    }
  } else if (!superseded) {
    showRender(request, msg);
  }
  pump();
}

const pt = (n) => String(Math.round(n * 100) / 100);
const sep = '<span class="sep">/</span>';

function paint(msg) {
  const url = URL.createObjectURL(new Blob([msg.png], { type: "image/png" }));
  const previous = state.shown;
  state.shown = url;
  el.shot.onload = () => {
    if (previous && previous !== state.last?.url) URL.revokeObjectURL(previous);
  };
  el.shot.src = url;
  // Never show the phone larger than its size in points: 1 pt = 1 CSS px.
  el.shot.style.maxWidth = `min(100%, ${Math.round(msg.width)}px)`;
  el.shot.hidden = false;
  el.placeholder.hidden = true;

  const warnings = msg.warnings || [];
  el.warnings.replaceChildren(
    ...warnings.map((w) => {
      const li = document.createElement("li");
      li.textContent = w;
      return li;
    }),
  );
  el.warnings.hidden = warnings.length === 0;

  if (state.problem && state.problem.source === "JSON") {
    // The text became invalid while this render was in flight.
    markStale();
  } else {
    el.stage.dataset.state = "fresh";
    el.stage.dataset.note = "";
    setProblem(null);
  }
  return url;
}

function showPreview(request, msg) {
  paint(msg);
  state.good = request.scene;
  state.previews++;
  const device = state.info?.devices.find((d) => d.id === (state.parsed?.device || "iphone-17-pro"));
  const scale = device ? device.scale : 3;
  el.readout.innerHTML =
    `${pt(msg.width)} × ${pt(msg.height)} pt${sep}preview <b>${Math.round(msg.ms)} ms</b>` +
    `${sep}rendering at ${pt(scale)}x`;
  el.downloadPng.disabled = true;
  for (const b of [el.copySvg, el.downloadSvg]) b.disabled = false;
  if (!state.problem) setStatus("ok", "Valid");
}

function showRender(request, msg) {
  const old = state.last;
  const url = paint(msg);
  if (old && old.url !== url) URL.revokeObjectURL(old.url);
  state.good = request.scene;
  state.last = {
    scene: request.scene,
    blob: new Blob([msg.png], { type: "image/png" }),
    url,
    pixelWidth: msg.pixelWidth,
    pixelHeight: msg.pixelHeight,
    width: msg.width,
    height: msg.height,
    scale: msg.scale,
    ms: msg.ms,
    previewMs: request.previewMs,
    warnings: msg.warnings || [],
  };
  state.renders++;
  el.shot.dataset.renders = String(state.renders);
  el.shot.dataset.pixelWidth = String(msg.pixelWidth);
  el.shot.dataset.pixelHeight = String(msg.pixelHeight);

  el.readout.innerHTML =
    `<b>${msg.pixelWidth} × ${msg.pixelHeight}</b> px` +
    `${sep}${pt(msg.width)} × ${pt(msg.height)} pt @${pt(msg.scale)}x` +
    `${sep}<b>${Math.round(msg.ms)} ms</b>` +
    (request.previewMs ? ` <span class="dim">(preview ${Math.round(request.previewMs)} ms)</span>` : "") +
    `${sep}${formatBytes(state.last.blob.size)}`;

  for (const b of [el.downloadPng, el.copySvg, el.downloadSvg]) b.disabled = false;
  if (!state.problem) setStatus("ok", "Valid");
}

function showRenderError(error, source) {
  const m = /\bat line (\d+) column (\d+)\s*$/.exec(error);
  const problem = { source, message: m ? error.slice(0, m.index).trim() : error };
  if (m) {
    problem.line = Number(m[1]);
    problem.col = Number(m[2]);
  }
  setProblem(problem);
  markStale();
}

function markStale() {
  if (state.shown) {
    el.stage.dataset.state = "stale";
    el.stage.dataset.note = "Showing the last good render";
  }
}

// ------------------------------------------------------------- problems ----

function setStatus(kind, text) {
  el.status.dataset.state = kind;
  el.status.textContent = text;
}

function setProblem(problem) {
  state.problem = problem;
  if (!problem) {
    el.problem.hidden = true;
    el.scene.removeAttribute("aria-invalid");
    return;
  }
  const where = problem.line ? ` line ${problem.line}, column ${problem.col}` : "";
  el.problem.replaceChildren();
  const head = document.createElement("b");
  head.textContent = problem.source + where;
  el.problem.append(head, "\n" + problem.message);
  el.problem.hidden = false;
  el.scene.setAttribute("aria-invalid", "true");
  setStatus("error", problem.line ? `Error on line ${problem.line}` : "Error");
}

el.problem.addEventListener("click", () => {
  const p = state.problem;
  el.scene.focus();
  if (!p || !p.line) return;
  const text = el.scene.value;
  const at = indexOf(text, p.line, p.col);
  el.scene.setSelectionRange(at, Math.min(text.length, at + 1));
  const lineHeight = parseFloat(getComputedStyle(el.scene).lineHeight) || 19;
  el.scene.scrollTop = Math.max(0, (p.line - 5) * lineHeight);
});

// ---------------------------------------------------------- scene state ----

/** Called whenever the editor text changed (typing, controls, examples). */
function sceneChanged({ immediate = false } = {}) {
  const text = el.scene.value;
  const result = parseScene(text);
  if (result.problem) {
    state.parsed = null;
    clearTimeout(state.timer);
    clearTimeout(state.fullTimer);
    state.queued = null;
    el.controls.disabled = true;
    setProblem(result.problem);
    markStale();
    return;
  }
  state.parsed = result.value;
  if (state.problem && state.problem.source === "JSON") setProblem(null);
  // `info` arrives with the first worker; later workers (restarts) reuse it.
  el.controls.disabled = !state.info;
  save();
  if (!state.info) return setStatus("busy", "Loading the renderer");
  syncControls(result.value);
  scheduleRender(immediate ? 0 : RENDER_DEBOUNCE_MS);
}

/** Applies a change made with a quick control to the scene text. */
function mutate(change) {
  if (!state.parsed) return;
  const scene = structuredClone(state.parsed);
  change(scene);
  el.scene.value = pretty(scene) + "\n";
  sceneChanged({ immediate: true });
}

function save() {
  try {
    localStorage.setItem(STORE_KEY, JSON.stringify({ example: state.example, scene: el.scene.value }));
  } catch {
    // Private mode or storage disabled: the playground works without it.
  }
}

function restore() {
  try {
    const saved = JSON.parse(localStorage.getItem(STORE_KEY) || "null");
    if (saved && typeof saved.scene === "string" && saved.scene.trim()) return saved;
  } catch {
    // Ignore unreadable storage.
  }
  return null;
}

// -------------------------------------------------------------- controls ----

function option(value, label, extra = {}) {
  const o = document.createElement("option");
  o.value = value;
  o.textContent = label;
  Object.assign(o, extra);
  return o;
}

function fillStaticOptions() {
  const info = state.info;
  el.device.replaceChildren(...info.devices.map((d) => option(d.id, d.name || d.id)));
  el.apps.replaceChildren(...info.apps.map((a) => option(a.id, a.name || a.id)));
  fillWallpapers();
}

function titleCase(id) {
  return id.replace(/[-_]+/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
}

function fillWallpapers() {
  if (!state.info) return;
  const keep = el.wallpaper.value;
  const presets = document.createElement("optgroup");
  presets.label = "Presets";
  presets.append(...state.info.wallpapers.map((id) => option(`preset:${id}`, titleCase(id))));
  const nodes = [option("", "Default"), presets];
  const images = [...state.assets].filter(([, a]) => a.kind === "image");
  if (images.length) {
    const group = document.createElement("optgroup");
    group.label = "Your images";
    group.append(...images.map(([name]) => option(`image:${name}`, name)));
    nodes.push(group);
  }
  el.wallpaper.replaceChildren(...nodes);
  el.wallpaper.value = keep;
}

/** Selects `value` in a <select>, adding a one-off entry for values it does not list. */
function selectValue(select, value, label) {
  for (const o of select.querySelectorAll("option[data-extra]")) o.remove();
  if (![...select.options].some((o) => o.value === value)) {
    const o = option(value, label);
    o.dataset.extra = "1";
    select.prepend(o);
  }
  select.value = value;
}

function wallpaperKey(w) {
  if (w === undefined || w === null) return ["", "Default"];
  if (typeof w === "string") return w.startsWith("#") ? ["custom", `Colour ${w}`] : [`preset:${w}`, titleCase(w)];
  if (typeof w === "object") {
    if (typeof w.image === "string") return [`image:${w.image}`, w.image];
    if (typeof w.preset === "string") return [`preset:${w.preset}`, titleCase(w.preset)];
    if (w.gradient) return ["custom", "Custom gradient"];
    if (typeof w.color === "string") return ["custom", `Colour ${w.color}`];
  }
  return ["custom", "Custom"];
}

function dockLabel(item) {
  if (typeof item === "string") return item;
  if (item && typeof item === "object") {
    if (typeof item.app === "string" && item.app !== "custom") return item.app;
    if (typeof item.label === "string" && item.label) return item.label;
    if (item.widget) return "widget";
    if (typeof item.app === "string") return item.app;
  }
  return "?";
}

function syncControls(scene) {
  const device = typeof scene.device === "string" ? scene.device : "iphone-17-pro";
  selectValue(el.device, device, device);

  const [key, label] = wallpaperKey(scene.wallpaper);
  selectValue(el.wallpaper, key, label);

  const appearance = scene.appearance === "dark" ? "dark" : "light";
  for (const r of document.querySelectorAll('input[name="appearance"]')) r.checked = r.value === appearance;
  const style = scene.style === "ios18" ? "ios18" : "ios26";
  for (const r of document.querySelectorAll('input[name="style"]')) r.checked = r.value === style;

  const now = typeof scene.now === "string" && scene.now.length >= 16 ? scene.now.slice(0, 16) : DEFAULT_NOW;
  if (document.activeElement !== el.now) el.now.value = now;

  el.frame.checked = scene.frame !== undefined && scene.frame !== false && scene.frame !== null;

  const dock = Array.isArray(scene.dock) ? scene.dock : [];
  el.dockChips.replaceChildren(
    ...dock.map((item, index) => {
      const li = document.createElement("li");
      const name = document.createElement("span");
      name.textContent = dockLabel(item);
      const remove = document.createElement("button");
      remove.type = "button";
      remove.textContent = "×";
      remove.title = remove.ariaLabel = `Remove ${name.textContent} from the dock`;
      remove.addEventListener("click", () =>
        mutate((s) => {
          s.dock.splice(index, 1);
        }),
      );
      li.append(name, remove);
      return li;
    }),
  );
  el.dockAdd.disabled = dock.length >= DOCK_MAX;
  el.dockAdd.placeholder = dock.length >= DOCK_MAX ? "Dock is full" : "Add app";
}

el.device.addEventListener("change", () => mutate((s) => (s.device = el.device.value)));

el.wallpaper.addEventListener("change", () => {
  const v = el.wallpaper.value;
  if (v === "custom") return;
  mutate((s) => {
    if (v === "") return void delete s.wallpaper;
    const old = s.wallpaper && typeof s.wallpaper === "object" ? s.wallpaper : {};
    const kept = {};
    for (const k of ["dim", "blur"]) if (k in old) kept[k] = old[k];
    const at = v.indexOf(":");
    s.wallpaper = { [v.slice(0, at)]: v.slice(at + 1), ...kept };
  });
});

for (const name of ["appearance", "style"]) {
  for (const r of document.querySelectorAll(`input[name="${name}"]`)) {
    r.addEventListener("change", () => r.checked && mutate((s) => (s[name] = r.value)));
  }
}

el.now.addEventListener("input", () => {
  // Empty while the user is part-way through typing a date.
  if (el.now.value.length >= 16) mutate((s) => (s.now = el.now.value.slice(0, 16) + ":00"));
});

el.frame.addEventListener("change", () => mutate((s) => (s.frame = el.frame.checked)));

function resolveApp(text) {
  const q = text.trim().toLowerCase();
  if (!q || !state.info) return null;
  const apps = state.info.apps;
  const hit =
    apps.find((a) => a.id === q) ||
    apps.find((a) => (a.name || "").toLowerCase() === q) ||
    apps.find((a) => (a.aliases || []).some((x) => String(x).toLowerCase() === q));
  return hit ? hit.id : null;
}

function addDockApp() {
  const id = resolveApp(el.dockAdd.value);
  if (!id) {
    if (el.dockAdd.value.trim()) el.dockAdd.setAttribute("aria-invalid", "true");
    return;
  }
  el.dockAdd.value = "";
  el.dockAdd.removeAttribute("aria-invalid");
  mutate((s) => {
    if (!Array.isArray(s.dock)) s.dock = [];
    if (s.dock.length < DOCK_MAX) s.dock.push(id);
  });
  if (!el.dockAdd.disabled) el.dockAdd.focus();
}

el.dockAdd.addEventListener("keydown", (ev) => {
  if (ev.key === "Enter") {
    ev.preventDefault();
    addDockApp();
  } else if (ev.key === "Backspace" && !el.dockAdd.value && Array.isArray(state.parsed?.dock) && state.parsed.dock.length) {
    mutate((s) => void s.dock.pop());
  }
});
el.dockAdd.addEventListener("input", (ev) => {
  el.dockAdd.removeAttribute("aria-invalid");
  // Picking a suggestion from the list adds it straight away.
  const picked = ev.inputType === "insertReplacementText" || ev.inputType === undefined;
  if (picked && state.info?.apps.some((a) => a.id === el.dockAdd.value)) addDockApp();
});
el.dockAdd.addEventListener("change", addDockApp);

// -------------------------------------------------------------- examples ----

function base64ToBytes(b64) {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}

function useExampleAssets(example) {
  for (const [name, a] of [...state.assets]) if (a.origin === "example") removeAsset(name, { quiet: true });
  for (const [name, b64] of Object.entries(example.assets || {})) {
    if (!state.assets.has(name)) addAsset(name, base64ToBytes(b64), "example", { quiet: true });
  }
  renderAssetList();
  fillWallpapers();
}

function loadExample(name) {
  const example = EXAMPLES.find((e) => e.name === name) || STARTER;
  state.example = example.name;
  el.example.value = example.name;
  useExampleAssets(example);
  el.scene.value = example.scene;
  el.scene.scrollTop = 0;
  sceneChanged({ immediate: true });
}

el.example.replaceChildren(...EXAMPLES.map((e) => option(e.name, e.title || e.name)));
el.example.addEventListener("change", () => loadExample(el.example.value));
el.reset.addEventListener("click", () => loadExample(el.example.value));

// ---------------------------------------------------------------- assets ----

function kindOf(name, type = "") {
  if (FONT_EXT.test(name)) return "font";
  if (type.startsWith("image/") || /\.(png|jpe?g|webp|svg|gif)$/i.test(name)) return "image";
  return "file";
}

function mimeOf(name) {
  const ext = (/\.([a-z0-9]+)$/i.exec(name) || [])[1]?.toLowerCase();
  return { png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", webp: "image/webp", svg: "image/svg+xml", gif: "image/gif" }[ext] || "";
}

function formatBytes(n) {
  if (n < 1000) return `${n} B`;
  if (n < 1e6) return `${(n / 1e3).toFixed(n < 1e4 ? 1 : 0)} kB`;
  return `${(n / 1e6).toFixed(n < 1e7 ? 2 : 1)} MB`;
}

function addAsset(name, bytes, origin, { quiet = false } = {}) {
  const old = state.assets.get(name);
  if (old?.url) URL.revokeObjectURL(old.url);
  const kind = kindOf(name);
  const url = kind === "image" ? URL.createObjectURL(new Blob([bytes], { type: mimeOf(name) })) : "";
  state.assets.set(name, { bytes, url, kind, origin });
  state.worker?.postMessage({ type: "asset", name, bytes });
  if (!quiet) {
    renderAssetList();
    fillWallpapers();
    if (state.parsed) syncControls(state.parsed);
    scheduleRender(0);
  }
}

function removeAsset(name, { quiet = false } = {}) {
  const a = state.assets.get(name);
  if (!a) return;
  if (a.url) URL.revokeObjectURL(a.url);
  state.assets.delete(name);
  state.worker?.postMessage({ type: "removeAsset", name });
  if (!quiet) {
    renderAssetList();
    fillWallpapers();
    if (state.parsed) syncControls(state.parsed);
    scheduleRender(0);
  }
}

function renderAssetList() {
  const rows = [];
  for (const [name, a] of state.assets) {
    const li = document.createElement("li");
    const thumb = document.createElement("span");
    thumb.className = "thumb";
    if (a.url) thumb.style.backgroundImage = `url("${a.url}")`;
    else thumb.textContent = (/\.([a-z0-9]+)$/i.exec(name) || [, "file"])[1].slice(0, 4);

    const label = document.createElement("button");
    label.type = "button";
    label.className = "asset-name";
    label.textContent = name;
    label.title = "Copy the name";
    label.addEventListener("click", async () => {
      if (await copyText(name)) flash(label, "Copied", name);
    });

    const meta = document.createElement("span");
    meta.className = "asset-meta";
    meta.textContent = formatBytes(a.bytes.length);

    const x = document.createElement("button");
    x.type = "button";
    x.className = "x";
    x.textContent = "×";
    x.title = x.ariaLabel = `Remove ${name}`;
    x.addEventListener("click", () => removeAsset(name));

    li.append(thumb, label, meta, x);
    rows.push(li);
  }
  for (const f of state.fonts) {
    const li = document.createElement("li");
    const thumb = document.createElement("span");
    thumb.className = "thumb";
    thumb.textContent = "Aa";
    const label = document.createElement("span");
    label.className = "asset-name";
    label.style.cursor = "default";
    label.textContent = f.name;
    const meta = document.createElement("span");
    meta.className = "asset-meta";
    meta.textContent = `font, ${formatBytes(f.bytes.length)}`;
    li.append(thumb, label, meta, document.createElement("span"));
    rows.push(li);
  }
  el.assetList.replaceChildren(...rows);
}

async function addFiles(files) {
  let sceneFile = null;
  for (const file of files) {
    if (/\.json$/i.test(file.name) || file.type === "application/json") {
      sceneFile = file;
      continue;
    }
    const bytes = new Uint8Array(await file.arrayBuffer());
    if (FONT_EXT.test(file.name)) {
      state.fonts.push({ name: file.name, bytes });
      state.worker?.postMessage({ type: "font", bytes });
      renderAssetList();
      scheduleRender(0);
    } else {
      addAsset(file.name, bytes, "user");
    }
  }
  if (sceneFile) {
    el.scene.value = await sceneFile.text();
    el.scene.scrollTop = 0;
    sceneChanged({ immediate: true });
  }
}

el.file.addEventListener("change", async () => {
  await addFiles([...el.file.files]);
  el.file.value = "";
});

let dragDepth = 0;
const hasFiles = (ev) => [...(ev.dataTransfer?.types || [])].includes("Files");
addEventListener("dragenter", (ev) => {
  if (!hasFiles(ev)) return;
  ev.preventDefault();
  dragDepth++;
  el.dropveil.hidden = false;
});
addEventListener("dragover", (ev) => {
  if (hasFiles(ev)) ev.preventDefault();
});
addEventListener("dragleave", (ev) => {
  if (!hasFiles(ev)) return;
  dragDepth = Math.max(0, dragDepth - 1);
  if (!dragDepth) el.dropveil.hidden = true;
});
addEventListener("drop", (ev) => {
  if (!hasFiles(ev)) return;
  ev.preventDefault();
  dragDepth = 0;
  el.dropveil.hidden = true;
  addFiles([...ev.dataTransfer.files]);
});

// ---------------------------------------------------------------- editor ----

el.scene.addEventListener("input", () => sceneChanged());

el.scene.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") return el.scene.blur();
  if (ev.key !== "Tab" || ev.shiftKey || ev.altKey || ev.ctrlKey || ev.metaKey) return;
  ev.preventDefault();
  // insertText keeps the browser's undo history intact.
  if (!document.execCommand || !document.execCommand("insertText", false, "  ")) {
    el.scene.setRangeText("  ", el.scene.selectionStart, el.scene.selectionEnd, "end");
    sceneChanged();
  }
});

el.format.addEventListener("click", () => {
  if (!state.parsed) return el.problem.click();
  el.scene.value = pretty(state.parsed) + "\n";
  sceneChanged({ immediate: true });
});

// --------------------------------------------------------------- exports ----

function flash(button, text, original = button.textContent) {
  button.textContent = text;
  clearTimeout(button._flash);
  button._flash = setTimeout(() => (button.textContent = original), 1100);
}

async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.cssText = "position:fixed;opacity:0;pointer-events:none";
    document.body.append(ta);
    ta.select();
    let ok = false;
    try {
      ok = document.execCommand("copy");
    } catch {
      ok = false;
    }
    ta.remove();
    return ok;
  }
}

function download(blob, filename) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = filename;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 4000);
}

function fileStem() {
  let device = "home-screen";
  try {
    device = JSON.parse(state.good).device || device;
  } catch {
    // Keep the generic name.
  }
  return `springshot-${String(device).replace(/[^a-z0-9-]+/gi, "-")}`;
}

function postSvgRequest(waiter) {
  const id = ++state.seq;
  state.svgWaiters.set(id, waiter);
  state.worker.postMessage({ type: "svg", id, scene: waiter.scene, flatten: waiter.flatten });
}

function requestSvg() {
  return new Promise((resolve, reject) => {
    if (!state.good) return reject(new Error("nothing rendered yet"));
    postSvgRequest({ resolve, reject, scene: state.good, flatten: el.flatten.checked });
  });
}

el.downloadPng.addEventListener("click", () => {
  if (state.last) download(state.last.blob, `${fileStem()}.png`);
});

el.downloadSvg.addEventListener("click", async () => {
  try {
    const svg = await requestSvg();
    download(new Blob([svg], { type: "image/svg+xml" }), `${fileStem()}.svg`);
  } catch (e) {
    flash(el.downloadSvg, "Failed", "Download SVG");
    console.warn("springshot: SVG export failed:", e.message);
  }
});

el.copySvg.addEventListener("click", async () => {
  const pending = requestSvg();
  try {
    if (navigator.clipboard?.write && window.ClipboardItem) {
      // Handing the clipboard a promise keeps the write inside the click gesture.
      const item = new ClipboardItem({ "text/plain": pending.then((svg) => new Blob([svg], { type: "text/plain" })) });
      await navigator.clipboard.write([item]);
    } else if (!(await copyText(await pending))) {
      throw new Error("clipboard unavailable");
    }
    flash(el.copySvg, "Copied", "Copy SVG");
  } catch (e) {
    pending.catch(() => {});
    try {
      if (await copyText(await pending)) return flash(el.copySvg, "Copied", "Copy SVG");
    } catch {
      // Fall through to the failure message.
    }
    flash(el.copySvg, "Copy failed", "Copy SVG");
    console.warn("springshot: copying the SVG failed:", e.message);
  }
});

// ------------------------------------------------------------------ boot ----

function boot() {
  const saved = restore();
  const example = EXAMPLES.find((e) => e.name === saved?.example) || DEFAULT_EXAMPLE;
  state.example = example.name;
  el.example.value = example.name;
  setStatus("busy", "Loading");
  startWorker();
  useExampleAssets(example);
  el.scene.value = saved ? saved.scene : example.scene;
  sceneChanged({ immediate: true });
}

boot();
