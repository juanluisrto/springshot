#!/usr/bin/env bash
# Renders every examples/home-*.json to docs/gallery/<name>.png at full
# resolution, plus a half-size preview (docs/gallery/<name>.webp, or .jpg when
# Pillow has no WebP support) for the README.
#
#   tools/gallery.sh            # all scenes
#   tools/gallery.sh home-dark  # only the named scene(s)
#
# Needs cargo. Previews need python3 with Pillow (installed with pip when
# missing); without it only the PNGs are written.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

cargo build -q -p springshot-cli
bin="${CARGO_TARGET_DIR:-$root/target}/debug/springshot"
out="docs/gallery"
mkdir -p "$out"

if [ "$#" -gt 0 ]; then
  scenes=()
  for name in "$@"; do scenes+=("examples/$(basename "$name" .json).json"); done
else
  scenes=(examples/home-*.json)
fi

pngs=()
failed=0
for scene in "${scenes[@]}"; do
  name="$(basename "$scene" .json)"
  if "$bin" render "$scene" -o "$out/$name.png"; then
    echo "rendered $out/$name.png"
    pngs+=("$out/$name.png")
  else
    echo "FAILED   $scene" >&2
    failed=1
  fi
done

if command -v python3 >/dev/null 2>&1 && [ "${#pngs[@]}" -gt 0 ]; then
  if ! python3 -c "import PIL" 2>/dev/null; then
    python3 -m pip install --quiet pillow || true
  fi
  if python3 -c "import PIL" 2>/dev/null; then
    python3 - "${pngs[@]}" <<'PY'
import os, sys
from PIL import Image, features

webp = features.check("webp")
for path in sys.argv[1:]:
    im = Image.open(path).convert("RGBA")
    half = im.resize((max(1, im.width // 2), max(1, im.height // 2)), Image.LANCZOS)
    base = os.path.splitext(path)[0]
    if webp:
        dst = base + ".webp"
        half.save(dst, "WEBP", quality=86, method=6)
        stale = base + ".jpg"
    else:
        # JPEG has no alpha: put framed (transparent) renders on white.
        dst = base + ".jpg"
        flat = Image.new("RGB", half.size, "white")
        flat.paste(half, mask=half.getchannel("A"))
        flat.save(dst, "JPEG", quality=88, optimize=True)
        stale = base + ".webp"
    if os.path.exists(stale):
        os.remove(stale)
    print(f"preview  {dst} ({half.width}x{half.height}, {os.path.getsize(dst) // 1024} KB)")
PY
  else
    echo "Pillow not available: previews skipped, PNG only" >&2
  fi
else
  echo "python3 not available: previews skipped, PNG only" >&2
fi

exit "$failed"
