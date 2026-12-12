#!/usr/bin/env bash
# Regenerates the agent-facing files of the site (web/) from the repository's
# sources of truth, so they never drift:
#
#   springshot list apps|devices|widgets|wallpapers --json  ->  web/data/*.json
#   docs/SCENE.md, docs/CLI.md         ->  web/docs/scene.md, web/docs/cli.md
#   examples/home-*.json (+ the files they reference)  ->  web/examples/
#   the live lists                     ->  enums in web/schema/scene.schema.json
#   all of the above                   ->  web/llms.txt, web/llms-full.txt,
#                                          web/robots.txt, web/sitemap.xml, web/.nojekyll
#   SITE_URL                           ->  in every web/**/index.html: the script that
#                                          makes the page work at a URL without a
#                                          trailing slash, the canonical and social
#                                          URLs, and (as absolute URLs) every link
#                                          meant for agents
#
# Hand-written, never overwritten: web/docs/recipes.md (except that the site
# URL it spells out follows SITE_URL), everything in
# web/schema/scene.schema.json except the generated parts ($id, the device /
# widget kind / wallpaper preset enums, the default device, the app id
# examples and the grid limits), and the rest of the index pages.
#
#   tools/build-site-data.sh           # write
#   tools/build-site-data.sh --check   # write nothing; exit 1 if a file is stale
#
# Run it BEFORE tools/site-images.sh: the landing page links each gallery
# tile to its scene in web/examples/, which this script fills.
#
# Environment:
#   SITE_URL        where web/ is served from, no trailing slash
#                   (default https://www.juanluis.me/springshot).
#                   Changing it rewrites every absolute link, including the
#                   ones in web/docs/recipes.md and in the index pages.
#   REPO_URL        (default https://github.com/juanluisrto/springshot)
#   SPRINGSHOT_BIN  the CLI to ask (default: build target/debug/springshot)
#
# Needs cargo (unless SPRINGSHOT_BIN is set) and python3; standard library only.
# Run it after changing a device, an app, a widget kind, a wallpaper, an
# example, docs/SCENE.md, docs/CLI.md, web/docs/recipes.md or the <head> or the
# "For agents" section of an index page, and commit the result.
# tools/check-schema.sh, tools/check-recipes.sh and tools/check-site.sh test
# what it makes.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

check=0
for arg in "$@"; do
  case "$arg" in
    --check) check=1 ;;
    -h|--help) sed -n '2,42p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "error: unknown argument $arg (see --help)" >&2; exit 2 ;;
  esac
done

if [ -z "${SPRINGSHOT_BIN:-}" ]; then
  cargo build -q -p springshot-cli
  SPRINGSHOT_BIN="${CARGO_TARGET_DIR:-$root/target}/debug/springshot"
fi
[ -x "$SPRINGSHOT_BIN" ] || { echo "error: no springshot binary at $SPRINGSHOT_BIN" >&2; exit 1; }

SITE_URL="${SITE_URL:-https://www.juanluis.me/springshot}"
REPO_URL="${REPO_URL:-https://github.com/juanluisrto/springshot}"

SPRINGSHOT_BIN="$SPRINGSHOT_BIN" SITE_URL="${SITE_URL%/}" REPO_URL="${REPO_URL%/}" CHECK="$check" python3 - <<'PY'
import json, os, posixpath, re, subprocess, sys
from urllib.parse import urlsplit

BIN = os.environ["SPRINGSHOT_BIN"]
SITE = os.environ["SITE_URL"]
REPO = os.environ["REPO_URL"]
CHECK = os.environ["CHECK"] == "1"
WEB = "web"
# App ids the engine draws itself from the scene's date; `list apps` (the
# catalogue) does not carry them.
ENGINE_DRAWN_APPS = [("calendar", "Calendar"), ("clock", "Clock")]

stale, written, warnings = [], [], []


def warn(msg):
    warnings.append(msg)
    print(f"warning: {msg}", file=sys.stderr)


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def emit(path, data):
    """Writes text or bytes to web/<path> (or, with --check, compares)."""
    full = os.path.join(WEB, path)
    raw = data.encode("utf-8") if isinstance(data, str) else data
    old = None
    if os.path.exists(full):
        with open(full, "rb") as f:
            old = f.read()
    if old == raw:
        return
    if CHECK:
        stale.append(full)
        return
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "wb") as f:
        f.write(raw)
    written.append(full)


def cli_json(*args):
    r = subprocess.run([BIN, *args], capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"error: springshot {' '.join(args)} failed: {r.stderr.strip()}")
    return json.loads(r.stdout)


def dump(value):
    return json.dumps(value, indent=2, ensure_ascii=False) + "\n"


def tidy(value):
    """Rounds away f32 noise (92.80000305175781 -> 92.8); whole numbers become integers."""
    if isinstance(value, float):
        r = round(value, 3)
        return int(r) if r == int(r) else r
    if isinstance(value, list):
        return [tidy(v) for v in value]
    if isinstance(value, dict):
        return {k: tidy(v) for k, v in value.items()}
    return value


# ---------------------------------------------------------------- data ---
apps = cli_json("list", "apps", "--json")
devices = tidy(cli_json("list", "devices", "--json"))
widgets = cli_json("list", "widgets", "--json")
wallpapers = cli_json("list", "wallpapers", "--json")
for d in devices:
    # The plain `list devices` table prints the pixel size; the JSON does not.
    d["pixelWidth"] = round(d["width"] * d["scale"])
    d["pixelHeight"] = round(d["height"] * d["scale"])

emit("data/apps.json", dump(apps))
emit("data/devices.json", dump(devices))
emit("data/widgets.json", dump(widgets))
emit("data/wallpapers.json", dump(wallpapers))

device_ids = [d["id"] for d in devices]
widget_kinds = [w["kind"] for w in widgets]
app_ids = [a["id"] for a in apps]

m = re.search(r'fn default_device\(\)\s*->\s*String\s*\{\s*"([^"]+)"', read("crates/springshot-core/src/scene.rs"))
default_device = m.group(1) if m else None
if default_device not in device_ids:
    m = re.search(r"`([a-z0-9-]+)`\s*\(default\)", read("docs/SCENE.md"))
    default_device = m.group(1) if m and m.group(1) in device_ids else device_ids[0]
    warn(f"could not read the default device from scene.rs; using {default_device}")
default_dev = next(d for d in devices if d["id"] == default_device)
columns = max(d["columns"] for d in devices)
rows = max(d["rows"] for d in devices)

# ------------------------------------------------------------ examples ---
EXAMPLE_NOTES = {
    "home-classic": "The stock first page: Apple apps, the Search pill, a light wallpaper with dark labels.",
    "home-widgets": "System widgets next to apps: Weather, Calendar, Reminders.",
    "home-tracker": "A habit tracker mocked up with the generic `stat` widget (bars, squares, steppers); page dots.",
    "home-dark": "Dark appearance: Music, Fitness and Stocks widgets, badges, battery percentage.",
    "home-social": "A full page of third-party apps, numeric and text badges, a 5G status bar.",
    "home-photo": "A photo as wallpaper with `blur` and `dim`; icons pinned to the lower rows with `at`.",
    "home-promax-framed": "A device frame in a colour, with a large Calendar widget.",
    "home-ios18": "`\"style\": \"ios18\"`: flat icons, frosted dock, Batteries and Clock widgets.",
    "home-custom": "Bring your own: an app with its own `icon` file, `image` widgets from an SVG and a JPEG.",
    "home-planner": "The other generic widgets (`countdown`, `ring`, `list`, `text`), rounded corners.",
    "home-large-icons": "`\"icons\": {\"size\": \"large\"}`: bigger icons, no labels, a widget on the same grid.",
    "home-dark-icons": "`\"icons\": {\"appearance\": \"dark\"}`: the dark variant of every icon.",
    "home-tinted": "`\"icons\": {\"appearance\": \"tinted\"}`: every icon in one tint colour on dark tiles.",
    "home-iphone-18": "The iPhone 18 Pro in a silver `frame`, which shows its narrower Dynamic Island; Weather, Fitness and "
                      "Calendar widgets with their own content (`city`, `temp`, the three rings, `events`).",
}


def asset_refs(scene):
    """Local files a scene refers to: item icons, widget src, wallpaper image."""
    refs = []
    wp = scene.get("wallpaper")
    if isinstance(wp, dict) and isinstance(wp.get("image"), str):
        refs.append(wp["image"])
    for item in list(scene.get("items") or []) + list(scene.get("dock") or []):
        if not isinstance(item, dict):
            continue
        if isinstance(item.get("icon"), str):
            refs.append(item["icon"])
        w = item.get("widget")
        if isinstance(w, dict) and isinstance(w.get("src"), str):
            refs.append(w["src"])
    return [r for r in refs if not re.match(r"^(data:|https?:|file:|/|~)", r)]


def describe(name, scene):
    """What an example demonstrates: the hand-written note, or facts read from the scene."""
    note = EXAMPLE_NOTES.get(name)
    if note is None:
        facts = []
        kinds = []
        for item in scene.get("items") or []:
            if isinstance(item, dict) and isinstance(item.get("widget"), dict):
                k = f"{item['widget'].get('kind')} ({item.get('size', 'small')})"
                if k not in kinds:
                    kinds.append(k)
        if kinds:
            facts.append("widgets: " + ", ".join(kinds))
        for key in ("appearance", "style", "icons", "frame", "pageIndicator", "roundedCorners"):
            if key in scene and scene[key] not in (False, None):
                facts.append(f"`{key}`: `{json.dumps(scene[key])}`")
        note = ("; ".join(facts) or "apps on the default wallpaper") + "."
        note = note[0].upper() + note[1:]
    return f"{note} Device `{scene.get('device', default_device)}`."


examples = []  # (name, description)
site_files = {}  # repo path -> site path, for link rewriting
example_assets = set()
for fname in sorted(os.listdir("examples")):
    if not re.fullmatch(r"home-.*\.json", fname):
        continue
    text = read(os.path.join("examples", fname))
    scene = json.loads(text)
    name = fname[:-5]
    emit(f"examples/{fname}", text)
    site_files[f"examples/{fname}"] = f"examples/{fname}"
    examples.append((name, describe(name, scene)))
    for ref in asset_refs(scene):
        src = posixpath.normpath(posixpath.join("examples", ref))
        if not src.startswith("examples/") or not os.path.isfile(src):
            warn(f"examples/{fname} refers to {ref}, which is not a file under examples/")
            continue
        with open(src, "rb") as f:
            emit(src, f.read())
        site_files[src] = src
        example_assets.add(src)

# Examples that no longer exist in examples/ go away from the site too.
if os.path.isdir(os.path.join(WEB, "examples")):
    for dirpath, _, files in os.walk(os.path.join(WEB, "examples")):
        for f in files:
            rel = posixpath.relpath(posixpath.join(dirpath.replace(os.sep, "/"), f), WEB)
            if rel not in site_files:
                if CHECK:
                    stale.append(os.path.join(WEB, rel) + " (should be removed)")
                else:
                    os.remove(os.path.join(WEB, rel))
                    written.append(os.path.join(WEB, rel) + " (removed)")

# ---------------------------------------------------------------- docs ---
site_files["docs/SCENE.md"] = "docs/scene.md"
site_files["docs/CLI.md"] = "docs/cli.md"
LINK = re.compile(r"(\]\()([^)\s]+)(\))")
EXTERNAL = re.compile(r"^(#|[a-zA-Z][a-zA-Z0-9+.-]*:)")


def outside_fences(text, fn):
    """Applies fn to every line that is not inside a ``` block."""
    out, fenced = [], False
    for line in text.split("\n"):
        if line.lstrip().startswith("```"):
            fenced = not fenced
            out.append(line)
        else:
            out.append(line if fenced else fn(line))
    return "\n".join(out)


def rewrite_links(text, source_dir, to_site, absolute, label):
    """Rewrites relative Markdown links.

    source_dir: the directory the links are relative to. to_site: maps a path
    in that tree to a site path, or None when the target is not on the site
    (then it becomes a link to the repository). absolute: emit SITE_URL links
    instead of links relative to web/docs/.
    """
    def one(m):
        target = m.group(2)
        if EXTERNAL.match(target):
            return m.group(0)
        path, _, anchor = target.partition("#")
        resolved = posixpath.normpath(posixpath.join(source_dir, path))
        site = to_site(resolved)
        if site is not None:
            new = f"{SITE}/{site}" if absolute else posixpath.relpath(site, "docs")
        elif os.path.exists(resolved):
            new = f"{REPO}/{'tree' if os.path.isdir(resolved) else 'blob'}/main/{resolved}"
        else:
            warn(f"{label}: link target {target} does not exist")
            return m.group(0)
        return m.group(1) + new + ("#" + anchor if anchor else "") + m.group(3)
    return outside_fences(text, lambda line: LINK.sub(one, line))


def from_repo(path):
    return site_files.get(path)


def from_site(path):  # for files that already live under web/
    rel = posixpath.relpath(path, WEB)
    return None if rel.startswith("..") else rel


def demote(text):
    return outside_fences(text, lambda line: "#" + line if line.startswith("#") else line)


docs_full = {}
for src, dst in (("docs/SCENE.md", "scene.md"), ("docs/CLI.md", "cli.md")):
    body = read(src)
    note = f"<!-- Generated from {src} by tools/build-site-data.sh. Edit the source, not this copy. -->\n"
    emit(f"docs/{dst}", note + rewrite_links(body, "docs", from_repo, False, src))
    docs_full[dst] = rewrite_links(body, "docs", from_repo, True, src)

schema_path = os.path.join(WEB, "schema", "scene.schema.json")
schema = json.loads(read(schema_path))
defs = schema["$defs"]

# web/docs/recipes.md is hand-written, but the one absolute URL it has to
# spell out (the WebAssembly import) must follow SITE_URL. The site URL of the
# previous run is the schema's $id.
SCHEMA_TAIL = "/schema/scene.schema.json"
previous_site = schema.get("$id", "")
previous_site = previous_site[:-len(SCHEMA_TAIL)] if previous_site.endswith(SCHEMA_TAIL) else ""
recipes = read(os.path.join(WEB, "docs", "recipes.md"))
if previous_site and previous_site != SITE and previous_site in recipes:
    recipes = recipes.replace(previous_site, SITE)
    emit("docs/recipes.md", recipes)
docs_full["recipes.md"] = rewrite_links(recipes, "web/docs", from_site, True, "web/docs/recipes.md")

# -------------------------------------------------------------- schema ---
schema["$id"] = f"{SITE}/schema/scene.schema.json"
schema["properties"]["device"]["default"] = default_device
schema["properties"]["items"]["maxItems"] = columns * rows
defs["DeviceId"]["enum"] = device_ids
defs["WidgetKind"]["enum"] = widget_kinds
defs["WallpaperPreset"]["enum"] = wallpapers
defs["AppId"]["examples"] = [i for i, _ in ENGINE_DRAWN_APPS if i not in app_ids] + app_ids
item = defs["ItemObject"]
at = item["properties"]["at"]["prefixItems"]
at[0]["maximum"], at[1]["maximum"] = columns - 1, rows - 1
spans = {"small": (2, 2), "medium": (4, 2), "large": (4, 4)}
for rule in item["allOf"]:
    size = rule["if"]["properties"]["size"]["const"]
    w, h = spans[size]
    limits = rule["then"]["properties"]["at"]["prefixItems"]
    limits[0]["maximum"], limits[1]["maximum"] = columns - w, rows - h
emit("schema/scene.schema.json", dump(schema))

# ------------------------------------------------------------ llms.txt ---
top_fields = [k for k in schema["properties"] if not k.startswith("$")]
smallest = """{
  "wallpaper": "%s",
  "items": [
    { "widget": { "kind": "weather" }, "size": "small", "label": "Weather" },
    "photos", "camera",
    { "app": "messages", "badge": 3 },
    "maps"
  ],
  "dock": ["phone", "safari", "mail", "music"]
}""" % ("aurora" if "aurora" in wallpapers else wallpapers[0])
json.loads(smallest)


def code_list(values):
    return ", ".join(f"`{v}`" for v in values)


def device_note(d):
    """What an agent must know before picking this device, read from the JSON."""
    notes = []
    if d["id"] == default_device:
        notes.append("default")
    if d.get("provisional"):
        m = re.search(r"\(([^)]+)\)\s*$", d["name"])
        if m:
            notes.append(m.group(1))
        notes.append("layout approximate")
        if d.get("sideColumn"):
            notes.append("status bar and dock in a column on the right")
    return f"`{d['id']}`" + (f" ({'; '.join(notes)})" if notes else "")


device_line = ", ".join(device_note(d) for d in devices)
if any(d.get("provisional") for d in devices):
    device_line += (". A device marked *layout approximate* (`provisional: true` in devices.json) has no published "
                    "Home Screen geometry: choose it only when that device is the point")
if any(d.get("islandEstimated") and not d.get("provisional") for d in devices):
    device_line += (". `islandEstimated: true` there means only the Dynamic Island, drawn with `frame`, is an estimate")

# Recipe numbers are looked up, so that the template cannot point at the wrong one.
def recipe_number(marker):
    for line in recipes.split("\n"):
        m = re.match(r"## (\d+)\. (.*)", line)
        if m and marker in m.group(2):
            return int(m.group(1))
    sys.exit(f"error: web/docs/recipes.md has no numbered recipe whose heading contains {marker!r}")


recipe_stat = recipe_number("`stat`")
recipe_system = recipe_number("System widgets")
GENERIC_KINDS = ("stat", "list", "text", "countdown", "ring")
generic_kinds = [w["kind"] for w in widgets if w["kind"] in GENERIC_KINDS]
engine_kinds = [w["kind"] for w in widgets if w.get("source") == "engine"]
system_kinds = [w["kind"] for w in widgets if w["kind"] not in generic_kinds + engine_kinds]
# The parameter tables of recipes.md must cover exactly the system kinds.
documented = re.findall(r"^### `([a-z-]+)`$", recipes, flags=re.M)
if sorted(documented) != sorted(system_kinds):
    warn(f"web/docs/recipes.md has parameter tables for {sorted(documented)}, "
         f"but the widget kinds without one of their own are {sorted(system_kinds)}")

# The install scripts are files of the newest GitHub release (the release
# workflow attaches web/install.sh and web/install.ps1), so they are named
# only while those files exist.
install = ("No Rust, Xcode, simulator or browser is needed: `npm install -g springshot` (or, without installing, "
           "`npx springshot render scene.json -o home.png`) brings a prebuilt binary for macOS, Linux or Windows.")
if os.path.isfile(os.path.join(WEB, "install.sh")):
    install += (f" Without npm: `curl -fsSL {REPO}/releases/latest/download/install.sh | sh`"
                + (f", or in PowerShell `irm {REPO}/releases/latest/download/install.ps1 | iex`;"
                   if os.path.isfile(os.path.join(WEB, "install.ps1")) else ";")
                + " it downloads the latest release, checks its SHA-256 and puts `springshot` in `~/.local/bin`.")
install += (" It is one self-contained binary of about 8 MB (the download is about 4 MB). As a library for Node and "
            "browsers: `npm install springshot-core` (the same engine as WebAssembly). From source, with a Rust "
            f"toolchain: `cargo install --locked --git {REPO} springshot-cli`.")
if os.path.isfile("docs/INSTALL.md"):
    install += f" Every way to install: {REPO}/blob/main/docs/INSTALL.md."

asset_names = ", ".join(f"`{posixpath.basename(a)}`" for a in sorted(example_assets))

preface = f"""# springshot

> springshot draws an iPhone Home Screen from one JSON object, the "scene", and writes a PNG that passes for a real screenshot. No simulator, no Xcode, no browser: a Rust CLI and a WebAssembly module share one engine. Use it to show an app icon or a widget on a Home Screen for a README, a landing page, a pull request or a store listing draft.

What an agent needs first:

- **Input.** One JSON object = one Home Screen page. Every field is optional (`{{}}` is valid); keys are camelCase. Apps are named by id and flow in order into a {columns}-column x {rows}-row grid; the dock takes up to 4 apps. A widget takes 2x2 (`small`), 4x2 (`medium`) or 4x4 (`large`) cells.
- **Output.** A PNG of the bare screen at {default_dev['scale']}x ({default_dev['pixelWidth']} x {default_dev['pixelHeight']} px for the default device), optionally the SVG it is made from. Deterministic: the clock is the scene's `now`, never the real time; rendering never goes online.
- **CLI.** `springshot render scene.json -o home.png` (`-` reads the scene from stdin). Exit 0 = written. A `warning:` on stderr means a placeholder was drawn (unknown app id, missing file): fix the scene. Exit 3 = invalid scene, 4 = an item does not fit, 2 = bad flag, 5 = I/O.
- **Install.** {install}
- **WebAssembly.** `import init, {{ render_png, check }} from "{SITE}/playground/pkg/springshot_wasm.js"`, `await init()`, then `render_png(sceneJson, assets)` returns PNG bytes and `check(sceneJson, assets)` returns `{{ width, height, scale, warnings }}`. `assets` maps the file names used in the scene to bytes.
- **Validate.** JSON Schema (draft 2020-12): {SITE}/schema/scene.schema.json. It rejects misspelt keys and out-of-range values that the engine silently ignores.
- **Your own artwork.** App icon: `{{"app": "my-app", "label": "My App", "icon": "my-icon.png"}}`. Widget picture: `{{"widget": {{"kind": "image", "src": "my-widget.png"}}, "size": "medium", "label": "My App"}}`. With the CLI, paths resolve relative to the scene file.
- **Examples.** The scenes listed under Examples render without a warning. Some refer to files, published next to them in `examples/assets/` ({asset_names}): fetch those to the same relative path, or the render warns and draws a placeholder.

A small complete scene:

```json
{smallest}
```

Top-level fields: {code_list(top_fields)}.

- `device`: {device_line}.
- `wallpaper`: a preset ({code_list(wallpapers)}), a `#hex` colour, `{{"gradient": ...}}` or `{{"image": "photo.jpg", "blur": 12, "dim": 0.2}}`.
- Widget kinds: {code_list(system_kinds)} look like Apple's widgets and draw sample content when they get no parameters; {code_list(generic_kinds)} are cards drawn from your data; {code_list(engine_kinds)} are for your own picture or a flat card. A widget is `{{"widget": {{"kind": "weather", "city": "Madrid", "temp": 31}}, "size": "small", "label": "Weather"}}`: the parameters sit next to `kind`. They are NOT checked: a name the kind does not know (`"location"`, `"temperature"`) is ignored without a warning and the sample content is drawn. The parameter tables are in recipes.md: recipe {recipe_system} for the system kinds, recipe {recipe_stat} for the generic ones.
- App ids: see apps.json below, plus {' and '.join(f'`{i}`' for i, _ in ENGINE_DRAWN_APPS)} (drawn from `now`). Unknown ids are allowed and get a placeholder.
"""

examples_md = "\n".join(f"- [{name}]({SITE}/examples/{name}.json): {desc}" for name, desc in examples)

index = f"""
## Docs

- [Recipes]({SITE}/docs/recipes.md): start here. Complete scenes with their commands for the common tasks (own icon and widget, dark and tinted icons, large icons, photo wallpaper, status bar, frame, other devices including the iPhone 18 line-up, a tracker widget from data, the parameters of every system widget) and the list of common mistakes.
- [Scene reference]({SITE}/docs/scene.md): every scene field, its type, default and meaning; layout and icon resolution rules.
- [CLI reference]({SITE}/docs/cli.md): `render`, `widget`, `list`, `icons fetch`; every flag, exit codes, where image paths resolve.

## Machine-readable

- [Scene JSON Schema]({SITE}/schema/scene.schema.json): draft 2020-12, with descriptions, defaults and the current device, widget kind and wallpaper enums.
- [apps.json]({SITE}/data/apps.json): the app catalogue: `id`, `name` (the Home Screen label), `aliases`, `bundleId`, `appStoreId`, `icon` (`apple/...` is one of Apple's apps, `brands/...` a third-party app).
- [devices.json]({SITE}/data/devices.json): every device: `id`, `name`, point size, `scale`, `pixelWidth` / `pixelHeight`, grid and widget sizes, and the flags `provisional` (approximate layout) and `islandEstimated`.
- [widgets.json]({SITE}/data/widgets.json): widget kinds and where they come from (no parameters: those are in the recipes).
- [wallpapers.json]({SITE}/data/wallpapers.json): wallpaper preset ids.

## Examples

{examples_md}

## Optional

- [llms-full.txt]({SITE}/llms-full.txt): this page, the three docs and the id tables in one file.
- [Playground]({SITE}/playground): edit a scene in the browser and see it rendered by the WebAssembly engine.
- [Site]({SITE}): what springshot is, with a gallery of rendered examples.
- [Repository]({REPO}): source, issues, `AGENTS.md` for agents working on springshot itself.
"""

llms = preface + index


def llms_shape_errors(text):
    """llmstxt.org: an H1, a blockquote, free text, then H2 sections that hold
    nothing but a list of `- [title](url)` links, each optionally followed by
    `: description`. The reference parser (pip install llms-txt) crashes on
    anything else under an H2."""
    errs = []
    lines = text.split("\n")
    if not lines[0].startswith("# ") or lines[0].startswith("## "):
        errs.append("line 1 is not the H1")
    if not any(l.startswith("> ") for l in lines[1:4]):
        errs.append("no blockquote summary right after the H1")
    link = re.compile(r"^- \[[^\]]+\]\([^)\s]+\)(: \S.*)?$")
    section = None
    for n, line in enumerate(lines, 1):
        if line.startswith("##"):
            if not re.match(r"^## \S", line):
                errs.append(f"line {n}: only H2 headings may follow the preface: {line[:60]!r}")
            section = line[3:].strip()
        elif section is not None and line.strip() and not link.match(line):
            errs.append(f"line {n} (under '## {section}') is not a '- [title](url): description' link: {line[:70]!r}")
    return errs


shape = llms_shape_errors(llms)
if shape:
    sys.exit("error: llms.txt would not follow the llmstxt.org shape:\n  " + "\n  ".join(shape))
emit("llms.txt", llms)

# ------------------------------------------------------- llms-full.txt ---
def table(header, rows_):
    out = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    out += ["| " + " | ".join(str(c).replace("|", "\\|") for c in r) + " |" for r in rows_]
    return "\n".join(out)


def strip_title(text):
    """Drops a document's own H1 (the section heading replaces it)."""
    lines = text.strip("\n").split("\n")
    if lines and lines[0].startswith("# "):
        lines = lines[1:]
    return "\n".join(lines).strip("\n")


apple = [a for a in apps if a.get("icon", "").startswith("apple/")]
others = [a for a in apps if not a.get("icon", "").startswith("apple/")]
app_rows = lambda group: [(f"`{a['id']}`", a["name"], ", ".join(a.get("aliases") or [])) for a in group]
engine_rows = [(f"`{i}`", n, "drawn by the engine from the scene's `now`; not in apps.json") for i, n in ENGINE_DRAWN_APPS if i not in app_ids]

full = preface + f"""
This file is the whole manual in one piece: the recipes, the scene reference, the CLI reference and the id tables. The same content as separate files is listed in {SITE}/llms.txt.

## Recipes

{demote(strip_title(docs_full['recipes.md']))}

## Scene JSON reference

{demote(strip_title(docs_full['scene.md']))}

## The `springshot` command

{demote(strip_title(docs_full['cli.md']))}

## Id tables

Generated from `springshot list ... --json`. The same data as JSON: {SITE}/data/devices.json, {SITE}/data/widgets.json, {SITE}/data/wallpapers.json, {SITE}/data/apps.json.

### Devices

{table(["id", "name", "points", "pixels"], [(f"`{d['id']}`" + (" (default)" if d['id'] == default_device else ""), d["name"], f"{d['width']} x {d['height']}", f"{d['pixelWidth']} x {d['pixelHeight']}") for d in devices])}

### Widget kinds

{table(["kind", "source"], [(f"`{w['kind']}`", "engine: " + w["about"] if w.get("about") else "built-in widget") for w in widgets])}

### Wallpaper presets

{code_list(wallpapers)}

### Apple's apps

Always drawn with springshot's own icon (App Store artwork in the icon cache is ignored for them).

{table(["id", "Home Screen name", "aliases"], engine_rows + app_rows(apple))}

### Third-party apps

Drawn icons by default; `springshot icons fetch <id>` caches the real App Store artwork locally.

{table(["id", "Home Screen name", "aliases"], app_rows(others))}

### Examples

{examples_md}
"""
emit("llms-full.txt", full)

# --------------------------------------------------------- index pages ---
# The host of SITE_URL may serve an index page at a URL without the trailing
# slash (a proxy that strips it: <site>/playground instead of
# <site>/playground/), where every relative link of the page would resolve
# one level too high. Two things make the pages work there:
#
# * SLASH_SCRIPT, the first element of <head>, puts the slash back in the
#   document's URL before the parser resolves anything. Browsers only.
#   SCANNER_STOP comes right after it. It is a real, harmless policy (no
#   <base>, no plugins), and it is there for its side effect: a browser's
#   preload scanner runs ahead of the script and would ask for the stylesheet,
#   the fonts and the first pictures one level too high (seven 404s per load
#   of the landing page in Chromium); a page with a CSP <meta> gets no
#   speculative request until the parser has passed that tag, and by then the
#   URL is right (Chromium; WebKit sends none either way; Firefox is not held
#   back and wastes those requests, see web/README.md). tools/check-site.sh
#   checks both lines.
# * A client that runs no JavaScript (an agent, a crawler) gets an absolute
#   URL for everything meant for it: the canonical and social URLs, the
#   <link rel="alternate"> hints, every link of the section with id="agents",
#   and every other <a> that leads to a text file of the site (a scene of the
#   gallery, a reference, llms.txt: TEXT_FILE). The page's own script makes
#   those relative again (web/site.js, web/playground/app.js), so a copy of
#   the site served elsewhere links to its own files. The links people
#   navigate with (the other page, the pictures) stay relative.
SLASH_SCRIPT = ('<script>try{!function(l,p){/(\\/|\\.html)$/.test(p)||history.replaceState(null,"",p+"/"+l.search+l.hash)}'
                '(location,location.pathname)}catch(e){}</script>')
SCANNER_STOP = """<meta http-equiv="Content-Security-Policy" content="base-uri 'self'; object-src 'none'">"""
TEXT_FILE = re.compile(r"\.(?:json|md|txt)(?:[?#]|$)")


def site_url(rel):
    return f"{SITE}/{rel}" if rel else SITE


def site_path(value, page_dir):
    """The file under web/ that a link of an index page points at, or None.
    An absolute URL counts when the end of its path is such a file, whatever
    its host: that is how a page written for another SITE_URL is moved."""
    def exists(rel):
        full = os.path.join(WEB, rel)
        return os.path.isfile(full) or (CHECK and full in stale)

    path = value.split("#")[0].split("?")[0]
    if re.match(r"^[a-zA-Z][a-zA-Z0-9+.-]*:", value):
        parts = [x for x in urlsplit(value).path.split("/") if x]
        for i in range(len(parts)):
            if exists("/".join(parts[i:])):
                return "/".join(parts[i:])
        return None
    rel = posixpath.normpath(posixpath.join(page_dir, path))
    return rel if not rel.startswith("..") and exists(rel) else None


def index_page(rel_dir):
    """Fills in the generated parts of web/<rel_dir>/index.html."""
    name = posixpath.join(rel_dir, "index.html")
    doc = read(os.path.join(WEB, name))
    page_url = site_url(rel_dir)
    og_image = f"{SITE}/img/og.png"

    head = re.search(r"<head[^>]*>\n", doc)
    if not head:
        sys.exit(f"error: web/{name} has no <head> on a line of its own")
    rest = doc[head.end():]
    old = re.match(r'(<script>[^<]*replaceState[^<]*</script>\n)?(<meta http-equiv="Content-Security-Policy"[^>]*>\n)?', rest)
    doc = doc[:head.end()] + SLASH_SCRIPT + "\n" + SCANNER_STOP + "\n" + rest[old.end():]

    def attr(pattern, value, required=False):
        nonlocal doc
        doc, n = re.subn(pattern, lambda m: m.group(1) + value + m.group(2), doc)
        if required and n != 1:
            sys.exit(f"error: web/{name}: expected exactly one match of {pattern!r}, found {n}")

    attr(r'(<link rel="canonical" href=")[^"]*(")', page_url, required=True)
    attr(r'(<meta property="og:url" content=")[^"]*(")', page_url)
    attr(r'(<meta property="og:image" content=")[^"]*(")', og_image)
    attr(r'(<meta name="twitter:image" content=")[^"]*(")', og_image)

    def json_ld(m):
        data = json.loads(m.group(2))
        if "url" in data:
            data["url"] = page_url
        if "image" in data:
            data["image"] = og_image
        return m.group(1) + "\n" + json.dumps(data, indent=2, ensure_ascii=False) + "\n" + m.group(3)

    doc = re.sub(r'(<script type="application/ld\+json">)(.*?)(</script>)', json_ld, doc, flags=re.S)

    def agent_link(m):
        value = m.group(2)
        if value.startswith("#") or value.startswith(REPO):
            return m.group(0)
        rel = site_path(value, rel_dir)
        if rel is None:
            if re.match(r"^[a-zA-Z][a-zA-Z0-9+.-]*:", value):
                return m.group(0)  # another site
            sys.exit(f"error: web/{name}: the link {value!r} points at nothing under web/")
        anchor = "#" + value.split("#", 1)[1] if "#" in value else ""
        return m.group(1) + site_url(rel) + anchor + m.group(3)

    doc = re.sub(r'(<link rel="(?:alternate|describedby)"[^>]*?\shref=")([^"]*)(")', agent_link, doc)
    doc = re.sub(
        r'(<section\b[^>]*\bid="agents"[^>]*>)(.*?)(</section>)',
        lambda m: m.group(1) + re.sub(r'(\shref=")([^"]*)(")', agent_link, m.group(2)) + m.group(3),
        doc, flags=re.S,
    )
    doc = re.sub(r'(<a\b[^>]*?\shref=")([^"]*)(")', lambda m: agent_link(m) if TEXT_FILE.search(m.group(2)) else m.group(0), doc)
    # The two places that spell the address of llms.txt out as text.
    doc = re.sub(r"(<!-- For agents:[^>]*?\bStart with )\S+?(\. -->)", lambda m: m.group(1) + f"{SITE}/llms.txt" + m.group(2), doc)
    doc = re.sub(r"(curl -fsSL )https?://[^\s<]+?(/llms\.txt)", lambda m: m.group(1) + SITE + m.group(2), doc)
    emit(name, doc)


index_pages = []  # "" for web/index.html, "playground" for web/playground/index.html
for dirpath, dirnames, files in os.walk(WEB):
    dirnames[:] = sorted(d for d in dirnames if d not in ("test", "pkg", "node_modules"))
    if "index.html" in files:
        rel = posixpath.relpath(dirpath.replace(os.sep, "/"), WEB)
        index_pages.append("" if rel == "." else rel)
for rel in index_pages:
    index_page(rel)

# ---------------------------------------- robots.txt, sitemap, nojekyll ---
AI_AGENTS = [
    "GPTBot", "ChatGPT-User", "OAI-SearchBot", "ClaudeBot", "Claude-User", "Claude-SearchBot", "anthropic-ai",
    "PerplexityBot", "Perplexity-User", "Google-Extended", "GoogleOther", "Applebot", "Applebot-Extended",
    "CCBot", "Amazonbot", "Bytespider", "meta-externalagent", "cohere-ai", "MistralAI-User", "DuckAssistBot",
]
robots = (
    "# springshot. Everything here is public and meant to be read, by people,\n"
    "# crawlers and AI agents alike. Agents: start at llms.txt.\n"
    f"#   {SITE}/llms.txt\n"
    f"#   {SITE}/llms-full.txt\n\n"
    "User-agent: *\nAllow: /\n\n"
    "# AI crawlers and assistants, named so that none has to guess.\n"
    + "".join(f"User-agent: {a}\n" for a in AI_AGENTS)
    + "Allow: /\n\n"
    f"Sitemap: {SITE}/sitemap.xml\n"
)
emit("robots.txt", robots)

# The index pages are listed the way they are linked everywhere else: the
# directory, no trailing slash, no "index.html".
urls = list(index_pages)
urls += ["llms.txt", "llms-full.txt", "docs/recipes.md", "docs/scene.md", "docs/cli.md", "schema/scene.schema.json"]
urls += [f"data/{n}.json" for n in ("apps", "devices", "widgets", "wallpapers")]
urls += [f"examples/{name}.json" for name, _ in examples]
urls += [f for f in ("install.sh", "install.ps1") if os.path.isfile(os.path.join(WEB, f))]
sitemap = (
    '<?xml version="1.0" encoding="UTF-8"?>\n'
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
    + "".join(f"  <url><loc>{site_url(u)}</loc></url>\n" for u in urls)
    + "</urlset>\n"
)
emit("sitemap.xml", sitemap)
emit(".nojekyll", "")

# ------------------------------------------------------- self-checks ---
# Every site link in llms.txt must be a file this run can see under web/.
missing_own, missing_other = [], []
for url in sorted(set(re.findall(re.escape(SITE) + r"(?![\w.-])(?:/[^\s)\"`>]*)?", llms))):
    rel = url[len(SITE) + 1:].rstrip(".,")
    if rel.endswith("/"):
        sys.exit(f"error: llms.txt links to {url}: index pages are linked without the trailing slash")
    target = os.path.join(WEB, rel)
    if rel == "" or os.path.isdir(target):
        target = os.path.join(target, "index.html")
    if os.path.exists(target) or (CHECK and target in stale):
        continue
    # The landing page, the playground and the gallery are built by other tools.
    (missing_other if rel == "" or rel.split("/")[0] in ("playground", "gallery") else missing_own).append(url)
for url in missing_other:
    warn(f"llms.txt links to {url}, which is not in web/ yet (built by another tool)")
if missing_own:
    sys.exit("error: llms.txt links to files that do not exist: " + ", ".join(missing_own))

n_lines = llms.count("\n")
if n_lines > 110:
    warn(f"llms.txt is {n_lines} lines; it is meant to be an index of about 100")

if CHECK:
    if stale:
        print("stale (run tools/build-site-data.sh):")
        for s in stale:
            print("  " + s)
        sys.exit(1)
    print("site data is up to date")
else:
    for w in written:
        print("wrote " + w)
    if not written:
        print("site data is up to date; nothing written")
    for name in ("llms.txt", "llms-full.txt"):
        size = os.path.getsize(os.path.join(WEB, name))
        print(f"{name}: {size} bytes, about {round(size / 4 / 100) * 100} tokens")
    print(f"{len(devices)} devices, {len(apps)} apps, {len(widgets)} widget kinds, {len(wallpapers)} wallpapers, "
          f"{len(examples)} examples; default device {default_device}; site {SITE}")
PY
