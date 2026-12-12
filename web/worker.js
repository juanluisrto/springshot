// Rendering worker: owns the WebAssembly module so the page never blocks.
//
// in:  { type: "init", module }          first message: a compiled WebAssembly.Module, or null to fetch it
//      { type: "render", id, scene, scale }   scale null = the device scale
//      { type: "svg", id, scene, flatten }
//      { type: "asset", name, bytes }      { type: "removeAsset", name }
//      { type: "font", bytes }
// out: { type: "ready", info } | { type: "fatal", error }
//      { type: "rendered", id, ok, ms, png?, pixelWidth?, pixelHeight?, width?, height?, scale?, warnings?, error? }
//      { type: "svg", id, ok, svg?, error? }
//      { type: "crashed", error }          the module trapped; the page starts a fresh worker

import init, * as springshot from "./pkg/springshot_wasm.js";

let start;
const started = new Promise((resolve) => (start = resolve));
const ready = started
  .then((module) => init(module ? { module_or_path: module } : undefined))
  .then(
    () => {
      postMessage({ type: "ready", info: JSON.parse(springshot.info()) });
      return true;
    },
    (e) => {
      postMessage({ type: "fatal", error: message(e) });
      return false;
    },
  );

function message(e) {
  return e && e.message ? String(e.message) : String(e);
}

// A Rust panic surfaces as a WebAssembly trap. After one the module's state
// cannot be trusted, so the page replaces the worker.
function trapped(e) {
  return typeof WebAssembly !== "undefined" && e instanceof WebAssembly.RuntimeError;
}

function handle(msg) {
  switch (msg.type) {
    case "asset":
      springshot.set_asset(msg.name, msg.bytes);
      return;
    case "removeAsset":
      springshot.remove_asset(msg.name);
      return;
    case "font":
      springshot.register_font(msg.bytes);
      return;
    case "render": {
      const t0 = performance.now();
      try {
        const r = springshot.render(msg.scene, null, msg.scale ?? undefined);
        const ms = performance.now() - t0;
        postMessage({ type: "rendered", id: msg.id, ok: true, ms, ...r }, [r.png.buffer]);
      } catch (e) {
        if (trapped(e)) throw e;
        postMessage({ type: "rendered", id: msg.id, ok: false, ms: performance.now() - t0, error: message(e) });
      }
      return;
    }
    case "svg": {
      try {
        const svg = springshot.render_svg(msg.scene, null, !!msg.flatten);
        postMessage({ type: "svg", id: msg.id, ok: true, svg });
      } catch (e) {
        if (trapped(e)) throw e;
        postMessage({ type: "svg", id: msg.id, ok: false, error: message(e) });
      }
      return;
    }
  }
}

// Every handler awaits the same promise, so messages are handled in order.
onmessage = async (ev) => {
  if (ev.data.type === "init") return start(ev.data.module);
  if (!(await ready)) return;
  try {
    handle(ev.data);
  } catch (e) {
    postMessage({ type: "crashed", error: message(e) });
  }
};
