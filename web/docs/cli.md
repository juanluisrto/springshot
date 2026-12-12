<!-- Generated from docs/CLI.md by tools/build-site-data.sh. Edit the source, not this copy. -->
# The `springshot` command

`springshot` renders an iOS Home Screen from a JSON scene to PNG (and SVG).
No simulator, no browser, no network unless you ask for it.

    npm install -g springshot                    # a prebuilt binary; the other ways are in INSTALL.md
    springshot render examples/basic.json -o home.png

[`INSTALL.md`](https://github.com/juanluisrto/springshot/blob/main/docs/INSTALL.md) lists every way to install it (npm, an install
script, a plain download, cargo). In a clone of the repository,
`cargo build --release -p springshot-cli` builds `target/release/springshot`;
the `examples/` paths on this page are files of the repository.

The scene format is described in [`SCENE.md`](scene.md).

| Command | What it does |
|---|---|
| [`render`](#springshot-render) | scene JSON -> PNG and/or SVG |
| [`icons fetch`](#springshot-icons-fetch) | download real App Store icons into the icon cache |
| [`icons dirs`](#springshot-icons-dirs) | print where real icons are looked for |
| [`list`](#springshot-list) | apps, devices, wallpapers, widgets the renderer knows |
| [`widget`](#springshot-widget) | one widget on a neutral backdrop |

Exit codes:

| Code | Meaning |
|---|---|
| 0 | ok |
| 1 | `icons fetch`: at least one icon could not be fetched |
| 2 | usage error (bad flag, unknown device/preset/widget kind on the command line, a `--country` that is not an App Store storefront) |
| 3 | invalid scene (bad JSON, unknown field value, unknown device in the scene, bad widget parameters). The message ends with the place in the scene file, `at line N column M`: at or just after the offending value (after the closing `}` when that value is the last one of its object). |
| 4 | render failure (for example an item that does not fit on the page) |
| 5 | I/O error (scene not readable, output not writable, font directory missing) |

Errors go to stderr as `error: ...`, warnings as `warning: ...`. A warning
never changes the exit code: an unknown app or a missing image is drawn as a
placeholder and reported.

Output on stdout can be piped into a command that stops reading early
(`springshot list apps | head -3`): a closed pipe ends the command quietly
with exit 0.

## `springshot render`

    springshot render <scene.json|-> -o <out.png> [--svg <out.svg>] [--flatten-text]
        [--device <id>] [--appearance light|dark] [--style ios26|ios18]
        [--now <ISO>] [--frame[=<color>]]
        [--wallpaper <preset|#hex|image>] [--wallpaper-blur <PT>] [--wallpaper-dim <0..1>]
        [--icons light|dark|auto|tinted] [--icon-size regular|large] [--tint <#hex>] [--no-labels]
        [--time <TEXT>] [--hour24] [--battery <LEVEL>] [--charging] [--battery-percentage]
        [--signal <0..4>] [--wifi <0..3>] [--network <TEXT>]
        [--font-dir <DIR>]... [--icons-dir <DIR>] [--allow-net]

| Option | |
|---|---|
| `<scene>` | Scene file, or `-` to read the scene from stdin. UTF-8; a byte order mark is accepted, and so is UTF-16 with one, which is what `echo '{...}' > scene.json` writes in Windows PowerShell 5. |
| `-o, --output <out.png>` | PNG to write, at the device's pixel size (3x). `-` writes to stdout. Missing parent directories are created. |
| `--svg <out.svg>` | Also write the single SVG document the PNG is rasterized from. `-o` may be left out when `--svg` is given. |
| `--flatten-text` | With `--svg`: convert all text to paths, so the SVG looks the same in any viewer without the fonts. The file is rewritten in a normalized form: embedded SVG images (icons, wallpaper, widget art) are inlined with their own id prefix (`n0-`, `n1-`, ...), so ids differ from the plain `--svg` output; the picture is the same. |
| `--device <id>` | Override the scene's `device` (`springshot list devices`). |
| `--appearance light\|dark` | Override the scene's `appearance`. |
| `--style ios26\|ios18` | Override the scene's `style` (Liquid Glass or the flatter iOS 18 look). |
| `--now <ISO>` | Override the scene's date and time: `YYYY-MM-DDTHH:MM[:SS]`. Drives the status bar clock, the Calendar and Clock icons and the widgets. |
| `--wallpaper <value>` | Replace the wallpaper: a preset id (`springshot list wallpapers`), a `#hex` colour, or an image file (PNG/JPEG/WebP/SVG; the path is relative to the working directory). The scene's `blur` and `dim` go with the wallpaper they belonged to. |
| `--wallpaper-blur <PT>` | Blur the wallpaper (`wallpaper.blur`): a gaussian of that many points, 0-200. `0` makes a wallpaper the scene blurs sharp again. Like the iOS "Blur" wallpaper option. On a scene without a wallpaper it blurs the default one and nothing else (the CLI writes `{"blur": N, "dim": 0}`, since a wallpaper object would otherwise be dimmed 12% in dark appearance). |
| `--wallpaper-dim <0..1>` | Darken the wallpaper (`wallpaper.dim`): `0` not at all, `1` black. |
| `--icons light\|dark\|auto\|tinted` | Icon theme (`icons.appearance`): the normal icons, their dark variants, light or dark following the appearance, or one-colour glyphs on dark tiles. Independent of `--appearance`, as on iOS. |
| `--icon-size regular\|large` | Icon size (`icons.size`): `regular` is the normal grid with labels; `large` draws bigger icons and no labels. |
| `--tint <#hex>` | Colour of tinted icons (`icons.tint`), `#rrggbb` or `#rgb`. The `#` may be left out (`--tint ff9500`), which saves quoting it in a shell. Implies `--icons tinted`; with any other `--icons` value it is an error. |
| `--no-labels` | Draw no labels under icons and widgets (`labels: false`), at any icon size. |
| `--time <TEXT>` | Status bar time text (`statusBar.time`), at most 12 characters; a clock time (`9:41`, `21:41`, `9:41 AM`) is what fits, see [Status bar text that does not fit](#status-bar-text-that-does-not-fit). Only the text changes: `--now` is what moves the Calendar and Clock icons and the widgets. |
| `--hour24` | 24-hour status bar clock (`statusBar.hour24`): `21:41` instead of `9:41`. No effect on a `--time` text. |
| `--battery <LEVEL>` | Battery level (`statusBar.battery`): a percentage `0`-`100` (`35`, `35%`) or a fraction `0`-`1` (`0.35`). A plain number above 1 is a percentage, so `1` is full and one percent is `1%` or `0.01`. 20% or less is drawn red. |
| `--charging` | Draw the battery as charging: green, with a bolt (`statusBar.charging`). |
| `--battery-percentage` | Draw the percentage inside the battery (`statusBar.showPercentage`). |
| `--signal <0..4>` | Filled cellular bars (`statusBar.signal`). |
| `--wifi <0..3>` | Filled Wi-Fi arcs (`statusBar.wifi`); `0` hides the Wi-Fi symbol. |
| `--network <TEXT>` | Cellular network name drawn in place of the Wi-Fi symbol, e.g. `5G`, `LTE` (`statusBar.network`). Sets `wifi` to 0 so that it shows, unless `--wifi` is given too. 12 characters is only the upper bound of what is accepted: beside the Dynamic Island (`--frame`) about four fit (`5G`, `LTE`, `5G+`, `5G E`), see [Status bar text that does not fit](#status-bar-text-that-does-not-fit). |
| `--frame[=<color>]` | Draw the device frame. `--frame` is the black bezel; `--frame=silver`, `--frame=natural`, `--frame='#445566'` pick a colour; `--frame=false` turns off a frame the scene asked for. |
| `--font-dir <DIR>` | Extra font directory, repeatable. See [Fonts](#fonts). |
| `--icons-dir <DIR>` | Look for real app icons (`<app-id>.png`) here before the icon caches. See [Real icons](#real-icons). |
| `--allow-net` | Allow `http://` / `https://` image sources in the scene to be downloaded. Without it they are skipped with a warning. |

The overrides patch the scene's JSON before it is parsed, so they behave
exactly as if the scene file had said so. A flag changes only its own field:
`--battery 35` on a scene with `"statusBar": {"charging": true}` keeps the
bolt. A flag that is left out leaves the scene alone (there is no
`--no-charging`; edit the scene for that). A value out of range is a usage
error (exit 2) and nothing is written. A flag whose field has another type
in the scene than the scene format allows (`"icons": 7` with `--icons dark`)
is an invalid scene (exit 3).

### Status bar text that does not fit

The engine draws the time and the network name at their natural width; it
does not shrink or cut them. The time sits in the middle of the space left
of the Dynamic Island, the network name left of the battery with the signal
bars to its left. A text that is too wide is therefore drawn over its
neighbours, and `render` says so:

    $ springshot render examples/home-classic.json -o out/home.png --frame --network Verizon
    warning: status bar: the network name "Verizon" is too wide for the space between the Dynamic Island and the battery on iphone-17-pro: the signal bars are drawn under the island. A short name such as 5G or LTE fits

It is a warning (exit 0, the picture is written), and it is the same for a
text from a flag and one from the scene's `statusBar`. What fits:

| | Dynamic Island drawn (`frame`, `roundedCorners` or `dynamicIsland`) | not drawn (the default: a plain screenshot) |
|---|---|---|
| network name | about four characters: `5G`, `LTE`, `5G+`, `5G E` fit on every device; `5G UC`, `5G UW`, a carrier name do not | whatever is left beside the time: `T-Mobile 5G+` fits beside `9:41` |
| time | clock times: `9:41`, `21:41`, `9:41 AM` | the same, and more as long as it stays clear of the signal bars |

`iphone-18-pro` and `iphone-18-pro-max` have a narrower Dynamic Island (an
estimate, see `docs/METRICS.md`), so slightly longer names such as `5G UC`
fit beside it. `iphone-duo` stacks its status bar in a column on the right
edge: there the time and the network name each have the column's width
(about 76 pt: clock times, `5G`, `LTE`, `5G UC`), with or without a frame,
and the warning says `too wide for the side column`. `iphone-duo-inner` has
no cut-out, so the right-hand column of the table applies to it with a frame
too.

Nothing is reported for a network name that is not drawn (`--wifi 1` or more
shows the Wi-Fi symbol instead) or for a hidden status bar.

Examples:

    # The basics
    springshot render examples/basic.json -o out/basic.png

    # Same scene, another phone, dark, with a frame
    springshot render examples/basic.json -o out/dark.png \
        --device iphone-16 --appearance dark --wallpaper midnight --frame

    # Your own wallpaper and a fixed moment
    springshot render scene.json -o out/home.png --wallpaper ~/Pictures/beach.jpg --now 2026-12-24T18:30

    # Large dark icons (no labels) on a blurred wallpaper, on cellular with a low battery
    springshot render examples/home-classic.json -o out/large-dark.png \
        --icon-size large --icons dark --wallpaper-blur 10 --network 5G --battery 15

    # Only the status bar: 24-hour time, charging at 80% with the number, weak Wi-Fi
    springshot render scene.json -o out/charging.png \
        --now 2026-12-24T18:30 --hour24 --battery 80 --charging --battery-percentage --signal 2 --wifi 1

    # A portable SVG (text as paths), no PNG
    springshot render scene.json --svg out/home.svg --flatten-text

    # From a pipe, to a pipe
    echo '{"items":["phone","safari","mail"],"dock":["messages"]}' | springshot render - -o - > home.png

### Where image paths resolve

`src` / `icon` / wallpaper `image` strings in a scene are resolved by the CLI:

| Source | Resolution |
|---|---|
| `widget.png`, `art/icon.svg` | relative to **the scene file's directory** (the working directory for a scene read from stdin) |
| `/abs/path.png`, `~/path.png`, `file:///abs/path.png` | as given |
| `data:image/png;base64,...`, `data:image/svg+xml,%3Csvg...` | decoded in place |
| `https://...`, `http://...` | downloaded only with `--allow-net` |

### Real icons

For every app the engine first asks the CLI for real artwork
(`appicon://<app-id>`) and falls back to the built-in drawn icon. The CLI
looks for `<app-id>.png` (also `.jpg`, `.jpeg`, `.webp`) in, in order:

1. `--icons-dir <DIR>`
2. `./.springshot-cache/icons/` (relative to the working directory)
3. `.springshot-cache/icons/` next to the scene file
4. the user cache: `$XDG_CACHE_HOME/springshot/icons`, else
   `~/Library/Caches/springshot/icons` on macOS, else `~/.cache/springshot/icons`

`springshot icons fetch` fills the user cache (4) by default. An explicit
`"icon": "..."` on a scene item always wins over all of this. Artwork is a
full-bleed square; the engine applies the icon mask.

Apple's own apps (Mail, Music, Calendar, Clock, Settings ...) are the
exception: they always show the engine's drawn icon, because what the App
Store has for them is often another design than the icon on the Home Screen.
Artwork in the caches (2-4) is ignored for them; only a file you put in
`--icons-dir` yourself (`--icons-dir mine/` with `mine/music.png`) replaces
one. `icons fetch` skips them for the same reason: naming every app of a
scene, Apple's included, is fine (`skip`, exit 0).

Real artwork is the app's normal (light) icon. With `--icons dark` or
`--icons tinted` the engine prefers its own dark variant of an app and uses
the real artwork only for apps it has no dark variant of.

### Fonts

Text is drawn with the embedded Inter, so output is identical on every
machine. Apple's SF Pro is used instead when the CLI can find it:

* every `--font-dir <DIR>`;
* every directory in the `SPRINGSHOT_FONT_DIR` environment variable (a path
  list, `:`-separated);
* on macOS, `/Library/Fonts` and `~/Library/Fonts`, automatically, when they
  hold `SF-Pro*.otf` / `SF-Pro*.ttf` (what Apple's
  [font download](https://developer.apple.com/fonts/) installs).

SF Pro is not redistributable and is never bundled.

## `springshot icons fetch`

    springshot icons fetch [<app-id>...] [--all] [--country us] [--size 1024]
        [--dir <DIR>] [--skip-existing] [--include-apple]
    springshot icons fetch --search "<name>" --as <id>
    springshot icons fetch --bundle-id <bundle.id> --as <id>
    springshot icons fetch --app-store-id <number> --as <id>

Downloads official artwork from the App Store and saves it as `<id>.png` in
the icon cache, where `render` finds it. For each app it resolves the
`bundleId` / `appStoreId` from the catalog, asks
`https://itunes.apple.com/lookup`, takes `artworkUrl512`, and requests that
artwork as a `<size>x<size>` PNG.

Not every app is in every country's App Store (Wallapop and Binance are not
in the US one). When the storefront asked first does not have an app, the
lookup is repeated in `us`, `es`, `gb`, `de` and `fr`, in that order, and the
`ok` line says which one answered (`[storefront es]`). A network error is
reported at once, without trying other storefronts. A `--country` the App
Store has no storefront for (`uk`: the code is `gb`) ends the whole run at
the first request with a usage error (exit 2). The requests carry the
app's bundle id or App Store id, the storefront and a `springshot/<version>`
User-Agent, nothing else.

| Option | |
|---|---|
| `<app-id>...` | Catalog ids, aliases or names (`springshot list apps`). Apple's own apps are listed as `skip` (see `--include-apple`); `calendar` and `clock`, which the engine draws from the scene's date, are Apple apps too. An id that is not in the catalog is a `FAIL`. |
| `--all` | Every catalog app that has a `bundleId` or `appStoreId`, except Apple's own. Apple apps and apps that are not on the App Store are listed as `skip`. |
| `--country <cc>` | The storefront asked first, a two-letter App Store country code. Default `us`. `us`, `es`, `gb`, `de`, `fr` are tried after it. A code that is not a storefront (`uk`, `zz`) is a usage error: `--country "uk" is not an App Store storefront (did you mean gb?)`. |
| `--size <px>` | Artwork size, 16-2048. Default `1024`. |
| `--dir <DIR>` | Save here instead of the user cache (for example `--dir .springshot-cache/icons` to keep icons with a project; that directory is git-ignored here). |
| `--skip-existing` | Do not download icons that are already there: they are listed as `have` and counted apart in the summary (`0 fetched, 90 already there, 0 failed, 44 skipped`). |
| `--include-apple` | Also fetch Apple's own apps that are on the App Store (Mail, Notes, Maps ...). Without it they are listed as `skip`, also when named. Apple apps that are not on the App Store (Music, Phone, Calendar, Clock ...) are a `skip` with or without it: there is nothing to fetch. `render` uses such artwork only from `--icons-dir`, so fetch it with `--dir <DIR>` and render with `--icons-dir <DIR>`. |
| `--search <name> --as <id>` | Save the first App Store search hit for `<name>` as `<id>.png`. |
| `--bundle-id <id> --as <id>` | Save the app with that bundle id as `<id>.png`. |
| `--app-store-id <n> --as <id>` | Save the app with that numeric App Store id as `<id>.png`. |

Apps are fetched one at a time. Each prints one line (`ok`, `have`, `skip` on
stdout; `FAIL` with the reason on stderr); the exit code is 1 if any failed.
A `skip` is not a failure. The last line is the summary; `fetched` counts
downloads only.

    $ springshot icons fetch whatsapp instagram spotify
    ok    whatsapp           WhatsApp (net.whatsapp.WhatsApp)  1024x1024  -> ~/.cache/springshot/icons/whatsapp.png
    ok    instagram          Instagram (com.burbn.instagram)  1024x1024  -> ~/.cache/springshot/icons/instagram.png
    ok    spotify            Spotify: Music and Podcasts (com.spotify.client)  1024x1024  -> ~/.cache/springshot/icons/spotify.png
    3 fetched, 0 failed, 0 skipped; icon cache: ~/.cache/springshot/icons

    # Apps that are missing from the US storefront are found in another one
    $ springshot icons fetch wallapop binance
    ok    wallapop           Wallapop - Vende y compra (com.secondhanding.WallaPop)  1024x1024  [storefront es]  -> ~/.cache/springshot/icons/wallapop.png
    ok    binance            Binance: Compra Bitcoin Crypto (com.czzhao.binance)  1024x1024  [storefront es]  -> ~/.cache/springshot/icons/binance.png

    # The apps of a scene, Apple's own included: those are skipped, not failed
    $ springshot icons fetch whatsapp calendar clock mail music
    skip  calendar           Apple app, not on the App Store: the drawn icon is used
    skip  clock              Apple app, not on the App Store: the drawn icon is used
    skip  mail               Apple app: the drawn icon is used (--include-apple fetches it; render then takes it only from --icons-dir)
    skip  music              Apple app, not on the App Store: the drawn icon is used
    ok    whatsapp           WhatsApp (net.whatsapp.WhatsApp)  1024x1024  -> ~/.cache/springshot/icons/whatsapp.png
    1 fetched, 0 failed, 4 skipped; icon cache: ~/.cache/springshot/icons

    # Everything the catalog knows, skipping what is already cached
    springshot icons fetch --all --skip-existing

    # An app that is not in the catalog: fetch it under an id of your choice,
    # then use that id in a scene: { "app": "duolingo", "label": "Duolingo" }
    springshot icons fetch --search "Duolingo" --as duolingo
    springshot icons fetch --bundle-id com.google.Maps --as google-maps

The artwork belongs to its owners. It is cached on your machine and never
committed or bundled.

Network: HTTPS via rustls with the Mozilla root certificates. A proxy is
taken from `ALL_PROXY` / `HTTPS_PROXY` / `HTTP_PROXY` (lower-case too;
`NO_PROXY` is honoured), and certificates in the PEM file named by
`SSL_CERT_FILE` are trusted in addition to the Mozilla roots, which is what a
TLS-inspecting corporate proxy needs. Hosts contacted: `itunes.apple.com`
and the artwork CDN the lookup points to (`is*-ssl.mzstatic.com`).

## `springshot icons dirs`

Prints the directories searched for real icons, in order (without
`--icons-dir`):

    $ springshot icons dirs
    .springshot-cache/icons
    ~/.cache/springshot/icons

## `springshot list`

    springshot list apps|devices|wallpapers|widgets [--json]

| | Plain output | `--json` |
|---|---|---|
| `apps` | table: id, Home Screen name, `store` (`icons fetch` downloads the real artwork) or `drawn` (the drawn icon is what you get: Apple's own apps and apps that are not on the App Store), aliases | the catalog entries: `id`, `name`, `aliases`, `bundleId`, `appStoreId`, `icon` |
| `devices` | table: id, name, size in points and pixels; `(layout approximate)` marks a device whose Home Screen geometry is not published (`iphone-duo`, `iphone-duo-inner`), `(Dynamic Island estimated)` one whose cut-out size or place is an estimate (`iphone-18-pro`, `iphone-18-pro-max`, `iphone-air`) | every metric of each device (screen, `cornerRadii`, the cut-out `island`, grid, widget sizes, dock, `sideColumn`) and two flags: `provisional` (the whole layout is an approximation) and `islandEstimated` (the `island` rectangle is an estimate; also true on `iphone-duo`). `island.w` is 0 on a screen with no visible cut-out (`iphone-duo-inner`) |
| `wallpapers` | one preset id per line | array of ids |
| `widgets` | one kind per line; the engine's own `image` / `svg` / `color` come with a hint | `[{"kind", "source": "builtin" \| "engine"}]` |

    springshot list devices

The devices, default first: `iphone-17-pro`, `iphone-18-pro`,
`iphone-18-pro-max`, `iphone-duo` (the cover display of the foldable),
`iphone-duo-inner` (its inner display, upright), `iphone-17-pro-max`,
`iphone-air`, `iphone-17`, `iphone-16`, `iphone-16-plus`, `iphone-16-pro`,
`iphone-16-pro-max`, `iphone-15-pro`. Sizes and notes are in
[`SCENE.md`](scene.md#devices).

    springshot list apps --json | jq -r '.[] | select(.bundleId) | .id'

## `springshot widget`

    springshot widget <kind> [--size small|medium|large] [--params <file.json>]
        [--appearance light|dark] [--now <ISO>] [--device <id>] [--bare]
        [--font-dir <DIR>]... -o <out.png> [--svg <out.svg>]

Renders one widget, clipped to its shape with its shadow, on a neutral
backdrop at 3x. Handy for iterating on widget parameters without a whole scene.

| Option | |
|---|---|
| `<kind>` | A widget kind from `springshot list widgets`. |
| `--size` | `small` (default), `medium`, `large`. |
| `--params` | The widget's parameters: a JSON file, `-` for stdin, or inline JSON (`--params '{"city":"Madrid"}'`). It is the widget object of a scene without `"kind"`; a full `{"kind": ..., ...}` object or a scene item `{"widget": {...}}` is accepted too. Without it the widget draws its defaults. |
| `--appearance` | `light` (default) or `dark`. |
| `--now <ISO>` | The moment the widget shows. Default `2026-06-09T09:41`. |
| `--device <id>` | The device whose widget size and corner radius are used. Default `iphone-17-pro`. |
| `--bare` | Only the widget, transparent outside its shape: no backdrop, no shadow. |
| `-o`, `--svg` | PNG and/or SVG output, as for `render`. |

    springshot widget weather --size medium --appearance dark -o out/weather.png
    springshot widget stat --size small --params examples/widgets/stat-steps-small.json -o out/steps.png
    springshot widget calendar --size large --now 2026-12-24T18:30 -o out/calendar.png

    # Preview how your own app's widget image will be cropped
    springshot widget image --size medium --params '{"src":"my-widget.png"}' -o out/mine.png
    # ... or letterboxed on a colour instead of cropped
    springshot widget image --size medium --params '{"src":"my-widget.png","fit":"contain","background":"#101014"}' -o out/mine.png

The engine's own kinds take the same parameters as in a scene
(`docs/SCENE.md`): `image` / `svg` read `src`, `fit` (`cover` by default,
`contain`, `stretch`) and `background` (`#hex`); `color` reads `color`
(default white, `#1c1c1e` with `--appearance dark`).

`src` paths in `--params` resolve against the params file's directory
(the working directory for inline JSON and stdin).

## Environment

| Variable | Effect |
|---|---|
| `SPRINGSHOT_FONT_DIR` | Extra font directories (path list), as `--font-dir`. |
| `XDG_CACHE_HOME` | Base of the user cache (`$XDG_CACHE_HOME/springshot/icons`). |
| `HTTPS_PROXY`, `ALL_PROXY`, `HTTP_PROXY`, `NO_PROXY` | Proxy for `icons fetch` and `--allow-net`. |
| `SSL_CERT_FILE` | PEM file with extra trusted root certificates. |
