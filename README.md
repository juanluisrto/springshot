# springshot

springshot draws an iOS Home Screen from a JSON file and writes a PNG. There
is no simulator, no Xcode and no browser involved: the scene is laid out in
Rust, emitted as one SVG document and rasterized with
[resvg](https://github.com/linebender/resvg). It exists for the moment when
you need a picture of your app icon or your widget sitting on a Home Screen
(for a README, a landing page, a pull request, a store listing draft) and
booting a simulator, arranging icons by hand and taking a screenshot is more
work than the picture deserves.

**Site:** <https://www.juanluis.me/springshot>, with a gallery, a
[playground](https://www.juanluis.me/springshot/playground) that runs
the engine in your browser, and
[llms.txt](https://www.juanluis.me/springshot/llms.txt) for agents.

It is the idea behind [xeet](https://github.com/rauchg/xeet), which renders
X posts without a browser, applied to the iPhone Home Screen. xeet is the
inspiration for this project and for the shape of this README.

**How close is it?** The goal is an image that passes for a real screenshot
at a glance, not one that matches a device pixel for pixel. xeet checks
itself against headless Chrome; springshot has no such reference suite yet.
Geometry comes from Apple's published numbers and from measurements of
reference images, good to about a point ([docs/METRICS.md](docs/METRICS.md));
the icons are redrawn by hand; the default font is Inter, not SF Pro. Put a
render next to a real screenshot and you will find differences.

## Install

```sh
npm install -g springshot      # or run it once: npx springshot render scene.json -o home.png
```

The npm package brings the prebuilt binary for your machine (macOS arm64 and
x64, Linux x64 and arm64, Windows x64) and runs no install script. Without
npm:

```sh
# macOS, Linux
curl -fsSL https://github.com/juanluisrto/springshot/releases/latest/download/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://github.com/juanluisrto/springshot/releases/latest/download/install.ps1 | iex
```

Or build it from source, with a Rust toolchain:

```sh
cargo install --locked --git https://github.com/juanluisrto/springshot springshot-cli
```

What you get is one self-contained binary of about 8 MB; the download is
about 4 MB; no Rust, Xcode, simulator or browser needed. In JavaScript,
`npm install springshot-core` is the same engine as a WebAssembly library for
Node and browsers. Versions, checksums, updating, uninstalling and the notes
for macOS and Windows are in [docs/INSTALL.md](docs/INSTALL.md).

## Gallery

Every picture below is rendered from a scene in [`examples/`](examples) by
[`tools/gallery.sh`](tools/gallery.sh), with the built-in drawn icons. These
are the half-size previews; the full-resolution PNGs are next to them in
[`docs/gallery/`](docs/gallery).

<table>
<tr>
<td align="center" width="20%"><a href="examples/home-classic.json"><img src="docs/gallery/home-classic.webp" alt="Stock Apple apps on a light wallpaper"></a><br><b>home-classic</b><br>The stock first page: Apple apps, Search pill, light wallpaper with dark labels.</td>
<td align="center" width="20%"><a href="examples/home-widgets.json"><img src="docs/gallery/home-widgets.webp" alt="Weather, Calendar and Reminders widgets with apps"></a><br><b>home-widgets</b><br>System widgets with apps: Weather, Calendar, Reminders.</td>
<td align="center" width="20%"><a href="examples/home-tracker.json"><img src="docs/gallery/home-tracker.webp" alt="Four tracker widgets"></a><br><b>home-tracker</b><br>A habit tracker mocked up with the generic <code>stat</code> widget, page dots.</td>
<td align="center" width="20%"><a href="examples/home-dark.json"><img src="docs/gallery/home-dark.webp" alt="Dark appearance"></a><br><b>home-dark</b><br>Dark appearance: Music, Fitness and Stocks widgets, badges, battery percentage.</td>
<td align="center" width="20%"><a href="examples/home-social.json"><img src="docs/gallery/home-social.webp" alt="A full page of third-party apps"></a><br><b>home-social</b><br>24 third-party apps, numeric and text badges, 5G status bar.</td>
</tr>
<tr>
<td align="center"><a href="examples/home-photo.json"><img src="docs/gallery/home-photo.webp" alt="Blurred photo wallpaper"></a><br><b>home-photo</b><br>Your own photo as wallpaper, with <code>blur</code> and <code>dim</code>; icons pinned to the lower rows.</td>
<td align="center"><a href="examples/home-promax-framed.json"><img src="docs/gallery/home-promax-framed.webp" alt="Framed iPhone 17 Pro Max"></a><br><b>home-promax-framed</b><br><code>iphone-17-pro-max</code> in an orange frame, large Calendar widget.</td>
<td align="center"><a href="examples/home-ios18.json"><img src="docs/gallery/home-ios18.webp" alt="iOS 18 style"></a><br><b>home-ios18</b><br><code>"style": "ios18"</code>: flat icons, frosted dock, Batteries and Clock widgets.</td>
<td align="center"><a href="examples/home-custom.json"><img src="docs/gallery/home-custom.webp" alt="Custom app icon and image widgets"></a><br><b>home-custom</b><br>Bring your own: an app with its own icon file, widgets from an SVG and a JPEG.</td>
<td align="center"><a href="examples/home-planner.json"><img src="docs/gallery/home-planner.webp" alt="Countdown, ring, list and text widgets"></a><br><b>home-planner</b><br>The other generic widgets (<code>countdown</code>, <code>ring</code>, <code>list</code>, <code>text</code>) on <code>iphone-air</code>, rounded corners.</td>
</tr>
<tr>
<td align="center"><a href="examples/home-large-icons.json"><img src="docs/gallery/home-large-icons.webp" alt="Large icons without labels"></a><br><b>home-large-icons</b><br><code>"icons": {"size": "large"}</code>: bigger icons, no labels, a widget on the same grid.</td>
<td align="center"><a href="examples/home-dark-icons.json"><img src="docs/gallery/home-dark-icons.webp" alt="Dark icons"></a><br><b>home-dark-icons</b><br><code>"icons": {"appearance": "dark"}</code>: the dark variant of every icon, dark appearance.</td>
<td align="center"><a href="examples/home-tinted.json"><img src="docs/gallery/home-tinted.webp" alt="Tinted icons"></a><br><b>home-tinted</b><br><code>"icons": {"appearance": "tinted"}</code>: every icon in one tint colour on dark tiles.</td>
<td align="center"><a href="examples/home-iphone-18.json"><img src="docs/gallery/home-iphone-18.webp" alt="iPhone 18 Pro in a silver frame"></a><br><b>home-iphone-18</b><br><code>iphone-18-pro</code> in a silver frame: the narrower Dynamic Island (its width is an estimate), Weather, Fitness and Calendar widgets.</td>
<td></td>
</tr>
</table>

## Quick start

With `springshot` [installed](#install), a scene file is all it takes:

```sh
echo '{"wallpaper":"aurora","items":["photos","camera","maps","notes"],"dock":["phone","safari","mail","music"]}' > scene.json
springshot render scene.json -o home.png
```

`home.png` is 1206 x 2622 px, the exact size of an iPhone 17 Pro screenshot.

The commands in the rest of this README use the scenes in
[`examples/`](examples), so run them in a clone of the repository:

```sh
git clone https://github.com/juanluisrto/springshot
cd springshot
springshot render examples/home-classic.json -o home.png
```

To build the binary from that clone instead of installing it (a stable Rust
toolchain is all it needs):

```sh
cargo build --release -p springshot-cli     # binary: target/release/springshot
export PATH="$PWD/target/release:$PATH"     # so that `springshot` below is this build
```

A few variations on the same scene:

```sh
# another phone, dark, in a device frame
springshot render examples/home-classic.json -o dark.png \
    --device iphone-16 --appearance dark --wallpaper midnight --frame

# the flatter iOS 18 look
springshot render examples/home-classic.json -o ios18.png --style ios18

# the SVG the PNG is made from, with text converted to paths
springshot render examples/home-classic.json --svg home.svg --flatten-text

# a scene from a pipe
echo '{"items":["phone","safari","mail"],"dock":["messages"]}' | springshot render - -o home.png
```

All commands, flags and exit codes are in [docs/CLI.md](docs/CLI.md).

## Controlling the look

Everything below can be written in the scene or passed to `render` as a
flag. A flag changes only its own field and wins over the scene. The same
controls are in the [playground](#site-and-playground).

**Wallpaper: your image, blurred and dimmed.** `blur` is a Gaussian blur in
points, like the Blur option in the iOS wallpaper editor; `dim` is a black
overlay from 0 to 1.

```json
{ "wallpaper": { "image": "photo.jpg", "blur": 12, "dim": 0.2 } }
```

```sh
springshot render examples/home-classic.json -o photo.png \
    --wallpaper examples/assets/oeschinen-lake.jpg --wallpaper-blur 12 --wallpaper-dim 0.2
```

**Icon size.** `regular` is the normal grid with a label under every icon;
`large` draws bigger icons and no labels, as in the iOS "Customize" sheet.
`"labels": false` hides the labels at the regular size.

```json
{ "icons": { "size": "large" } }
```

```sh
springshot render examples/home-classic.json -o large.png --icon-size large
springshot render examples/home-classic.json -o bare.png --no-labels
```

**Icon theme.** `light` (default), `dark`, `tinted` with a `tint` colour, or
`auto`, which follows the scene's `appearance`. The two settings are
separate, as on iOS: `icons.appearance` picks the icon artwork, the scene's
`appearance` (`light` / `dark`) is what the widgets, the dock and the other
glass are drawn in.

```json
{ "appearance": "dark", "icons": { "appearance": "tinted", "tint": "#ff9500" } }
```

```sh
springshot render examples/home-classic.json -o dark-icons.png --icons dark
springshot render examples/home-classic.json -o tinted.png --tint ff9500     # implies --icons tinted
springshot render examples/home-classic.json -o all-dark.png \
    --appearance dark --icons auto --wallpaper midnight
```

**Status bar.** The time comes from `now` unless `time` gives the text
directly. `battery` is 0 to 1 in the scene (the flag also takes a
percentage); 20% or less is drawn red. `network` replaces the Wi-Fi symbol.

```json
{
  "statusBar": {
    "time": "12:30", "hour24": false,
    "battery": 0.35, "charging": true, "showPercentage": true,
    "signal": 3, "wifi": 2
  }
}
```

```sh
springshot render examples/home-classic.json -o status.png \
    --time 12:30 --battery 35 --charging --battery-percentage --signal 3 --wifi 2

# on cellular in the evening, 24-hour clock, low battery
springshot render examples/home-classic.json -o 5g.png \
    --now 2026-06-09T21:41 --hour24 --network 5G --battery 15
```

Every field is described in [docs/SCENE.md](docs/SCENE.md), every flag in
[docs/CLI.md](docs/CLI.md).

## A scene

A scene is one Home Screen page. Every field is optional; apps are named by
id and flow into the 4 x 6 grid in order, the way iOS places them.

```json
{
  "wallpaper": "aurora",
  "items": [
    { "widget": { "kind": "weather" }, "size": "small", "label": "Weather" },
    "photos", "camera",
    { "app": "messages", "badge": 3 },
    "maps"
  ],
  "dock": ["phone", "safari", "mail", "music"]
}
```

A small widget takes 2 x 2 cells, a medium one 4 x 2, a large one 4 x 4, and
icons fill the cells beside them. An item can pin itself with
`"at": [column, row]`. An item that does not fit is an error that names the
item; an unknown app or a missing image is drawn as a placeholder and
reported as a warning.

The full schema (status bar, icon size and theme, page dots, badges, labels,
frame, rounded corners, the Rust API) is in [docs/SCENE.md](docs/SCENE.md).

## Widgets

`springshot list widgets` prints every kind this build can draw. There are
three groups.

**System look-alikes**: `calendar`, `weather`, `clock`, `batteries`,
`fitness`, `reminders`, `stocks`, `music`, `notes`. With no parameters each
draws plausible demo content; pass parameters to change it. The scenes in
[`examples/`](examples) show the parameters in use, and recipes 10 and 11 of
[`web/docs/recipes.md`](web/docs/recipes.md) tabulate every parameter of
every kind.

**Generic building blocks**: `stat`, `list`, `text`, `countdown`, `ring`.
These are brand-neutral cards for mocking up a third-party widget, or one
you have not built yet, from plain data. A counter with a goal, a progress
bar, a week chart and buttons is a `stat`:

```json
{
  "widget": {
    "kind": "stat", "title": "Pull-ups", "symbol": "pullup", "tint": "green",
    "value": 27, "goal": 50, "caption": "23 to go today",
    "chart": { "type": "bars", "days": [0, 26, 34, 50, 0, 42, 27] },
    "buttons": ["<", "+6", "+10", { "type": "stepper", "label": "+7" }]
  },
  "size": "medium", "label": "Tracker"
}
```

That is the first widget of
[`examples/home-tracker.json`](examples/home-tracker.json). More parameter
sets for every generic kind are in [`examples/widgets/`](examples/widgets).

**Your own widget, as a picture**: if you already have an image of your
widget (a screenshot, a Figma export, an SVG you generate), place it with
the `image` kind. PNG, JPEG, WebP and SVG are accepted; the picture is scaled
to fill the widget and springshot adds the corner shape, the shadow and the
label.

```json
{ "widget": { "kind": "image", "src": "my-widget.png" }, "size": "medium", "label": "My App" }
```

`src` is resolved relative to the scene file. `"fit"` can be `"cover"`
(default), `"contain"` or `"stretch"`.

To work on one widget without a whole scene:

```sh
springshot widget stat --size small --params examples/widgets/stat-steps-small.json -o steps.png
springshot widget image --size medium --params '{"src":"examples/assets/fernway-widget-medium.svg"}' -o mine.png
```

## Icons

About 130 app icons are drawn as SVG and compiled into the binary: Apple's
own apps (`assets/icons/apple/`) and common third-party apps
(`assets/icons/brands/`). The Calendar and Clock icons are drawn from the
scene's `now`, so they show the right date and time. List what is there
with:

```sh
springshot list apps            # id, Home Screen name, artwork source, aliases
springshot list apps --json
```

Apps are matched by id, alias or name, case-insensitively: `"app-store"`,
`"App Store"` and `"appstore"` are the same app. The drawn icons are
hand-drawn approximations: recognisable, not exact. Each also has a dark
variant, used by the dark and tinted icon themes
([Controlling the look](#controlling-the-look)).

**Real App Store artwork.** When you want the genuine icon, fetch it once:

```sh
springshot icons fetch whatsapp instagram spotify
springshot icons fetch --all --skip-existing
springshot icons fetch --search "Duolingo" --as duolingo    # an app the catalog does not know
```

This asks the iTunes lookup API for the app and saves its artwork as
`<id>.png` in a cache on your machine (`springshot icons dirs` prints where).
`render` uses a cached icon in preference to the drawn one from then on.
An app that is not sold in the US storefront needs `--country <cc>`.
The artwork belongs to its publishers: it stays in your local cache, it is
never committed to this repository and never bundled. Rendering itself
never goes online: the network is used by `icons fetch`, and by `render` only
for `https://` image sources in a scene when you pass `--allow-net`.

**Your own app.** Give any item an `icon` file (a square, full-bleed PNG,
JPEG, WebP or SVG, for example your 1024 px App Store icon) and a `label`.
springshot applies the icon mask:

```json
{ "app": "fernway", "label": "Fernway", "icon": "assets/fernway-icon.svg", "badge": 2 }
```

An app id springshot has never heard of, with no `icon`, gets a generated
placeholder (a gradient with the initial) and a warning.

## Wallpapers

The wallpaper is a preset, a colour, a gradient or your own image. One of:

```
"wallpaper": "aurora"
"wallpaper": "#1c1c1e"
"wallpaper": { "gradient": { "stops": ["#ff9a8b", "#6a5af9"], "angle": 180 } }
"wallpaper": { "image": "photo.jpg", "blur": 8, "dim": 0.15 }
```

* **Presets**: `aurora`, `ember`, `glacier`, `graphite`, `lilac`, `meadow`,
  `midnight`, `ocean`, `sand`, `sunrise`, `glass-blue`
  (`springshot list wallpapers`). They are original artwork, not Apple's
  wallpapers.
* **Your own image**: PNG, JPEG, WebP or SVG, resolved relative to the scene
  file, scaled to fill the screen and centred.
* **`blur`**: a Gaussian blur of the wallpaper, in points, like the Blur
  option in the iOS wallpaper editor.
* **`dim`**: a black overlay from 0 to 1, to push a busy photo back behind
  the icons.

`blur` and `dim` work on every wallpaper form, not only on images. Label and
status bar colours adapt to the wallpaper underneath (dark text on a very
light wallpaper), and can be forced with `labelColor` and `statusBar.color`.

From the command line, `--wallpaper <preset|#hex|image file>` replaces the
scene's wallpaper, and `--wallpaper-blur <points>` and
`--wallpaper-dim <0..1>` set `blur` and `dim`.
[`examples/home-photo.json`](examples/home-photo.json) is a complete example.

## Devices, appearance and styles

| Setting | Values | Default |
|---|---|---|
| `device` | <!-- gen:device-ids -->`iphone-17-pro`, `iphone-18-pro`, `iphone-18-pro-max`, `iphone-duo`, `iphone-duo-inner`, `iphone-17-pro-max`, `iphone-air`, `iphone-17`, `iphone-16`, `iphone-16-plus`, `iphone-16-pro`, `iphone-16-pro-max`, `iphone-15-pro`<!-- /gen:device-ids --> | `iphone-17-pro` |
| `appearance` | `light`, `dark` | `light` |
| `style` | `ios26` (Liquid Glass: clear dock, glass rims, glass Search pill), `ios18` (flat icons, frosted dock) | `ios26` |
| `frame` | `false`, `true`, or a colour: `black`, `silver`, `natural`, `gold`, `blue`, `orange`, `pink`, `green`, `#hex` | `false` |

Each is a scene field and a `render` flag (`--device`, `--appearance`,
`--style`, `--frame`). `appearance` does not change the app icons; that is
`icons.appearance` ([Controlling the look](#controlling-the-look)). `springshot list devices` prints point and pixel
sizes. Output is always at 3x. What is measured and what is estimated for
the newest devices (the iPhone 18 Pro family's Dynamic Island, the
approximate layouts of `iphone-duo` and `iphone-duo-inner`, the cover and
the inner display of the iPhone Duo) is in
[docs/SCENE.md](docs/SCENE.md#devices).

Without a frame the output is the bare screen, a plain rectangle like a real
screenshot (no Dynamic Island, because screenshots do not contain it).
`"frame"` draws a generic phone bezel on a transparent canvas;
`"roundedCorners": true` clips the screen to the display's corner radius
without a bezel. The status bar clock, the Calendar icon and the widgets all
follow `"now"` (default `2026-06-09T09:41:00`), so nothing depends on the
day you run it.

## Fonts

Inter (four weights, text and display cuts) is embedded, so a render looks
the same on every machine, including CI and the browser. The text is set to
ask for SF Pro first and fall back to Inter, so if Apple's SF Pro is
available, it is used and the result is closer to a real device:

* on macOS, `/Library/Fonts` and `~/Library/Fonts` are checked automatically
  for `SF-Pro*.otf` / `SF-Pro*.ttf`, which is where Apple's
  [font download](https://developer.apple.com/fonts/) installs them;
* anywhere else, point at a directory that holds the font files:

```sh
springshot render scene.json -o home.png --font-dir ~/fonts/sf-pro
SPRINGSHOT_FONT_DIR=~/fonts/sf-pro springshot render scene.json -o home.png
```

SF Pro is Apple's and is not redistributable; springshot never bundles it.
Emoji do not render: there is no colour emoji font in the pipeline.

## Site and playground

[`web/`](web) is the project's site, as static files with no build step on
the host: a landing page ([`web/index.html`](web/index.html)), the
playground, and the plain-text files an LLM agent reads (`llms.txt`,
`llms-full.txt`, a JSON Schema of the scene, the app, device, widget and
wallpaper lists as JSON, the docs as Markdown; see [AGENTS.md](AGENTS.md)).

The playground ([`web/playground/`](web/playground)) runs the same engine in
the browser, compiled to WebAssembly: a scene editor on the left, the
rendered phone on the right, with quick controls for device, wallpaper (blur
and dim included), appearance, style, icon size and theme, labels, frame and
the status bar. `playground/?example=home-dark` opens it on an example. The
built module is committed, so serving the directory is enough:

```sh
python3 -m http.server 8000 --directory web
# open http://localhost:8000             the landing page
# open http://localhost:8000/playground/  the playground
```

The workflow in
[`.github/workflows/pages.yml`](.github/workflows/pages.yml) publishes
`web/` with GitHub Pages on every push to `main` that can change it, and
<https://www.juanluis.me/springshot> forwards to what it publishes
([web/README.md](web/README.md#deploy) has the details).

Most of the site is generated from the engine and committed. After changing
the engine, an icon, a device or an example:

```sh
tools/gallery.sh           # docs/gallery/ and web/gallery/
tools/build-site-data.sh   # the agent-facing files, web/examples/
tools/site-images.sh       # web/img/, the generated blocks of web/index.html, the device ids above

# the playground's WebAssembly module
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
tools/build-wasm.sh
```

Each of them has a `--check` that writes nothing and fails when what is
committed is behind (`tools/gallery.sh` excepted: pictures are not compared).
The Pages workflow runs those checks, with `tools/check-site.sh`,
`tools/check-schema.sh` and `tools/check-recipes.sh`, before it publishes, so
a change to a device or an example without regeneration fails there instead
of deploying a stale site.

The module is also usable on its own (`render_png(sceneJson, assets)` returns
a `Uint8Array`). See [web/README.md](web/README.md) for the layout of the
site, the API, deployment notes and the smoke test.

## How it works

```
scene JSON  ->  layout  ->  one SVG document  ->  resvg  ->  PNG
```

1. **Scene.** The JSON is parsed into a typed scene. Device metrics (screen
   size, grid origin and pitch, icon size, widget sizes, dock) come from a
   table per device, in points.
2. **Layout.** Pinned items are placed first; everything else takes the next
   free cell in row-major order. Widgets occupy blocks of cells.
3. **One SVG.** Wallpaper, status bar, icons with their mask, widgets,
   labels, badges, the Search pill or page dots, and the dock are written
   into a single SVG whose `viewBox` is the screen in points. SVG has no
   backdrop blur, so glass is done by drawing the wallpaper a second time,
   blurred and clipped to the glass shape.
4. **Raster.** resvg renders that SVG at 3x with the embedded fonts. With
   `--svg` you get the document itself.

The core is a pure function: the same scene and the same input files give
the same bytes (from one build: another platform, or the WebAssembly module,
may round a handful of pixels differently). It reads no clock (the time is the scene's `now`), opens no
files and makes no network requests; the host hands it bytes. The CLI is one
host (files, the icon cache, `icons fetch`), the WebAssembly module is
another. Widgets are drawn by providers behind a small trait, so a host can
add its own kinds. No crate uses `unsafe`.

## Workspace

| Path | What |
|---|---|
| `crates/springshot-core` | The engine: scene model, devices, layout, status bar, dock, labels, wallpaper, icon resolution, composition. |
| `crates/springshot-widgets` | The built-in widgets: system look-alikes and generic kinds. |
| `crates/springshot-kit` | Shared primitives: embedded fonts, SVG to PNG, the icon and widget corner shapes, the widget provider contract. |
| `crates/springshot-cli` | The `springshot` binary: file and font loading, the icon cache, `icons fetch`. |
| `crates/springshot-wasm` | WebAssembly bindings. |
| `web/` | The site: landing page, `playground/`, `gallery/`, the files for agents (`llms.txt`, `schema/`, `data/`, `docs/`, `examples/`) and the install scripts. |
| `npm/` | The npm packages: `springshot` (a launcher for the prebuilt binary) and `springshot-core` (the engine as WebAssembly). See [docs/NPM.md](docs/NPM.md). |
| `assets/icons/`, `assets/catalog/` | Drawn app icons and the app catalog (names, aliases, bundle ids). |
| `assets/wallpapers/`, `assets/fonts/` | Wallpaper presets; Inter. |
| `examples/` | Example scenes, widget parameter sets and the files they use. |
| `docs/` | [SCENE.md](docs/SCENE.md), [CLI.md](docs/CLI.md), [INSTALL.md](docs/INSTALL.md), [METRICS.md](docs/METRICS.md), [DESIGN.md](docs/DESIGN.md), [SIZE.md](docs/SIZE.md) (what is in the binary), [RELEASING.md](docs/RELEASING.md), [NPM.md](docs/NPM.md), the gallery. |
| `tools/` | `gallery.sh` (re-render the gallery), `site-images.sh` (the landing page's pictures and generated blocks), `build-site-data.sh` (the files for agents), `build-wasm.sh` (rebuild the playground), `third-party-licenses.sh` (the crates in the binary and their licences), the `check-*.sh` scripts, `ship/` (the npm packages). |

## Roadmap

What exists today is one Home Screen page on an iPhone. Not done yet:

* **Simulator parity tests.** A reference set of real screenshots and a
  pixel-diff suite, so "convincing" becomes a measured number.
* **Lock Screen**, with its clock, widgets and notifications.
* **Notifications**: banners and stacks.
* **More widgets.**
* Folders, the App Library, iPad and landscape.

## Licence and trademarks

The source code is licensed under the [Apache License 2.0](LICENSE).
[NOTICE](NOTICE) lists what is not: Inter is embedded under the SIL Open
Font License 1.1, and the brand glyph geometry of many third-party icons
comes from [Simple Icons](https://github.com/simple-icons/simple-icons)
(CC0). [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) lists the Rust
crates that are compiled into the binary and the WebAssembly module, with
their licences; it ships in every release archive and npm package that
holds one of the two.

The app icons in this repository are hand-drawn approximations of logos
that are trademarks of their respective companies and of Apple. They are
included for mock-up purposes, so that a rendered Home Screen is
recognisable; they are not covered by the Apache licence and no right to
those marks is granted. Check the owner's brand guidelines before you
publish an image that shows them.

Real App Store artwork is not in this repository. `springshot icons fetch`
downloads it to a cache on your own machine, and it is never committed or
bundled.

Apple, iPhone, iOS and the names of Apple's apps are trademarks of Apple
Inc. springshot is not affiliated with or endorsed by Apple or by any app
publisher.
