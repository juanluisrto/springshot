#!/usr/bin/env bash
# Builds the WebAssembly package and the playground's generated files.
#
#   tools/build-wasm.sh
#   tools/build-wasm.sh --check   # build nothing; exit 1 when what is committed is
#                                 # behind: examples.js against examples/, and the
#                                 # devices, apps, widget kinds and wallpapers the
#                                 # committed module knows against the CLI's lists
#
# Output (all committed, so web/ deploys as plain static files):
#   web/playground/pkg/springshot_wasm.js, springshot_wasm_bg.wasm, *.d.ts   wasm-bindgen --target web
#   web/playground/pkg/contents.json     what the built module says it knows (from its
#                                        info()); this is what --check compares
#   web/playground/examples.js           examples/*.json + the files they use; titles
#                                        from tools/gallery-captions.json
#
# Needs: cargo with the wasm32-unknown-unknown target, wasm-bindgen-cli 0.2.130
# (the version pinned in crates/springshot-wasm/Cargo.toml), python3, node.
# wasm-opt (binaryen) is used when it is on PATH: -O3 makes the module a few
# percent smaller (docs/SIZE.md), so install it (npm install -g binaryen)
# before building what gets committed. --check needs
# only python3 and the CLI (SPRINGSHOT_BIN, or cargo to build it).
# SPRINGSHOT_WASM_SIMD=0 turns WebAssembly SIMD off (on by default).
# CARGO_TARGET_DIR is honoured.
#
# The build is `cargo rustc --lib --crate-type cdylib`, not `cargo build`: the
# crate is also an rlib (for its tests), and cargo skips the profile's link-time
# optimisation for a package that has an rlib among its crate types, which
# leaves the module about a megabyte larger. It differs from a plain release
# build in two more ways, both set through the environment so that the profile
# in Cargo.toml stays as it is:
#   * strip = "debuginfo" instead of the profile's strip = true, which would
#     also drop the module's target_features section; wasm-bindgen reads it
#     (and warns when it is missing) and removes the name section itself;
#   * the repository and the cargo home are remapped (--remap-path-prefix), so
#     that the committed .wasm carries no path of the machine that built it.
#     The script stops if one is left.
# tools/ship/build-core.mjs builds the npm package the same way.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

check=0
for arg in "$@"; do
  case "$arg" in
    --check) check=1 ;;
    -h|--help) sed -n '2,34p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "error: unknown argument $arg (see --help)" >&2; exit 2 ;;
  esac
done

pkg="web/playground/pkg"

if [ "$check" = 0 ]; then
  BINDGEN_VERSION="0.2.130"
  if ! command -v wasm-bindgen >/dev/null 2>&1; then
    echo "error: wasm-bindgen not found. Install it with:" >&2
    echo "  cargo install wasm-bindgen-cli --version $BINDGEN_VERSION --locked" >&2
    exit 1
  fi
  have="$(wasm-bindgen --version | awk '{print $2}')"
  if [ "$have" != "$BINDGEN_VERSION" ]; then
    echo "error: wasm-bindgen $have found, $BINDGEN_VERSION needed (it must match the crate)." >&2
    exit 1
  fi
  if ! command -v node >/dev/null 2>&1; then
    echo "error: node not found (it runs the built module once, to write $pkg/contents.json)." >&2
    exit 1
  fi

  # WebAssembly SIMD roughly halves the render time (tiny-skia uses it) and every
  # current browser has it (Chrome 91, Firefox 89, Safari 16.4).
  # SPRINGSHOT_WASM_SIMD=0 builds without it for older engines.
  flags="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS:-}"
  if [ "${SPRINGSHOT_WASM_SIMD:-1}" != "0" ]; then
    flags="$flags -C target-feature=+simd128"
    echo "==> cargo rustc --crate-type cdylib (wasm32-unknown-unknown, release, simd128, local paths remapped)"
  else
    echo "==> cargo rustc --crate-type cdylib (wasm32-unknown-unknown, release, no SIMD, local paths remapped)"
  fi
  # rustc writes the source path of every dependency into panic messages:
  # unmapped, the committed file would carry the home directory of whoever
  # built it. (A path with a space in it cannot be passed this way; the check
  # after the build then stops the script.)
  cargo_home="${CARGO_HOME:-$HOME/.cargo}"
  export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="$flags --remap-path-prefix=$root=. --remap-path-prefix=$cargo_home=/cargo"
  # Keep the target_features section (see the top of this file).
  export CARGO_PROFILE_RELEASE_STRIP="${CARGO_PROFILE_RELEASE_STRIP:-debuginfo}"
  # cargo writes into CARGO_TARGET_DIR when it is set: read the module from there.
  wasm="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/springshot_wasm.wasm"
  cargo rustc -p springshot-wasm --lib --crate-type cdylib --target wasm32-unknown-unknown --release
  if [ ! -f "$wasm" ]; then
    echo "error: cargo did not write $wasm" >&2
    exit 1
  fi

  # The new package is put together next to the old one and replaces it only
  # when every step worked, so a failed build leaves the playground as it was.
  new="$pkg.new"
  rm -rf "$new"
  trap 'rm -rf "$new"' EXIT
  echo "==> wasm-bindgen --target web"
  wasm-bindgen --target web --remove-name-section --remove-producers-section --out-dir "$new" "$wasm"

  if command -v wasm-opt >/dev/null 2>&1; then
    echo "==> wasm-opt -O3"
    wasm-opt -O3 --enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals -o "$new/springshot_wasm_bg.wasm.opt" "$new/springshot_wasm_bg.wasm"
    mv "$new/springshot_wasm_bg.wasm.opt" "$new/springshot_wasm_bg.wasm"
  else
    echo "==> wasm-opt not found, skipped"
  fi

  # What is committed is published: no path of this machine may be in it.
  for prefix in "$HOME" "$cargo_home" "$root" "${RUSTUP_HOME:-$HOME/.rustup}"; do
    case "$prefix" in ""|/) continue ;; esac
    if LC_ALL=C grep -q -a -F "$prefix/" "$new/springshot_wasm_bg.wasm"; then
      echo "error: the built .wasm contains the local path $prefix/ ($(LC_ALL=C grep -a -o -F "$prefix/" "$new/springshot_wasm_bg.wasm" | wc -l | tr -d ' ') times)." >&2
      echo "  It would be committed and published. Check RUSTFLAGS (it overrides the flags this script sets)." >&2
      exit 1
    fi
  done

  echo "==> $pkg/contents.json"
  # The built module is asked what it knows; nothing in this file comes from the CLI.
  node --input-type=module - "$root/$new" <<'JS'
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
const dir = process.argv[2];
const { default: init, info } = await import(pathToFileURL(`${dir}/springshot_wasm.js`).href);
await init({ module_or_path: readFileSync(`${dir}/springshot_wasm_bg.wasm`) });
const all = JSON.parse(info());
const contents = {
  note: "Written by tools/build-wasm.sh from the module's info(). tools/build-wasm.sh --check compares it with the CLI.",
  version: all.version,
  devices: all.devices.map((d) => d.id),
  wallpapers: all.wallpapers,
  widgetKinds: all.widgetKinds,
  apps: all.apps.map((a) => a.id),
};
writeFileSync(`${dir}/contents.json`, JSON.stringify(contents, null, 1) + "\n");
console.log(`    ${contents.devices.length} devices, ${contents.apps.length} apps, ${contents.widgetKinds.length} widget kinds, ${contents.wallpapers.length} wallpapers`);
JS

  rm -rf "$pkg"
  mv "$new" "$pkg"
  trap - EXIT
fi

out="$pkg/springshot_wasm_bg.wasm"

echo "==> web/playground/examples.js"
python3 - "$root" "$check" <<'PY'
import base64, json, pathlib, re, sys

root = pathlib.Path(sys.argv[1])
CHECK = sys.argv[2] == "1"
src = root / "examples"
MAX_ASSET = 6 * 1024 * 1024
# The gallery's titles, so that the Example menu and the landing page agree.
captions = json.loads((root / "tools" / "gallery-captions.json").read_text(encoding="utf-8"))


def title(stem):
    """The gallery's title, or one made from the file name ("home-ios18" -> "iOS 18")."""
    if stem in captions:
        return captions[stem]["title"]
    words = re.sub(r"^home[-_]", "", stem).replace("-", " ").replace("_", " ").strip()
    words = words[:1].upper() + words[1:]
    words = re.sub(r"\biphone\b", "iPhone", words, flags=re.I)
    return re.sub(r"\bios ?(\d+)\b", r"iOS \1", words, flags=re.I)


def refs(value, found):
    """Every string in the scene that names a file next to it."""
    if isinstance(value, dict):
        for v in value.values():
            refs(v, found)
    elif isinstance(value, list):
        for v in value:
            refs(v, found)
    elif isinstance(value, str) and value and len(value) < 300 and "://" not in value and not value.startswith(("#", "/", "data:")):
        try:
            p = (src / value).resolve()
            if p.is_file() and src.resolve() in p.parents:
                found[value] = p
        except OSError:
            pass


examples = []
for f in sorted(src.glob("*.json")):
    text = f.read_text(encoding="utf-8")
    try:
        scene = json.loads(text)
    except ValueError as e:
        print(f"    skip {f.name}: {e}", file=sys.stderr)
        continue
    if not isinstance(scene, dict):
        continue
    found = {}
    refs(scene, found)
    assets = {}
    for name, p in sorted(found.items()):
        if p.stat().st_size > MAX_ASSET:
            print(f"    {f.name}: {name} is over {MAX_ASSET} bytes, not embedded", file=sys.stderr)
            continue
        assets[name] = base64.b64encode(p.read_bytes()).decode("ascii")
    examples.append({"name": f.stem, "title": title(f.stem), "scene": text.rstrip() + "\n", "assets": assets})
    if not CHECK:
        print(f"    {f.name}: {title(f.stem)}" + (f" (+{len(assets)} file{'s' if len(assets) != 1 else ''})" if assets else ""))

body = ",\n".join("  " + json.dumps(e, ensure_ascii=False) for e in examples)
text = (
    "// Generated by tools/build-wasm.sh from examples/*.json. Do not edit.\n"
    "// Each entry: { name, title, scene (JSON text), assets: { file name: base64 } }.\n"
    "export const examples = [\n" + body + ("\n" if body else "") + "];\n"
)
dst = root / "web" / "playground" / "examples.js"
if CHECK:
    if not dst.exists() or dst.read_text(encoding="utf-8") != text:
        print("  STALE  web/playground/examples.js (examples/ or tools/gallery-captions.json changed)", file=sys.stderr)
        print("  run tools/build-wasm.sh and commit the result", file=sys.stderr)
        sys.exit(1)
    print(f"    up to date, {len(examples)} example(s)")
else:
    dst.write_text(text, encoding="utf-8")
    print(f"    {len(examples)} example(s)")
PY

if [ "$check" = 1 ]; then
  # What the committed module was built with, against the engine as it is now.
  echo "==> $pkg/contents.json against the CLI"
  if [ -n "${SPRINGSHOT_BIN:-}" ]; then
    bin="$SPRINGSHOT_BIN"
  else
    cargo build -q -p springshot-cli
    bin="${CARGO_TARGET_DIR:-$root/target}/debug/springshot"
  fi
  lists="$(mktemp -d)"
  trap 'rm -rf "$lists"' EXIT
  for what in devices apps widgets wallpapers; do "$bin" list "$what" --json > "$lists/$what.json"; done
  python3 - "$root/$pkg" "$lists" <<'PY'
import json, pathlib, sys

pkg = pathlib.Path(sys.argv[1])
lists = pathlib.Path(sys.argv[2])
devices, apps, widgets, wallpapers = (json.loads((lists / f"{n}.json").read_text()) for n in ("devices", "apps", "widgets", "wallpapers"))
bad = []
for name in ("springshot_wasm.js", "springshot_wasm_bg.wasm", "contents.json"):
    if not (pkg / name).exists():
        bad.append(f"{name} is missing")
if not bad:
    have = json.loads((pkg / "contents.json").read_text(encoding="utf-8"))
    want = {
        "devices": [d["id"] for d in devices],
        "apps": [a["id"] for a in apps],
        "wallpapers": wallpapers,
        "widgetKinds": [w["kind"] for w in widgets if w.get("source") == "builtin"],
    }
    for key, values in want.items():
        got = have.get(key, [])
        if key == "widgetKinds":
            # The module also lists the kinds every host has, which are not widgets of the engine.
            got = [k for k in got if k in values or k not in ("image", "svg", "color")]
        missing = [v for v in values if v not in got]
        extra = [v for v in got if v not in values]
        if missing:
            bad.append(f"{key}: the committed module does not have {', '.join(missing)}")
        if extra:
            bad.append(f"{key}: the committed module still has {', '.join(extra)}")
for line in bad:
    print(f"  STALE  web/playground/pkg: {line}", file=sys.stderr)
if bad:
    print("  run tools/build-wasm.sh and commit the result", file=sys.stderr)
    sys.exit(1)
print(f"    up to date: {len(devices)} devices, {len(apps)} apps, {len(wallpapers)} wallpapers")
PY
  exit 0
fi

bytes="$(wc -c < "$out" | tr -d ' ')"
gz="$(gzip -9 -c "$out" | wc -c | tr -d ' ')"
echo "==> $out: $bytes bytes ($(( bytes / 1024 )) KiB), gzip $gz bytes ($(( gz / 1024 )) KiB)"
