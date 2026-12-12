// The typed, friendly API of springshot-core on top of the raw wasm-bindgen
// exports (springshot_core.js). Shared by the browser entry and, as the
// generated api.cjs, by the Node entry; they differ only in how they find
// the .wasm file.
//
// tools/ship/build-core.mjs turns this file into api.cjs line by line: keep
// the import below on one line, and every export an `export function`.

import init, * as raw from './springshot_core.js';

const decoder = new TextDecoder('utf-8', { fatal: true });

/** A scene object, JSON text, or JSON text as bytes -> JSON text. */
function sceneText(scene) {
  if (typeof scene === 'string') return scene;
  if (scene instanceof ArrayBuffer) return decoder.decode(new Uint8Array(scene));
  if (ArrayBuffer.isView(scene)) return decoder.decode(scene);
  if (scene !== null && typeof scene === 'object') return JSON.stringify(scene);
  throw new TypeError(`springshot: the scene must be an object or a JSON string, got ${scene === null ? 'null' : typeof scene}`);
}

/** Uint8Array, ArrayBuffer, any other view (or, in assets, a string) -> what the module takes. */
function bytes(value, what) {
  if (value instanceof Uint8Array) return value;
  if (ArrayBuffer.isView(value)) return new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
  if (value instanceof ArrayBuffer) return new Uint8Array(value);
  throw new TypeError(`springshot: ${what} must be a Uint8Array or an ArrayBuffer`);
}

/** `assets` as a plain object of name -> Uint8Array | string, or null. */
function assetTable(assets) {
  if (assets === undefined || assets === null) return null;
  if (typeof assets !== 'object') throw new TypeError('springshot: assets must be an object or a Map of file name -> bytes');
  const entries = assets instanceof Map ? assets.entries() : Object.entries(assets);
  const table = {};
  for (const [name, value] of entries) {
    table[name] = typeof value === 'string' ? value : bytes(value, `asset "${name}"`);
  }
  return table;
}

function scaleOf(options) {
  const scale = options.scale;
  if (scale === undefined || scale === null) return undefined;
  if (typeof scale !== 'number') throw new TypeError('springshot: scale must be a number');
  return scale;
}

function createApi() {
  const info = () => JSON.parse(raw.info());
  const api = {
    version: info().version,

    renderPng(scene, options = {}) {
      const text = sceneText(scene);
      const assets = assetTable(options.assets);
      const scale = scaleOf(options);
      return scale === undefined ? raw.render_png(text, assets) : raw.render(text, assets, scale).png;
    },

    render(scene, options = {}) {
      return raw.render(sceneText(scene), assetTable(options.assets), scaleOf(options));
    },

    renderSvg(scene, options = {}) {
      return raw.render_svg(sceneText(scene), assetTable(options.assets), Boolean(options.flattenText));
    },

    check(scene, options = {}) {
      return raw.check(sceneText(scene), assetTable(options.assets));
    },

    info,

    registerFont(font) {
      raw.register_font(bytes(font, 'the font'));
    },

    clearFonts() {
      raw.clear_fonts();
    },

    setAsset(name, value) {
      const data = typeof value === 'string' ? new TextEncoder().encode(value) : bytes(value, `asset "${name}"`);
      raw.set_asset(String(name), data);
    },

    removeAsset(name) {
      return raw.remove_asset(String(name));
    },

    clearAssets() {
      raw.clear_assets();
    },
  };
  return Object.freeze(api);
}

/**
 * Makes the `springshot()` function of an entry point. `locate(wasm)` turns
 * the `wasm` option (undefined when not given) into what the module's init
 * accepts: a URL, a Response, bytes or a compiled WebAssembly.Module, or a
 * promise of one. `explain(error)`, when given, replaces the error of a load
 * from the default location (no `wasm` option) by one that says what to do.
 */
export function entry(locate, explain) {
  let pending = null;
  return function springshot(options) {
    if (!pending) {
      const wasm = options === undefined || options === null ? undefined : options.wasm;
      pending = Promise.resolve()
        .then(() => locate(wasm))
        .then((source) => init({ module_or_path: source }))
        .then(createApi, (error) => {
          throw wasm === undefined && explain ? explain(error) : error;
        })
        .catch((error) => {
          pending = null; // let the next call try again
          throw error;
        });
    }
    return pending;
  };
}

/**
 * The error for a .wasm file that is not where the package put it, which is
 * what happens when a bundler moves the JavaScript and leaves the file behind.
 */
export function loadError(error, where) {
  const reason = error && error.message ? error.message : String(error);
  const from = where && !reason.includes(String(where)) ? ` from ${where}` : '';
  return new Error(
    `springshot-core: could not load springshot_core_bg.wasm${from}: ${reason}\n` +
      'The file ships next to the JavaScript of the package. If a bundler or a build step moved the code without it, ' +
      'copy the file there, or pass its URL, its path or its bytes: springshot({ wasm }).',
    { cause: error },
  );
}
