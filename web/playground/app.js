// springshot playground. Plain ES modules, no build step: the page edits a
// scene (JSON text is the single source of truth), a Web Worker renders it.

import { examples as repoExamples } from "./examples.js";

// The links to the site's text files are absolute in the HTML, for clients
// that run no script (see ../site.js). Here they become relative again, so
// that a copy of the site served somewhere else links to its own files. The
// site is one level above this page.
const canonical = document.querySelector('link[rel="canonical"]');
if (canonical && /(\/|\.html)$/.test(location.pathname)) {
  const site = canonical.getAttribute("href").replace(/[^/]*$/, "");
  for (const a of document.querySelectorAll("a[href]")) {
    const href = a.getAttribute("href");
    if (href.startsWith(site)) a.setAttribute("href", `../${href.slice(site.length)}`);
  }
}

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
  wallBlur: $("wall-blur"),
  wallBlurVal: $("wall-blur-val"),
  wallDim: $("wall-dim"),
  wallDimVal: $("wall-dim-val"),
  labels: $("labels"),
  labelsText: $("labels-text"),
  iconTint: $("icon-tint"),
  battery: $("battery"),
  batteryVal: $("battery-val"),
  charging: $("charging"),
  showPercentage: $("show-percentage"),
  network: $("network"),
  hour24: $("hour24"),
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
  splicing: false, // a quick control is editing the text: mutate() handles the change itself
  frameValue: null, // the scene's frame colour, kept while the Frame switch is off
  wifiValue: null, // the Wi-Fi level a Network text replaced, put back when the text is cleared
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

/**
 * Strict JSON scanner. Reports where the text stops being JSON (`error`) and,
 * when the root is an object, where each of its members sits in the text:
 * `members[n] = { keyStart, keyEnd, valueStart, valueEnd }`, with `open` and
 * `close` the positions of the root braces.
 */
function scanJson(text) {
  let i = 0;
  let depth = 0;
  const root = { error: null, members: [], open: -1, close: -1 };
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
    const top = depth === 0;
    const close = () => {
      if (top) root.close = i;
      depth--;
      i++;
    };
    if (top) root.open = i;
    depth++;
    i++;
    ws();
    if (text[i] === "}") return close();
    for (;;) {
      ws();
      if (text[i] === "}") fail("Trailing comma before }");
      if (text[i] !== '"') fail(`Expected a "key" in double quotes, found ${found()}`);
      const keyStart = i;
      string();
      const keyEnd = i;
      ws();
      if (text[i] !== ":") fail(`Expected : after the key, found ${found()}`);
      i++;
      ws();
      const valueStart = i;
      value();
      if (top) root.members.push({ keyStart, keyEnd, valueStart, valueEnd: i });
      ws();
      if (text[i] === ",") {
        i++;
        continue;
      }
      if (text[i] === "}") return close();
      fail(`Expected , or } but found ${found()}`);
    }
  }
  function array() {
    depth++;
    i++;
    ws();
    if (text[i] === "]") return void (depth--, i++);
    for (;;) {
      ws();
      if (text[i] === "]") fail("Trailing comma before ]");
      value();
      ws();
      if (text[i] === ",") {
        i++;
        continue;
      }
      if (text[i] === "]") return void (depth--, i++);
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
  } catch (e) {
    if (typeof e.at !== "number") throw e;
    root.error = e;
  }
  return root;
}

/** Where the text stops being JSON: `{ message, at }`, or null when it is fine. */
const locateJsonError = (text) => scanJson(text).error;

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

/**
 * The smallest edit of `text` (a JSON object) that sets its top-level member
 * `key` to `value`, or removes the member when `value` is undefined. Only the
 * member's own characters are touched, so hand formatting elsewhere survives.
 * Returns `{ start, end, replacement }`, or null when there is nothing to do.
 */
function topLevelEdit(text, key, value) {
  const scan = scanJson(text);
  if (scan.error || scan.open < 0) return null;
  const members = scan.members;
  let at = -1; // The last one wins, as in JSON.parse.
  members.forEach((m, n) => {
    try {
      if (JSON.parse(text.slice(m.keyStart, m.keyEnd)) === key) at = n;
    } catch {
      // A key JSON.parse rejects cannot be the one we are after.
    }
  });

  if (value === undefined) {
    if (at < 0) return null;
    const m = members[at];
    // Remove the member together with one comma: the one before it, or, for
    // the first member, the one after it.
    if (at > 0) return { start: members[at - 1].valueEnd, end: m.valueEnd, replacement: "" };
    if (members.length > 1) return { start: m.keyStart, end: members[1].keyStart, replacement: "" };
    return { start: scan.open + 1, end: scan.close, replacement: "" };
  }

  const name = JSON.stringify(key) + ": ";
  const body = pretty(value, 1, name.length);
  if (at >= 0) {
    const m = members[at];
    if (text.slice(m.valueStart, m.valueEnd) === body) return null;
    return { start: m.valueStart, end: m.valueEnd, replacement: body };
  }
  if (!members.length) return { start: scan.open + 1, end: scan.close, replacement: `\n  ${name}${body}\n` };
  // Append after the last member, indented like it.
  const last = members[members.length - 1];
  const lineStart = text.lastIndexOf("\n", last.keyStart - 1) + 1;
  const indent = text.slice(lineStart, last.keyStart);
  const glue = /^[ \t]*$/.test(indent) ? ",\n" + indent : ", ";
  return { start: last.valueEnd, end: last.valueEnd, replacement: glue + name + body };
}

/** True where a keyboard and an undo shortcut can be expected (not on phones). */
const finePointer = () => !window.matchMedia || matchMedia("(hover: hover) and (pointer: fine)").matches;

/**
 * Replaces `[start, end)` of the editor text. Where it can, the edit goes
 * through the browser's own editing command, so that it lands on the
 * textarea's undo stack next to what the user typed (assigning `.value`
 * would wipe that stack). Focus and scroll positions are put back.
 */
function replaceInEditor(start, end, replacement) {
  const ta = el.scene;
  const expected = ta.value.slice(0, start) + replacement + ta.value.slice(end);
  if (ta.value === expected) return;
  const active = document.activeElement;
  // Not while a date is being typed (moving focus would reset the field's
  // cursor), and not on touch devices (focusing the editor raises the keyboard).
  if (document.execCommand && active !== el.now && finePointer()) {
    const pane = ta.closest(".left");
    const scroll = [ta.scrollTop, ta.scrollLeft, pane ? pane.scrollTop : 0, window.scrollX, window.scrollY];
    state.splicing = true;
    try {
      ta.focus({ preventScroll: true });
      ta.setSelectionRange(start, end);
      if (replacement) document.execCommand("insertText", false, replacement);
      else document.execCommand("delete");
    } catch {
      // Handled below: the text is compared with what it should be.
    } finally {
      state.splicing = false;
    }
    if (active !== ta) {
      if (active && active !== document.body && active.isConnected && typeof active.focus === "function") {
        active.focus({ preventScroll: true });
      } else {
        ta.blur();
      }
    }
    ta.scrollTop = scroll[0];
    ta.scrollLeft = scroll[1];
    if (pane) pane.scrollTop = scroll[2];
    if (window.scrollX !== scroll[3] || window.scrollY !== scroll[4]) window.scrollTo(scroll[3], scroll[4]);
    if (ta.value === expected) return;
  }
  // No editing command here (or it did something else): still a minimal
  // change of the text, but the browser forgets the editor's undo history.
  const top = ta.scrollTop;
  ta.value = expected;
  ta.scrollTop = top;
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

// The scene's top-level keys (docs/SCENE.md). The engine ignores any other
// key without a word, so a slip such as "devcie" silently does nothing.
const SCENE_KEYS = [
  "device", "appearance", "style", "now", "statusBar", "wallpaper", "items", "dock",
  "pageIndicator", "pages", "currentPage", "icons", "labels", "labelColor", "frame",
  "roundedCorners", "dynamicIsland",
];

function editDistance(a, b) {
  let row = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++) {
      next[j] = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    }
    row = next;
  }
  return row[b.length];
}

/** Warnings for top-level keys that look like a misspelt scene key. */
function misspeltKeys(sceneText) {
  let scene;
  try {
    scene = JSON.parse(sceneText);
  } catch {
    return [];
  }
  if (!scene || typeof scene !== "object" || Array.isArray(scene)) return [];
  const flat = (k) => k.toLowerCase().replace(/[-_\s]/g, "");
  const out = [];
  for (const key of Object.keys(scene)) {
    if (SCENE_KEYS.includes(key)) continue;
    const near = SCENE_KEYS.find((k) => flat(k) === flat(key)) ||
      SCENE_KEYS.find((k) => editDistance(flat(k), flat(key)) <= (k.length > 4 ? 2 : 1));
    if (near && !(near in scene)) out.push(`"${key}" is not a scene key and is ignored: did you mean "${near}"?`);
  }
  return out;
}

const pt = (n) => String(Math.round(n * 100) / 100);
const sep = '<span class="sep">/</span>';

function paint(msg, request) {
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

  const warnings = [...misspeltKeys(request.scene), ...(msg.warnings || [])];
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
  paint(msg, request);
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
  const url = paint(msg, request);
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

const SIZES = ["small", "medium", "large"];
const ICON_LOOKS = ["light", "dark", "auto", "tinted"];
const quoted = (list) => list.map((x) => `"${x}"`).join(", ").replace(/, ([^,]*)$/, " or $1");

/** What is wrong with one entry of `items` or `dock`, or "" when it looks right. */
function itemFault(item) {
  if (typeof item === "string") return "";
  if (item === null || typeof item !== "object" || Array.isArray(item)) {
    return `expected "app-id" or an object, found ${Array.isArray(item) ? "an array" : JSON.stringify(item)}`;
  }
  const isString = (v) => v === undefined || v === null || typeof v === "string";
  if (!isString(item.app)) return `"app" must be a string`;
  if (item.widget !== undefined && item.widget !== null) {
    const w = item.widget;
    if (typeof w !== "object" || Array.isArray(w)) return `"widget" must be an object: { "kind": "..." }`;
    if (typeof w.kind !== "string") return `"widget" needs a "kind" string`;
  }
  if (item.size !== undefined && item.size !== null && !SIZES.includes(item.size)) {
    return `"size" is ${JSON.stringify(item.size)}, expected ${quoted(SIZES)}`;
  }
  if (!isString(item.label)) return `"label" must be a string`;
  if (!isString(item.icon)) return `"icon" must be a string`;
  if (item.badge !== undefined && item.badge !== null) {
    const b = item.badge;
    if (typeof b !== "string" && !(Number.isInteger(b) && b >= 0)) return `"badge" must be a whole number or a string`;
  }
  if (item.at !== undefined && item.at !== null) {
    const ok = Array.isArray(item.at) && item.at.length === 2 && item.at.every((n) => Number.isInteger(n) && n >= 0);
    if (!ok) return `"at" must be [column, row]`;
  }
  if (item.iconAppearance !== undefined && item.iconAppearance !== null && !ICON_LOOKS.includes(item.iconAppearance)) {
    return `"iconAppearance" is ${JSON.stringify(item.iconAppearance)}, expected ${quoted(ICON_LOOKS)}`;
  }
  return "";
}

/**
 * The engine reports a value that fits none of its accepted shapes as "data
 * did not match any variant of untagged enum ItemRepr". Say what is expected
 * instead and, for items, find the entry at fault.
 */
function explainSchemaError(error, scene) {
  const m = /untagged enum (\w+?)(?:Repr)?\b/.exec(error);
  if (!m) return null;
  switch (m[1]) {
    case "Item": {
      const shapes = 'Use "app-id", { "app": "..." } or { "widget": { "kind": "..." }, "size": "small" | "medium" | "large" }.';
      for (const list of ["items", "dock"]) {
        const entries = Array.isArray(scene?.[list]) ? scene[list] : [];
        for (let n = 0; n < entries.length; n++) {
          const fault = itemFault(entries[n]);
          if (fault) return `${list}[${n}]: ${fault}.\n${shapes}`;
        }
      }
      return `An entry of "items" or "dock" is not a valid app or widget.\n${shapes}`;
    }
    case "Wallpaper":
      return 'wallpaper must be "preset-id", "#hex", or an object with one of preset, image, color or gradient: { "stops": ["#hex", "#hex"] }.';
    case "GradientStop":
      return 'wallpaper.gradient.stops: each stop must be "#hex" or { "color": "#hex", "offset": 0.0 to 1.0 }.';
    case "Icons":
      return 'icons must be "regular", "large", or an object: { "size": "regular" | "large", "appearance": "light" | "dark" | "auto" | "tinted", "tint": "#hex" }.';
    case "Frame":
      return 'frame must be true, false, a colour name ("black", "silver", "natural", "gold", "blue", "orange", "pink", "green") or "#hex".';
    case "Badge":
      return "badge must be a whole number or a string.";
    default:
      return `${m[1]} has a value the scene format does not accept.`;
  }
}

function showRenderError(error, source) {
  const m = /\bat line (\d+) column (\d+)\s*$/.exec(error);
  const problem = { source, message: m ? error.slice(0, m.index).trim() : error };
  if (m) {
    problem.line = Number(m[1]);
    problem.col = Number(m[2]);
  }
  const hint = explainSchemaError(error, state.parsed);
  if (hint) {
    problem.message = hint;
    // serde reports where it gave up (the end of the value), not what is wrong.
    delete problem.line;
    delete problem.col;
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

/**
 * Applies a change made with a quick control to the scene text. Only the
 * top-level members the change touched are rewritten: the rest of the text
 * keeps its formatting, and the edit can be undone in the editor.
 */
function mutate(change) {
  if (!state.parsed) return;
  const before = state.parsed;
  const scene = structuredClone(before);
  change(scene);
  let changed = false;
  for (const key of new Set([...Object.keys(before), ...Object.keys(scene)])) {
    if (JSON.stringify(before[key]) === JSON.stringify(scene[key])) continue;
    changed = true;
    // More than one pass only to remove a key the text holds twice.
    for (let pass = 0; pass < 8; pass++) {
      const edit = topLevelEdit(el.scene.value, key, scene[key]);
      if (!edit) break;
      replaceInEditor(edit.start, edit.end, edit.replacement);
      if (scene[key] !== undefined) break;
    }
  }
  if (!changed) return;
  let same = false;
  try {
    same = JSON.stringify(JSON.parse(el.scene.value)) === JSON.stringify(scene);
  } catch {
    same = false;
  }
  // Safety net: the splices did not produce the scene we meant, so write it out whole.
  if (!same) replaceInEditor(0, el.scene.value.length, pretty(scene) + "\n");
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
  if (typeof w === "object" && !Array.isArray(w)) {
    if (typeof w.image === "string") return [`image:${w.image}`, w.image];
    if (typeof w.preset === "string") return [`preset:${w.preset}`, titleCase(w.preset)];
    if (w.gradient) return ["custom", "Custom gradient"];
    if (typeof w.color === "string") return ["custom", `Colour ${w.color}`];
    return ["", "Default"]; // Only dim and/or blur: the default wallpaper.
  }
  return ["custom", "Custom"];
}

/** The scene's wallpaper as an object: a bare string is shorthand for a preset or a colour. */
function wallpaperObject(w) {
  if (typeof w === "string") return w.startsWith("#") ? { color: w } : { preset: w };
  return w && typeof w === "object" && !Array.isArray(w) ? { ...w } : {};
}

/** Points the wallpaper at a preset or an image, keeping its dim and blur. */
function setWallpaperSource(s, kind, value) {
  const old = wallpaperObject(s.wallpaper);
  const kept = {};
  for (const k of ["dim", "blur"]) if (k in old) kept[k] = old[k];
  if (kind) s.wallpaper = { [kind]: value, ...kept };
  else if (Object.keys(kept).length) s.wallpaper = kept;
  else delete s.wallpaper;
}

const ICON_SIZES = { regular: "regular", small: "regular", large: "large" };
const DEFAULT_TINT = "#4f8cff";

/** The scene's `icons` as an object holding only what it sets: a bare string is shorthand. */
function iconsObject(icons) {
  if (typeof icons === "string") {
    if (icons in ICON_SIZES) return { size: icons };
    if (icons.startsWith("#")) return { appearance: "tinted", tint: icons };
    return { appearance: icons };
  }
  return icons && typeof icons === "object" && !Array.isArray(icons) ? { ...icons } : {};
}

/** #rgb or #rrggbb as the #rrggbb a colour input takes, or "" for anything else. */
function hex6(colour) {
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(typeof colour === "string" ? colour.trim() : "");
  if (!m) return "";
  const h = m[1].length === 3 ? [...m[1]].map((c) => c + c).join("") : m[1];
  return "#" + h.toLowerCase();
}

const statusBarObject = (sb) => (sb && typeof sb === "object" && !Array.isArray(sb) ? { ...sb } : {});
const clampInt = (v, lo, hi, fallback) => (typeof v === "number" && Number.isFinite(v) ? Math.min(hi, Math.max(lo, Math.round(v))) : fallback);
const setRadio = (name, value) => {
  for (const r of document.querySelectorAll(`input[name="${name}"]`)) r.checked = r.value === String(value);
};

/** Slider readouts follow the slider while it moves; the scene is written when it is released. */
function showReadouts() {
  el.wallBlurVal.textContent = `${Number(el.wallBlur.value)} pt`;
  el.wallDimVal.textContent = `${Math.round(Number(el.wallDim.value) * 100)}%`;
  el.batteryVal.textContent = `${Number(el.battery.value)}%`;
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

  const wall = wallpaperObject(scene.wallpaper);
  const pictured = typeof wall.image === "string" || typeof wall.preset === "string";
  if (document.activeElement !== el.wallBlur || !el.wallBlur.matches(":active")) {
    el.wallBlur.value = String(typeof wall.blur === "number" ? Math.min(30, Math.max(0, wall.blur)) : 0);
  }
  if (document.activeElement !== el.wallDim || !el.wallDim.matches(":active")) {
    // The engine dims an image or preset by 0.12 in dark appearance unless told otherwise.
    const dim = typeof wall.dim === "number" ? wall.dim : appearance === "dark" && pictured ? 0.12 : 0;
    el.wallDim.value = String(Math.min(0.6, Math.max(0, dim)));
  }

  const icons = iconsObject(scene.icons);
  const large = ICON_SIZES[icons.size] === "large";
  setRadio("icon-size", large ? "large" : "regular");
  const theme = ICON_LOOKS.includes(icons.appearance) ? icons.appearance : "light";
  setRadio("icon-theme", theme);
  el.iconTint.hidden = theme !== "tinted";
  if (document.activeElement !== el.iconTint) el.iconTint.value = hex6(icons.tint) || DEFAULT_TINT;

  // Large icons never draw labels, whatever `labels` says.
  el.labels.checked = scene.labels !== false && !large;
  el.labels.disabled = large;
  el.labelsText.textContent = large ? "Off with Large" : "App names";
  el.labels.title = large ? "Large icons mode never draws labels" : "";

  const sb = statusBarObject(scene.statusBar);
  if (document.activeElement !== el.battery || !el.battery.matches(":active")) {
    el.battery.value = String(typeof sb.battery === "number" ? Math.round(Math.min(1, Math.max(0, sb.battery)) * 100) : 100);
  }
  el.charging.checked = sb.charging === true;
  el.showPercentage.checked = sb.showPercentage === true;
  setRadio("signal", clampInt(sb.signal, 0, 4, 4));
  setRadio("wifi", clampInt(sb.wifi, 0, 3, 3));
  if (document.activeElement !== el.network) el.network.value = typeof sb.network === "string" ? sb.network : "";
  el.hour24.checked = sb.hour24 === true;
  showReadouts();

  el.frame.checked = scene.frame !== undefined && scene.frame !== false && scene.frame !== null;
  // Remember a frame colour so that switching the frame off and on keeps it.
  if (typeof scene.frame === "string" && scene.frame) state.frameValue = scene.frame;
  else if (scene.frame === true) state.frameValue = null;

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

  for (const b of el.assetList.querySelectorAll(".asset-use")) {
    const name = b.dataset.asset;
    const current = wall.image === name;
    b.disabled = false;
    b.setAttribute("aria-pressed", String(current));
    b.title = current ? `${name} is the wallpaper` : `Use ${name} as the wallpaper`;
  }
}

el.device.addEventListener("change", () => mutate((s) => (s.device = el.device.value)));

el.wallpaper.addEventListener("change", () => {
  const v = el.wallpaper.value;
  if (v === "custom") return;
  const at = v.indexOf(":");
  mutate((s) => (v === "" ? setWallpaperSource(s, "") : setWallpaperSource(s, v.slice(0, at), v.slice(at + 1))));
});

for (const range of [el.wallBlur, el.wallDim, el.battery]) range.addEventListener("input", showReadouts);

el.wallBlur.addEventListener("change", () =>
  mutate((s) => {
    const w = wallpaperObject(s.wallpaper);
    const blur = Number(el.wallBlur.value);
    if (blur > 0) w.blur = blur;
    else delete w.blur;
    if (Object.keys(w).length) s.wallpaper = w;
    else delete s.wallpaper;
  }),
);

el.wallDim.addEventListener("change", () =>
  mutate((s) => {
    // Always written, 0 included: without it the engine picks its own dim in dark appearance.
    s.wallpaper = { ...wallpaperObject(s.wallpaper), dim: Math.round(Number(el.wallDim.value) * 100) / 100 };
  }),
);

for (const r of document.querySelectorAll('input[name="icon-size"]')) {
  r.addEventListener("change", () => r.checked && mutate((s) => (s.icons = { ...iconsObject(s.icons), size: r.value })));
}

for (const r of document.querySelectorAll('input[name="icon-theme"]')) {
  r.addEventListener("change", () => {
    if (!r.checked) return;
    mutate((s) => {
      const icons = { ...iconsObject(s.icons), appearance: r.value };
      if (r.value === "tinted" && !hex6(icons.tint)) icons.tint = el.iconTint.value || DEFAULT_TINT;
      s.icons = icons;
    });
  });
}

el.iconTint.addEventListener("change", () =>
  mutate((s) => (s.icons = { ...iconsObject(s.icons), appearance: "tinted", tint: el.iconTint.value })),
);

el.labels.addEventListener("change", () => mutate((s) => (s.labels = el.labels.checked)));

const setStatusBar = (change) =>
  mutate((s) => {
    const sb = statusBarObject(s.statusBar);
    change(sb);
    s.statusBar = sb;
  });

el.battery.addEventListener("change", () => setStatusBar((sb) => (sb.battery = Number(el.battery.value) / 100)));
el.charging.addEventListener("change", () => setStatusBar((sb) => (sb.charging = el.charging.checked)));
el.showPercentage.addEventListener("change", () => setStatusBar((sb) => (sb.showPercentage = el.showPercentage.checked)));
el.hour24.addEventListener("change", () => setStatusBar((sb) => (sb.hour24 = el.hour24.checked)));

for (const name of ["signal", "wifi"]) {
  for (const r of document.querySelectorAll(`input[name="${name}"]`)) {
    r.addEventListener("change", () => r.checked && setStatusBar((sb) => (sb[name] = Number(r.value))));
  }
}

el.network.addEventListener("change", () => {
  const text = el.network.value.trim();
  setStatusBar((sb) => {
    if (text) {
      // The engine draws the text in place of the Wi-Fi glyph, so only when wifi is 0.
      const wifi = clampInt(sb.wifi, 0, 3, 3);
      if (wifi > 0) state.wifiValue = wifi;
      sb.network = text;
      sb.wifi = 0;
    } else {
      delete sb.network;
      if (sb.wifi === 0 && state.wifiValue) sb.wifi = state.wifiValue;
      state.wifiValue = null;
    }
  });
});
el.network.addEventListener("keydown", (ev) => {
  if (ev.key === "Enter") el.network.blur();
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

el.frame.addEventListener("change", () =>
  mutate((s) => (s.frame = el.frame.checked ? (state.frameValue ?? true) : false)),
);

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
  state.frameValue = null;
  state.wifiValue = null;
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

    let use = document.createElement("span");
    if (a.kind === "image") {
      const current = state.parsed && wallpaperObject(state.parsed.wallpaper).image === name;
      use = document.createElement("button");
      use.type = "button";
      use.className = "asset-use";
      use.dataset.asset = name;
      use.textContent = "Wallpaper";
      use.title = current ? `${name} is the wallpaper` : `Use ${name} as the wallpaper`;
      use.setAttribute("aria-pressed", String(!!current));
      use.disabled = !state.parsed;
      use.addEventListener("click", () => {
        if (wallpaperObject(state.parsed?.wallpaper).image !== name) mutate((s) => setWallpaperSource(s, "image", name));
      });
    }

    li.append(thumb, label, meta, use, x);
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
    li.append(thumb, label, meta, document.createElement("span"), document.createElement("span"));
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
    state.frameValue = null;
    state.wifiValue = null;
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

el.scene.addEventListener("input", () => {
  if (!state.splicing) sceneChanged();
});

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
  replaceInEditor(0, el.scene.value.length, pretty(state.parsed) + "\n");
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

/**
 * `?example=<name>` (the landing page's gallery links here) opens that
 * example instead of the scene saved from the last visit. The query is then
 * removed, so a reload keeps whatever was edited since.
 */
function linkedExample() {
  let name = null;
  try {
    const url = new URL(location.href);
    name = url.searchParams.get("example");
    if (name !== null) {
      url.searchParams.delete("example");
      history.replaceState(null, "", url);
    }
  } catch {
    // No URL API or no history: ignore the link.
  }
  return name ? EXAMPLES.find((e) => e.name === name) || null : null;
}

function boot() {
  const linked = linkedExample();
  const saved = linked ? null : restore();
  const example = linked || EXAMPLES.find((e) => e.name === saved?.example) || DEFAULT_EXAMPLE;
  state.example = example.name;
  el.example.value = example.name;
  setStatus("busy", "Loading");
  startWorker();
  useExampleAssets(example);
  el.scene.value = saved ? saved.scene : example.scene;
  sceneChanged({ immediate: true });
}

boot();
