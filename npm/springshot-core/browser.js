// springshot-core for browsers, workers, bundlers, Deno and anything else
// with fetch(): the .wasm file is fetched from next to this module.
//
// `new URL("./springshot_core_bg.wasm", import.meta.url)` is the form that
// Vite, webpack 5 and Parcel recognise as an asset, so they need no
// configuration. Rollup and esbuild leave it alone: there the file has to be
// copied next to the bundle, or its location passed as `{ wasm }`. The same
// goes for a single-file bundle and for a file served from somewhere else.

import { entry, loadError } from './api.js';

let url;

function locate(wasm) {
  if (wasm !== undefined) return wasm;
  url = undefined;
  url = new URL('./springshot_core_bg.wasm', import.meta.url);
  return url;
}

export const springshot = entry(locate, (error) => loadError(error, url));

export default springshot;
