# springshot recipes

Task-oriented, copy-pasteable. Each recipe is a complete scene and the
command that renders it. Save the JSON as `scene.json`, run the command in
the same directory, and read the PNG.

Conventions used below:

* `springshot` is the CLI binary. Build it once with a stable Rust toolchain:
  `git clone https://github.com/juanluisrto/springshot && cd springshot && cargo build --release -p springshot-cli`,
  then use `target/release/springshot`.
* A scene is ONE JSON object describing ONE Home Screen page. Every field is
  optional. Field reference: [scene.md](scene.md). JSON Schema:
  [scene.schema.json](../schema/scene.schema.json). Flags and exit
  codes: [cli.md](cli.md).
* Success is exit code 0 and nothing on stderr. A `warning:` line on stderr
  means something was replaced by a placeholder: the PNG is written, but fix
  the scene. Always read stderr.
* The output is the bare screen at 3x the device's point size, exactly like
  a real screenshot. Pixel sizes per device are in
  [devices.json](../data/devices.json).
* `my-icon.png`, `my-widget.png` and `photo.jpg` stand for your own files,
  next to `scene.json`. Nothing at hand? Sample files are in `../examples/assets/`:
  [fernway-icon.svg](../examples/assets/fernway-icon.svg),
  [fernway-widget-medium.svg](../examples/assets/fernway-widget-medium.svg),
  [oeschinen-lake.jpg](../examples/assets/oeschinen-lake.jpg).

Every scene and command on this page is run by `tools/check-recipes.sh` in
the repository, and every scene is validated against the schema by
`tools/check-schema.sh`.

## 1. The smallest useful scene

`{}` is valid (an empty page). Apps are named by id and flow into the
4-column x 6-row grid in order; the dock takes up to 4.

```json
{
  "items": ["photos", "camera", "maps", "weather", "notes", "reminders"],
  "dock": ["phone", "safari", "messages", "music"]
}
```

```sh
springshot render scene.json -o home.png
```

App ids are in [apps.json](../data/apps.json) (`springshot list apps`).
A scene can also come from a pipe: `echo '{"items":["mail"]}' | springshot render - -o home.png`.

## 2. My app icon and my widget on a Home Screen

Give the app item your `icon` file and a `label`; place a picture of your
widget with the `image` widget kind. springshot applies the icon mask, the
widget corner shape, the shadow and the labels.

```json
{
  "wallpaper": "aurora",
  "items": [
    { "widget": { "kind": "image", "src": "my-widget.png" }, "size": "medium", "label": "My App" },
    { "app": "my-app", "label": "My App", "icon": "my-icon.png", "badge": 2 },
    "photos", "camera", "maps",
    "weather", "notes", "reminders", "settings"
  ],
  "dock": ["phone", "safari", "messages", "music"]
}
```

```sh
springshot render scene.json -o home.png
```

* `icon`: a square, full-bleed PNG, JPEG, WebP or SVG (your 1024 px App Store
  icon). Do not round the corners yourself.
* `"app"` is any id you like when you bring an `icon`; it does not have to be
  in the catalog.
* Widget picture: `"size"` is `small` (2x2 cells, square), `medium` (4x2,
  about 2.1 : 1) or `large` (4x4, about 0.96 : 1). The exact point sizes per
  device are `widgetSmall` / `widgetMedium` / `widgetLarge` in
  [devices.json](../data/devices.json); export at 3x. The picture is
  scaled to fill and cropped (`"fit": "cover"`); use `"fit": "contain"` with a
  `"background": "#hex"` to letterbox instead.
* Preview only the widget: `springshot widget image --size medium --params '{"src":"my-widget.png"}' -o widget.png`

## 3. Dark mode with dark icons

Two separate settings, as on iOS: `appearance` darkens the widgets, the dock
and the glass; `icons.appearance` picks the icon artwork. Dark `appearance`
alone leaves the icons light.

```json
{
  "appearance": "dark",
  "icons": { "appearance": "dark" },
  "wallpaper": "midnight",
  "items": [
    { "widget": { "kind": "weather" }, "size": "small", "label": "Weather" },
    { "widget": { "kind": "calendar" }, "size": "small", "label": "Calendar" },
    "photos", "camera", "maps", "clock",
    "notes", "reminders", "music", "settings"
  ],
  "dock": ["phone", "safari", "messages", "mail"]
}
```

```sh
springshot render scene.json -o home.png
```

`"icons": { "appearance": "auto" }` follows `appearance` (dark icons when
dark). From flags, on any scene: `--appearance dark --icons dark --wallpaper midnight`.

## 4. Large icons without labels

`"size": "large"` is the iOS "Large" icon mode: bigger icons and no labels
under apps or widgets. The grid is still 4 x 6.

```json
{
  "icons": { "size": "large" },
  "wallpaper": "ocean",
  "items": [
    "photos", "camera", "maps", "weather",
    "notes", "reminders", "clock", "calendar",
    "music", "podcasts", "app-store", "settings"
  ],
  "dock": ["phone", "safari", "messages", "mail"]
}
```

```sh
springshot render scene.json -o home.png
```

To keep the regular size and only drop the labels, use `"labels": false`
instead. Flags: `--icon-size large`, `--no-labels`.

## 5. Tinted icons

Every icon in one colour on dark tiles (the iOS 18 "Tinted" look). Use it
with dark appearance.

```json
{
  "appearance": "dark",
  "icons": { "appearance": "tinted", "tint": "#ff9500" },
  "wallpaper": "graphite",
  "items": [
    "photos", "camera", "maps", "weather",
    "notes", "reminders", "clock", "calendar",
    "whatsapp", "instagram", "spotify", "youtube"
  ],
  "dock": ["phone", "safari", "messages", "mail"]
}
```

```sh
springshot render scene.json -o home.png
```

`tint` is a `#rrggbb` colour; a very dark one is lightened with a warning.
Flag: `--tint ff9500` (implies `--icons tinted`).

## 6. Photo wallpaper with blur

`image` is your picture, scaled to fill the screen. `blur` is a Gaussian
blur in points (like the iOS wallpaper "Blur" option), `dim` a black overlay
from 0 to 1 that pushes a busy photo back behind the icons.

```json
{
  "wallpaper": { "image": "photo.jpg", "blur": 12, "dim": 0.2 },
  "items": [
    { "app": "photos", "at": [0, 4] }, { "app": "camera", "at": [1, 4] },
    { "app": "maps", "at": [2, 4] }, { "app": "weather", "at": [3, 4] },
    { "app": "notes", "at": [0, 5] }, { "app": "music", "at": [1, 5] },
    { "app": "clock", "at": [2, 5] }, { "app": "settings", "at": [3, 5] }
  ],
  "dock": ["phone", "safari", "messages", "mail"]
}
```

```sh
springshot render scene.json -o home.png
```

`"at": [column, row]` (0-based) pins icons to the lower rows so the photo
stays visible. Label and status bar colours adapt to the wallpaper; force
them with `"labelColor"` and `"statusBar": {"color": ...}` (`light` or
`dark`). Other wallpaper forms: `"aurora"` (a preset from
[wallpapers.json](../data/wallpapers.json)), `"#1c1c1e"` (a colour),
`{"gradient": {"stops": ["#ff9a8b", "#6a5af9"], "angle": 180}}`. Flags on any
scene: `--wallpaper photo.jpg --wallpaper-blur 12 --wallpaper-dim 0.2` (the
flag's path is relative to the working directory).

## 7. Status bar: time, battery, Wi-Fi, 5G

On Wi-Fi at 12:30, charging at 35 % with the number shown:

```json
{
  "statusBar": {
    "time": "12:30",
    "battery": 0.35, "charging": true, "showPercentage": true,
    "signal": 3, "wifi": 2
  },
  "items": ["photos", "camera", "maps", "weather"],
  "dock": ["phone", "safari", "messages", "music"]
}
```

```sh
springshot render scene.json -o home.png
```

On 5G in the evening, 24-hour clock, low battery. `network` is drawn in
place of the Wi-Fi symbol, so `wifi` must be 0:

```json
{
  "now": "2026-06-09T21:41:00",
  "statusBar": { "hour24": true, "wifi": 0, "network": "5G", "signal": 4, "battery": 0.15 },
  "items": ["photos", "camera", "maps", "weather"],
  "dock": ["phone", "safari", "messages", "music"]
}
```

```sh
springshot render scene.json -o home.png
```

* `battery` is a fraction from 0 to 1, not a percentage. 0.2 or less is red.
* `now` (`YYYY-MM-DDTHH:MM[:SS]`) moves the clock, the Calendar and Clock
  icons and the widgets together; `time` replaces only the status bar text.
* The same from flags: `--time 12:30 --battery 35 --charging --battery-percentage --signal 3 --wifi 2`,
  or `--now 2026-06-09T21:41 --hour24 --network 5G --battery 15`.

## 8. Device frame

`"frame": true` draws a generic black bezel around the screen on a
transparent canvas (and the Dynamic Island, which a bare screenshot does not
have). A colour name or `#hex` picks the bezel colour.

```json
{
  "frame": "natural",
  "wallpaper": "sunrise",
  "items": [
    { "widget": { "kind": "calendar" }, "size": "small", "label": "Calendar" },
    "photos", "camera", "maps", "weather"
  ],
  "dock": ["phone", "safari", "messages", "music"]
}
```

```sh
springshot render scene.json -o home.png
```

Frame colours: `black`, `silver`, `natural`, `gold`, `blue`, `orange`,
`pink`, `green`, or `#hex`. Flag: `--frame` or `--frame=silver`. For rounded
screen corners without a bezel use `"roundedCorners": true`.

## 9. Render for another device

`device` is a scene field and a flag. The scene never holds coordinates, so
the same scene renders on every device.

```json
{
  "device": "iphone-16",
  "wallpaper": "lilac",
  "items": [
    { "widget": { "kind": "weather" }, "size": "medium", "label": "Weather" },
    "photos", "camera", "maps", "notes"
  ],
  "dock": ["phone", "safari", "messages", "music"]
}
```

```sh
springshot render scene.json -o home.png
springshot render scene.json -o home-plus.png --device iphone-16-plus
for d in $(springshot list devices --json | python3 -c 'import json,sys; print(" ".join(x["id"] for x in json.load(sys.stdin)))'); do
  springshot render scene.json -o "home-$d.png" --device "$d"
done
```

Device ids with their point and pixel sizes are in
[devices.json](../data/devices.json) (`springshot list devices`). The
flag wins over the scene.

## 10. A tracker widget from data (`stat`)

The generic `stat` widget draws a counter card from plain data: a value
over a goal, a progress bar, a week chart and buttons. Use it to mock up a
third-party widget, or one you have not built yet.

```json
{
  "wallpaper": "meadow",
  "items": [
    {
      "widget": {
        "kind": "stat", "title": "Pull-ups", "symbol": "pullup", "tint": "green",
        "value": 27, "goal": 50, "caption": "23 to go today",
        "chart": { "type": "bars", "days": [0, 26, 34, 50, 0, 42, 27] },
        "buttons": ["<", "+6", "+10", { "type": "stepper", "label": "+7" }]
      },
      "size": "medium", "label": "Tracker"
    },
    {
      "widget": {
        "kind": "stat", "title": "Water", "symbol": "drop", "tint": "blue",
        "value": 5, "goal": 8, "unit": "glasses",
        "buttons": [{ "type": "stepper", "label": "+1" }]
      },
      "size": "small", "label": "Tracker"
    },
    {
      "widget": {
        "kind": "stat", "title": "Reading", "symbol": "book", "tint": "purple",
        "value": 15, "goal": 30, "unit": "min"
      },
      "size": "small", "label": "Tracker"
    },
    "health", "fitness", "notes", "settings"
  ],
  "dock": ["phone", "safari", "messages", "music"]
}
```

```sh
springshot render scene.json -o home.png
```

`stat` parameters, all optional (with none, the widget draws demo content):

| Param | Meaning |
|---|---|
| `title`, `symbol`, `tint` | Header text; a symbol (`figure`, `pullup`, `person`, `drop`, `book`, `dumbbell`, `flame`, `star`, `heart`, `check`, `moon`, `cup`, `bolt`, `leaf`, `coin`, `pencil`, `run`, `bed`, `plus`, `minus`, `circle`, `clock`, `calendar`); a colour (`green`, `blue`, `purple`, `red`, `orange`, `yellow`, `teal`, `pink`, `grey`, `indigo`, `mint`, `cyan`, `brown` or `#rrggbb`). |
| `value`, `goal`, `unit`, `caption` | The number, its target, a unit after it, a line of small text. |
| `progress` | 0 to 1. Default `value / goal`. |
| `chart` | `{"type": "bars", "days": [numbers]}` or `{"type": "squares", "days": [[shades per day]]}` with shades `"dark"`, `"base"`, `"light"`. Medium and large only. |
| `buttons` | 1 to 4 of: `"+6"` (text), `"<"` (back), `{"type": "stepper", "label": "+1"}`, `{"label": "Boxing", "dot": "dark"}`. |
| `heatmap`, `history` | Large only: `"heatmap": true` and `"history": [{"label", "detail", "value"}]`. |

The other generic kinds work the same way: `list` (`title`, `rows`: strings
or `{text, value, done}`), `text` (`eyebrow`, `text`, `footnote`,
`background`), `countdown` (`title`, `date`, `start`, `style`: `bar` or
`ring`), `ring` (`rings`: 1 to 3 of `{label, value, goal, unit, tint}`). See
[home-planner.json](../examples/home-planner.json) and
[home-tracker.json](../examples/home-tracker.json). Iterate on
one widget without a scene: `springshot widget stat --size medium --params '{"title":"Steps","value":8200,"goal":10000}' -o widget.png`.

## 11. Page dots, a pinned widget, SVG output

```json
{
  "pageIndicator": "dots", "pages": 3, "currentPage": 1,
  "wallpaper": { "gradient": { "stops": ["#ff9a8b", "#6a5af9"], "angle": 180 } },
  "items": [
    { "widget": { "kind": "music" }, "size": "medium", "label": "Music", "at": [0, 4] },
    "photos", "camera", "maps", "weather"
  ],
  "dock": ["phone", "safari", "messages", "music"]
}
```

```sh
springshot render scene.json -o home.png --svg home.svg --flatten-text
```

`pageIndicator` is `search` (default, the Search pill), `dots` or `none`.
`--svg` writes the vector document the PNG is made from; `--flatten-text`
turns its text into paths so it looks the same in any viewer.

## 12. From JavaScript, without the CLI (WebAssembly)

The same engine runs in the browser and in Node. The module is published
with the site at `playground/pkg/`; in the repository it is
`web/playground/pkg/`.

```js
import init, { render_png, check } from "https://juanluisrto.github.io/springshot/playground/pkg/springshot_wasm.js";

await init(); // Node: await init({ module_or_path: fs.readFileSync("web/playground/pkg/springshot_wasm_bg.wasm") })

const scene = JSON.stringify({
  items: ["photos", "camera", { app: "my-app", label: "My App", icon: "my-icon.png" }],
  dock: ["phone", "safari", "messages", "music"],
});
// Files are passed by name; there is no file system.
const assets = { "my-icon.png": new Uint8Array(await (await fetch("my-icon.png")).arrayBuffer()) };

const { warnings } = check(scene, assets);   // { width, height, scale, warnings } without rasterizing; throws on an invalid scene
const png = render_png(scene, assets);       // Uint8Array, PNG at the device scale
```

Also exported: `render_svg(scene, assets, flattenText)`,
`render(scene, assets, scale?)` (returns `{ png, width, height, scale,
pixelWidth, pixelHeight, warnings }`) and `info()` (a JSON string with the
devices, wallpapers, apps and widget kinds of the build). `assets` is `null`,
a plain object or a `Map` of name to bytes.

## Common mistakes

**An app id that is not in the catalog.** It renders, as a gradient
placeholder with the initial, and warns. Use an id from
[apps.json](../data/apps.json), or bring an `icon` (recipe 2).

<!-- expect: exit 0, stderr: no icon for app "my-cool-app" -->
```json
{ "items": ["photos", "my-cool-app"] }
```

**Widgets start on even columns and even rows.** A flowing widget takes the
first free block whose top-left cell has an even column (0 or 2) and an even
row (0, 2 or 4); apps fill the cells around it. So a small widget after one
app lands in columns 2-3, not 1-2, and a medium or large widget after a few
apps starts on the next even row while later apps fill the gap above it.
Put widgets first, or pin with `"at"`.

**Six rows only: 24 cells.** An app is 1 cell, a small widget 4, a medium
widget 8, a large widget 16. What does not fit is an error (exit 4), not a
second page: a scene is one page. Here nine apps use rows 0 to 2, so the
large widget would have to start on row 4 and needs four rows:

<!-- expect: exit 4, stderr: does not fit -->
```json
{
  "items": [
    "photos", "camera", "maps", "weather",
    "notes", "reminders", "clock", "calendar",
    "music",
    { "widget": { "kind": "calendar" }, "size": "large" }
  ]
}
```

**Files are resolved relative to the scene file**, not the working
directory (`icon`, widget `src`, wallpaper `image`). For a scene read from
stdin it is the working directory. The `--wallpaper <file>` flag is relative
to the working directory. A file that is not found is a warning and a
placeholder, never an error:

<!-- expect: exit 0, stderr: not found -->
```json
{ "items": [{ "widget": { "kind": "image", "src": "no-such-file.png" }, "size": "small" }] }
```

**Apple's apps always show the drawn icons.** `springshot icons fetch`
downloads real App Store artwork for third-party apps only; artwork in the
icon cache is ignored for Apple's own apps (Mail, Music, Calendar, ...). To
replace one, set `icon` on the item or pass `--icons-dir`.

**More things that render without an error but are wrong:**

* `"battery": 80`. It is a fraction: `0.8`.
* `"appearance": "dark"` and expecting dark icons. Add `"icons": {"appearance": "dark"}` or `"auto"`.
* `"network": "5G"` without `"wifi": 0`: the Wi-Fi symbol is drawn instead.
* Labels with `"icons": {"size": "large"}`: large icons never have labels.
* A fifth dock entry, or a widget in the dock: skipped with a warning.
* A misspelt key (`"wallpapr"`, `"statusbar"`): the engine ignores unknown
  keys silently. Keys are camelCase. Validate against
  [scene.schema.json](../schema/scene.schema.json), which rejects them.
* An unknown wallpaper preset, widget kind or frame colour: default
  wallpaper, placeholder card or black bezel.
* Emoji in a label or widget text: there is no colour emoji font; they do
  not render.
* Expecting a Dynamic Island or rounded corners in the bare output: a real
  screenshot has neither. Use `frame` or `roundedCorners`.
* More than one page, folders, the Lock Screen, iPad, landscape: not
  supported.

**An invalid scene is exit 3** (bad JSON, a wrong type, an unknown `device`,
an unknown enum value); the message ends with `at line N column M`. Exit 4
is a layout failure, exit 5 an unreadable or unwritable file, exit 2 a bad
flag.
