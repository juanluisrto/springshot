#!/usr/bin/env bash
# Regenerates everything on the landing page (web/index.html) that is made
# from the engine rather than written by hand:
#
#   web/img/*.webp            the hero, the scene-to-picture demo and the
#                             "what you can control" pictures, all rendered by
#                             the springshot CLI (then scaled or cropped)
#   web/img/og.png            the 1200x630 social card, composed from renders
#   web/img/fonts/*.woff2     Latin subsets of Inter from assets/fonts (OFL 1.1)
#   web/index.html            the blocks between <!-- gen:NAME --> and
#                             <!-- /gen:NAME -->: the counts, the demo scene,
#                             the gallery and the device list, and the width
#                             and height of the pictures above. The device list
#                             and the counts come from `springshot list ... --json`,
#                             the gallery from web/gallery/*.webp, its titles
#                             from tools/gallery-captions.json.
#   README.md                 the gen:device-ids block (the ids of the device table)
#
#   tools/gallery.sh && tools/site-images.sh
#   tools/site-images.sh --check   # write nothing; exit 1 when web/index.html or
#                                  # README.md is behind the engine, the examples
#                                  # or web/gallery/, or a picture is missing
#
# Run it after changing the engine, an icon, a widget, a device or an example.
# Needs cargo (unless SPRINGSHOT_BIN names the CLI) and python3 with Pillow
# (WebP support); the fonts are only re-subset when fontTools and brotli are
# installed (pip install fonttools brotli). Scratch files go to out/site/site/.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

check=0
for arg in "$@"; do
  case "$arg" in
    --check) check=1 ;;
    -h|--help) sed -n '2,27p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "error: unknown argument $arg (see --help)" >&2; exit 2 ;;
  esac
done

if [ -n "${SPRINGSHOT_BIN:-}" ]; then
  bin="$SPRINGSHOT_BIN"
else
  cargo build -q -p springshot-cli
  bin="${CARGO_TARGET_DIR:-$root/target}/debug/springshot"
fi
# The committed pictures must show the drawn icons, never real App Store
# artwork: `springshot render` prefers an icon it finds in an icon cache
# (`springshot icons fetch`). A project cache stops the script; the user cache
# is pointed at an empty directory for the renders below.
for cache in .springshot-cache/icons examples/.springshot-cache/icons; do
  if [ -d "$cache" ] && [ -n "$(ls -A "$cache" 2>/dev/null)" ]; then
    echo "error: $cache holds fetched app icons. The site's pictures must use the drawn icons: move it away and run again." >&2
    exit 1
  fi
done
no_cache="$(mktemp -d)"
trap 'rm -rf "$no_cache"' EXIT
export XDG_CACHE_HOME="$no_cache"
unset SPRINGSHOT_FONT_DIR

if [ "$check" = 1 ]; then tmp="out/site/site/check"; else tmp="out/site/site/img-src"; fi
rm -rf "$tmp"
mkdir -p "$tmp" web/img/fonts

# render <name> <scene> [flags...]  ->  $tmp/<name>.png
# With --check only the pictures whose size is printed on the page are drawn.
render() {
  local name="$1"
  shift
  if [ "$check" = 1 ] && [ "$name" != demo ]; then return 0; fi
  "$bin" render "$@" -o "$tmp/$name.png"
  echo "rendered $name"
}

# ---------------------------------------------------------------- hero ----
# The newest phone stands in front (the page's alt text describes this scene).
hero=examples/home-iphone-18.json
[ -f "$hero" ] || hero=examples/home-widgets.json
render hero-center "$hero" --frame=silver
render hero-left   examples/home-dark.json    --frame=black
render hero-right  examples/home-tracker.json --frame=silver

# -------------------------------------------------- scene to picture ----
# The scene printed on the page is this file, byte for byte. Lines are kept
# under 46 characters so that it fits a phone screen without scrolling.
cat > "$tmp/demo.json" <<'JSON'
{
  "wallpaper": "aurora",
  "items": [
    {
      "widget": {
        "kind": "weather",
        "city": "Lisbon",
        "temp": 22
      },
      "size": "small",
      "label": "Weather"
    },
    "photos", "camera",
    { "app": "messages", "badge": 3 },
    "maps",
    "notes", "tv", "podcasts", "settings"
  ],
  "dock": ["phone", "safari", "mail", "music"]
}
JSON
render demo "$tmp/demo.json"

# ------------------------------------------------ what you can control ----
classic=examples/home-classic.json

# Wallpaper: your image, blurred.
render wall-blur-0  examples/home-photo.json --wallpaper-blur 0
render wall-blur-8  examples/home-photo.json --wallpaper-blur 8
render wall-blur-24 examples/home-photo.json --wallpaper-blur 24

# Icon size.
render size-regular "$classic"
render size-large   "$classic" --icon-size large

# Icon theme (the light one is size-regular).
render theme-dark   "$classic" --appearance dark --icons dark --wallpaper graphite
render theme-tinted "$classic" --appearance dark --tint ff9500 --wallpaper midnight

# Style: the foot of the same scene in both styles.
render style-ios26 examples/home-widgets.json --style ios26
render style-ios18 examples/home-widgets.json --style ios18

# Status bar: only the top strip of each render is kept.
cat > "$tmp/status.json" <<'JSON'
{ "wallpaper": "ocean", "items": [], "dock": [] }
JSON
render status-1 "$tmp/status.json"
render status-2 "$tmp/status.json" --now 2026-06-09T21:41 --hour24 --network 5G --battery 15
render status-3 "$tmp/status.json" --battery 80 --charging --battery-percentage --signal 2 --wifi 1
render status-4 "$tmp/status.json" --time 12:30 --network LTE --signal 3 --battery 35 --battery-percentage

# Frame: the bare screenshot (size-regular again), rounded corners, a bezel.
python3 - "$classic" "$tmp/rounded.json" <<'ROUNDED'
import json, sys
scene = json.load(open(sys.argv[1]))
scene["roundedCorners"] = True
json.dump(scene, open(sys.argv[2], "w"))
ROUNDED
render frame-rounded "$tmp/rounded.json"
render frame-bezel   "$classic" --frame=orange

# Widgets: system look-alikes, generic kinds, your own picture.
widget() {
  local name="$1"
  shift
  if [ "$check" = 1 ]; then return 0; fi
  "$bin" widget "$@" --bare -o "$tmp/$name.png"
  echo "rendered $name"
}
widget widget-weather  weather  --size small --params '{"city":"Lisbon","temp":22,"condition":"partly-cloudy","conditionText":"Partly Cloudy","high":26,"low":17,"unit":"C"}'
widget widget-fitness  fitness  --size small --appearance dark
widget widget-stat     stat     --size small --params examples/widgets/stat-steps-small.json
widget widget-text     text     --size small --params examples/widgets/text-quote-gradient.json
widget widget-own      image    --size medium --params '{"src":"examples/assets/fernway-widget-medium.svg"}'

# Devices: one framed render per distinct screen size, from the device list.
# Within a size the newest model comes first and is the one rendered.
"$bin" list devices --json    > "$tmp/devices.json"
"$bin" list apps --json       > "$tmp/apps.json"
"$bin" list widgets --json    > "$tmp/widgets.json"
"$bin" list wallpapers --json > "$tmp/wallpapers.json"
python3 - "$tmp/devices.json" "$tmp/device-groups.json" <<'PY' > "$tmp/device-sizes.txt"
import json, re, sys

groups = {}
for d in json.load(open(sys.argv[1])):
    size = (round(d["width"]), round(d["height"]))
    groups.setdefault(size, []).append(d)


def model(d):
    m = re.match(r"iPhone (\d+)", d["name"])
    return int(m.group(1)) if m else -1


out = []
for size in sorted(groups):
    members = sorted(groups[size], key=model, reverse=True)  # stable: list order within a model
    out.append({
        "width": size[0],
        "height": size[1],
        "id": members[0]["id"],
        "names": [d["name"] for d in members],
        "provisional": any(d.get("provisional") for d in members),
    })
    print(members[0]["id"])
json.dump(out, open(sys.argv[2], "w"))
PY
while read -r id; do
  render "device-$id" examples/home-widgets.json --device "$id" --frame=natural
done < "$tmp/device-sizes.txt"

# ------------------------------------- scale, crop, compose, write HTML ----
python3 - "$root" "$tmp" "$check" "$hero" <<'PY'
import html, json, pathlib, re, sys

from PIL import Image, ImageDraw, ImageFont

root = pathlib.Path(sys.argv[1])
tmp = root / sys.argv[2]
CHECK = sys.argv[3] == "1"
hero_scene = pathlib.Path(sys.argv[4])
img = root / "web" / "img"
total = 0
stale = []  # --check: what is behind


def save(build, name, quality=80):
    """Writes web/img/<name>.webp from the picture build() returns and returns
    (width, height). With --check nothing is drawn: the size is read from the
    file that is there."""
    global total
    dst = img / f"{name}.webp"
    if CHECK:
        if not dst.exists():
            stale.append(f"web/img/{name}.webp is missing")
            return (1, 1)
        return Image.open(dst).size
    im = build()
    im.save(dst, "WEBP", quality=quality, method=6)
    total += dst.stat().st_size
    print(f"  web/img/{name}.webp  {im.width}x{im.height}  {dst.stat().st_size // 1024} KB")
    return im.size


def load(name):
    return Image.open(tmp / f"{name}.png").convert("RGBA")


def fit(im, width):
    return im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)


sizes = {}

# Hero and demo.
sizes["hero-center"] = save(lambda: fit(load("hero-center"), 660), "hero-center", 82)
sizes["hero-left"] = save(lambda: fit(load("hero-left"), 520), "hero-left", 80)
sizes["hero-right"] = save(lambda: fit(load("hero-right"), 520), "hero-right", 80)
sizes["demo"] = save(lambda: fit(load("demo"), 603), "demo", 82)

# Whole phones for the control plates.
for name in [
    "wall-blur-0", "wall-blur-8", "wall-blur-24", "size-regular", "size-large",
    "theme-dark", "theme-tinted",
]:
    sizes[name] = save(lambda: fit(load(name), 402), name, 78)


# Style: the foot of the screen (labels of the last row, Search pill, dock),
# where the two styles differ most.
def foot(name):
    im = load(name)
    return fit(im.crop((0, round(im.height * 0.735), im.width, im.height)), 804)


for name in ["style-ios26", "style-ios18"]:
    sizes[name] = save(lambda: foot(name), name, 82)


# Status bar: the top 62 pt, at the pixels of the render (1206 wide: they are
# shown about 460 CSS px wide, so this stays sharp on a 2x screen).
def strip(name):
    im = load(name)
    return im.crop((0, 0, im.width, round(62 * im.width / 402)))


for n in range(1, 5):
    sizes[f"status-{n}"] = save(lambda: strip(f"status-{n}"), f"status-{n}", 84)


# Frame: the top of each, all three cut to one shape so that their captions
# line up (the framed render is wider than the screen, so 70% of its height
# would be a different shape).
def top(name):
    im = fit(load(name), 402)
    return im.crop((0, 0, 402, 612))


for name, src in [("frame-none", "size-regular"), ("frame-rounded", "frame-rounded"), ("frame-bezel", "frame-bezel")]:
    sizes[name] = save(lambda: top(src), name, 78)


# Widgets at 2 px per point.
def two_thirds(name):
    im = load(name)
    return fit(im, round(im.width * 2 / 3))


for name in ["widget-weather", "widget-fitness", "widget-stat", "widget-text", "widget-own"]:
    sizes[name] = save(lambda: two_thirds(name), name, 84)

# Devices: every distinct size at the same scale (1 px per point, a third of
# the render), so the pictures compare.
devices = json.loads((tmp / "devices.json").read_text())
groups = [  # [(points width, points height), id of the rendered device, [names], layout is provisional]
    [(g["width"], g["height"]), g["id"], g["names"], g["provisional"]]
    for g in json.loads((tmp / "device-groups.json").read_text())
]


def third(name):
    im = load(name)
    return fit(im, round(im.width / 3))


for size, dev, _names, _provisional in groups:
    sizes[f"device-{dev}"] = save(lambda: third(f"device-{dev}"), f"device-{dev}", 78)

for old in img.glob("device-*.webp"):
    if old.stem not in sizes:
        if CHECK:
            stale.append(f"web/img/{old.name} is for a screen size that no device has any more")
        else:
            old.unlink()

if not CHECK:
    print(f"  {total // 1024} KB of WebP in web/img/")

# ------------------------------------------------------------- og.png ----
def social_card():
    W, H = 1200, 630
    card = Image.new("RGB", (W, H), "#0e0e0d")
    draw = ImageDraw.Draw(card)
    display = ImageFont.truetype(str(fonts / "InterDisplay-SemiBold.otf"), 84)
    text = ImageFont.truetype(str(fonts / "Inter-Regular.otf"), 28)
    mono_like = ImageFont.truetype(str(fonts / "Inter-Medium.otf"), 22)
    shots = ["home-widgets", "home-dark", "home-tracker"]
    x, shot_w = 624, 176
    for i, name in enumerate(shots):
        src = root / "docs" / "gallery" / f"{name}.png"
        if not src.exists():
            continue
        im = fit(Image.open(src).convert("RGB"), shot_w)
        # The mask is drawn at 4x and scaled down, for smooth corners.
        mask = Image.new("L", (im.width * 4, im.height * 4), 0)
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, mask.width - 1, mask.height - 1), radius=26 * 4, fill=255)
        mask = mask.resize(im.size, Image.LANCZOS)
        y = 96 + (56 if i % 2 else 0)
        card.paste(im, (x, y), mask)
        x += shot_w + 18
    # Brand mark: the favicon's four tiles.
    mx, my, cell, gap = 72, 150, 26, 9
    for r in range(2):
        for c in range(2):
            fill = "#ecebe6" if (r, c) != (1, 1) else "#6f6e68"
            draw.rounded_rectangle((mx + c * (cell + gap), my + r * (cell + gap), mx + c * (cell + gap) + cell, my + r * (cell + gap) + cell), radius=7, fill=fill)
    draw.text((72, 236), "springshot", font=display, fill="#ecebe6")
    draw.text((74, 352), "Draw an iOS Home Screen from JSON.", font=text, fill="#ecebe6")
    draw.text((74, 392), "No simulator, no browser.", font=text, fill="#9a988f")
    draw.text((74, 508), "scene.json  ->  home.png", font=mono_like, fill="#9a988f")
    card.save(img / "og.png", "PNG", optimize=True)
    print(f"  web/img/og.png  {W}x{H}  {(img / 'og.png').stat().st_size // 1024} KB")


fonts = root / "assets" / "fonts"
if not CHECK:
    social_card()
# -------------------------------------------------------------- fonts ----
try:
    if CHECK:
        raise KeyError
    from fontTools import subset
    from fontTools.ttLib import TTFont
    import brotli  # noqa: F401  (WOFF2 needs it)

    ranges = list(range(0x20, 0x7F)) + list(range(0xA0, 0x100)) + [
        0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2026, 0x2192, 0x00D7, 0x00B7, 0x2022, 0x2032, 0x2033,
    ]
    for src, dst in [
        ("Inter-Regular.otf", "inter-regular.woff2"),
        ("Inter-Medium.otf", "inter-medium.woff2"),
        ("Inter-SemiBold.otf", "inter-semibold.woff2"),
        ("InterDisplay-SemiBold.otf", "inter-display-semibold.woff2"),
    ]:
        opts = subset.Options()
        opts.flavor = "woff2"
        opts.layout_features = ["kern", "liga", "calt", "ccmp", "locl", "mark", "mkmk", "tnum", "case", "zero", "ss01", "cv11"]
        opts.name_IDs = [1, 2, 3, 4, 6, 13, 14]
        opts.notdef_outline = True
        opts.desubroutinize = True
        # recalcTimestamp=False: the file keeps the source's "modified" date, so
        # that the same input gives the same bytes on every run.
        font = TTFont(fonts / src, recalcTimestamp=False)
        s = subset.Subsetter(opts)
        s.populate(unicodes=ranges)
        s.subset(font)
        font.flavor = "woff2"
        font.save(img / "fonts" / dst)
        print(f"  web/img/fonts/{dst}  {(img / 'fonts' / dst).stat().st_size // 1024} KB")
except ImportError:
    print("  fontTools or brotli missing: web/img/fonts/ left as it is", file=sys.stderr)
except KeyError:
    pass

# --------------------------------------------------- web/index.html ----
page = root / "web" / "index.html"
if not page.exists():
    print("  web/index.html not found: nothing to fill in", file=sys.stderr)
    sys.exit(1 if CHECK else 0)
doc = page.read_text(encoding="utf-8")
# The site's address, as tools/build-site-data.sh wrote it into the page.
canonical = re.search(r'<link rel="canonical" href="([^"]+)"', doc)
if not canonical:
    sys.exit("error: web/index.html has no <link rel=\"canonical\">: run tools/build-site-data.sh")
site = canonical.group(1).rstrip("/")


def fill_in(text, where, name, body):
    pattern = re.compile(rf"(<!-- gen:{re.escape(name)} -->)(.*?)(<!-- /gen:{re.escape(name)} -->)", re.S)
    if not pattern.search(text):
        print(f"  {where} has no gen:{name} block", file=sys.stderr)
        return text
    return pattern.sub(lambda m: m.group(1) + body + m.group(3), text)


def fill(name, body):
    """Every gen:<name> block of web/index.html (a name may be used twice)."""
    global doc
    doc = fill_in(doc, "web/index.html", name, body)


def esc(s):
    return html.escape(str(s), quote=True)


# Counts.
apps = json.loads((tmp / "apps.json").read_text())
widgets = json.loads((tmp / "widgets.json").read_text())
wallpapers = json.loads((tmp / "wallpapers.json").read_text())
builtin_widgets = [w for w in widgets if w.get("source") == "builtin"]
for key, value in {
    "n-apps": len(apps),
    "n-widgets": len(builtin_widgets),
    "n-devices": len(devices),
    "n-wallpapers": len(wallpapers),
    "n-sizes": len(groups),
}.items():
    fill(key, str(value))

# The demo scene, highlighted.
token = re.compile(r'("(?:[^"\\]|\\.)*")(\s*:)?|(-?\d+(?:\.\d+)?|true|false|null)')


def highlight(source):
    out, pos = [], 0
    for m in token.finditer(source):
        out.append(esc(source[pos:m.start()]))
        if m.group(1) and m.group(2):
            out.append(f'<span class="k">{esc(m.group(1))}</span>{esc(m.group(2))}')
        elif m.group(1):
            out.append(f'<span class="s">{esc(m.group(1))}</span>')
        else:
            out.append(f'<span class="n">{esc(m.group(3))}</span>')
        pos = m.end()
    out.append(esc(source[pos:]))
    return "".join(out)


demo = (tmp / "demo.json").read_text(encoding="utf-8").rstrip("\n")
json.loads(demo)
fill("demo-scene", highlight(demo))
demo_png = Image.open(tmp / "demo.png")
fill("demo-size", f"{demo_png.width} &times; {demo_png.height}")

# The gallery, from web/gallery/<name>.webp, in the order of
# tools/gallery-captions.json (also read by tools/build-wasm.sh for the
# playground's menu). A scene that is not in it is described from its own JSON.
captions = {
    name: (c["title"], c["text"])
    for name, c in json.loads((root / "tools" / "gallery-captions.json").read_text(encoding="utf-8")).items()
}
order = list(captions)
device_names = {d["id"]: d["name"] for d in devices}
gallery = root / "web" / "gallery"
names = sorted(
    (p.stem for p in gallery.glob("home-*.webp") if "@" not in p.stem),
    key=lambda n: (order.index(n) if n in order else len(order), n),
)
items = []
for name in names:
    im = Image.open(gallery / f"{name}.webp")
    w, h = im.size
    cut = im.convert("RGBA").getpixel((0, 0))[3] < 255
    scene = {}
    try:
        scene = json.loads((root / "examples" / f"{name}.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        pass
    device = device_names.get(str(scene.get("device", "")).lower(), "")
    if name in captions:
        title, text = captions[name]
    else:
        title = name.removeprefix("home-").replace("-", " ").capitalize()
        bits = [device or "The default device", str(scene.get("appearance", "light")) + " appearance"]
        if scene.get("style"):
            bits.append(f"<code>{esc(scene['style'])}</code> style")
        if scene.get("frame"):
            bits.append("in a device frame")
        text = ", ".join(bits) + "."
    alt = f"Rendered Home Screen: {re.sub('<[^>]+>', '', text)}"
    big = f"gallery/{name}@2x.webp" if (gallery / f"{name}@2x.webp").exists() else f"gallery/{name}.webp"
    small = f"gallery/{name}@0.5x.webp"
    srcset = ""
    if (gallery / f"{name}@0.5x.webp").exists():
        sw = Image.open(gallery / f"{name}@0.5x.webp").width
        srcset = f' srcset="{small} {sw}w, gallery/{name}.webp {w}w" sizes="(min-width: 1100px) 220px, (min-width: 700px) 23vw, 45vw"'
    # The scene's copy on the site. tools/build-site-data.sh publishes every
    # examples/home-*.json there, so the link is the same whichever of the two
    # scripts ran first; --check fails while the copy is missing. The link is
    # absolute, like every link of the page to a text file (an agent follows
    # it without running the page's script: tools/build-site-data.sh).
    scene_url = f"{site}/examples/{name}.json"
    if not (root / "examples" / f"{name}.json").exists():
        stale.append(f"web/gallery/{name}.webp has no examples/{name}.json: remove the picture or restore the scene")
    elif not (root / "web" / "examples" / f"{name}.json").exists():
        stale.append(f"web/examples/{name}.json is missing: run tools/build-site-data.sh")
        print(f"  web/examples/{name}.json is not there yet: run tools/build-site-data.sh before publishing", file=sys.stderr)
    items.append(
        f"""
      <li class="shot{' shot--cut' if cut else ''}">
        <a class="shot-img" href="{big}" data-zoom="{esc(name)}" aria-label="{esc(title)}: view larger">
          <img src="gallery/{name}.webp"{srcset} width="{w}" height="{h}" loading="lazy" decoding="async" alt="{esc(alt)}">
        </a>
        <h3>{esc(title)}</h3>
        <p>{text}</p>
        <p class="shot-links"><a href="{scene_url}">{name}.json</a><a href="playground/?example={name}">Edit in playground</a></p>
      </li>"""
    )
fill("gallery", "".join(items) + "\n    ")

# The devices, one figure per distinct screen size. Every picture is drawn
# at the same number of pixels per point, and the page keeps it that way: a
# figure's width is its picture's share of the widest row. The rows are
# worked out here for one, two and three rows (wide, tablet and phone
# screens): each split is the one whose widest row is narrowest.
def rows(widths, k):
    """widths cut into at most k consecutive rows: (widest row sum, most items in a row, [row lengths])."""
    best = None

    def walk(start, left, acc):
        nonlocal best
        if start == len(widths):
            cand = (max(sum(widths[a:b]) for a, b in acc), max(b - a for a, b in acc), [b - a for a, b in acc])
            if best is None or cand[:2] < best[:2]:
                best = cand
            return
        if left == 0:
            return
        for end in range(start + 1, len(widths) + 1):
            walk(end, left - 1, acc + [(start, end)])

    walk(0, k, [])
    return best


pic_w = [sizes[f"device-{g[1]}"][0] for g in groups]
pic_h = max(sizes[f"device-{g[1]}"][1] for g in groups)
splits = {k: rows(pic_w, k) for k in (1, 2, 3)}
breaks = {k: set() for k in (2, 3)}  # index of the figure a row ends with
for k in (2, 3):
    at = 0
    for length in splits[k][2][:-1]:
        at += length
        breaks[k].add(at - 1)
figs = []
for i, (size, dev, dev_names, provisional) in enumerate(groups):
    w, h = sizes[f"device-{dev}"]
    # "iPhone" once per column, then the models: the columns are narrow.
    family = all(n.startswith("iPhone ") for n in dev_names)
    listed = ('<span class="fam">iPhone</span>' if family else "") + "<ul>" + "".join(
        f"<li>{esc(n[7:] if family else n)}</li>" for n in dev_names
    ) + "</ul>" + ('<span class="prov">layout approximate</span>' if provisional else "")
    figs.append(
        f"""
          <figure class="device" style="--w:{w}">
            <div class="device-pic"><img src="img/device-{dev}.webp" width="{w}" height="{h}" loading="lazy" decoding="async" alt="The same scene on a {size[0]} by {size[1]} point screen ({esc(dev_names[0])})"></div>
            <figcaption><span class="pt">{size[0]} &times; {size[1]} pt</span>{listed}</figcaption>
          </figure>"""
        + "".join(f'\n          <span class="devices-brk devices-brk--{k}"></span>' for k in (2, 3) if i in breaks[k])
    )
props = ";".join(f"--sum{k}:{splits[k][0]};--n{k}:{splits[k][1]}" for k in (1, 2, 3)) + f";--tall:{pic_h}"
fill("devices", f'\n        <div class="devices" style="{props}">' + "".join(figs) + "\n        </div>\n        ")
# "the iPhone 15 to the iPhone 18 line-up", from the model numbers in the names.
models = sorted({int(m.group(1)) for d in devices for m in [re.match(r"iPhone (\d+)", d["name"])] if m})
if models:
    fill("device-range", f", from the iPhone {models[0]} to the iPhone {models[-1]} line-up," if len(models) > 1 else f" of the iPhone {models[0]} line-up")
tallest = max(d["height"] for d in devices)
fill("device-flag", next(d["id"] for d in devices if d["height"] == tallest))

# Which phone stands in front of the hero.
try:
    front = device_names.get(str(json.loads((root / hero_scene).read_text(encoding="utf-8")).get("device", "")).lower(), "")
except (OSError, ValueError):
    front = ""
fill(
    "hero-caption",
    (f"In front: {esc(front)}, rendered from " if front else "In front: ")
    + f'<a href="{site}/examples/{hero_scene.name}">{hero_scene.name}</a>',
)

# width/height of every hand-written <img src="img/<name>.webp"> follow the files.
def dims(m):
    w, h = sizes.get(m.group(2), (m.group(4), m.group(5)))
    return f'{m.group(1)}{m.group(2)}{m.group(3)}width="{w}" height="{h}"'


doc = re.sub(r'(<img\b[^>]*?src="img/)([a-z0-9-]+)(\.webp"[^>]*?)width="(\d+)" height="(\d+)"', dims, doc)

# README.md: the ids of its device table, in the engine's order.
readme = root / "README.md"
readme_old = readme.read_text(encoding="utf-8")
readme_new = fill_in(readme_old, "README.md", "device-ids", ", ".join(f"`{d['id']}`" for d in devices))

if CHECK:
    if doc != page.read_text(encoding="utf-8"):
        old = page.read_text(encoding="utf-8")
        blocks = [
            n for n in sorted(set(re.findall(r"<!-- gen:([a-z0-9-]+) -->", doc)))
            if re.findall(rf"<!-- gen:{n} -->(.*?)<!-- /gen:{n} -->", doc, re.S) != re.findall(rf"<!-- gen:{n} -->(.*?)<!-- /gen:{n} -->", old, re.S)
        ]
        stale.append("web/index.html is stale" + (f" (gen: {', '.join(blocks)})" if blocks else " (width/height of a picture)"))
    if readme_new != readme_old:
        stale.append("README.md is stale (gen: device-ids)")
    for line in stale:
        print(f"  STALE  {line}", file=sys.stderr)
    if stale:
        print("  run tools/gallery.sh, tools/build-site-data.sh, tools/site-images.sh, tools/build-wasm.sh and commit the result", file=sys.stderr)
        sys.exit(1)
    print(f"  web/index.html and README.md are up to date: {len(names)} gallery entries, {len(devices)} devices in {len(groups)} sizes")
    sys.exit(0)

page.write_text(doc, encoding="utf-8")
if readme_new != readme_old:
    readme.write_text(readme_new, encoding="utf-8")
print(f"  web/index.html: counts, demo scene, {len(names)} gallery entries, {len(devices)} devices in {len(groups)} sizes")
PY
