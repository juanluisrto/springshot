#!/usr/bin/env bash
# Runs every recipe of web/docs/recipes.md with the real CLI.
#
#   tools/check-recipes.sh
#
# For each ```json block the scene is written to <out>/<nn>-<slug>/scene.json
# next to stand-in files for the names the recipes use (my-icon.png,
# my-widget.png, photo.jpg), then the commands of the ```sh block that follows
# it are run in that directory with `springshot` on PATH. A recipe passes when
# every command exits 0, nothing is written to stderr (so: no warnings) and
# every PNG it names with -o exists.
#
# A block that documents a mistake is preceded by a line such as
#   <!-- expect: exit 4, stderr: does not fit -->
# and passes when `springshot render scene.json -o home.png` ends with that
# exit code and its stderr contains that text.
#
# Widget parameters are not checked by the engine (an unknown one is ignored
# without a warning), so they are checked here:
#   * every parameter of every built-in widget in a recipe scene must change
#     the picture at that widget's size (render with it, render without it,
#     compare), which catches a misspelt or made-up name and a parameter the
#     size does not draw;
#   * every parameter in the tables under the `### `kind`` headings must be
#     used by one of those scenes, so the tables only list names that work;
#   * every `iphone-...` id in the text must be a device of this build.
#
# Then every examples/home-*.json must have its copy in web/examples/, which
# is rendered from that directory: it must render without a warning (so the
# files it refers to were published with it) and be identical to its source.
#
# Environment: SPRINGSHOT_BIN (default: build target/debug/springshot),
# OUT_DIR (default out/check-recipes; the renders stay there to be looked at).
# Needs cargo (unless SPRINGSHOT_BIN is set) and python3 (standard library).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if [ -z "${SPRINGSHOT_BIN:-}" ]; then
  cargo build -q -p springshot-cli
  SPRINGSHOT_BIN="${CARGO_TARGET_DIR:-$root/target}/debug/springshot"
fi
case "$SPRINGSHOT_BIN" in /*) ;; *) SPRINGSHOT_BIN="$root/$SPRINGSHOT_BIN" ;; esac
[ -x "$SPRINGSHOT_BIN" ] || { echo "error: no springshot binary at $SPRINGSHOT_BIN" >&2; exit 1; }

out="${OUT_DIR:-out/check-recipes}"
case "$out" in /*) ;; *) out="$root/$out" ;; esac
rm -rf "$out"
mkdir -p "$out/bin"
ln -s "$SPRINGSHOT_BIN" "$out/bin/springshot"

RECIPES="${RECIPES:-web/docs/recipes.md}" OUT="$out" python3 - <<'PY'
import glob, json, os, re, shutil, struct, subprocess, sys, zlib

root = os.getcwd()
out = os.environ["OUT"]
path = os.environ["RECIPES"]
lines = open(path, encoding="utf-8").read().split("\n")


def png(path, w, h, pixel):
    """A stand-in picture, written with the standard library only."""
    raw = bytearray()
    for y in range(h):
        raw.append(0)
        for x in range(w):
            raw.extend(pixel(x / (w - 1), y / (h - 1)))
    def chunk(tag, data):
        body = tag + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b""))


def icon_pixel(u, v):
    # Green gradient tile with a white disc: a full-bleed square, no rounding.
    if (u - 0.5) ** 2 + (v - 0.5) ** 2 < 0.075:
        return (255, 255, 255)
    return (int(52 + 40 * v), int(199 - 70 * v), int(120 - 30 * v))


def widget_pixel(u, v):
    # Dark card with a row of bars, like a small chart.
    bar = int(u * 14)
    if 0.08 < u < 0.92 and bar % 2 == 1 and v > 0.85 - 0.5 * ((bar * 37) % 11) / 11 and v < 0.86:
        return (48, 209, 88)
    return (int(28 + 16 * v), int(28 + 18 * v), int(34 + 26 * v))


stand_ins = os.path.join(out, "stand-ins")
os.makedirs(stand_ins)
png(os.path.join(stand_ins, "my-icon.png"), 256, 256, icon_pixel)
png(os.path.join(stand_ins, "my-widget.png"), 524, 246, widget_pixel)
shutil.copy(os.path.join(root, "examples/assets/oeschinen-lake.jpg"), os.path.join(stand_ins, "photo.jpg"))

# --- parse: json blocks, the sh block that follows each, expect comments ---
blocks = []  # {"line", "heading", "json", "sh", "expect"}
heading = "top"
i = 0
last_json = None
expect_re = re.compile(r"<!--\s*expect:\s*exit\s+(\d+)\s*(?:,\s*stderr:\s*(.*?))?\s*-->")
while i < len(lines):
    line = lines[i]
    if line.startswith("## "):
        heading = line[3:].strip()
        last_json = None
    m = re.match(r"^```(\w*)\s*$", line)
    if m:
        lang = m.group(1)
        j = i + 1
        while j < len(lines) and not lines[j].startswith("```"):
            j += 1
        if j >= len(lines):
            sys.exit(f"{path}:{i + 1}: unterminated code block")
        body = "\n".join(lines[i + 1:j])
        if lang == "json":
            expect = None
            if i > 0:
                em = expect_re.search(lines[i - 1])
                if em:
                    expect = (int(em.group(1)), em.group(2) or "")
            last_json = {"line": i + 1, "heading": heading, "json": body, "sh": None, "expect": expect}
            blocks.append(last_json)
        elif lang == "sh" and last_json is not None and last_json["sh"] is None:
            last_json["sh"] = body
        i = j
    i += 1

if not blocks:
    sys.exit(f"{path}: no ```json blocks found")

env = dict(os.environ, PATH=os.path.join(out, "bin") + os.pathsep + os.environ["PATH"])
default_cmd = "springshot render scene.json -o home.png"
failed = 0


def png_size(p):
    with open(p, "rb") as f:
        head = f.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    return struct.unpack(">II", head[16:24])


for n, b in enumerate(blocks, 1):
    slug = re.sub(r"[^a-z0-9]+", "-", b["heading"].lower()).strip("-")[:40]
    d = os.path.join(out, f"{n:02d}-{slug}")
    os.makedirs(d)
    for name in os.listdir(stand_ins):
        shutil.copy(os.path.join(stand_ins, name), d)
    with open(os.path.join(d, "scene.json"), "w", encoding="utf-8") as f:
        f.write(b["json"] + "\n")
    cmd = b["sh"] if b["sh"] is not None and b["expect"] is None else default_cmd
    r = subprocess.run(["bash", "-euo", "pipefail", "-c", cmd], cwd=d, env=env, capture_output=True, text=True)
    where = f"{path}:{b['line']} ({b['heading']})"
    problems = []
    if b["expect"] is None:
        if b["sh"] is None:
            problems.append("no ```sh block follows this scene")
        if r.returncode != 0:
            problems.append(f"exit {r.returncode}")
        if r.stderr.strip():
            problems.append("stderr: " + r.stderr.strip().replace("\n", " | "))
        outputs = re.findall(r"-o\s+\"?([\w.-]+\.png)", cmd)
        sizes = []
        for o in dict.fromkeys(outputs):
            p = os.path.join(d, o)
            size = png_size(p) if os.path.exists(p) else None
            if size is None:
                problems.append(f"{o} was not written")
            else:
                sizes.append(f"{o} {size[0]}x{size[1]}")
        pngs = sorted(x for x in os.listdir(d) if x.endswith(".png") and x not in os.listdir(stand_ins))
        detail = ", ".join(sizes) if sizes else ""
        if len(pngs) > len(sizes):
            detail += f" (+{len(pngs) - len(sizes)} more PNG)"
    else:
        code, text = b["expect"]
        if r.returncode != code:
            problems.append(f"expected exit {code}, got {r.returncode}")
        if text and text not in r.stderr:
            problems.append(f"expected stderr to contain {text!r}, got: {r.stderr.strip()!r}")
        detail = f"exit {code}" + (f", stderr has {text!r}" if text else "") + " as documented"
    if problems:
        failed += 1
        print(f"FAIL  {where}: " + "; ".join(problems))
    else:
        print(f"ok    {where}: {detail}")

print(f"{len(blocks) - failed} of {len(blocks)} recipe scenes passed; renders in {os.path.relpath(out, root)}/")

# --- widget parameters: every one in a recipe must do something ------------
def cli_json(*args):
    return json.loads(subprocess.run(["springshot", *args], env=env, capture_output=True, text=True, check=True).stdout)


builtin = {w["kind"] for w in cli_json("list", "widgets", "--json") if w.get("source") != "engine"}
wdir = os.path.join(out, "widget-params")
os.makedirs(wdir)


def widget_png(kind, size, scene, params):
    cmd = ["springshot", "widget", kind, "--size", size, "--params", json.dumps(params), "-o", "-",
           "--appearance", scene.get("appearance", "light")]
    for flag, key in (("--now", "now"), ("--device", "device")):
        if isinstance(scene.get(key), str):
            cmd += [flag, scene[key]]
    r = subprocess.run(cmd, cwd=wdir, env=env, capture_output=True)
    return r.stdout if r.returncode == 0 and not r.stderr.strip() else None


used = {}   # kind -> parameter names used by a recipe scene
checked = dead = 0
for b in blocks:
    if b["expect"] is not None:
        continue
    scene = json.loads(b["json"])
    for item in scene.get("items") or []:
        w = item.get("widget") if isinstance(item, dict) else None
        if not isinstance(w, dict) or w.get("kind") not in builtin:
            continue
        kind, size = w["kind"], item.get("size", "small")
        params = {k: v for k, v in w.items() if k != "kind"}
        used.setdefault(kind, set()).update(params)
        full = widget_png(kind, size, scene, params)
        for name in params:
            checked += 1
            without = widget_png(kind, size, scene, {k: v for k, v in params.items() if k != name})
            if full is None or without is None:
                dead += 1
                print(f"FAIL  {path}:{b['line']} ({b['heading']}): `springshot widget {kind} --size {size}` "
                      f"does not render cleanly with these parameters")
                break
            if full == without:
                dead += 1
                print(f"FAIL  {path}:{b['line']} ({b['heading']}): parameter \"{name}\" of the {size} {kind} widget "
                      f"changes nothing: the kind does not know it, or this size does not draw it")
print(f"{checked - dead} of {checked} widget parameters in the recipe scenes change the picture at their size")
failed += dead

# --- the parameter tables only list parameters a scene exercises ------------
tabled = {}   # kind -> [(line number, name)]
kind = None
for n, line in enumerate(lines, 1):
    m = re.match(r"^### `([a-z-]+)`\s*$", line)
    if m:
        kind = m.group(1)
    elif line.startswith("## "):
        kind = None
    elif kind and line.startswith("| `"):
        for name in re.findall(r"`([A-Za-z]+)`", line.split("|")[1]):
            tabled.setdefault(kind, []).append((n, name))
rows = untested = 0
for kind, names in tabled.items():
    for n, name in names:
        rows += 1
        if kind not in builtin:
            untested += 1
            print(f"FAIL  {path}:{n}: a parameter table for `{kind}`, which is not a built-in widget kind")
        elif name not in used.get(kind, ()):
            untested += 1
            print(f"FAIL  {path}:{n}: `{name}` is in the `{kind}` table but no recipe scene uses it, so nothing shows it works")
if tabled:
    print(f"{rows - untested} of {rows} parameters in the widget tables ({', '.join(tabled)}) are exercised by a recipe scene")
failed += untested

# --- device ids named in the text exist -------------------------------------
device_ids = {d["id"] for d in cli_json("list", "devices", "--json")}
named = sorted(set(re.findall(r"`(iphone-[a-z0-9-]+)`", "\n".join(lines))))
unknown = [d for d in named if d not in device_ids]
for d in unknown:
    print(f"FAIL  {path}: names the device `{d}`, which `springshot list devices` does not have")
print(f"{len(named) - len(unknown)} of {len(named)} device ids named in the text exist")
failed += len(unknown)

# --- the published example scenes, from where the site serves them ---------
# web/examples/ must be self-contained: every file a scene refers to is there.
site_examples = os.path.join(root, "web", "examples")
sources = sorted(os.path.basename(f) for f in glob.glob(os.path.join(root, "examples", "home-*.json")))
copies = sorted(f for f in os.listdir(site_examples) if f.endswith(".json")) if os.path.isdir(site_examples) else []
if not sources:
    failed += 1
    print("FAIL  examples/ has no home-*.json scenes")
bad = 0
for f in sources:
    if f not in copies:
        bad += 1
        print(f"FAIL  examples/{f} has no copy in web/examples/: run tools/build-site-data.sh")
for f in copies:
    if f not in sources:
        bad += 1
        print(f"FAIL  web/examples/{f} has no source in examples/: run tools/build-site-data.sh")
names = [f for f in sources if f in copies]
os.makedirs(os.path.join(out, "examples"))
for f in names:
    target = os.path.join(out, "examples", f[:-5] + ".png")
    r = subprocess.run(["springshot", "render", f, "-o", target], cwd=site_examples, env=env, capture_output=True, text=True)
    same = open(os.path.join(site_examples, f), "rb").read() == open(os.path.join(root, "examples", f), "rb").read() \
        if os.path.exists(os.path.join(root, "examples", f)) else False
    if r.returncode != 0 or r.stderr.strip() or not same:
        bad += 1
        why = f"exit {r.returncode} {r.stderr.strip()}" if (r.returncode or r.stderr.strip()) else "differs from examples/" + f
        print(f"FAIL  web/examples/{f}: {why}")
print(f"{len(sources) - bad} of {len(sources)} scenes of examples/home-*.json are in web/examples/, render there without a warning "
      "and equal their source" if bad <= len(sources) else f"{bad} problems in web/examples/")
sys.exit(1 if failed or bad else 0)
PY
