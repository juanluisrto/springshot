# springshot recipes

Task-oriented, copy-pasteable. Each recipe is a complete scene and the
command that renders it. Save the JSON as `scene.json`, run the command in
the same directory, and read the PNG.

Conventions used below:

* `springshot` is the CLI binary. `npm install -g springshot` puts a prebuilt
  one on your `PATH` (macOS, Linux, Windows; no Rust needed), and
  `npx springshot ...` runs it without installing. Without npm:
  `curl -fsSL https://github.com/juanluisrto/springshot/releases/latest/download/install.sh | sh`.
  From source, with a Rust toolchain:
  `cargo install --locked --git https://github.com/juanluisrto/springshot springshot-cli`.
  [llms.txt](../llms.txt) lists every way to install.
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
springshot render scene.json -o home-18-pro.png --device iphone-18-pro --frame
for d in $(springshot list devices --json | python3 -c 'import json,sys; print(" ".join(x["id"] for x in json.load(sys.stdin)))'); do
  springshot render scene.json -o "home-$d.png" --device "$d"
done
```

Device ids with their point and pixel sizes are in
[devices.json](../data/devices.json) (`springshot list devices`). The
flag wins over the scene.

The iPhone 18 line-up:

* `iphone-18-pro` and `iphone-18-pro-max` have the screens of
  `iphone-17-pro` and `iphone-17-pro-max`: a bare screenshot of the same
  scene is the same picture, pixel for pixel. Only the Dynamic Island is
  narrower, and it is drawn only with `frame`, `roundedCorners` or
  `dynamicIsland`.
* `iphone-duo` is the cover display of the foldable iPhone Duo and
  `iphone-duo-inner` its inner display, held upright. Their Home Screen
  geometry is not published, so both are approximations: `"provisional":
  true` in devices.json, `(layout approximate)` in `springshot list devices`.
  On `iphone-duo` the status bar and the dock (a vertical one) are stacked in
  a column on the right edge and the grid sits to its left; on
  `iphone-duo-inner` the page is centred with wallpaper on both sides. Scenes
  need no change, but pick these two only when the foldable is what you want
  to show: choosing a device by size alone lands you on a layout that does
  not look like a regular iPhone.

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
        "kind": "stat", "title": "Pull-ups", "symbol": "pullup", "tint": "orange",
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

`stat` parameters, all optional (with none, the widget draws demo content).
A `symbol` or `tint` that is not in the list, like any parameter the widget
does not know, is ignored without a warning:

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

## 11. System widgets with your own content

The nine look-alikes of Apple's widgets (`calendar`, `weather`, `clock`,
`batteries`, `fitness`, `reminders`, `stocks`, `music`, `notes`) draw demo
content when they get no parameters. To show your own content, put the
parameters next to `kind`. The date and the time always come from the
scene's `now`, never from a parameter.

```json
{
  "now": "2026-06-09T09:41:00",
  "wallpaper": "glacier",
  "items": [
    {
      "widget": {
        "kind": "calendar", "weekStart": "monday",
        "events": [
          { "title": "Design review", "start": "10:00", "end": "11:00", "color": "purple" },
          { "title": "Lunch with Ines", "time": "13:00", "color": "#34c759" }
        ]
      },
      "size": "medium", "label": "Calendar"
    },
    {
      "widget": { "kind": "clock", "code": "TYO", "offsetHours": 7, "accent": "orange" },
      "size": "small", "label": "Clock"
    },
    {
      "widget": {
        "kind": "reminders", "list": "Groceries", "color": "orange", "count": 5,
        "items": ["Oat milk", "Lemons", { "title": "Sourdough" }, { "title": "Eggs", "done": true }]
      },
      "size": "small", "label": "Reminders"
    },
    {
      "widget": {
        "kind": "notes", "folder": "Trips",
        "notes": [{ "title": "Lisbon in May", "snippet": "Book the tram tour, pack the good camera.", "date": "Monday" }]
      },
      "size": "small", "label": "Notes"
    },
    "photos", "camera", "maps", "settings"
  ],
  "dock": ["phone", "safari", "messages", "mail"]
}
```

```sh
springshot render scene.json -o home.png
```

Stocks, Music, Fitness and Batteries, in dark appearance:

```json
{
  "appearance": "dark",
  "wallpaper": "midnight",
  "items": [
    {
      "widget": {
        "kind": "stocks",
        "symbols": [
          "AAPL",
          { "symbol": "ACME", "name": "Acme Corp.", "price": 84.2, "changePercent": -1.8 },
          { "symbol": "FERN", "name": "Fernway", "price": 12.4, "change": 0.6, "points": [11.8, 11.9, 11.7, 12.1, 12.0, 12.4] }
        ]
      },
      "size": "medium", "label": "Stocks"
    },
    {
      "widget": {
        "kind": "music", "title": "Slow Tide", "artist": "Marlowe", "colors": ["#ff9a8b", "#6a5af9"], "playing": true,
        "recent": [{ "title": "Night Drive", "artist": "Neon Harbor", "colors": ["#0a84ff", "#30d158"] }]
      },
      "size": "medium", "label": "Music"
    },
    {
      "widget": {
        "kind": "fitness",
        "move": { "value": 410, "goal": 600 }, "exercise": { "value": 22, "goal": 30 }, "stand": { "value": 9, "goal": 12 }
      },
      "size": "small", "label": "Fitness"
    },
    {
      "widget": {
        "kind": "batteries",
        "devices": [
          { "kind": "iphone", "level": 76 },
          { "kind": "watch", "level": 41, "charging": true },
          { "kind": "airpods", "level": 100 }
        ]
      },
      "size": "small", "label": "Batteries"
    }
  ],
  "dock": ["phone", "safari", "messages", "mail"]
}
```

```sh
springshot render scene.json -o home.png
```

A larger size shows more of the same data: the large Weather widget adds the
hourly row (medium has it too) and the daily list; a medium or large Clock is
a world clock.

```json
{
  "now": "2026-06-09T09:41:00",
  "wallpaper": "ocean",
  "items": [
    {
      "widget": {
        "kind": "weather", "city": "Madrid", "temp": 31,
        "condition": "partly-cloudy", "conditionText": "Mostly Sunny", "high": 33, "low": 19,
        "hourly": [
          { "time": "Now", "temp": 31 }, { "time": "11AM", "temp": 32 }, { "time": "12PM", "temp": 33 },
          { "time": "1PM", "temp": 33, "condition": "sunny" }, { "time": "2PM", "temp": 32, "condition": "cloudy" },
          { "time": "3PM", "temp": 30, "condition": "storm" }
        ],
        "daily": [
          { "day": "Today", "high": 33, "low": 19 }, { "day": "Wed", "high": 34, "low": 20, "condition": "sunny" },
          { "day": "Thu", "high": 29, "low": 18, "condition": "rain" }, { "day": "Fri", "high": 27, "low": 16, "condition": "cloudy" },
          { "day": "Sat", "high": 30, "low": 17, "condition": "sunny" }
        ]
      },
      "size": "large", "label": "Weather"
    },
    {
      "widget": {
        "kind": "clock",
        "cities": [
          { "city": "Madrid", "offsetHours": 0 }, { "city": "New York", "offsetHours": -6 },
          { "city": "Tokyo", "offsetHours": 7 }, { "city": "Sydney", "offsetHours": 8 }
        ]
      },
      "size": "medium", "label": "Clock"
    }
  ],
  "dock": ["phone", "safari", "messages", "mail"]
}
```

```sh
springshot render scene.json -o home.png
```

The parameters of each kind, all optional. **A parameter that is not in
these tables is ignored without a warning**: `"location": "Madrid"` on
`weather` draws the default "Cupertino". Neither the engine nor the JSON
Schema checks widget parameters, so copy the names from here and look at the
PNG. A colour is a name (`red`, `orange`, `yellow`, `green`, `mint`, `teal`,
`cyan`, `blue`, `indigo`, `purple`, `pink`, `brown`, `grey`) or `#rrggbb`.
Every kind works at every size; a size draws what it has room for.

### `weather`

| Parameter | Meaning |
|---|---|
| `city` | The place name. Default "Cupertino". |
| `temp` | The current temperature, a number. Default 72. |
| `high`, `low` | The "H:33° L:19°" line. Default: made up around `temp`. |
| `condition` | The symbol and the sky colour: `sunny`, `partly-cloudy`, `cloudy`, `rain`, `snow`, `storm` or `night-clear`. Default `sunny`, or `night-clear` when `now` is between 20:00 and 06:00. |
| `conditionText` | The words next to the symbol. Default: from `condition` ("Partly Cloudy"). |
| `hourly` | Medium and large: up to 6 of `{"time": "1PM", "temp": 33, "condition": "sunny"}` (`condition` is optional). Default: made up from `temp`. |
| `daily` | Large: up to 5 of `{"day": "Wed", "high": 34, "low": 20, "condition": "sunny"}` (`condition` is optional). Default: made up from `high` and `low`. |

Temperatures are drawn as given, with a degree sign and no unit letter:
nothing is converted. `"unit": "c"` only narrows the made-up values (the
default `high` / `low` and forecasts) to a Celsius-sized range.

### `calendar`

The weekday, the day number and the month grid come from `now`.

| Parameter | Meaning |
|---|---|
| `events` | An array of `{"title": "Design review", "start": "10:00", "end": "11:00", "color": "purple"}`. `"time"` replaces `start` / `end` with any text; with none of the three the line reads "all-day". A bare string is a title alone. Small and medium draw the first 2, large the first 4. Leave the key out for a sample day; `[]` draws "No events today". |
| `weekStart` | `"monday"` starts the month grid (medium and large) on Monday. Default: Sunday. |

### `clock`

| Parameter | Meaning |
|---|---|
| `offsetHours` | Small: hours added to the scene's `now`, so with `now` at 09:41, `7` shows 16:41. Default 0. |
| `code` | Small: the letters on the dial, up to three. Instead of it, `"city": "Tokyo"` uses the first three letters of the name. Default "CUP". |
| `accent` | The colour of the second hand. Default red. |
| `cities` | Medium and large: up to 4 of `{"city": "Tokyo", "offsetHours": 7}`, one dial each with the name, Today / Tomorrow / Yesterday and the offset. Default: Cupertino, New York, London, Tokyo. Small ignores it. |

### `batteries`

| Parameter | Meaning |
|---|---|
| `devices` | Up to 4 of `{"kind": "watch", "level": 41, "charging": true}`. `kind` picks the glyph: `iphone`, `watch`, `airpods`, `case` or `ipad`. `level` is a percentage from 0 to 100. `"name"` replaces the device name, which only large draws. A single device on small is drawn with a big percentage. Default: four sample devices. |

### `fitness`

| Parameter | Meaning |
|---|---|
| `move`, `exercise`, `stand` | Each `{"value": 410, "goal": 600}`: kilocalories, minutes and hours. A ring is full once `value` reaches `goal`. Defaults: 320 of 500, 18 of 30, 7 of 12. |

### `reminders`

| Parameter | Meaning |
|---|---|
| `list` | The list name. Default "Reminders". |
| `color` | The colour of the name and the list icon. Default blue. |
| `items` | Strings, or `{"title": "Eggs", "done": true}`; a done item is not drawn. Small draws about 3, medium 4, large 7. Leave the key out for sample items. |
| `count` | The big number. Default: the number of open items. |

### `stocks`

Always dark, like the app.

| Parameter | Meaning |
|---|---|
| `symbols` | An array; small draws the first entry, medium 3, large 6. An entry is a ticker string (`AAPL`, `^DJI`, `TSLA`, `GOOGL`, `AMZN` and `MSFT` come with a name and a sample quote) or `{"symbol": "ACME", "name": "Acme Corp.", "price": 84.2, "changePercent": -1.8}`. `"change"`, in currency, can stand in for `changePercent`. `"points"` (2 or more numbers) is the sparkline; without it one is made up that ends where the change says. |

### `music`

| Parameter | Meaning |
|---|---|
| `title`, `artist` | The main track. |
| `colors` | Two colours for its artwork, which is a drawn gradient: no cover picture is loaded. |
| `playing` | `true` makes the caption "NOW PLAYING". Default: "RECENTLY PLAYED". |
| `recent` | Medium and large: the small tiles, each `{"title": ..., "artist": ..., "colors": [...]}`. Medium draws 4 tiles without text, large 8 with their titles; missing ones are made up. |

### `notes`

| Parameter | Meaning |
|---|---|
| `folder` | The header text. Default "Notes". |
| `notes` | An array of `{"title": ..., "snippet": ..., "date": ...}`; `date` is free text ("Monday", "9:12 AM"). Small draws the first note, medium 2, large about 6. Default: sample notes. |

Iterate on one widget without a scene:
`springshot widget weather --size large --params '{"city":"Madrid","temp":31}' -o widget.png`.

## 12. Page dots, a pinned widget, SVG output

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

## 13. From JavaScript, without the CLI (WebAssembly)

The same engine runs in the browser and in Node. The module is published
with the site at `playground/pkg/`; in the repository it is
`web/playground/pkg/`.

```js
import init, { render_png, check } from "https://www.juanluis.me/springshot/playground/pkg/springshot_wasm.js";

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
* A widget parameter the kind does not have (`"location"` or
  `"temperature"` on `weather`), or a value it does not know (`"condition":
  "foggy"`, `"symbol": "rocket"` or `"tint": "magenta"` on `stat`): ignored
  without a warning, and the default is drawn. Nothing checks widget
  parameters, not even the schema. Use the names in recipes 10 and 11.
* Choosing `iphone-duo` or `iphone-duo-inner` for their size: they are the
  foldable's two displays, with an approximate layout (recipe 9).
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
