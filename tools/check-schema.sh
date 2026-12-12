#!/usr/bin/env bash
# Tests web/schema/scene.schema.json with a real validator (python jsonschema,
# draft 2020-12).
#
#   tools/check-schema.sh
#
# 1. The schema itself is a valid draft 2020-12 schema, and its generated
#    enums equal the live `springshot list ... --json` output.
# 2. Valid: every examples/*.json and web/examples/*.json, every ```json
#    scene in web/docs/recipes.md and web/llms.txt, and a set of scenes that
#    use each shorthand the engine accepts (bare-string item, bare-string
#    wallpaper, frame bool|string, icons string|object, ...). Each shorthand
#    scene is also rendered: the engine must accept it without a warning.
# 3. Invalid: a set of deliberately wrong scenes. The schema must reject each
#    one, and the engine must do what the case says it does: exit 3 (invalid
#    scene), exit 4 (does not fit), a warning, or nothing at all ("silent":
#    the scenes the schema exists to catch).
# 4. Useful messages: for a wrong value inside a wallpaper, icons or item
#    object the first error must point at the faulty field (for example
#    /wallpaper/dim), not at the whole object, so that an agent can repair
#    the scene from the message alone.
#
# Environment: SPRINGSHOT_BIN (default: build target/debug/springshot).
# Needs python3 with the jsonschema package (installed with pip when missing).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if ! python3 -c "import jsonschema, sys; sys.exit(0 if hasattr(jsonschema, 'Draft202012Validator') else 1)" 2>/dev/null; then
  python3 -m pip install --quiet "jsonschema>=4"
fi

if [ -z "${SPRINGSHOT_BIN:-}" ]; then
  cargo build -q -p springshot-cli
  SPRINGSHOT_BIN="${CARGO_TARGET_DIR:-$root/target}/debug/springshot"
fi
[ -x "$SPRINGSHOT_BIN" ] || { echo "error: no springshot binary at $SPRINGSHOT_BIN" >&2; exit 1; }

SPRINGSHOT_BIN="$SPRINGSHOT_BIN" python3 - <<'PY'
import glob, json, os, re, subprocess, sys, tempfile
from jsonschema import Draft202012Validator

BIN = os.path.abspath(os.environ["SPRINGSHOT_BIN"])
schema = json.load(open("web/schema/scene.schema.json", encoding="utf-8"))
failures = []


def fail(msg):
    failures.append(msg)
    print("FAIL  " + msg)


# --- 1. the schema ---------------------------------------------------------
Draft202012Validator.check_schema(schema)
validator = Draft202012Validator(schema)
print("ok    web/schema/scene.schema.json is a valid draft 2020-12 schema")


def cli_json(*args):
    return json.loads(subprocess.run([BIN, *args], capture_output=True, text=True, check=True).stdout)


live = {
    "DeviceId": [d["id"] for d in cli_json("list", "devices", "--json")],
    "WidgetKind": [w["kind"] for w in cli_json("list", "widgets", "--json")],
    "WallpaperPreset": cli_json("list", "wallpapers", "--json"),
}
for name, values in live.items():
    if schema["$defs"][name]["enum"] == values:
        print(f"ok    $defs.{name}.enum equals the live list ({len(values)} values)")
    else:
        fail(f"$defs.{name}.enum differs from the live list: run tools/build-site-data.sh")


def errors(scene):
    return sorted(validator.iter_errors(scene), key=lambda e: list(e.absolute_path))


def engine(scene_text, cwd):
    r = subprocess.run([BIN, "render", "-", "-o", os.path.join(cwd, "out.png")], input=scene_text,
                       capture_output=True, text=True, cwd=cwd)
    return r.returncode, r.stderr.strip()


# --- 2. scenes that must validate -----------------------------------------
def must_pass(label, scene):
    errs = errors(scene)
    if errs:
        e = errs[0]
        fail(f"{label}: schema rejects a valid scene at /{'/'.join(map(str, e.absolute_path))}: {e.message[:200]}")
        return False
    return True


files = sorted(glob.glob("examples/*.json")) + sorted(glob.glob("web/examples/*.json"))
passed = sum(must_pass(f, json.load(open(f, encoding="utf-8"))) for f in files)
print(f"ok    {passed} of {len(files)} example scenes validate (examples/*.json, web/examples/*.json)")
if not glob.glob("web/examples/*.json"):
    fail("web/examples/ is empty: run tools/build-site-data.sh")

doc_blocks = 0
for path in ("web/docs/recipes.md", "web/llms.txt"):
    lines = open(path, encoding="utf-8").read().split("\n")
    i = 0
    while i < len(lines):
        if lines[i].strip() == "```json":
            j = lines.index("```", i + 1)
            # A block under an "expect:" comment is a documented mistake,
            # run by tools/check-recipes.sh.
            if not (i > 0 and "expect:" in lines[i - 1]):
                doc_blocks += must_pass(f"{path}:{i + 1}", json.loads("\n".join(lines[i + 1:j])))
            i = j
        i += 1
if doc_blocks < 2:
    fail("found fewer than 2 ```json scenes in web/docs/recipes.md and web/llms.txt")
print(f"ok    {doc_blocks} scenes in web/docs/recipes.md and web/llms.txt validate")

SHORTHANDS = [
    ("the empty scene", {}),
    ("bare-string items and dock", {"items": ["photos", "App Store", "appstore"], "dock": ["phone"]}),
    ("bare-string wallpaper: a preset", {"wallpaper": "aurora"}),
    ("bare-string wallpaper: a colour", {"wallpaper": "#112233"}),
    ("wallpaper object: colour with blur and dim", {"wallpaper": {"color": "#1c1c1e", "blur": 4, "dim": 0.3}}),
    ("gradient with string stops", {"wallpaper": {"gradient": {"stops": ["#ff9a8b", "#6a5af9"], "angle": 90}}}),
    ("gradient with {color, offset} stops", {"wallpaper": {"gradient": {"stops": [{"color": "#000", "offset": 0.2}, {"color": "#ffffff"}]}}}),
    ("frame: true", {"frame": True}),
    ("frame: a colour name", {"frame": "silver"}),
    ("frame: a hex colour", {"frame": "#445566"}),
    ("icons: size string", {"icons": "large"}),
    ("icons: appearance string", {"icons": "dark"}),
    ("icons: a hex colour means tinted", {"icons": "#ff9f0a"}),
    ("icons: object", {"icons": {"size": "large", "appearance": "tinted", "tint": "#ff9500"}}),
    ("icons: accepted aliases", {"icons": {"size": "small", "appearance": "automatic"}}),
    ("badge: a number and a text", {"items": [{"app": "mail", "badge": 12}, {"app": "messages", "badge": "1.2K"}]}),
    ("pinned app and per-item icon appearance", {"items": [{"app": "notes", "at": [3, 5], "iconAppearance": "dark", "label": ""}]}),
    ("widget with free parameters, pinned", {"items": [{"widget": {"kind": "stat", "title": "Steps", "value": 8200, "goal": 10000}, "size": "medium", "at": [0, 4]}]}),
    ("nulls where the engine has an option", {"now": None, "wallpaper": None, "dynamicIsland": None, "statusBar": {"time": None, "network": None, "carrier": None}}),
    ("every status bar field", {"statusBar": {"time": "9:41", "hour24": True, "signal": 0, "wifi": 0, "network": "LTE", "battery": 0.05, "charging": True, "showPercentage": True, "color": "light", "hidden": False}}),
    ("page dots, labels off, rounded corners, island", {"pageIndicator": "dots", "pages": 4, "currentPage": 3, "labels": False, "labelColor": "dark", "roundedCorners": True, "dynamicIsland": True}),
    ("every device id", None),
]
with tempfile.TemporaryDirectory() as tmp:
    ok = 0
    for label, scene in SHORTHANDS:
        variants = [scene] if scene is not None else [{"device": d} for d in live["DeviceId"]]
        good = True
        for v in variants:
            good &= must_pass(f"shorthand: {label}", v)
            code, err = engine(json.dumps(v), tmp)
            if code != 0 or err:
                good = False
                fail(f"shorthand: {label}: the engine does not accept it cleanly (exit {code}) {err}")
        ok += good
    print(f"ok    {ok} of {len(SHORTHANDS)} shorthand scenes validate and render without a warning")

    # --- 3. scenes that must NOT validate ------------------------------------
    # (what is wrong, scene, what the engine does: exit3 | exit4 | warning | silent)
    INVALID = [
        ("unknown device id", {"device": "iphone-99"}, "exit3"),
        ("appearance is not light|dark", {"appearance": "blue"}, "exit3"),
        ("unknown style", {"style": "ios17"}, "exit3"),
        ("unknown widget size", {"items": [{"widget": {"kind": "weather"}, "size": "huge"}]}, "exit3"),
        ("widget without a kind", {"items": [{"widget": {}}]}, "exit3"),
        ("an item that is a number", {"items": [42]}, "exit3"),
        ("items is not an array", {"items": "mail"}, "exit3"),
        ("unknown icons shorthand", {"icons": "huge"}, "exit3"),
        ("unknown icon appearance on an item", {"items": [{"app": "mail", "iconAppearance": "neon"}]}, "exit3"),
        ("frame is a number", {"frame": 7}, "exit3"),
        ("battery as a string percentage", {"statusBar": {"battery": "80%"}}, "exit3"),
        ("gradient without stops", {"wallpaper": {"gradient": {"angle": 90}}}, "exit3"),
        ("fractional page count", {"pages": 1.5}, "exit3"),
        ("negative badge", {"items": [{"app": "mail", "badge": -1}]}, "exit3"),
        ("at with one coordinate", {"items": [{"app": "mail", "at": [0]}]}, "exit3"),
        ("unknown page indicator", {"pageIndicator": "pill"}, "exit3"),
        ("labelColor is not auto|light|dark", {"labelColor": "white"}, "exit3"),
        ("labels is a string", {"labels": "no"}, "exit3"),
        ("the scene is an array", [{"items": ["mail"]}], "exit3"),
        ("pinned outside the grid", {"items": [{"app": "mail", "at": [4, 0]}]}, "exit4"),
        ("large widget pinned too low to fit", {"items": [{"widget": {"kind": "calendar"}, "size": "large", "at": [0, 4]}]}, "exit4"),
        ("more apps than the page has cells", {"items": [f"app-{i}" for i in range(25)]}, "exit4"),
        ("unknown wallpaper preset", {"wallpaper": "nope"}, "warning"),
        ("now is not a date-time", {"now": "tomorrow"}, "warning"),
        ("five dock entries", {"dock": ["phone", "safari", "messages", "mail", "music"]}, "warning"),
        ("a widget in the dock", {"dock": ["phone", {"widget": {"kind": "weather"}}]}, "warning"),
        ("an item with neither app nor widget", {"items": [{"label": "Nothing"}]}, "warning"),
        ("tint is a colour name, not #hex", {"icons": {"appearance": "tinted", "tint": "red"}}, "warning"),
        ("unknown widget kind", {"items": [{"widget": {"kind": "nope"}}]}, "warning"),
        ("image widget without src", {"items": [{"widget": {"kind": "image"}}]}, "warning"),
        ("battery as a percentage number", {"statusBar": {"battery": 80}}, "silent"),
        ("nine signal bars", {"statusBar": {"signal": 9}}, "silent"),
        ("dim above 1", {"wallpaper": {"preset": "aurora", "dim": 2}}, "silent"),
        ("misspelt top-level key", {"wallpapr": "aurora", "items": ["mail"]}, "silent"),
        ("statusBar key in the wrong case", {"statusbar": {"battery": 0.5}}, "silent"),
        ("misspelt status bar field", {"statusBar": {"showPercent": True}}, "silent"),
        ("unknown frame colour", {"frame": "purple"}, "silent"),
        ("an item that is both an app and a widget", {"items": [{"app": "mail", "widget": {"kind": "weather"}}]}, "silent"),
        ("size on an app", {"items": [{"app": "mail", "size": "large"}]}, "silent"),
        ("badge on a widget", {"items": [{"widget": {"kind": "weather"}, "badge": 3}]}, "silent"),
    ]
    rejected = 0
    by_engine = {}
    for label, scene, expect in INVALID:
        errs = errors(scene)
        code, err = engine(json.dumps(scene), tmp)
        if expect == "exit3":
            engine_ok = code == 3
        elif expect == "exit4":
            engine_ok = code == 4
        elif expect == "warning":
            engine_ok = code == 0 and "warning:" in err
        else:
            engine_ok = code == 0 and err == ""
        if not errs:
            fail(f"invalid: {label}: the schema ACCEPTS {json.dumps(scene)[:120]}")
        elif not engine_ok:
            fail(f"invalid: {label}: expected the engine to answer {expect}, got exit {code} {err[:160]!r}")
        else:
            rejected += 1
            by_engine[expect] = by_engine.get(expect, 0) + 1
    detail = ", ".join(f"{n} {k}" for k, n in by_engine.items())
    print(f"ok    {rejected} of {len(INVALID)} invalid scenes are rejected by the schema (engine: {detail})")

# --- 4. errors name the faulty field -----------------------------------------
# (scene, JSON pointer of the first error, text its message must contain)
LOCATED = [
    ({"wallpaper": {"preset": "aurora", "dim": 1.5}}, "/wallpaper/dim", "maximum"),
    ({"wallpaper": {"image": "photo.jpg", "blurr": 12}}, "/wallpaper", "blurr"),
    ({"wallpaper": {"gradient": {"stops": ["#ffffff", "red"]}}}, "/wallpaper/gradient/stops/1", "does not match"),
    ({"wallpaper": {"gradient": {"stops": [{"color": "#fff", "offset": 2}, "#000"]}}}, "/wallpaper/gradient/stops/0/offset", "maximum"),
    ({"icons": {"size": "big"}}, "/icons/size", "is not one of"),
    ({"icons": {"appearance": "tinted", "tint": "red"}}, "/icons/tint", "does not match"),
    ({"items": [{"app": "mail", "label": None}]}, "/items/0/label", "is not of type"),
    ({"items": [{"app": "mail", "badge": -1}]}, "/items/0/badge", "minimum"),
    ({"items": [{"widget": {"kind": "weather"}, "badge": 2}]}, "/items/0", "'app' is a dependency of 'badge'"),
    ({"items": [{"app": "mail", "size": "large"}]}, "/items/0", "'widget' is a dependency of 'size'"),
    ({"items": ["mail", {"widget": {"kind": "wether"}}]}, "/items/1/widget/kind", "is not one of"),
    ({"items": [{"widget": {"kind": "image"}}]}, "/items/0/widget", "'src' is a required property"),
    ({"items": [{"app": "mail", "at": [4, 0]}]}, "/items/0/at/0", "maximum"),
    ({"dock": ["phone", {"widget": {"kind": "weather"}}]}, "/dock/1", "'app' is a required property"),
    ({"statusBar": {"battery": 80}}, "/statusBar/battery", "maximum"),
    ({"device": "iphone-99"}, "/device", "is not one of"),
]
located = 0
for scene, pointer, text in LOCATED:
    errs = errors(scene)
    got = [("/" + "/".join(map(str, e.absolute_path)), e.message) for e in errs]
    if any(p == pointer and text in m for p, m in got):
        located += 1
    else:
        fail(f"message: {json.dumps(scene)[:100]}: expected an error at {pointer} containing {text!r}, got {got[:2]}")
print(f"ok    {located} of {len(LOCATED)} wrong values are reported at the faulty field")

if failures:
    print(f"{len(failures)} failure(s)")
    sys.exit(1)
print("schema checks passed")
PY
