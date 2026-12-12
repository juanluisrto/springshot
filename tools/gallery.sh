#!/usr/bin/env bash
# Renders every examples/home-*.json to docs/gallery/<name>.png at full
# resolution, plus a half-size preview (docs/gallery/<name>.webp, or .jpg when
# Pillow has no WebP support) for the README, and the pictures of the site's
# gallery (web/index.html):
#
#   web/gallery/<name>.webp        half size, about 603 px wide: the grid
#   web/gallery/<name>@0.5x.webp   quarter size: the grid on 1x screens
#   web/gallery/<name>@2x.webp     full resolution: the "view larger" picture
#
# tools/site-images.sh then lists web/gallery/ in the page: run it afterwards
# when a scene was added or removed.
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

    # The site's gallery (WebP only: every current browser reads it).
    if webp:
        name = os.path.basename(base)
        os.makedirs("web/gallery", exist_ok=True)
        quarter = im.resize((max(1, im.width // 4), max(1, im.height // 4)), Image.LANCZOS)
        for suffix, picture, quality in (("", half, 80), ("@0.5x", quarter, 80), ("@2x", im, 82)):
            site = f"web/gallery/{name}{suffix}.webp"
            picture.save(site, "WEBP", quality=quality, method=6)
            print(f"site     {site} ({picture.width}x{picture.height}, {os.path.getsize(site) // 1024} KB)")
PY
  else
    echo "Pillow not available: previews skipped, PNG only" >&2
  fi
else
  echo "python3 not available: previews skipped, PNG only" >&2
fi

exit "$failed"
