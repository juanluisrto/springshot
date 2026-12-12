# springshot playground

A static page that renders iOS Home Screens in the browser with the
springshot engine compiled to WebAssembly. No framework and no bundler: plain
ES modules, one HTML file, one stylesheet.

    web/
      index.html  style.css
      app.js        the page: controls, editor, validation, exports
      worker.js     owns the WebAssembly module, renders off the main thread
      examples.js   generated: examples/*.json and the files they use
      pkg/          generated: wasm-bindgen output (springshot_wasm.js, springshot_wasm_bg.wasm)
      test/smoke.mjs

`pkg/` and `examples.js` are generated but **committed**, so the directory
deploys as-is with no build step on the host.

## Build

    rustup target add wasm32-unknown-unknown
    cargo install wasm-bindgen-cli --version 0.2.130 --locked
    tools/build-wasm.sh

The script builds `crates/springshot-wasm` for `wasm32-unknown-unknown` in
release mode with WebAssembly SIMD (`SPRINGSHOT_WASM_SIMD=0` turns it off for
engines older than Chrome 91 / Firefox 89 / Safari 16.4), runs `wasm-bindgen --target web --out-dir web/pkg`, runs
`wasm-opt -O3` when binaryen is on `PATH`, and regenerates `web/examples.js`
(needs `python3`). The `wasm-bindgen` CLI version must match the crate's
`wasm-bindgen` dependency exactly; the script checks it.

Re-run it after changing the engine, the widgets, an icon, a wallpaper or
anything under `examples/`, and commit the result.

The `.wasm` is about 12 MB (4.4 MB gzipped, less with brotli): most of it
is the embedded Inter fonts and the icon set.

## Serve locally

Module workers and `fetch` need http, not `file://`:

    python3 -m http.server 8000 --directory web
    # open http://localhost:8000

## Test

    node web/test/smoke.mjs

Drives the page in headless Chromium through Playwright (the `playwright`
package and its Chromium must already be installed): renders every example,
checks the output pixel size, exercises each control (it must change only its
own scene member and the pixels), the validation, the
exports and the asset picker, fails on any console error, and writes
screenshots to `out/wasm/`.

## Deploy

Upload the contents of `web/` to any static host (GitHub Pages, Vercel,
Netlify, Cloudflare Pages, S3, nginx). Nothing runs on the server.

* All URLs are relative, so it works from a sub-path
  (`https://user.github.io/springshot/`).
* Serve `.wasm` as `application/wasm` (every common host does) so the browser
  can compile it while it downloads. The page falls back to a slower path if
  the type is wrong.
* Turn on gzip or brotli for `.wasm` and `.js`.
* No special headers are needed: no `SharedArrayBuffer`, so no COOP/COEP.
* `web/test/` does not need to be published.

Vercel: set the project's root directory to `web`, framework preset "Other",
no build command. GitHub Pages: publish the `web` folder (for example with
`actions/upload-pages-artifact` and `path: web`).

## Quick controls

Each control owns one top-level member of the scene (docs/SCENE.md) and shows
what the JSON says when the JSON is edited by hand.

| Control | Scene member |
|---|---|
| Device, Appearance, Style, Time and date, Frame, Dock | `device`, `appearance`, `style`, `now`, `frame`, `dock` |
| Wallpaper, Wallpaper blur (0 to 30 pt), Wallpaper dim (0 to 60 %) | `wallpaper` `{preset \| image, blur, dim}`. A bare-string wallpaper becomes an object first; blur 0 removes `blur`; dim is always written (the engine otherwise dims by 0.12 in dark appearance). The "Wallpaper" button on an image asset sets `wallpaper.image`. |
| Icon size (Regular, Large), Icon theme (Light, Dark, Auto, Tinted) and the tint colour, shown for Tinted | `icons` `{size, appearance, tint}`; the shorthand string becomes an object |
| Labels | `labels`; disabled with Large icons, which never draw labels |
| Status bar: Battery, Charging, Percentage, Signal bars, Wi-Fi arcs, Network, 24-hour | `statusBar` `{battery (0..1), charging, showPercentage, signal, wifi, network, hour24}`. A Network text sets `wifi` to 0 (the engine draws it in place of the Wi-Fi glyph); clearing it puts the previous Wi-Fi level back. |

Sliders, the tint colour and the Network text write the scene when released
or committed, not on every step.

## How it works

The scene JSON in the editor is the single source of truth. A quick control
rewrites only the top-level member it owns (the rest of the text keeps its
formatting) and does so through the browser's editing command, so Ctrl+Z in
the editor undoes it like typing; on touch devices and while a date is being
typed the same splice is applied without the undo entry. Typing in the editor
updates the controls. JSON errors are found on the main thread and reported
with line and column; errors from the engine (unknown device, item that does
not fit) come back from the worker. Two gaps of the engine are covered in
`app.js` until it handles them itself: its "untagged enum" errors are replaced
with a description of the expected shape (naming the item at fault), and a
top-level key that looks like a misspelt scene key gets a warning.

Each edit is rendered twice in the worker: a preview at 1 pixel per point
(a quarter of a second), then the real screenshot at the device scale (3x,
one to two seconds: resvg runs single-threaded in WebAssembly). A full-size render still running when the scene changes is cancelled by
replacing the worker; the compiled module is shared, so that is cheap.

Files dropped on the page (or picked) become assets, kept in memory only. A
scene refers to them by file name: `"wallpaper": { "image": "photo.jpg" }`,
`{ "widget": { "kind": "image", "src": "widget.png" } }`,
`{ "app": "custom", "label": "Mine", "icon": "icon.png" }`. An asset named
`appicon://<app-id>` replaces the drawn icon of a catalog app. Dropping an
`.otf`/`.ttf` registers it as a font (for example SF Pro, if you are licensed
to use it); dropping a `.json` loads it as the scene.

## Using the module yourself

```js
import init, { render_png, render_svg, render, info, register_font } from "./pkg/springshot_wasm.js";

await init();
const assets = { "wallpaper.jpg": new Uint8Array(await (await fetch("wallpaper.jpg")).arrayBuffer()) };

const png = render_png(sceneJson, assets);        // Uint8Array, device scale
const svg = render_svg(sceneJson, assets, true);  // string; true = text as paths
const r = render(sceneJson, assets, 1);           // { png, width, height, scale, pixelWidth, pixelHeight, warnings }
const meta = JSON.parse(info());                  // { version, devices, wallpapers, apps, widgetKinds, examples }
```

| Function | Returns |
|---|---|
| `render_png(scene_json, assets)` | `Uint8Array` (PNG at the device scale) |
| `render_svg(scene_json, assets, flatten_text)` | SVG `string` |
| `render(scene_json, assets, scale?)` | `{ png, width, height, scale, pixelWidth, pixelHeight, warnings }`; `scale` overrides the device scale |
| `check(scene_json, assets)` | `{ width, height, scale, warnings }` without rasterizing |
| `info()` | JSON `string` |
| `register_font(bytes)` / `clear_fonts()` | add font files next to the embedded Inter |
| `set_asset(name, bytes)` / `remove_asset(name)` / `clear_assets()` | park assets in the module so calls can pass `null` |

`assets` is `null`, a plain object or a `Map` of name to `Uint8Array`
(`ArrayBuffer`, or a string for SVG sources, also work). Invalid scenes throw
an `Error` whose message says what is wrong and, for JSON errors, where.
`init()` also accepts `{ module_or_path }` with a URL, a `Response`, bytes or
a compiled `WebAssembly.Module`. In Node, pass the bytes:
`await init({ module_or_path: fs.readFileSync("web/pkg/springshot_wasm_bg.wasm") })`.
