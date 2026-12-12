# The springshot site

`web/` is the deployed site (<https://www.juanluis.me/springshot>): static
files, no framework, no bundler and no build step on the host. The links
people follow are relative, so it works from a sub-path, from a domain root
and from `python3 -m http.server --directory web`; the links meant for
agents are absolute ([Deploy](#deploy) says why). It makes no request to any
other site: no CDN, no web fonts from elsewhere, no analytics.

    web/
      index.html  site.css  site.js   the landing page
      img/                            its pictures (WebP), og.png, favicon.svg,
                                      img/fonts/ (Latin subsets of Inter, OFL 1.1)
      gallery/                        previews of examples/home-*.json
      playground/                     the WebAssembly playground (below)
        index.html  style.css
        app.js        the page: controls, editor, validation, exports
        worker.js     owns the WebAssembly module, renders off the main thread
        examples.js   generated: examples/*.json and the files they use
        pkg/          generated: wasm-bindgen output (springshot_wasm.js, springshot_wasm_bg.wasm)
                      and contents.json (what the built module knows)
        test/smoke.mjs
      llms.txt  llms-full.txt         entry points for LLM agents
      schema/  data/  docs/  examples/   the scene's JSON Schema, the app, device,
                                      widget and wallpaper lists, the docs as Markdown,
                                      the gallery's scenes
      install.sh  install.ps1         the install scripts; every release carries a copy
                                      (docs/INSTALL.md), which is the one people run
      robots.txt  sitemap.xml  .nojekyll

Generated files are **committed**, so the directory deploys as it is.

| What | Made by | From |
|---|---|---|
| `gallery/<name>.webp` (half size), `<name>@0.5x.webp`, `<name>@2x.webp` (full resolution) | `tools/gallery.sh` | `examples/home-*.json` |
| `llms.txt`, `llms-full.txt`, `schema/`, `data/`, `docs/scene.md`, `docs/cli.md`, `examples/`, `robots.txt`, `sitemap.xml`; in `index.html` and `playground/index.html` the first two lines of `<head>` and every absolute URL | `tools/build-site-data.sh` | the CLI, `docs/` and `SITE_URL` (see [AGENTS.md](../AGENTS.md)) |
| `img/*.webp`, `img/og.png`, `img/fonts/*.woff2`, and the blocks of `index.html` between `<!-- gen:NAME -->` and `<!-- /gen:NAME -->` (the counts, the demo scene, the gallery, the device list, the hero's caption) plus the `width`/`height` of its pictures; also the device ids in the repository's `README.md` | `tools/site-images.sh` | the `springshot` CLI: renders, and `springshot list ... --json`; `tools/gallery-captions.json` |
| `playground/pkg/`, `playground/examples.js` | `tools/build-wasm.sh` | `crates/springshot-wasm`, `examples/`, `tools/gallery-captions.json` |

After changing the engine, an icon, a widget, a device or an example, run
them in that order and commit the result:

    tools/gallery.sh && tools/build-site-data.sh && tools/site-images.sh && tools/build-wasm.sh

A new `examples/home-<name>.json` appears in the landing page's gallery and
in the playground's Example menu by itself; give it a title and a sentence
in `tools/gallery-captions.json`, which both read. A new device appears in
the device list, in the counts and in the playground's Device menu by itself.

The last three scripts take `--check`: nothing is written, and the exit code
is 1 when a committed file is behind. `tools/site-images.sh --check` compares
the generated blocks of `index.html` and the README's device ids with the
CLI's lists, `examples/` and `gallery/` (pictures are not redrawn, so a
change that only moves pixels is not noticed). `tools/build-wasm.sh --check`
compares `playground/examples.js` with `examples/`, and the devices, apps,
widget kinds and wallpapers recorded in `playground/pkg/contents.json` with
the CLI's (so a module built before a device was added is caught; a module
built before a drawing change is not). `tools/check-site.sh` reads the index
pages without a browser: the two generated lines at the top of `<head>`, the
canonical URLs, that no link meant for agents is relative, and that every
relative link leads to a file. The Pages workflow runs all of them, with
`tools/check-schema.sh` and `tools/check-recipes.sh`, before it publishes.

## The landing page

One page, `index.html`, with `site.css` and `site.js` (copy buttons and the
gallery's "view larger" dialog; the page reads and works without it). The
text is hand-written; everything that depends on the engine is filled in by
`tools/site-images.sh`, so do not edit inside the `gen:` blocks. The page
does not load the WebAssembly module: that stays in `playground/`. Pictures
are WebP with `width` and `height`, lazy below the fold; a full load is
a little over 1 MB.

The device pictures in "What you can control" are all drawn at one scale and
the page keeps it: each figure's width is its picture's share of the widest
row, and the rows for wide, tablet and phone screens (one, two and three
lines) are worked out by the script, for however many screen sizes the
engine has.

`tools/site-images.sh` needs python3 with Pillow, and fontTools with brotli
to re-subset the fonts (`pip install pillow fonttools brotli`).

## The playground

`playground/` is a static page that renders iOS Home Screens in the browser
with the springshot engine compiled to WebAssembly: plain ES modules, one
HTML file, one stylesheet. `playground/?example=<name>` opens it on that
example (the landing page's gallery links there).

### Build

    rustup target add wasm32-unknown-unknown
    cargo install wasm-bindgen-cli --version 0.2.130 --locked
    tools/build-wasm.sh

The script builds `crates/springshot-wasm` for `wasm32-unknown-unknown` in
release mode with WebAssembly SIMD (`SPRINGSHOT_WASM_SIMD=0` turns it off for
engines older than Chrome 91 / Firefox 89 / Safari 16.4), runs `wasm-bindgen --target web --out-dir web/playground/pkg`, runs
`wasm-opt -O3` when binaryen is on `PATH`, asks the built module what it knows
(`web/playground/pkg/contents.json`, needs `node`) and regenerates
`web/playground/examples.js` (needs `python3`). The new package replaces
`web/playground/pkg` only when every step worked, and `CARGO_TARGET_DIR` is
honoured. The `wasm-bindgen` CLI version must match the crate's
`wasm-bindgen` dependency exactly; the script checks it.

Re-run it after changing the engine, the widgets, an icon, a wallpaper or
anything under `examples/`, and commit the result.

The `.wasm` is about 5.5 MB (about 2.5 MB gzipped, less with brotli):
most of it is the embedded Inter subsets and the icon set. The script prints
the exact size.

### Serve locally

Module workers and `fetch` need http, not `file://`:

    python3 -m http.server 8000 --directory web
    # open http://localhost:8000/playground/   (the landing page is at /)

### Test

    node web/playground/test/smoke.mjs

Serves `web/` and drives `playground/` in headless Chromium through Playwright (the `playwright`
package and its Chromium must already be installed): renders every example,
checks the output pixel size, exercises each control (it must change only its
own scene member and the pixels), the validation, the
exports, the asset picker and the `?example=` link, fails on any console
error, and writes screenshots to `out/wasm/`.

### Quick controls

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

### How it works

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

### Using the module yourself

```js
import init, { render_png, render_svg, render, info, register_font } from "./playground/pkg/springshot_wasm.js";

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
`await init({ module_or_path: fs.readFileSync("web/playground/pkg/springshot_wasm_bg.wasm") })`.

## Deploy

The site's address is <https://www.juanluis.me/springshot>. The files are
published by GitHub Pages
([`.github/workflows/pages.yml`](../.github/workflows/pages.yml) uploads
`web/` after the checks pass) at `https://juanluisrto.github.io/springshot/`,
and the site at `www.juanluis.me`, which lives in another repository,
forwards `/springshot` to that origin. It needs one rule per index page (a
directory with an `index.html`: today `web/` and `web/playground/`;
`tools/check-site.sh` prints the list) and one for everything else:

    /springshot              ->  <origin>/index.html
    /springshot/playground   ->  <origin>/playground/index.html
    /springshot/:path*       ->  <origin>/:path*

That host removes trailing slashes: `/springshot/playground/` is redirected
to `/springshot/playground`. So the index pages are served at URLs where a
relative link (`site.css`, `playground/`, `../`) would resolve one level too
high. Every index page therefore starts its `<head>` with two lines, written
by `tools/build-site-data.sh` and checked by `tools/check-site.sh`:

1. A script that puts the slash back in the document's URL with
   `history.replaceState`, before the parser resolves anything. The address
   bar then shows `/springshot/playground/`; a link or a reload goes through
   the host's redirect and the script again. It does nothing when the path
   already ends in `/` or `.html`, so the same files work on GitHub Pages
   itself, at a domain root and from a local server.
2. `<meta http-equiv="Content-Security-Policy" content="base-uri 'self'; object-src 'none'">`.
   The policy is real and harmless (the pages have no `<base>` and no
   plugins), and it is there for its side effect. A browser's preload
   scanner runs ahead of scripts: without this line Chromium asks for the
   stylesheet, the fonts, the script and the first pictures one level too
   high before line 1 has run (seven requests that end in 404 per load of
   the landing page, three for the playground; the page then loads them
   again from the right place). With a CSP `<meta>` in the page it sends no
   speculative request until the parser has passed that tag.

Measured through an emulation of that host, in cold loads of both pages:
Chromium 158 and WebKit 26.6 send no request to the wrong place. Firefox 155
is not held back by the `<meta>`: when the whole `<head>` arrives in one
piece, its speculative loader asks for those seven files (three for the
playground) one level too high, gets a 404 for each and logs the two scripts
of the playground as errors in the console; the parser then loads everything
from the right place, and the pages are styled and work in every load. Those
requests are wasted, nothing more.

Do not replace this with `<base href>`: it turns the in-page `#anchors` into
navigations, which that host then redirects.

A client that runs no JavaScript (an agent, a crawler) and fetches
`https://www.juanluis.me/springshot` gets an absolute URL for everything
meant for it: the canonical and social URLs, the `<link rel="alternate">`
hints, every link of the "For agents" section, and every other `<a>` that
leads to a `.json`, `.md` or `.txt` file of the site (the gallery's scenes,
the references, `llms.txt` in the footer). `llms.txt`, `llms-full.txt`,
`robots.txt` and `sitemap.xml` contain absolute URLs only. In a browser,
`site.js` and `playground/app.js` turn those `<a>` links back into relative
ones, so a copy served from a local server or from the origin links to its
own files and not to the published site.

What stays relative, and so does not resolve at the slash-less URL without
JavaScript: the stylesheet, the pictures, the scripts and the links between
the two pages. Such a client reads the text and can follow every link to a
file, but sees no styling and no pictures; at
`https://www.juanluis.me/springshot/index.html` it gets all of it. Only the
host can change that, by serving the two index pages without stripping the
slash.

To serve it somewhere else, upload the contents of `web/` to any static host
(GitHub Pages, Vercel, Netlify, Cloudflare Pages, S3, nginx) and run
`SITE_URL=https://example.org/springshot tools/build-site-data.sh` once, so
that the absolute URLs name that address. Nothing runs on the server.

* The links people navigate with are relative, so it works from a sub-path
  and from a domain root.
* Serve `.wasm` as `application/wasm` (every common host does) so the browser
  can compile it while it downloads. The page falls back to a slower path if
  the type is wrong.
* Turn on gzip or brotli for `.wasm` and `.js`.
* No special headers are needed: no `SharedArrayBuffer`, so no COOP/COEP.
* `web/playground/test/` and this README do not need to be published.

Vercel: set the project's root directory to `web`, framework preset "Other",
no build command. GitHub Pages: publish the `web` folder (for example with
`actions/upload-pages-artifact` and `path: web`).
