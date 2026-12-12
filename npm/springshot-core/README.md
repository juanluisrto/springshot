# springshot-core

Draws an iOS Home Screen from a JSON scene and returns a PNG (or SVG) that
passes for a real screenshot. This is the [springshot](https://www.juanluis.me/springshot)
engine compiled to WebAssembly: the same pictures as the `springshot` command,
in Node 18+ and in browsers, with no native code, no browser to drive and no
network access.

    npm install springshot-core

For the command line, install [`springshot`](https://www.npmjs.com/package/springshot) instead.

## Node

```js
import { writeFileSync, readFileSync } from "node:fs";
import springshot from "springshot-core";

const s = await springshot();

const png = s.renderPng({
  wallpaper: "aurora",
  items: [
    { widget: { kind: "weather" }, size: "small", label: "Weather" },
    "photos", "camera",
    { app: "messages", badge: 3 },
    { app: "my-app", label: "My App", icon: "my-icon.png" },
  ],
  dock: ["phone", "safari", "mail", "music"],
}, {
  assets: { "my-icon.png": readFileSync("my-icon.png") },
});

writeFileSync("home.png", png);   // 1206 x 2622, the default iPhone at 3x
```

CommonJS works the same way:

```js
const springshot = require("springshot-core");

springshot().then((s) => {
  require("node:fs").writeFileSync("home.png", s.renderPng({ dock: ["phone", "safari"] }));
});
```

`require` gets plain CommonJS, so it also works where `import()` does not,
such as Jest with its default configuration. `import` and `require` give the
same instance.

## Browser

With Vite, webpack 5 or Parcel the same import works with no configuration:
the `.wasm` file is referenced with
`new URL("./springshot_core_bg.wasm", import.meta.url)`, which they treat as
an asset. Rollup and esbuild do not copy the file: see
[below](#where-the-wasm-comes-from).

```js
import springshot from "springshot-core";

springshot().then((s) => {
  const png = s.renderPng({ wallpaper: "aurora", dock: ["phone", "safari", "mail", "music"] });
  document.querySelector("img").src = URL.createObjectURL(new Blob([png], { type: "image/png" }));
});
```

Without a bundler, load it as a module from any static host or CDN:

```html
<img id="home" width="402" alt="">
<script type="module">
  import springshot from "https://cdn.jsdelivr.net/npm/springshot-core@0.1.0/browser.js";

  const s = await springshot();
  const png = s.renderPng({ wallpaper: "aurora", dock: ["phone", "safari", "mail", "music"] });
  document.getElementById("home").src = URL.createObjectURL(new Blob([png], { type: "image/png" }));
</script>
```

A full-size render takes one to two seconds in a browser and blocks the
thread it runs on: for an interactive page, call it from a Web Worker (the
import works there too) and use `{ scale: 1 }` for previews.

## API

`springshot(options?)` loads the engine and resolves to an object with
synchronous methods. It loads once; later calls return the same instance.

| Method | Returns |
|---|---|
| `renderPng(scene, { assets?, scale? })` | `Uint8Array`: the PNG file, ready for `fs.writeFile`, a `Blob` or a `Response`. `scale` is pixels per point; the default is the device's (3). |
| `render(scene, { assets?, scale? })` | `{ png, width, height, scale, pixelWidth, pixelHeight, warnings }` |
| `renderSvg(scene, { assets?, flattenText? })` | the SVG document as a string; `flattenText: true` turns text into paths |
| `check(scene, { assets? })` | `{ width, height, scale, warnings }` without rasterizing |
| `info()` | `{ version, devices, wallpapers, apps, widgetKinds, examples }` |
| `registerFont(bytes)`, `clearFonts()` | add font files (TTF/OTF/TTC) next to the embedded Inter |
| `setAsset(name, bytes)`, `removeAsset(name)`, `clearAssets()` | keep files inside the module so calls need not pass them |
| `version` | the engine's version |

* **`scene`** is an object, a JSON string, or the bytes of a JSON file. Every
  field is optional. Reference: [SCENE.md](https://github.com/juanluisrto/springshot/blob/main/docs/SCENE.md),
  [JSON Schema](https://www.juanluis.me/springshot/schema/scene.schema.json),
  and [llms.txt](https://www.juanluis.me/springshot/llms.txt) for agents.
* **`assets`** maps the file names used in the scene (wallpaper `image`,
  widget `src`, app `icon`) to their bytes: a plain object or a `Map` of
  `Uint8Array`, `Buffer` or `ArrayBuffer` (a string is taken as SVG source).
  The engine never reads the disk or the network itself.
* An invalid scene throws an `Error` that says what is wrong and, for JSON
  errors, at which line and column. An unknown app or a missing file is not an
  error: a placeholder is drawn and reported in `warnings`.
* Rendering is deterministic: the clock is the scene's `now`, never the real
  time.

### Where the `.wasm` comes from

`springshot_core_bg.wasm` (about 5.5 MB, 2.5 MB gzipped: most of it is fonts
and icons) is a separate file next to the JavaScript. Node reads it from
disk; browsers fetch it from next to the script.

Rollup and esbuild bundle the JavaScript and leave the file behind, and so
do most bundles made for Node (unless `springshot-core` is kept external).
Then either copy `node_modules/springshot-core/springshot_core_bg.wasm` next
to the bundled JavaScript, which is where it is looked for, or say where it
is. The same goes for a single-file bundle, an edge runtime or a different
host:

```js
import springshot from "springshot-core";
import wasmUrl from "springshot-core/springshot_core_bg.wasm?url";   // Vite; or any URL you serve it from

const s = await springshot({ wasm: wasmUrl });   // URL, Response, bytes or WebAssembly.Module (in Node also a file path)
```

When the file cannot be loaded, the error names it and this option.

`springshot-core/raw` is the unwrapped wasm-bindgen module (`init`,
`initSync`, `render_png`, ...), for those who want it. Call its `init`
yourself: in Node it is not the module that `springshot()` loads.

TypeScript types are included.

## Licence

Apache-2.0. The embedded Inter fonts are under the SIL Open Font License.
The app icons are hand-drawn approximations of their owners' trademarks, for
mock-ups; see NOTICE. THIRD-PARTY-LICENSES.txt lists the Rust crates compiled
into the `.wasm` and their licences.
