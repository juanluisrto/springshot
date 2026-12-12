<!-- Generated from docs/SCENE.md by tools/build-site-data.sh. Edit the source, not this copy. -->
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
| `appearance` | `"light"` \| `"dark"` | `"light"` | System appearance: glass tints and what widgets receive in `ctx.appearance`. App icons stay in their Light variant unless `icons.appearance` says otherwise (`"auto"` follows this field), as on iOS with Light icons. |
| `style` | `"ios26"` \| `"ios18"` | `"ios26"` | `ios26`: Liquid Glass (clear dock with specular rim, icon edge highlight and contact shadow, glass Search pill). `ios18`: flat icons, frosted dock (heavy blur, light tint), no rims. |
| `now` | string `YYYY-MM-DDTHH:MM[:SS]` | `"2026-06-09T09:41:00"` | The moment shown: status bar time, Calendar and Clock icons, widgets. No time zones. An unparsable value falls back to the default with a warning. |
| `statusBar` | object | see below | Status bar contents. |
| `wallpaper` | object \| string | built-in `glass-blue` (`midnight` in dark appearance) | See "Wallpaper". |
| `items` | array of items | `[]` | The icon grid, in order. |
| `dock` | array of items | `[]` | Up to 4 apps, no labels. An empty dock draws no platter. Extra or non-app entries are skipped with a warning. |
| `pageIndicator` | `"search"` \| `"dots"` \| `"none"` | `"search"` | What sits above the dock: the glass Search pill, or page dots. |
| `pages` | integer | `1` | Number of dots when `pageIndicator` is `"dots"`. |
| `currentPage` | integer (0-based) | `0` | The highlighted dot. |
| `icons` | object \| string | `{"size": "regular", "appearance": "light"}` | Icon mode: regular with labels or large without, and light / dark / auto / tinted icons. See "Icons". |
| `labels` | bool | `true` | Draw app and widget labels. Large icons mode never draws them. |
| `labelColor` | `"auto"` \| `"light"` \| `"dark"` | `"auto"` | Label colour. `auto`: white, or near-black when the wallpaper under the grid is very light (mean luminance above 0.86). The Search pill follows the labels (near-black text on light glass). White labels get a soft shadow on photo/preset wallpapers. |
| `frame` | bool \| string | `false` | `true` or a colour draws a generic phone bezel around the screen on a transparent canvas. Colours: `black`, `silver`, `natural`, `gold`, `blue`, `orange`, `pink`, `green`, or `#hex`. The output grows by 16 pt on every side. |
| `roundedCorners` | bool | `false` | Without a frame: clip the screen to the display's corner radii (transparent corners). |
| `dynamicIsland` | bool | `null` | Draw the hardware cut-out: the Dynamic Island pill (narrower on the iPhone 18 Pro family), or the round camera hole of `iphone-duo`. Default: drawn only with `frame` or `roundedCorners`, because a real screenshot does not contain the cut-out. `iphone-duo-inner` has no visible cut-out: nothing is drawn there. |

By default the output is exactly the screen, a plain rectangle like a real
screenshot: 402x874 pt rasterized at 3x = 1206x2622 px for the default device.

## Devices

| id | Points | Pixels (@3x) |
|---|---|---|
| `iphone-17-pro` (default) | 402 x 874 | 1206 x 2622 |
| `iphone-18-pro` | 402 x 874 | 1206 x 2622 |
| `iphone-18-pro-max` | 440 x 956 | 1320 x 2868 |
| `iphone-duo` (cover display; layout approximate) | 466 x 678 | 1398 x 2034 |
| `iphone-duo-inner` (inner display, upright; point size inferred, layout approximate) | 669 x 951 | 2007 x 2853 |
| `iphone-17-pro-max` | 440 x 956 | 1320 x 2868 |
| `iphone-air` | 420 x 912 | 1260 x 2736 |
| `iphone-17` | 402 x 874 | 1206 x 2622 |
| `iphone-16` | 393 x 852 | 1179 x 2556 |
| `iphone-16-plus` | 430 x 932 | 1290 x 2796 |
| `iphone-16-pro` | 402 x 874 | 1206 x 2622 |
| `iphone-16-pro-max` | 440 x 956 | 1320 x 2868 |
| `iphone-15-pro` | 393 x 852 | 1179 x 2556 |

Every device has a 4-column x 6-row grid plus the dock.

**iPhone 18 family** (sources and the status of every number:
[`METRICS.md`](https://github.com/juanluisrto/springshot/blob/main/docs/METRICS.md#9-iphone-18-family)):

* `iphone-18-pro` and `iphone-18-pro-max` have the screens of `iphone-17-pro`
  and `iphone-17-pro-max`: the same pixels, grid, widgets and dock in every
  mode. A plain screenshot of the same scene is the same picture. Only the
  Dynamic Island differs, and it is drawn only with `frame`,
  `roundedCorners` or `dynamicIsland`: 96 x 36.67 pt instead of 125.67 x
  36.67. The 96 pt is an estimate (Apple says "smaller" and gives no size:
  `"islandEstimated": true` in `springshot list devices --json`); the status
  bar stays where it is on the 17 Pro.
* `iphone-duo` is the **cover (outer) display** of the iPhone Duo, closed.
  The screen size is published; the Home Screen geometry is not, so this
  layout is an approximation (`"provisional": true` in
  `springshot list devices --json`). It follows what Apple describes: the
  camera in the top-right corner, the status bar and the Dock on the right
  side. The engine reserves an 84 pt column on the right edge for them (the
  time, then signal and Wi-Fi, then the battery, stacked under the camera;
  a vertical Dock of four 50 pt icons at the bottom of the column) and lays
  the 4 x 6 grid out in the 382 pt to its left, with the Search pill or the
  page dots centred under the grid. Scenes need no change: `dock` still takes
  up to four apps and `items` flow as on any other device. The display's
  corners are 8 pt on the hinge (left) side and 59 pt on the right; `frame`
  draws a bezel of that shape with one side button.
* `iphone-duo-inner` is the **inner (folding) display** of the iPhone Duo,
  open and held upright. Apple publishes the panel (1878 x 2670 px) and an
  App Store screenshot size of 2007 x 2853 px; the 669 x 951 pt size is
  inferred from that screenshot size, and nothing about this display's Home
  Screen is published, so this is an approximation too (`"provisional":
  true`). The engine draws one page the way the 440 x 956 class
  (`iphone-18-pro-max`) lays it out, centred on the wider screen: the same
  icons, widgets, Dock and Search pill, with 114.5 pt of wallpaper on each
  side, the time and the battery near the corners, and no cut-out (the
  camera is under the display). `frame` draws a bezel without buttons.
* Not devices: the open Duo in its landscape pose, where Apple shows two Home
  Screen pages side by side with Today View (one scene describes one page),
  and the rumoured iPhone 18, 18e and Air 2 (nothing about their screens is
  published).
* The default device stays `iphone-17-pro`. `iphone-18-pro` gives the same
  1206 x 2622 px screenshot.

## Icons

The two iOS Home Screen icon sizes and the icon appearance, as in the
"Customize" sheet (Small / Large, Light / Dark / Automatic / Tinted).

```json
{ "icons": { "size": "large", "appearance": "dark" } }
```

| Field | Type | Default | Meaning |
|---|---|---|---|
| `size` | `"regular"` \| `"large"` | `"regular"` | `regular`: normal icons with a label under each app and widget. `large`: bigger icons and **no labels**. `"small"` is accepted for `regular`. |
| `appearance` | `"light"` \| `"dark"` \| `"auto"` \| `"tinted"` | `"light"` | Which variant of each app icon is drawn. `auto` = `dark` when the scene `appearance` is `"dark"`, else `light`. |
| `tint` | `#rrggbb` | `"#4f8cff"` | Tint colour, only used by `"tinted"`. A bad colour falls back to the default with a warning. A colour too dark to read on the dark tiles (luma below 0.42, e.g. `#5e2ca5`) is lightened with the same hue and saturation, with a warning: iOS only offers hue and saturation. |

A bare string is shorthand: `"icons": "large"` (or `"regular"`) sets the size,
`"dark"` / `"light"` / `"auto"` / `"tinted"` the appearance, and `"#ff9f0a"`
means tinted with that colour. Any other string is an error. Without the
field every scene renders exactly as before.

**Large mode** (`size: "large"`) is a different layout, still 4 columns x 6
rows and a 4-app dock, with no labels under apps or widgets (`labels` has no
effect). Widgets are exact blocks of cells and line up with the icon columns
(small = 2x2 = pitch + icon, square; medium = 4x2; large = 4x4), rows use the
column pitch, and badges keep their regular size (about 25 pt, overhanging the
icon by 10.5 pt). The Search pill and the page dots keep their distance to the
dock top. The geometry depends on `style`, as on iOS:

On `iphone-duo` both rules below apply to the 382 pt page beside the side
column (icons 70.9 pt in `ios26`, 71.25 pt in `ios18`), and the side Dock
keeps its 50 pt icons. On `iphone-duo-inner` they give the Large layout of
the 440 pt class, centred.

* `ios26` (measured on 440x956, `docs/METRICS.md`; other widths scale it):
  icon = 0.1855 x screen width (72.9 / 74.6 / 77.9 / 79.7 / 81.6 pt on 393 /
  402 / 420 / 430 / 440); side margin : gap = 24 : 22, so four columns fill
  the width (pitch 92.5 / 94.6 / 98.8 / 101.2 / 103.5); the first row starts
  6 pt lower than in regular mode; dock 14.3 pt from the sides, 13.6 pt from
  the bottom, icon + 35.5 pt tall, its four icons spread evenly (side padding
  = gap, 14.6 to 17 pt).
* `ios18` (measured on 430x932, refs/01): icon = 1.1875 x the regular icon
  (71.25 / 73.6 / 76 pt on 393 / 402 / 420-440); side margin = gap, as in the
  regular grid (pitch 92.8 / 95.1 / 99.2 / 101.2 / 103.2); the first row
  starts 3 pt higher than in regular mode; frosted dock 14.4 pt from the
  sides, 13 pt from the bottom, icon + 34.3 pt tall, its icons on the grid
  columns.

**Dark icons** (`appearance: "dark"`, or `"auto"` in dark appearance) use the
embedded Dark variant of each icon (`assets/icons/{apple,brands}/<id>.dark.svg`:
dark tile, glyph in the app's colour). The engine-drawn Calendar and Clock
have dark variants (dark tile, red weekday and white day; black dial with
white numerals and hands, or in `ios26` white ticks, numerals and hands on the
dark tile). Apps without a Dark variant keep their light icon,
as third-party apps do on iOS; unknown apps get a dark placeholder tile.

**Tinted icons** (`appearance: "tinted"`, iOS 18 style) start from the same
artwork as dark mode and redraw it in one colour: a near-black tile, and
everything that stands out from the icon's own tile in shades of `tint`. It
applies to every app icon, including `icon` files and host artwork (a light
tile becomes the dark background and its glyph the tinted part; a gradient
tile is treated as tile over its whole range). "Stands out" is measured with
weights that keep saturated dark colours (a red glyph on a dark tile) visible.
Widgets are not tinted.

An item can opt out or in with its own `"iconAppearance"` (same values).
Icon appearance does not change the wallpaper, the glass or the widgets;
those follow the scene `appearance`.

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
| `showPercentage` | bool | `false` | The number inside the battery, iOS style: the body is filled, brighter up to the level and dimmer beyond it, with the digits in the contrast colour. |
| `color` | `"auto"` \| `"light"` \| `"dark"` | `"auto"` | Like `labelColor`, decided from the top 60 pt of the wallpaper: black only when that band is near-white (mean luminance above 0.82). |
| `hidden` | bool | `false` | Draw no status bar. |
| `carrier` | string | none | Accepted, not drawn (Dynamic Island phones show no carrier on the Home Screen). |

On `iphone-duo` the same fields are drawn stacked in the side column: the
time, under it the signal bars with the Wi-Fi glyph (or `network`), under
those the battery. `color: "auto"` is decided from the wallpaper under the
column.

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
| `label` | string | catalog name; the id in Title Case for unknown apps; none for widgets | Text under the icon/widget. `""` hides it. One line, up to the column pitch minus 4 pt wide: a label that is slightly too wide is tightened (letter-spacing, then down to 92 % size) so that e.g. "Google Calendar" shows in full; longer ones are truncated with a single ellipsis character (U+2026). Not drawn in large icons mode. |
| `icon` | string | | Image source (PNG/JPEG/WebP/SVG, square, full-bleed) loaded by the host. The engine applies the icon mask. |
| `badge` | number \| string | none | Red notification badge. `0` and `""` draw nothing. Same size (0.4 x the regular icon, about 25 pt) in regular and large icons mode. |
| `widget` | object | | `{"kind": "...", ...params}`: makes the item a widget. Everything except `kind` is passed to the widget as its params. |
| `size` | `"small"` \| `"medium"` \| `"large"` | `"small"` | Widget size: 2x2, 4x2 or 4x4 cells. |
| `at` | `[column, row]` | flow | Pin the item's top-left cell (0-based). |
| `iconAppearance` | `"light"` \| `"dark"` \| `"auto"` \| `"tinted"` | `icons.appearance` | Icon appearance for this app only. |

Layout: pinned items are placed first; every other item takes the first free
slot in row-major order, so icons fill the cells next to a small widget just
like on iOS. Widgets only start on even columns and even rows. An item that
does not fit (or a pin outside the grid / on top of another pin) is an error
naming the item.

Icon resolution, per app, with light icons: `icon` on the item -> real
artwork from the host (`Assets::load("appicon://<id>")`) -> engine-drawn
dynamic icon (`calendar`, `clock`, from `now`, in the design of the scene
`style`: `ios26` has a title-case weekday and a light full-tile clock face
with ticks and 12/3/6/9; `ios18` capitals and a white dial on black) -> embedded drawn icon
(`assets/icons/`) -> generated placeholder (gradient + initial), with a
warning.

With dark or tinted icons: `icon` on the item -> embedded Dark variant
(`<id>.dark.svg`; for `calendar` / `clock` the engine-drawn dark icon) ->
real artwork from the host (`appicon://<id>`, which is light) -> embedded
light icon -> placeholder on the dark tile, with a warning. Tinted then
recolours whatever was chosen.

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

`Device` has the screen (`width`, `height`, `scale`, `corner_radii` clockwise
from the top-left, the cut-out `island`: its width is 0 and
`Device::has_cutout()` is false on `iphone-duo-inner`), the grid, the widget
sizes, the dock (`dock`, `dock_icon_size`, `Device::dock_layout(ios26, n)`
returns the platter, its radius and the top-left corner of each icon),
`side_column` (the width of the control column on the right edge, 0 except
on `iphone-duo`), `provisional` (the whole layout is an approximation: the
two Duo displays) and `island_estimated` (the size or place of the cut-out
is an estimate: the iPhone 18 Pro family, `iphone-duo`, `iphone-air`).

`springshot_core::devices()` lists the devices with their regular layout,
`large_devices()` (or `Device::large()` / `find_device_for(id, true)`) the
same devices laid out for large icons in the `ios26` style, and
`large_devices_ios18()` (or `Device::large_for(false)`) in the `ios18` style.
`find_device_styled(id, large, ios26)` returns the layout a scene is drawn
with; `Device::regular()` goes back to the regular one. `Scene::icons` is an `Icons { size:
IconSize, appearance: IconAppearance, tint: Option<String> }`.

`Assets::load(src)` receives the scene's `icon` / `src` / wallpaper `image`
strings verbatim, and `appicon://<app-id>` (canonical catalog id) when the
engine looks for real app artwork. Preview without a CLI:

    cargo run -q -p springshot-core --example render -- examples/basic.json out/basic.png [--svg out.svg]
