# springshot design contract

springshot renders an iOS Home Screen from a JSON scene to PNG (and SVG) with
no simulator and no browser, in the spirit of [xeet](https://github.com/rauchg/xeet).
The bar is **convincing, not pixel-identical**: someone glancing at the output
should take it for a real iPhone screenshot. The target look is current iOS
(iOS 26 "Liquid Glass" era); a flatter iOS 18 look is an optional style.

Pipeline: `Scene (JSON) -> layout -> one SVG document -> resvg -> PNG`.
Everything is a pure function of its inputs: no clock, no network, no system
fonts inside the core. Hosts (the CLI, WASM) do the I/O and hand bytes in.

## Workspace

| Path | What | Owner |
|---|---|---|
| `crates/springshot-kit` | FROZEN shared primitives: embedded fonts, `render_png`, `flatten_text`, `shapes::continuous_rect` / `icon_mask` / `esc` / `num`, widget contract (`WidgetCtx`, `WidgetSvg`, `WidgetProvider`, `Moment`, `Appearance`, `WidgetFamily`, `widget::standalone`), font-family constants `UI_TEXT`, `UI_DISPLAY`, `UI_ROUNDED`. Read `src/lib.rs`, `src/shapes.rs`, `src/widget.rs`. | orchestrator only |
| `crates/springshot-core` | The engine: scene model, devices, layout, chrome (status bar, dock, labels, page dots), wallpaper, composition, icon resolution. Depends on kit only. | engine |
| `crates/springshot-widgets` | Built-in widgets (`WidgetProvider` impl). Depends on kit only. | widgets |
| `crates/springshot-cli` | `springshot` binary. Wires core + widgets, file I/O, icon fetching. | cli |
| `crates/springshot-wasm`, `web/` | WebAssembly bindings and the static playground page. | wasm |
| `assets/icons/apple/<id>.svg` | Hand-drawn Apple app icons | icon agents |
| `assets/icons/brands/<id>.svg` | Hand-drawn third-party app icons | brand agents |
| `assets/catalog/<batch>.json` | App catalog fragments | icon/brand agents |
| `assets/wallpapers/<id>.svg` | Wallpaper presets | wallpaper agent |
| `examples/` | Example scenes and their inputs | whoever adds one |
| `out/` | Scratch renders (git-ignored) | anyone; use `out/<your-label>/` |

Rules for everyone working in parallel:

* Touch only the paths you own. Never edit `springshot-kit`, the workspace
  `Cargo.toml`, or another owner's files; if you need a change there, say so
  in your final report.
* Build only your crate: `cargo build -p <crate>`; never the whole workspace
  (other crates may be mid-edit). Never `cargo clean`. Builds share
  `target/`; "Blocking waiting for file lock" just means wait.
* Do not run `git add/commit/push`. The orchestrator commits.
* Every crate keeps `#![forbid(unsafe_code)]`. No network or filesystem
  access in `core`, `widgets` or `kit` library code.
* Put scratch output under `out/<your-label>/` and look at your renders (Read
  the PNG) before you call something done.

Preview tools (prebuilt, rasterize with the embedded fonts):

    tools/bin/svg2png <in.svg> <out.png> [scale]
    tools/bin/icon_sheet <out.png> [--dark] <icon.svg|png>...   # icons masked at 120pt and 60pt on a wallpaper
    tools/bin/text2path "<text>" [weight] [size] [text|display]  # text outlines as SVG paths (for lettering inside icons)
    cargo run -q -p springshot-widgets --example preview -- <kind> <small|medium|large> <light|dark> <params.json|-> <out.png> [w h]

## Units, fonts, text

* All geometry is in **points**; the SVG `viewBox` is the device's point size
  and it is rasterized at the device scale (3x).
* Text is SVG `<text>` with `font-family` set to `springshot_kit::UI_TEXT`
  (`"SF Pro Text, SF Pro, Inter"`) for body sizes, `UI_DISPLAY` for >= 20 pt,
  `UI_ROUNDED` for rounded numerals. Inter (OFL) is embedded and is what
  renders by default; SF Pro is used when the host registers it. Weights
  available: 400, 500, 600, 700. Never rely on any other font. Emoji do not
  render: do not use emoji in text.
* resvg supports: paths, gradients (linear/radial), clipPath, mask, patterns,
  `<image>` with data URIs (PNG/JPEG/WebP/SVG), filters (feGaussianBlur,
  feColorMatrix, feComposite, feBlend, feOffset, feFlood, feMerge,
  feDropShadow, feComponentTransfer, feTurbulence...), `text-anchor`,
  `letter-spacing`, `<tspan>`, `mix-blend-mode`, `opacity`. It does NOT
  support: `backdrop-filter`, CSS in `<style>` beyond basics (use
  presentation attributes), `foreignObject`, scripts, animations.
  "Backdrop blur" is done by drawing the wallpaper again, blurred, clipped to
  the glass shape.

## App icons

An icon is one SVG file: `viewBox="0 0 1024 1024"`, **full-bleed square art**
(the background fills the whole square). No rounded corners, no mask, no
outer shadow, no border: the engine clips it to the iOS icon shape
(`shapes::icon_mask`) and adds any glass edge/shadow itself. Keep important
content inside the central ~80% (the mask eats the corners).

* Self-contained: no external references, no `<text>` (draw glyphs as paths),
  no `<style>`, no scripts. Gradients/filters are fine; prefix every `id` with
  `<icon-id>-`.
* File name is the app id: lowercase kebab-case (`app-store.svg`, `find-my.svg`).
* Style target: the current iOS look. Clean vector, the app's real colours and
  composition, soft vertical gradients, crisp glyphs. It must be instantly
  recognisable at 60 pt on a wallpaper. Judge it there, not at 1024.
* Third-party icons: the engine prefers real artwork the user fetched from
  the App Store (cached locally, never committed); the drawn SVG is the
  offline fallback.
* Dark appearance: an optional `<id>.dark.svg` next to `<id>.svg` is the icon's
  iOS "Dark" variant (standard dark tile: vertical gradient `#313131` to
  `#141414`, glyph in the app's key colour). The engine uses it when the scene
  asks for dark icons and falls back to the light file.
* Dynamic icons: the engine draws `calendar` (weekday + day from the scene
  date) and `clock` (hands from the scene time) itself; static `calendar.svg`
  / `clock.svg` are still provided as fallbacks.

Catalog fragment `assets/catalog/<batch>.json`: a JSON array of

    { "id": "whatsapp", "name": "WhatsApp", "aliases": ["wa"],
      "bundleId": "net.whatsapp.WhatsApp", "appStoreId": 310633997,
      "icon": "brands/whatsapp.svg" }

`name` is the Home Screen label exactly as iOS shows it. `bundleId` /
`appStoreId` are optional but wanted (verify them with
`https://itunes.apple.com/lookup?bundleId=...` or `?id=...`); omit them for
apps that are not on the App Store (Phone, Messages, Safari, Camera, Photos,
Settings, App Store, Wallet, Health...).

## Widgets

A widget is drawn by a `WidgetProvider` (see `springshot-kit/src/widget.rs`):
`render(kind, params, ctx) -> WidgetSvg { defs, body }`, in points, origin at
the widget's top-left, filling exactly `ctx.width x ctx.height`. The widget
draws its own full-bleed background; the engine clips it to the continuous
corner shape (radius `ctx.corner_radius`) and draws the shadow and the app-name
label underneath. Prefix every id with `ctx.id_prefix`. Respect
`ctx.appearance` (light/dark) and `ctx.now`.

Nominal sizes (they vary by device, so lay out from `ctx.width/height`, never
from constants): small ~158x158, medium ~338x158, large ~338x354 on a
393x852 pt phone; up to 170x170 / 364x170 / 364x382 on the largest.

Engine-level widget kinds every host gets (implemented in core, not by a provider):

* `{"kind":"image","src":"widget.png"}` — any PNG/JPEG/WebP/SVG, scaled to
  fill (aspect-fill, centred). This is how third-party app widgets (for
  example a screenshot or an exported SVG of your own app's widget) are placed.
* `{"kind":"svg","src":"widget.svg"}` — alias of image for SVG sources.
* `{"kind":"color","color":"#..."}` — placeholder.

## Scene JSON (top level; the engine owns the full schema in `docs/SCENE.md`)

```json
{
  "device": "iphone-17-pro",
  "appearance": "light",
  "style": "ios26",
  "now": "2026-06-09T09:41:00",
  "statusBar": { "signal": 4, "wifi": 3, "battery": 0.8, "charging": false, "carrier": null },
  "wallpaper": { "preset": "aurora" },
  "pages": 3, "currentPage": 0,
  "items": [
    { "widget": { "kind": "calendar" }, "size": "small", "label": "Calendar" },
    { "widget": { "kind": "image", "src": "squarecount-medium.png" }, "size": "medium", "label": "SquareCount" },
    { "app": "photos" }, { "app": "camera" },
    { "app": "whatsapp", "badge": 3 },
    { "app": "custom", "label": "SquareCount", "icon": "icon-1024.png" }
  ],
  "dock": ["phone", "safari", "messages", "music"],
  "frame": false
}
```

Items flow row-major into the 4-column grid exactly like iOS (a small widget
takes 2x2 cells, medium 4x2, large 4x4); an item may pin itself with
`"at": [col, row]`. `src`/`icon` strings are resolved by the host through an
`Assets` trait (the CLI resolves them relative to the scene file).
