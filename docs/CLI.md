# The `springshot` command

`springshot` renders an iOS Home Screen from a JSON scene to PNG (and SVG).
No simulator, no browser, no network unless you ask for it.

    cargo build --release -p springshot-cli      # binary: target/release/springshot
    springshot render examples/basic.json -o home.png

The scene format is described in [`SCENE.md`](SCENE.md).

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
| 2 | usage error (bad flag, unknown device/preset/widget kind on the command line) |
| 3 | invalid scene (bad JSON, unknown field value, unknown device in the scene, bad widget parameters) |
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
        [--now <ISO>] [--wallpaper <preset|#hex|image>] [--frame[=<color>]]
        [--font-dir <DIR>]... [--icons-dir <DIR>] [--allow-net]

| Option | |
|---|---|
| `<scene>` | Scene file, or `-` to read the scene from stdin. |
| `-o, --output <out.png>` | PNG to write, at the device's pixel size (3x). `-` writes to stdout. Missing parent directories are created. |
| `--svg <out.svg>` | Also write the single SVG document the PNG is rasterized from. `-o` may be left out when `--svg` is given. |
| `--flatten-text` | With `--svg`: convert all text to paths, so the SVG looks the same in any viewer without the fonts. The file is rewritten in a normalized form: embedded SVG images (icons, wallpaper, widget art) are inlined with their own id prefix (`n0-`, `n1-`, ...), so ids differ from the plain `--svg` output; the picture is the same. |
| `--device <id>` | Override the scene's `device` (`springshot list devices`). |
| `--appearance light\|dark` | Override the scene's `appearance`. |
| `--style ios26\|ios18` | Override the scene's `style` (Liquid Glass or the flatter iOS 18 look). |
| `--now <ISO>` | Override the scene's date and time: `YYYY-MM-DDTHH:MM[:SS]`. Drives the status bar clock, the Calendar and Clock icons and the widgets. |
| `--wallpaper <value>` | Override the wallpaper: a preset id (`springshot list wallpapers`), a `#hex` colour, or an image file (PNG/JPEG/WebP/SVG; the path is relative to the working directory). |
| `--frame[=<color>]` | Draw the device frame. `--frame` is the black bezel; `--frame=silver`, `--frame=natural`, `--frame='#445566'` pick a colour; `--frame=false` turns off a frame the scene asked for. |
| `--font-dir <DIR>` | Extra font directory, repeatable. See [Fonts](#fonts). |
| `--icons-dir <DIR>` | Look for real app icons (`<app-id>.png`) here before the icon caches. See [Real icons](#real-icons). |
| `--allow-net` | Allow `http://` / `https://` image sources in the scene to be downloaded. Without it they are skipped with a warning. |

The overrides patch the scene's JSON before it is parsed, so they behave
exactly as if the scene file had said so.

Examples:

    # The basics
    springshot render examples/basic.json -o out/basic.png

    # Same scene, another phone, dark, with a frame
    springshot render examples/basic.json -o out/dark.png \
        --device iphone-16 --appearance dark --wallpaper midnight --frame

    # Your own wallpaper and a fixed moment
    springshot render scene.json -o out/home.png --wallpaper ~/Pictures/beach.jpg --now 2026-12-24T18:30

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
        [--dir <DIR>] [--skip-existing]
    springshot icons fetch --search "<name>" --as <id>
    springshot icons fetch --bundle-id <bundle.id> --as <id>
    springshot icons fetch --app-store-id <number> --as <id>

Downloads official artwork from the App Store and saves it as `<id>.png` in
the icon cache, where `render` finds it. For each app it resolves the
`bundleId` / `appStoreId` from the catalog, asks
`https://itunes.apple.com/lookup`, takes `artworkUrl512`, and requests that
artwork as a `<size>x<size>` PNG.

| Option | |
|---|---|
| `<app-id>...` | Catalog ids, aliases or names (`springshot list apps`). |
| `--all` | Every catalog app that has a `bundleId` or `appStoreId`. Apps that are not on the App Store are listed as `skip`. |
| `--country <cc>` | Storefront, two letters. Default `us`. Some apps only exist in some storefronts. |
| `--size <px>` | Artwork size, 16-2048. Default `1024`. |
| `--dir <DIR>` | Save here instead of the user cache (for example `--dir .springshot-cache/icons` to keep icons with a project; that directory is git-ignored here). |
| `--skip-existing` | Do not download icons that are already there. |
| `--search <name> --as <id>` | Save the first App Store search hit for `<name>` as `<id>.png`. |
| `--bundle-id <id> --as <id>` | Save the app with that bundle id as `<id>.png`. |
| `--app-store-id <n> --as <id>` | Save the app with that numeric App Store id as `<id>.png`. |

Apps are fetched one at a time. Each prints one line (`ok`, `have`, `skip` on
stdout; `FAIL` with the reason on stderr); the exit code is 1 if any failed.

    $ springshot icons fetch whatsapp instagram mail spotify
    ok    whatsapp           WhatsApp (net.whatsapp.WhatsApp)  1024x1024  -> /home/me/.cache/springshot/icons/whatsapp.png
    ok    instagram          Instagram (com.burbn.instagram)  1024x1024  -> /home/me/.cache/springshot/icons/instagram.png
    ok    mail               Mail (com.apple.mobilemail)  1024x1024  -> /home/me/.cache/springshot/icons/mail.png
    ok    spotify            Spotify: Music and Podcasts (com.spotify.client)  1024x1024  -> /home/me/.cache/springshot/icons/spotify.png
    4 fetched, 0 failed, 0 skipped; icon cache: /home/me/.cache/springshot/icons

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
    /home/me/.cache/springshot/icons

## `springshot list`

    springshot list apps|devices|wallpapers|widgets [--json]

| | Plain output | `--json` |
|---|---|---|
| `apps` | table: id, Home Screen name, `store` (real artwork can be fetched) or `drawn`, aliases | the catalog entries: `id`, `name`, `aliases`, `bundleId`, `appStoreId`, `icon` |
| `devices` | table: id, name, size in points and pixels | every metric of each device (screen, grid, widget sizes, dock) |
| `wallpapers` | one preset id per line | array of ids |
| `widgets` | one kind per line; the engine's own `image` / `svg` / `color` come with a hint | `[{"kind", "source": "builtin" \| "engine"}]` |

    springshot list devices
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
