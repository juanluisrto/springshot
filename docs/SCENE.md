# Scene JSON reference

A scene describes one Home Screen page. Every field is optional; `{}` renders
an empty page on the default device. Keys are camelCase. Geometry is decided
by the device; the scene never contains coordinates (except `at`, in cells).

```json
{
  "device": "iphone-17-pro",
  "appearance": "light",
  "style": "ios26",
  "now": "2026-06-09T09:41:00",
  "statusBar": { "signal": 4, "wifi": 3, "battery": 0.8, "charging": false },
  "wallpaper": { "preset": "aurora" },
  "items": [
    { "widget": { "kind": "calendar" }, "size": "small", "label": "Calendar" },
    { "widget": { "kind": "image", "src": "my-widget.png" }, "size": "medium", "label": "My App" },
    "photos", "camera",
    { "app": "whatsapp", "badge": 3 },
    { "app": "custom", "label": "My App", "icon": "icon-1024.png" }
  ],
  "dock": ["phone", "safari", "messages", "music"],
  "frame": false
}
```

## Top level

| Field | Type | Default | Meaning |
|---|---|---|---|
| `device` | string | `"iphone-17-pro"` | Device id (table below). Case-insensitive; spaces/underscores count as dashes. Unknown id is an error. |
| `appearance` | `"light"` \| `"dark"` | `"light"` | System appearance: glass tints and what widgets receive in `ctx.appearance`. App icons (including the dynamic Calendar) stay in their Light variant, as on iOS with Light icons. |
| `style` | `"ios26"` \| `"ios18"` | `"ios26"` | `ios26`: Liquid Glass (clear dock with specular rim, icon edge highlight and contact shadow, glass Search pill). `ios18`: flat icons, frosted dock (heavy blur, light tint), no rims. |
| `now` | string `YYYY-MM-DDTHH:MM[:SS]` | `"2026-06-09T09:41:00"` | The moment shown: status bar time, Calendar and Clock icons, widgets. No time zones. An unparsable value falls back to the default with a warning. |
| `statusBar` | object | see below | Status bar contents. |
| `wallpaper` | object \| string | built-in `glass-blue` (`midnight` in dark appearance) | See "Wallpaper". |
| `items` | array of items | `[]` | The icon grid, in order. |
| `dock` | array of items | `[]` | Up to 4 apps, no labels. An empty dock draws no platter. Extra or non-app entries are skipped with a warning. |
| `pageIndicator` | `"search"` \| `"dots"` \| `"none"` | `"search"` | What sits above the dock: the glass Search pill, or page dots. |
| `pages` | integer | `1` | Number of dots when `pageIndicator` is `"dots"`. |
| `currentPage` | integer (0-based) | `0` | The highlighted dot. |
| `labels` | bool | `true` | Draw app and widget labels. |
| `labelColor` | `"auto"` \| `"light"` \| `"dark"` | `"auto"` | Label colour. `auto`: white, or near-black when the wallpaper under the grid is very light (mean luminance above 0.86). The Search pill follows the labels (near-black text on light glass). White labels get a soft shadow on photo/preset wallpapers. |
| `frame` | bool \| string | `false` | `true` or a colour draws a generic phone bezel around the screen on a transparent canvas. Colours: `black`, `silver`, `natural`, `gold`, `blue`, `orange`, `pink`, `green`, or `#hex`. The output grows by 16 pt on every side. |
| `roundedCorners` | bool | `false` | Without a frame: clip the screen to the display's corner radius (transparent corners). |
| `dynamicIsland` | bool | `null` | Draw the Dynamic Island pill. Default: drawn only with `frame` or `roundedCorners`, because a real screenshot does not contain the hardware cut-out. |

By default the output is exactly the screen, a plain rectangle like a real
screenshot: 402x874 pt rasterized at 3x = 1206x2622 px for the default device.

## Devices

| id | Points | Pixels (@3x) |
|---|---|---|
| `iphone-17-pro` (default) | 402 x 874 | 1206 x 2622 |
| `iphone-17-pro-max` | 440 x 956 | 1320 x 2868 |
| `iphone-air` | 420 x 912 | 1260 x 2736 |
| `iphone-17` | 402 x 874 | 1206 x 2622 |
| `iphone-16` | 393 x 852 | 1179 x 2556 |
| `iphone-16-plus` | 430 x 932 | 1290 x 2796 |
| `iphone-16-pro` | 402 x 874 | 1206 x 2622 |
| `iphone-16-pro-max` | 440 x 956 | 1320 x 2868 |
| `iphone-15-pro` | 393 x 852 | 1179 x 2556 |

Every device has a 4-column x 6-row grid plus the dock.

## statusBar

| Field | Type | Default | Meaning |
|---|---|---|---|
| `time` | string | from `now` | Explicit time text. |
| `hour24` | bool | `false` | `false`: `9:41` (12-hour, no AM/PM). `true`: `09:41` / `21:41`. |
| `signal` | 0-4 | `4` | Filled cellular bars. |
| `wifi` | 0-3 | `3` | Filled Wi-Fi arcs; `0` hides the Wi-Fi glyph. |
| `network` | string | none | Text drawn in place of Wi-Fi when `wifi` is 0, e.g. `"5G"`. |
| `battery` | 0.0-1.0 | `1.0` | Battery level. 20% or less is drawn red. |
| `charging` | bool | `false` | Green fill and a bolt. |
| `showPercentage` | bool | `false` | The number inside the battery. |
| `color` | `"auto"` \| `"light"` \| `"dark"` | `"auto"` | Like `labelColor`, decided from the top 60 pt of the wallpaper: black only when that band is near-white (mean luminance above 0.82). |
| `hidden` | bool | `false` | Draw no status bar. |
| `carrier` | string | none | Accepted, not drawn (Dynamic Island phones show no carrier on the Home Screen). |

## Wallpaper

One of the following (checked in this order). A bare string is shorthand:
`"aurora"` = `{"preset": "aurora"}`, `"#112233"` = `{"color": "#112233"}`.

| Form | Meaning |
|---|---|
| `{"image": "photo.jpg"}` | PNG/JPEG/WebP/SVG loaded by the host (the CLI resolves it relative to the scene file), scaled to fill, centred. |
| `{"preset": "aurora"}` | A built-in wallpaper: every file in `assets/wallpapers/` (id = file name) plus the procedural `glass-blue` and `midnight`. `springshot_core::wallpapers()` lists them. |
| `{"color": "#1c1c1e"}` | Solid colour. |
| `{"gradient": {"stops": ["#ff9a8b", "#6a5af9"], "angle": 180}}` | Linear gradient. `stops` are `#hex` strings (evenly spaced) or `{"color": "#hex", "offset": 0.0-1.0}`. `angle` is CSS-style: 180 = top to bottom (default), 90 = left to right. |

Extra fields on any form:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `dim` | 0.0-1.0 | `0` (`0.12` for an image/preset in dark appearance) | Black overlay on the wallpaper. |
| `blur` | points | `0` | Blurs the wallpaper itself (the iOS "Blur" option): a gaussian of that many points. |

A missing image, unknown preset or bad colour falls back to the default
wallpaper with a warning.

## Items

An item is an app or a widget. A bare string is shorthand for `{"app": "<id>"}`.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `app` | string | | App id, alias or name from the catalog (case-insensitive), e.g. `"whatsapp"`, `"App Store"`. Any other id is allowed and gets a generated placeholder icon unless `icon` is given. |
| `label` | string | catalog name; the id in Title Case for unknown apps; none for widgets | Text under the icon/widget. `""` hides it. One line, truncated with an ellipsis. |
| `icon` | string | | Image source (PNG/JPEG/WebP/SVG, square, full-bleed) loaded by the host. The engine applies the icon mask. |
| `badge` | number \| string | none | Red notification badge. `0` and `""` draw nothing. |
| `widget` | object | | `{"kind": "...", ...params}`: makes the item a widget. Everything except `kind` is passed to the widget as its params. |
| `size` | `"small"` \| `"medium"` \| `"large"` | `"small"` | Widget size: 2x2, 4x2 or 4x4 cells. |
| `at` | `[column, row]` | flow | Pin the item's top-left cell (0-based). |

Layout: pinned items are placed first; every other item takes the first free
slot in row-major order, so icons fill the cells next to a small widget just
like on iOS. Widgets only start on even columns and even rows. An item that
does not fit (or a pin outside the grid / on top of another pin) is an error
naming the item.

Icon resolution, per app: `icon` on the item -> real artwork from the host
(`Assets::load("appicon://<id>")`) -> engine-drawn dynamic icon (`calendar`,
`clock`, from `now`) -> embedded drawn icon (`assets/icons/`) -> generated
placeholder (gradient + initial), with a warning.

### Widget kinds

Built into the engine (available in every host):

| Kind | Params | Meaning |
|---|---|---|
| `image` | `src` (required), `fit`: `"cover"` (default) \| `"contain"` \| `"stretch"`, `background`: `#hex` | Any PNG/JPEG/WebP/SVG, e.g. a screenshot or export of your own app's widget. |
| `svg` | same as `image` | Alias of `image`. |
| `color` | `color`: `#hex` (default white, or `#1c1c1e` in dark appearance) | Flat placeholder. |

Any other kind is offered to the host's widget providers in order (the
`springshot` CLI registers the built-in widgets from `springshot-widgets`).
A kind nobody knows, or a provider error, draws a neutral placeholder card and
adds a warning; it never fails the render.

The engine clips each widget to the continuous-corner shape, draws its shadow
(and glass rim in `ios26`) and the label underneath.

## Rust API

```rust
let scene = springshot_core::Scene::from_json(json)?;
let host = springshot_core::Host { assets: &my_assets, widgets: &[&springshot_widgets::BuiltinWidgets], fonts: Default::default() };
let (png, rendered) = springshot_core::render_png(&scene, &host)?;   // rendered.svg, .width, .height, .scale, .warnings
```

`Assets::load(src)` receives the scene's `icon` / `src` / wallpaper `image`
strings verbatim, and `appicon://<app-id>` (canonical catalog id) when the
engine looks for real app artwork. Preview without a CLI:

    cargo run -q -p springshot-core --example render -- examples/basic.json out/basic.png [--svg out.svg]
