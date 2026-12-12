#!/usr/bin/env bash
# Rebuilds the embedded fonts in assets/fonts/ from the upstream Inter release.
#
#   tools/subset-fonts.sh [--check] [Inter-4.0.zip | directory holding the upstream .otf files]
#
# assets/fonts/*.otf are SUBSETS of Inter 4.0 (https://github.com/rsms/inter,
# release v4.0, static OpenType/CFF files from extras/otf/ of Inter-4.0.zip).
# The upstream files are not kept in this repository; this script downloads
# the release (or takes it as an argument), checks its SHA-256, and writes the
# eight subsets. The result is deterministic: assets/fonts/SHA256SUMS lists
# what the pinned tool versions below produce, and --check verifies the files
# in the tree against a fresh run without touching them.
#
# What the subsets keep (docs/SIZE.md has the reasoning and the numbers):
#   * every character upstream maps (2857 code points, the Private Use Area
#     alternates included), so no string draws differently from upstream;
#   * every OpenType feature the renderer can apply: FEATURES below. Those are
#     the ones the text shaper (harfrust, HarfBuzz's defaults) applies on its
#     own, plus `smcp`, which usvg asks for when an SVG says
#     `font-variant: small-caps`. usvg has no way to ask for any other
#     feature;
#   * the family and style names (fonts are looked up by family name), the
#     copyright, trademark and licence records.
# What they drop: hinting (the rasterizer draws unhinted outlines), glyph
# names, the lookups of the features nothing can ask for (stylistic sets,
# character variants, tabular and case-sensitive figures, `c2sc`, the
# sub/superscript and ordinal features) and the 83 glyphs of each face that
# have no code point and are reachable only through those. Outlines, advance
# widths, kerning and mark positioning are unchanged; the script checks the
# character set, the outlines, the advances and the feature list itself.
#
# Needs: python3 with fonttools and cffsubr at the versions pinned below
#   python3 -m pip install fonttools==4.69.1 cffsubr==0.4.0
# and curl (only when the release has to be downloaded).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

UPSTREAM_URL="https://github.com/rsms/inter/releases/download/v4.0/Inter-4.0.zip"
UPSTREAM_SHA256="ff970a5d4561a04f102a7cb781adbd6ac4e9b6c460914c7a101f15acb7f7d1a4"
FONTTOOLS_VERSION="4.69.1"
CFFSUBR_VERSION="0.4.0"

# Features HarfBuzz applies by default to horizontal text (harfrust
# src/planner.rs), then the one usvg can switch on (smcp: usvg
# src/text/layout.rs; its only other request is kern off). Inter has the ones
# marked *. frac/numr/dnom are applied around U+2044 FRACTION SLASH only.
FEATURES="ccmp locl mark mkmk kern calt frac numr dnom rlig rvrn liga clig rclt curs dist abvm blwm ltra ltrm rtla rtlm smcp"
#          *    *    *    *    *    *    *    *    *                                                                *

FACES="Inter-Regular Inter-Medium Inter-SemiBold Inter-Bold InterDisplay-Regular InterDisplay-Medium InterDisplay-SemiBold InterDisplay-Bold"

check=0
src=""
for a in "$@"; do
  case "$a" in
    --check) check=1 ;;
    -h|--help) sed -n '2,34p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) src="$a" ;;
  esac
done

python3 - <<PY || { echo "error: needs python3 with fonttools==$FONTTOOLS_VERSION and cffsubr==$CFFSUBR_VERSION (python3 -m pip install fonttools==$FONTTOOLS_VERSION cffsubr==$CFFSUBR_VERSION)" >&2; exit 1; }
import fontTools, cffsubr, sys
ok = fontTools.version == "$FONTTOOLS_VERSION" and cffsubr.__version__ == "$CFFSUBR_VERSION"
if not ok:
    print(f"found fonttools {fontTools.version}, cffsubr {cffsubr.__version__}", file=sys.stderr)
sys.exit(0 if ok else 1)
PY

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/upstream" "$work/out"

if [ -n "$src" ] && [ -d "$src" ]; then
  for f in $FACES; do cp "$src/$f.otf" "$work/upstream/"; done
else
  zip="$src"
  if [ -z "$zip" ]; then
    zip="$work/Inter-4.0.zip"
    echo "==> downloading $UPSTREAM_URL"
    curl -fsSL -o "$zip" "$UPSTREAM_URL"
  fi
  have="$(sha256sum "$zip" | awk '{print $1}')"
  if [ "$have" != "$UPSTREAM_SHA256" ]; then
    echo "error: $zip has SHA-256 $have, expected $UPSTREAM_SHA256" >&2
    exit 1
  fi
  # Read the eight files straight out of the archive (no shell unzip needed).
  python3 -I - "$zip" "$work/upstream" $FACES <<'PY'
import sys, zipfile
z = zipfile.ZipFile(sys.argv[1])
for face in sys.argv[3:]:
    with open(f"{sys.argv[2]}/{face}.otf", "wb") as f:
        f.write(z.read(f"extras/otf/{face}.otf"))
PY
fi

echo "==> subsetting"
FEATURES="$FEATURES" python3 -I - "$work/upstream" "$work/out" $FACES <<'PY'
import io, os, sys

from fontTools import subset
from fontTools.otlLib.optimize import compact as compact_gpos
from fontTools.pens.recordingPen import RecordingPen
from fontTools.ttLib import TTFont
import cffsubr

src_dir, out_dir, faces = sys.argv[1], sys.argv[2], sys.argv[3:]

features = os.environ["FEATURES"].split()


def short_names(n):
    """.notdef, then g1, g2 ...: the shortest names a name-keyed CFF can carry."""
    return [".notdef"] + [f"g{i}" for i in range(1, n)]


def rename_glyphs(data):
    """Replaces the glyph names (they live in the CFF charset) with short ones.
    Every other table refers to glyphs by index, so only CFF changes."""
    font = TTFont(io.BytesIO(data), recalcTimestamp=False, lazy=False)
    old = font.getGlyphOrder()
    new = short_names(len(old))
    cff = font["CFF "].cff
    top = cff[cff.fontNames[0]]
    cs = top.CharStrings
    for g in old:
        cs[g].decompile()
    cs.charStrings = {n: cs.charStrings[o] for o, n in zip(old, new)}
    top.charset = new
    out = TTFont(io.BytesIO(data), recalcTimestamp=False)
    cff_bytes = io.BytesIO()
    # Compile the renamed CFF on its own and splice it into an untouched copy.
    font.glyphOrder = new
    font["CFF "].cff.compile(cff_bytes, font, isCFF2=False)
    from fontTools.ttLib import newTable
    raw = newTable("CFF ")
    raw.decompile(cff_bytes.getvalue(), out)
    out["CFF "] = raw
    out.glyphOrder = new
    buf = io.BytesIO()
    out.save(buf)
    return buf.getvalue()


def outline(glyphset, name):
    pen = RecordingPen()
    glyphset[name].draw(pen)
    return pen.value


for face in faces:
    path = f"{src_dir}/{face}.otf"
    original = TTFont(path)
    # Every character upstream maps is kept.
    unicodes = sorted(original.getBestCmap())

    opts = subset.Options()
    opts.layout_features = features
    opts.layout_scripts = ["*"]
    opts.name_IDs = [0, 1, 2, 3, 4, 5, 6, 7, 13, 14, 16, 17]
    opts.name_languages = ["*"]
    opts.notdef_outline = True
    opts.hinting = False
    opts.legacy_cmap = False
    opts.symbol_cmap = False
    opts.prune_unicode_ranges = True
    opts.recalc_timestamp = False
    font = TTFont(path, recalcTimestamp=False)
    sub = subset.Subsetter(opts)
    sub.populate(unicodes=unicodes)
    sub.subset(font)
    buf = io.BytesIO()
    font.save(buf)

    # Removing hints flattens the charstring subroutines; build them again
    # (lossless, and less than half the size), then shorten the glyph names.
    font = TTFont(io.BytesIO(buf.getvalue()), recalcTimestamp=False)
    cffsubr.subroutinize(font, cff_version=1, keep_glyph_names=True)
    buf = io.BytesIO()
    font.save(buf)
    data = rename_glyphs(buf.getvalue())

    # Mark the file as a modified version (OFL 1.1 good practice), and store
    # the kerning classes in fontTools' most compact layout (same values).
    font = TTFont(io.BytesIO(data), recalcTimestamp=False)
    compact_gpos(font, 9)
    for rec in font["name"].names:
        if rec.nameID == 5:
            rec.string = rec.toUnicode() + ";springshot subset (tools/subset-fonts.sh)"
    buf = io.BytesIO()
    font.save(buf)
    data = buf.getvalue()

    # Self-check: every kept character keeps its outline and advance width,
    # and the tables fonts are matched by are intact.
    final = TTFont(io.BytesIO(data))
    ocmap, fcmap = original.getBestCmap(), final.getBestCmap()
    ogs, fgs = original.getGlyphSet(), final.getGlyphSet()
    ohmtx, fhmtx = original["hmtx"], final["hmtx"]
    assert set(fcmap) == set(ocmap), f"{face}: the character set changed"
    for table in ("GSUB", "GPOS"):
        have = {r.FeatureTag for r in final[table].table.FeatureList.FeatureRecord}
        want = {r.FeatureTag for r in original[table].table.FeatureList.FeatureRecord} & set(features)
        assert have == want, f"{face}: {table} features {sorted(have)}, expected {sorted(want)}"
    for cp in sorted(ocmap):
        o, f = ocmap[cp], fcmap[cp]
        assert ohmtx[o] == fhmtx[f], f"{face}: U+{cp:04X} metrics changed"
        assert outline(ogs, o) == outline(fgs, f), f"{face}: U+{cp:04X} outline changed"
    assert outline(ogs, ".notdef") == outline(fgs, ".notdef")
    for table, fields in (("OS/2", ("usWeightClass", "usWidthClass", "fsSelection", "sTypoAscender", "sTypoDescender", "sTypoLineGap", "sxHeight", "sCapHeight", "ySubscriptYSize", "yStrikeoutPosition", "yStrikeoutSize")), ("hhea", ("ascent", "descent", "lineGap")), ("head", ("unitsPerEm", "macStyle")), ("post", ("underlinePosition", "underlineThickness", "isFixedPitch", "italicAngle"))):
        for field in fields:
            assert getattr(original[table], field) == getattr(final[table], field), f"{face}: {table}.{field} changed"
    for nid in (1, 2, 16, 17):
        assert original["name"].getDebugName(nid) == final["name"].getDebugName(nid), f"{face}: name {nid} changed"

    with open(f"{out_dir}/{face}.otf", "wb") as f:
        f.write(data)
    print(f"    {face}.otf  {os.path.getsize(path)} -> {len(data)} bytes, {len(fcmap)} characters, {final['maxp'].numGlyphs} glyphs")
PY

( cd "$work/out" && sha256sum *.otf > SHA256SUMS )

if [ "$check" = 1 ]; then
  if ( cd "$root/assets/fonts" && sha256sum --quiet -c "$work/out/SHA256SUMS" ); then
    echo "==> assets/fonts matches a fresh subset of Inter 4.0"
  else
    echo "error: assets/fonts differs from a fresh subset (see above)" >&2
    exit 1
  fi
else
  cp "$work/out/"*.otf "$work/out/SHA256SUMS" "$root/assets/fonts/"
  total="$(cat "$root"/assets/fonts/*.otf | wc -c | tr -d ' ')"
  echo "==> assets/fonts: 8 files, $total bytes"
fi
