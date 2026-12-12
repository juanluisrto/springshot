# springshot

Draws an iOS Home Screen from a JSON file and writes a PNG (or SVG) that
passes for a real screenshot. No simulator, no Xcode, no browser: one native
binary, about a second per picture.

Use it to show your app icon or your widget on a Home Screen: for a README, a
landing page, a pull request, a store listing draft.

## Install

    npm install -g springshot      # or run it once: npx springshot ...

This package is a small launcher. The binary comes from the optional
dependency that matches your machine (macOS arm64 and x64, Linux x64 and
arm64, Windows x64): one self-contained file of about 8 MB, a download of
about 4 MB. There is no install script and nothing is downloaded outside
npm, so `--ignore-scripts` and offline caches work. Node 18 or later.

## Render

`scene.json`:

```json
{
  "wallpaper": "aurora",
  "items": [
    { "widget": { "kind": "weather" }, "size": "small", "label": "Weather" },
    "photos", "camera",
    { "app": "messages", "badge": 3 },
    { "app": "my-app", "label": "My App", "icon": "my-icon.png" }
  ],
  "dock": ["phone", "safari", "mail", "music"]
}
```

    npx springshot render scene.json -o home.png

`home.png` is 1206 x 2622 pixels, the screen of the default iPhone at 3x.
`my-icon.png` stands for your own icon, a file next to `scene.json`; until it
is there, that tile is drawn as a placeholder and reported as a warning.
Every field is optional; image paths are relative to the scene file.
`springshot list apps|devices|wallpapers|widgets` prints what it knows,
`springshot --help` the rest.

## More

* Site, gallery and a playground that runs in the browser: <https://www.juanluis.me/springshot>
* For LLM agents: <https://www.juanluis.me/springshot/llms.txt>
* Scene and CLI reference, source: <https://github.com/juanluisrto/springshot>
* The same engine as a WebAssembly library for Node and browsers: [`springshot-core`](https://www.npmjs.com/package/springshot-core)

## If the binary is missing

The launcher exits with 127 and says which package it looked for when the
binary for your machine is not installed. Prebuilt binaries exist for macOS
(arm64, x64), Linux (x64, arm64; static, so any distribution, Alpine
included) and Windows (x64).

* The optional dependency was skipped: the install ran with `--omit=optional`
  (or `optional=false` in `.npmrc`), or `node_modules` or the lockfile came
  from another operating system or CPU. Install again on that machine, or add
  the package the message names, for example
  `npm install springshot-linux-x64`.
* Another platform, or a binary of your own: `SPRINGSHOT_BINARY=/path/to/springshot`
  makes the launcher run that binary instead.

Other ways to install (install script, plain download, cargo):
<https://github.com/juanluisrto/springshot/blob/main/docs/INSTALL.md>.

Apache-2.0. The app icons are hand-drawn approximations of their owners'
trademarks, for mock-ups; see NOTICE.
