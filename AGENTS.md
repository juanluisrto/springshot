# AGENTS.md

For coding agents working IN this repository. If you only want to USE
springshot (write a scene, get a PNG), read [`web/llms.txt`](web/llms.txt)
instead (published at <https://www.juanluis.me/springshot/llms.txt>);
[`web/docs/recipes.md`](web/docs/recipes.md) has complete scenes for the
common tasks.

## What this is

springshot draws an iOS Home Screen from a JSON scene and writes a PNG:
`scene JSON -> layout -> one SVG document -> resvg -> PNG`. Rust workspace,
no simulator, no browser. The core is a pure function: no clock, no files, no
network; hosts (the CLI, the WebAssembly module) hand it bytes. The bar is
"passes for a real screenshot at a glance", not pixel identity.

Read first: [`README.md`](README.md), then
[`docs/DESIGN.md`](docs/DESIGN.md) (the contract: units, fonts, what resvg can
draw, the icon and widget rules), [`docs/SCENE.md`](docs/SCENE.md) (the scene
format), [`docs/CLI.md`](docs/CLI.md), [`docs/METRICS.md`](docs/METRICS.md)
(where the geometry comes from). For shipping: [`docs/INSTALL.md`](docs/INSTALL.md)
(how people install it), [`docs/RELEASING.md`](docs/RELEASING.md) (the tag,
the release workflow), [`docs/NPM.md`](docs/NPM.md) (the npm packages),
[`docs/SIZE.md`](docs/SIZE.md) (the release profile and why the binary is
the size it is: read it before touching `[profile.*]`, the fonts or the
dependencies).

## Build, run, test

```sh
cargo build -p springshot-cli                      # target/debug/springshot
./target/debug/springshot render examples/home-classic.json -o out/home.png
cargo test --workspace                             # what CI runs (.github/workflows/ci.yml)
cargo test -p springshot-core                      # one crate
```

* A stable Rust toolchain is all the CLI needs. `out/` is git-ignored: put
  scratch renders in `out/<your-label>/`.
* Look at what you render (open the PNG) before calling a visual change done.
  The tests cannot tell whether an icon looks right.
* Never `cargo clean`: builds share `target/` and take minutes.

## Where things live

The table with one owner per path is in
[`docs/DESIGN.md`](docs/DESIGN.md#workspace). Several agents may work at
once: touch only the paths you own, and say so in your report when you need a
change elsewhere.

| Path | What |
|---|---|
| `crates/springshot-kit` | Frozen shared primitives: embedded fonts, SVG to PNG, the icon and widget corner shapes, the widget provider contract. Do not edit. |
| `crates/springshot-core` | The engine. `src/scene.rs` is the scene model (serde, the truth for the format), `device.rs` the device table, `layout.rs` the grid flow, `render.rs` composition, `icons.rs` icon resolution, `wallpaper.rs`. |
| `crates/springshot-widgets` | Built-in widgets: `src/system/` (look-alikes), `src/generic/` (`stat`, `list`, `text`, `countdown`, `ring`). |
| `crates/springshot-cli` | The `springshot` binary: files, fonts, the icon cache, `icons fetch`, `list`. |
| `crates/springshot-wasm` | WebAssembly bindings. |
| `assets/icons/{apple,brands}/`, `assets/catalog/` | Drawn app icons and the app catalogue fragments. |
| `assets/wallpapers/`, `assets/fonts/` | Wallpaper presets; Inter. |
| `examples/` | Example scenes (`home-*.json` are the gallery), widget parameter sets, the files they use. |
| `docs/` | The references above and `docs/gallery/` (README pictures). |
| `web/` | The deployed static site: landing page, `playground/`, `gallery/`, the agent-facing files (`llms.txt`, `llms-full.txt`, `schema/`, `data/`, `docs/`, `examples/`), and the install scripts (`install.sh`, `install.ps1`) that every release carries. |
| `npm/` | The hand-written part of the npm packages: `springshot` (a launcher for the prebuilt binary) and `springshot-core` (the engine as WebAssembly). What is published is generated into `out/npm/` ([`docs/NPM.md`](docs/NPM.md)). |
| `tools/` | The scripts below; `tools/gallery-captions.json` (title and sentence of each gallery scene, read by the landing page and the playground's menu); `tools/ship/` (build, pack, test and publish the npm packages); `tools/subset-fonts.sh` (how `assets/fonts/` was made). |
| `.github/workflows/` | `ci.yml` (tests), `pages.yml` (checks, then deploys `web/`), `release.yml` (binaries for five targets on a tag). |

## Generated files: regenerate, do not hand-edit

Much of `web/` and `docs/gallery/` is generated and committed, so the site
deploys with no build step. After a change, run what applies, in the order of
the table, and commit the result. The order matters: `tools/site-images.sh`
links every gallery tile of `web/index.html` to its scene in `web/examples/`,
which only `tools/build-site-data.sh` fills, so a new example needs
`build-site-data.sh` first (otherwise the tile links to the repository
instead of the site).

| You changed | Run | It rewrites |
|---|---|---|
| a device, an app or icon, a widget kind, a wallpaper, an example, `docs/SCENE.md`, `docs/CLI.md`, `web/docs/recipes.md`, the `<head>`, the "For agents" section or a link to a `.json`, `.md` or `.txt` file of an index page | `tools/build-site-data.sh` | `web/data/*.json`, `web/docs/{scene,cli}.md`, `web/examples/`, the enums in `web/schema/scene.schema.json`, `web/llms.txt`, `web/llms-full.txt`, `web/robots.txt`, `web/sitemap.xml`, and in every `web/**/index.html` the first two lines of `<head>` and the absolute URLs |
| anything that changes how a scene looks, a device, an example, `tools/gallery-captions.json` | `tools/gallery.sh` then `tools/site-images.sh` (after `tools/build-site-data.sh`) | `docs/gallery/`, `web/gallery/`, `web/img/`, the `gen:` blocks of `web/index.html`, the device ids in `README.md` |
| `Cargo.lock` (a dependency added, removed or updated) | `tools/third-party-licenses.sh` | `THIRD-PARTY-LICENSES.txt`: the crates compiled into the binaries, their licences and licence texts. It ships in every release archive and in the npm packages that hold a binary or the `.wasm`; `--check` runs in `ci.yml` |
| the engine (a device too), the widgets, an icon, a wallpaper, an example, `tools/gallery-captions.json` | `tools/build-wasm.sh` | `web/playground/pkg/`, `web/playground/examples.js` (needs the `wasm32-unknown-unknown` target, the pinned `wasm-bindgen-cli` and node; uses `wasm-opt` when it is on `PATH`; see [`web/README.md`](web/README.md)) |

The checks. None writes anything; each exits 1 when what is committed is
behind. `.github/workflows/pages.yml` runs all of them on every push to
`main` that can make `web/` stale, and deploys only when they pass:

```sh
tools/build-site-data.sh --check   # the files of the first row
tools/check-site.sh                # the index pages: the trailing-slash script first in <head>, absolute URLs for agents, no dead relative link;
                                   # no empty or cut-off file under web/; the site named by its one address
tools/check-schema.sh              # the JSON Schema against every example, the shorthands, a set of invalid scenes, and where its errors point
tools/check-recipes.sh             # runs every scene and command of web/docs/recipes.md (no warnings allowed), checks that every
                                   # widget parameter it shows or tabulates changes the picture, and that web/examples/ is complete
tools/site-images.sh --check       # the gen: blocks of web/index.html and the README's device ids against the CLI's lists, examples/ and web/gallery/
tools/build-wasm.sh --check        # examples.js against examples/; what the committed module knows (pkg/contents.json) against the CLI's lists
node web/playground/test/smoke.mjs # the playground in headless Chromium (needs playwright; not run by the workflow)
```

The last two `--check` modes compare lists, not pixels: a change that only
moves pixels is not noticed, so regenerate after any drawing change.

A new device needs no hand edit in the agent-facing files: the id reaches
the schema enum, `devices.json`, `llms.txt` and the sitemap from
`springshot list devices --json`, and `llms.txt` marks a device whose JSON
says `"provisional": true`. Say what is special about it in `docs/SCENE.md`
and, if people will ask for it, in recipe 9 of `web/docs/recipes.md`.

Widget parameters are checked by nothing in the engine (an unknown one is
ignored without a warning), so `web/docs/recipes.md` is where an agent learns
them: when you add or rename a parameter of a built-in widget, update its
table there (recipes 10 and 11) and use it in one of that recipe's scenes;
`tools/check-recipes.sh` fails for a tabulated parameter that no scene
exercises and for one that changes nothing.

Hand-written and not generated: `web/docs/recipes.md`, the text of
`web/schema/scene.schema.json` (only its enums, `$id`, default device and grid
limits are filled in), the `llms.txt` template inside
`tools/build-site-data.sh`. When you add a scene field, update
`crates/springshot-core/src/scene.rs`, `docs/SCENE.md` and the schema
together, add a case to `tools/check-schema.sh`, and add a recipe when it is
something people will ask for.

`SITE_URL` (default `https://www.juanluis.me/springshot`, no trailing slash)
sets every absolute link: to move the site to another address, run
`SITE_URL=https://example.org/springshot tools/build-site-data.sh` once (it
also rewrites the URLs spelled out in `web/docs/recipes.md` and in the index
pages), and pass the same variable to the scripts of `tools/ship/`. Index
pages are linked without a trailing slash (`.../springshot/playground`),
because that is how the host serves them; [`web/README.md`](web/README.md#deploy)
says how the pages cope with that and what the host has to forward. `llms.txt`
names the install scripts only while `web/install.sh` and `web/install.ps1`
exist.

## Conventions

* **No secrets, no personal data.** Nothing in this repository needs a
  credential. Do not commit tokens, local paths, names or e-mail addresses.
  The only identifiers that belong in files are the repository URL
  <https://github.com/juanluisrto/springshot> and the site URL.
* **No real App Store artwork in the repository.** `springshot icons fetch`
  caches it on the user's machine (`.springshot-cache/` is git-ignored). Only
  drawn icons are committed.
* **Icon contract** (full text in [`docs/DESIGN.md`](docs/DESIGN.md#app-icons)):
  one SVG per app, `viewBox="0 0 1024 1024"`, full-bleed square art with no
  rounded corners, mask, outer shadow or border (the engine clips it); no
  `<text>`, `<style>`, scripts or external references; every `id` prefixed
  with the icon id; file name = app id in lowercase kebab-case; optional
  `<id>.dark.svg` for the dark variant; a catalogue entry in
  `assets/catalog/`. Judge an icon at 60 pt on a wallpaper, not at 1024.
* **Widgets** fill exactly `ctx.width x ctx.height`, lay out from those (sizes
  differ per device), prefix every id with `ctx.id_prefix`, respect
  `ctx.appearance` and `ctx.now`.
* **Determinism.** Same scene and inputs, same bytes. No clock, file or
  network access in `core`, `widgets` or `kit`; every crate keeps
  `#![forbid(unsafe_code)]`.
* **Text.** Inter is embedded (weights 400 to 700); SF Pro is never bundled.
  Emoji do not render: do not put them in scenes, widgets or icons.
* **Scenes are camelCase**, every field optional, and an unknown app, preset
  or widget kind is a warning with a placeholder, not an error. Keep it that
  way: a render should not fail for something a placeholder can show.
* **Site.** `web/` is static and is served from a sub-path. Links people
  navigate with (the other page, the pictures, the stylesheet) are relative;
  what an agent reads without running JavaScript is an absolute URL made
  from `SITE_URL`: the `<link rel="alternate">` hints, the "For agents"
  section, every `<a>` to a `.json`, `.md` or `.txt` file of the site,
  `llms.txt`, the sitemap. Write such a link either way:
  `tools/build-site-data.sh` makes it absolute, and the page's script
  (`web/site.js`, `web/playground/app.js`) makes it relative again in a
  browser, so a local copy links to its own files. Do not add a build step
  or a framework, and no `<base href>`.
* Do not `git commit`, `push` or rewrite history unless you were asked to.
