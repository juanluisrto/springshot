# Binary size

How big the `springshot` binary and the WebAssembly module are, where the
bytes go, and what was done about it. Everything here was measured; the rule
throughout was that **no render may change**: the same scene must give the
same PNG bytes before and after, whatever text it contains. Where size and
that rule pulled apart, the rule won (see [Fonts](#2-fonts)).

## Where it stands

`x86_64-unknown-linux-gnu`, Rust 1.97, `cargo build --release -p springshot-cli`:

| | before | after | |
|---|---:|---:|---:|
| `springshot`, as built | 20,936,008 | 8,278,272 | -60.5% |
| `springshot`, stripped | 18,648,184 | 8,278,272 | -55.6% |
| stripped, `gzip -9` (a `.tar.gz` release archive) | 7,468,587 | 3,990,810 | -46.6% |
| stripped, `xz -9` | 4,394,940 | 2,890,068 | -34.2% |
| static musl build (`x86_64-unknown-linux-musl`), stripped | 18,770,064 | 8,423,248 | -55.1% |
| static musl build, `gzip -9` | 7,575,179 | 4,083,970 | -46.1% |
| wasm as `cargo build -p springshot-wasm` makes it (`wasm-bindgen` output, no `wasm-opt`) | 11,860,110 | 6,783,547 | -42.8% |
| the same, `gzip -9` | 4,415,649 | 3,108,587 | -29.6% |
| wasm built with LTO (see [WebAssembly](#webassembly): what the scripts do now) | | 5,667,470 | -52.2% |
| the same, `gzip -9` | | 2,460,936 | -44.3% |
| render `examples/home-social.json`, CPU time, median | 668-670 ms | 653-665 ms | same |
| the same render, instructions executed (callgrind) | 7.607 G | 7.185 G | -5.6% |
| `examples/home-widgets.json`, instructions executed | 6.274 G | 6.058 G | -3.4% |
| `home-social.json` in the wasm module (Node 22), median | 1115-1159 ms | 1146-1200 ms | same |

"Before" and "after" are two builds of the same source snapshot, one with
the changes below reverted. All 2000 files of the render comparison (see
[Verification](#verification)) are byte-identical between the two.

What is in the 8.28 MB: 3.89 MB of code, 2.02 MB of fonts, 0.73 MB of
icons, wallpapers and catalogue, 0.75 MB of other constant data (the Mozilla
root certificates, Unicode and shaping tables, strings), 0.49 MB of unwind
tables and 0.37 MB of relocations. The HTTPS stack that `icons fetch` and
`--allow-net` need (ureq, rustls, ring, the roots) accounts for 1.33 MB
across those.

## Step by step

Cumulative, in the order the changes were made. Sizes in bytes; the binary is
the stripped `x86_64-unknown-linux-gnu` one, the wasm column is the
`wasm-bindgen` output of a plain `cargo build`. Render time is the CPU time
of `springshot render examples/home-social.json`, median of 5 runs after 2
warm-ups, on a shared 4-core machine: treat differences under 5% as noise
(the instruction counts above are the noise-free comparison).

| Step | binary | gzip -9 | wasm | wasm gzip -9 | render |
|---|---:|---:|---:|---:|---:|
| 0. Baseline: default release profile (20,934,352 unstripped) | 18,646,488 | 7,467,852 | 11,860,110 | 4,415,649 | 714 ms |
| 1. Release profile (below) | 12,036,832 | 5,024,815 | 11,167,627 | 4,195,980 | 679 ms |
| 2. Fonts subset, first cut: 1701 characters, default features only | 8,422,624 | 3,911,745 | 5,741,321 | 2,519,314 | 694 ms |
| 3a. resvg without `system-fonts` | 8,423,072 | 3,911,455 | 5,741,239 | 2,519,161 | 711 ms |
| 3b. HTTPS on ring instead of aws-lc-rs, one copy of the roots | 7,582,464 | 3,602,789 | (not in wasm) | | 665-674 ms |
| 4. Fonts: every character and `smcp` put back (the first cut changed how some text draws) | 8,278,272 | 3,990,810 | 6,783,547 | 3,108,587 | 653-665 ms |

Other agents changed the engine while steps 0 to 3 were measured (a device
was added and one was re-laid out), which is why step 2 is 0.1 MB more than
the fonts alone explain, and why the first table, not this one, is the
before/after comparison.

Measured and not adopted:

| Variant | binary | gzip -9 | |
|---|---:|---:|---|
| No network: `cargo build --release -p springshot-cli --no-default-features` | 6,950,776 | 3,278,648 | available, not the default |
| Fonts without the 764 Private Use Area characters (not built: the font files are 293,564 bytes smaller) | about 7.98 MB | about -0.17 MB | those code points would draw as missing glyphs |
| Fonts as in step 2 (1701 characters, no `smcp`) | 7,582,464 | 3,602,789 | rejected: 1156 characters and small caps stop rendering |
| clap without `color` and `suggestions` (measured at step 3b) | -16,272 | -7,096 | loses coloured help and "did you mean" |
| One `base64` and one `miniz_oxide` in the tree (bump base64, pin flate2 1.1.9; at step 3b) | -6,992 | -3,203 | not worth a pin |
| `-C force-unwind-tables=no` | 0 | 0 | no change |
| Embedded assets and fonts stored deflated (simulated at step 3b, see below) | -1.12 MB installed | `xz` download +0.33 MB | |

## 1. Release profile

`[profile.release]` in the workspace `Cargo.toml`. All of these with the
original fonts and dependencies:

| Profile (all: `codegen-units = 1`, `panic = "abort"`, `strip = true`) | binary | gzip -9 | render |
|---|---:|---:|---:|
| default release profile, stripped by hand | 18,646,488 | 7,467,852 | 714 ms |
| `lto = "thin"`, `opt-level = 3` | 17,464,608 | 7,063,396 | 731 ms |
| `lto = "fat"`, `opt-level = 3` | 14,483,088 | 5,907,715 | 752 ms |
| fat, 3, with clap/ureq/rustls/serde_json at `"z"` | 14,204,976 | 5,788,281 | 714 ms |
| fat, `opt-level = "s"` | 11,899,696 | 4,961,841 | 1823 ms |
| fat, `opt-level = "z"` | 11,520,288 | 4,791,375 | 3010 ms |
| fat, `"s"` with the raster crates at 3 | 12,258,064 | 5,147,759 | 960 ms |
| **fat, 3 for the raster crates, `"z"` for every other dependency (chosen)** | 12,036,832 | 5,024,815 | 679 ms |
| the same with `"s"` in place of `"z"` | 12,203,152 | 5,114,763 | 692 ms |

* **Fat LTO** is worth 3 MB over thin. 2.4 MB of that is not code: kit embeds
  all eight fonts and `core/src/text.rs` embeds four of them again for
  measuring; only fat LTO merges the two copies. That holds for the
  `springshot` binary (each font file is in it exactly once, glibc and musl).
  It holds for the WebAssembly module only because the scripts build it with
  `cargo rustc --crate-type cdylib`: a plain `cargo build` of that crate
  runs no LTO at all, see [WebAssembly](#webassembly).
* **`opt-level = "s"` / `"z"` for everything** make rendering 2.5x / 4.2x
  slower. A profile of a render says why the split works: tiny-skia is 65% of
  the instructions, miniz_oxide (PNG compression) 24%, libc `memset`/`memcpy`
  5%, the blur kernels (filtra, fearless_simd) 4%, png 1%. usvg, roxmltree,
  harfrust, read-fonts, serde_json and everything else together are under
  0.5%. So the pixel crates stay at 3 and everything else is built for size:
  0.5 MB more than `"z"` everywhere, at full speed.
* The **crate that links** sets the optimisation level of the whole LTO
  pass. With the profile at `"s"` and the raster crates at 3, rendering was
  still 35% slower; with an override putting `springshot-cli` at `"z"` it was
  30% slower. That is why the profile's own level is 3 and the size setting
  is on `package."*"`. (An override on the binary's own package also makes
  cargo fall back to `strip = "debuginfo"`, which leaves 1 MB of symbols.)
* **`panic = "abort"`**: nothing in the workspace catches a panic (no
  `catch_unwind`, no threads joined); tests use the test profile and are not
  affected. What it changes for a user: a panic now ends the process with
  SIGABRT (a shell reports status 134 and "Aborted", and a core file is
  written where core dumps are on) instead of exit status 101. The one way
  known to get there is a closed or full stderr: `eprintln!` panics when it
  cannot write, so a render that has a warning to print dies before it writes
  the PNG. That bug is older than the profile (it was exit 101 before); the
  fix belongs in the CLI (write warnings with `let _ = writeln!(...)`, as it
  already does for stdout).
* **`strip = true`** needs one exception: the wasm build. Without the
  `target_features` section wasm-bindgen cannot see that multi-value is
  available, warns, and emits different (working) JavaScript glue.
  `tools/build-wasm.sh` and `tools/ship/build-core.mjs` therefore build with
  `CARGO_PROFILE_RELEASE_STRIP=debuginfo`; wasm-bindgen drops the name and
  producers sections itself.

## 2. Fonts

`assets/fonts/` held the eight static OpenType files of **Inter 4.0**
(`extras/otf/` of `Inter-4.0.zip`, release v4.0 of
<https://github.com/rsms/inter>, byte-identical to upstream): 4,940,400
bytes, a quarter of the binary, and 7.4 MB counting the second copy of the
four text faces. They are now subsets made by `tools/subset-fonts.sh`:
**2,020,068 bytes** (231-260 KB each), 41% of upstream.

Licence: SIL Open Font License 1.1, Copyright (c) 2016 The Inter Project
Authors. The licence text shipped with Inter 4.0 declares **no Reserved Font
Name**, so a Modified Version may keep the name; the subsets keep the family
names "Inter" and "Inter Display" (fonts are looked up by family name), carry
the copyright, trademark and licence records, and say they are subsets in
their version string. `NOTICE` and `assets/fonts/README.md` record this.

The subsets are built so that **no string can draw differently** from the
upstream files:

* **Every character is kept**: all 2857 code points upstream maps, the 764
  Private Use Area ones (direct access to the alternate glyphs) included.
* **Every feature the renderer can apply is kept**: `ccmp`, `locl`, `mark`,
  `mkmk`, `kern`, `calt`, `frac`, `numr`, `dnom`, which are the features of
  Inter that the shaper (harfrust, with HarfBuzz's defaults) applies without
  being asked, and `smcp`, which usvg switches on for `font-variant:
  small-caps` in an SVG a user places as a widget, icon or wallpaper. usvg
  0.51 can ask the shaper for nothing else (`src/text/layout.rs`: `smcp` on,
  `kern` off), and nothing in the engine or the widgets sets `font-variant`.
* All eight faces. Text below 20 pt uses the Inter cut and text from 20 pt
  the Inter Display cut (`UI_TEXT` / `UI_DISPLAY` / `UI_ROUNDED` in kit), the
  widgets pass any weight from 400 to 700 to both, and user SVGs may contain
  `<text>` too, so no face is unreachable.

Dropped: hinting (resvg draws unhinted outlines), glyph names, the lookups
of the features nothing can ask for (`ss01`-`ss08`, `cv01`-`cv13`, `tnum`,
`pnum`, `case`, `zero`, `c2sc`, `sups`, `subs`, `sinf`, `ordn`, `dlig`,
`salt`, `aalt`, `cpsp`) and the 83 glyphs per face (of 2926) that have no
code point and are reachable only through those.

How the bytes went, for one face (Inter Regular, 605 KB): dropping the
unused feature lookups and their 83 glyphs gives 555 KB and dropping the
hinting 480 KB. Most of the saving comes after that: removing hints leaves
the CFF outlines without subroutines, and rebuilding them (`cffsubr`) more
than halves the file; short glyph names and compact kerning classes take
the rest, to 237 KB.

### The cut that was taken back

The first subset also dropped characters: it kept 1701 of the 2857 (Latin,
Greek, Cyrillic, Vietnamese, punctuation, currency, arrows, operators,
shapes) and only the default features, for 1,326,168 bytes. Verification
showed that this changed renders, so it was reverted: circled digits and
letters, the modifier letters used for ordinals ("1ˢᵗ" lost two of its four
superscripts), polytonic Greek (a decomposed "ἀ" silently lost its breathing
mark), 392 characters outside the Private Use Area in all and the 764 inside
it drew as missing-glyph boxes where they had drawn before, a badge holding
"①" changed width, and small caps in user SVGs were no longer applied. None
of that is in the examples, but it is user text, and the rule is that a
render does not change.

What each part of the character set costs, should the rule ever be relaxed
(all eight faces, bytes; the gzip column is what it adds to a download):

| Fonts | bytes | gzip -9 | |
|---|---:|---:|---|
| **every character, default features and `smcp` (chosen)** | 2,020,068 | 1,239,397 | identical rendering for any text |
| without the Private Use Area (2093 characters) | 1,726,504 | 1,068,660 | -294 KB; 764 code points that only font-aware text would contain draw as boxes |
| the first cut (1701 characters, no `smcp`) | 1,326,168 | 845,106 | -694 KB; the regressions above |
| every character and every feature | 2,133,988 | 1,301,669 | +114 KB for features nothing can switch on |
| upstream | 4,940,400 | | |

The upstream files are no longer in the repository. `tools/subset-fonts.sh`
downloads `Inter-4.0.zip` (SHA-256 pinned), produces the eight files with
pinned `fonttools` and `cffsubr` versions, and is deterministic
(`assets/fonts/SHA256SUMS`, `tools/subset-fonts.sh --check`).

That the subsets render the same was checked three ways:

1. The script itself compares, for every face, the character set with
   upstream's, the outline and the advance width of every character, the
   kept feature list, and the metrics and names fonts are matched and laid
   out by.
2. 48,988 lines of text were shaped and converted to outlines with the same
   usvg, harfrust and skrifa versions the binary uses, once per face with
   the upstream file and once with the subset: 391,904 results, **none
   different**. The lines: every character alone and between neutral
   letters, in normal and small-caps text; all ordered pairs of Basic Latin
   and Latin-1; over 500,000 random neighbours across the whole character
   set; every letter with every combining mark, stacked marks, NFD forms,
   Greek letters with breathings and accents; digit, punctuation and arrow
   sequences that trigger `calt` and `frac`; every string of every example;
   samples of all of these with negative and positive letter-spacing and
   with small caps. (Against the first cut the same run finds the
   differences: it is the test that would have caught them.)
3. The render comparison below, which includes scenes written for the
   characters and the feature the first cut had dropped.

Text measuring (`core/src/text.rs`, skrifa on the four Inter files) reads the
same embedded bytes and agrees: advance widths are unchanged, and the SVG
documents the engine emits (fitted and truncated labels included) are
byte-identical.

kit exports the embedded files (`springshot_kit::INTER_TEXT`,
`INTER_DISPLAY`) so that `core/src/text.rs` can measure with them instead of
embedding the four text faces a second time. Until core does, the
de-duplication depends on fat LTO (see [WebAssembly](#webassembly)).

## 3. Dependencies

* **resvg**: default features off in kit; `text`, `memmap-fonts`,
  `raster-images`, `svgz` kept. `system-fonts` (fontconfig, OS font
  directories) was never used: only the embedded fonts and `--font-dir`.
  The binary does not change (LTO had already removed the code); one crate
  less to build. `memmap-fonts` stays because it is what gives fontdb the
  directory loader. `raster-images` is all-or-nothing in resvg (PNG, JPEG,
  WebP and GIF together).
* **ureq**: its default TLS provider is now aws-lc-rs, although the manifest
  and `net.rs` said "rustls + ring". aws-lc-rs was 1.58 MB of C code and
  tables in the baseline binary and wants cmake or NASM on some targets. The CLI now depends on
  `ureq` with `rustls-no-provider` and on `rustls` with `ring`, names the
  provider in `src/net.rs`, and builds its root store from
  `webpki-root-certs` only (ureq's `webpki-roots` was a second copy of the
  Mozilla roots): -0.84 MB, and nine packages fewer in `Cargo.lock`
  (aws-lc-rs, aws-lc-sys, cmake, jobserver, pkg-config, dunce, a second
  getrandom, r-efi, webpki-roots). What ring does not have, compared with
  aws-lc-rs: post-quantum key exchange (the reason rustls marks the provider
  deprecated), and ECDSA P-521, so a server whose certificate chain is
  signed with P-521 is refused with a handshake failure. RSA, P-256, P-384
  and Ed25519 chains work, over TLS 1.2 and 1.3. Apple's hosts, the only
  ones `icons fetch` talks to, are not affected; an `--allow-net` image on a
  P-521 host would be (rare; going back to aws-lc-rs costs the 0.84 MB).
  `icons fetch` was run against the App Store with the new build, through a
  proxy with a private CA in `SSL_CERT_FILE`.
* **`net` feature** (default on) of `springshot-cli`: `--no-default-features`
  builds a binary with no HTTP or TLS code, 6,950,776 bytes (3.28 MB
  gzipped). `icons fetch` and `--allow-net` then fail with "built without
  network support"; everything else is unchanged. The default build has the
  network.

## 4. Embedded assets: compress them in the binary?

Not done. Storing the fonts, icons, wallpapers and catalogue deflated and
inflating them on first use helps the installed size and nothing else
(simulated on the step 3b binary, 7,582,464 bytes with 1.33 MB of fonts, by
replacing the embedded bytes; compressed with zlib and lzma from Python, so
the first row is 12 KB off the `gzip -9` figure of that step):

| | installed | `.tar.gz` download | `.tar.xz` download |
|---|---:|---:|---:|
| as built | 7,582,464 | 3,590,648 | 2,727,084 |
| fonts deflated, one stream per face | 7,095,694 | 3,569,721 | 3,032,976 |
| icons, wallpapers, catalogue deflated per file | 7,079,895 | 3,720,431 | 2,876,900 |
| the same as one stream | 6,949,457 | 3,589,702 | 2,746,508 |
| fonts per face + the rest as one stream | 6,462,687 | 3,567,932 | 3,053,752 |

* Installed size would drop by 1.12 MB at best, 0.63 MB without the fonts.
  With the fonts as they are now (2.02 MB, 1.22 MB deflated per face) the
  font rows save 0.80 MB instead of 0.49 MB, so the best case is about
  1.43 MB of 8.28 MB (17%).
* The download does not get smaller (the archive compresses the same bytes
  anyway) and gets larger with `xz`, which can no longer see what the eight
  faces have in common.
* Every render would inflate the fonts first (about 10-15 ms for 2 MB; a
  render is about 660 ms) and hold a second copy in memory; the icon stream
  is 1-2 ms.
* The fonts cannot be compressed in kit alone while `core/src/text.rs`
  embeds the same files with `include_bytes!`.

If the unpacked size ever matters more than this (an npm package page shows
it), the part worth doing is the icons, wallpapers and catalogue as one
stream: it can be done in `core/build.rs` plus a lazily initialised table,
needs only miniz_oxide (already in the tree), and costs nothing in download
size.

## WebAssembly

The same profile, fonts and features apply, with one catch that would cost
the module 1.1 MB, which is why `tools/build-wasm.sh` and
`tools/ship/build-core.mjs` run `cargo rustc -p springshot-wasm --lib
--crate-type cdylib` and not `cargo build`. What is committed in
`web/playground/pkg` is the "with LTO, then `wasm-opt -O3`" row below
(5,523,988 bytes, 2,461,948 gzipped, on the machine that built it).

**A plain `cargo build` does not run LTO for `springshot-wasm`.** Its manifest says
`crate-type = ["cdylib", "rlib"]`, and cargo applies `lto` only to a target
whose crate types are all linked ones (`bin`, `cdylib`, `staticlib`); with
`rlib` in the list it silently builds without it (`cargo build -v` shows no
`-C lto` on the `springshot_wasm` line). So `lto = "fat"` in the profile
never reached the module, and the two copies of the four Inter text faces
(kit's and `core/src/text.rs`'s, 1,015,612 bytes) are both in it: 15% of the
file. Nothing uses the `rlib` (no other crate depends on `springshot-wasm`
and it has no integration tests).

Measured, `wasm-bindgen` output with SIMD, current fonts:

| How it is built | bytes | gzip -9 | brotli 11 |
|---|---:|---:|---:|
| `cargo build -p springshot-wasm` (what the scripts ran before) | 6,783,547 | 3,108,587 | 1,627,157 |
| the same, then `wasm-opt -O3` (how `web/playground/pkg` was made before) | 6,608,864 | 3,133,767 | 1,657,790 |
| no LTO, but `core/src/text.rs` taking the fonts from `springshot_kit::INTER_TEXT` | 5,752,554 | 2,477,854 | |
| **`cargo rustc -p springshot-wasm --lib --crate-type cdylib`: fat LTO runs** | 5,667,470 | 2,460,936 | 1,612,347 |
| with LTO, then `wasm-opt -O3` (how `web/playground/pkg` and the npm package are made) | 5,524,093 | 2,461,908 | 1,616,177 |
| with LTO, then `wasm-opt -Oz` | 5,497,136 | 2,461,121 | 1,617,764 |
| with LTO, then `wasm-opt -Os` | 5,461,975 | 2,459,930 | 1,619,944 |
| before any of this work (11,422,784 after `wasm-opt -O3`) | 11,860,110 | 4,415,649 | |

Either fix removes the duplicate; they are independent and both are small:

* done: the build scripts run `cargo rustc -p springshot-wasm --lib
  --crate-type cdylib --target wasm32-unknown-unknown --release` instead of
  `cargo build -p springshot-wasm ...` (same output path; about 10 s more
  build time). Dropping `"rlib"` from the crate's `crate-type` would do the
  same;
* not done: in `core/src/text.rs`, index `springshot_kit::INTER_TEXT` instead of the
  four `include_bytes!` (a patched copy of the tree builds and renders 154
  outputs identically; it also makes the native build independent of LTO for
  this).

All of the variants above render every example and 86 stress scenes (309
PNG and SVG outputs) byte-identically to the module from before the size
work. Render time is the same for all of them within the noise of the
machine it was measured on (`home-social.json` in Node 22, medians of 11
runs in three interleaved rounds: 1131-1166 ms with LTO, 1110-1164 ms after
`-O3`, 1073-1149 ms after `-Os`, 1097-1186 ms for the module without LTO
after `-O3`; 1115-1159 ms for the module from before the size work). An
earlier measurement that had `wasm-opt -O3` 9% faster did not reproduce.
What `wasm-opt` buys is 2.5-3.6% of the file on disk and nothing over the
wire. `-O3`, which `tools/build-wasm.sh` already runs when `wasm-opt` is on
`PATH`, is fine; `-Os` is 62 KB smaller at the same speed. The flags the
module needs (binaryen 132): `--enable-simd --enable-bulk-memory
--enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals`.

## Verification

Two binaries were built from one snapshot of the tree: one as it is, one
with the fonts, manifests, lock file and `net.rs` put back as they were
(default release profile, upstream fonts). Each rendered 1715 commands:

* every `examples/*.json` (17 scenes) as is (PNG, SVG and flattened SVG),
  on each of the 13 devices plain and with `--frame --icon-size large
  --icons dark`, with both icon sizes, light, dark, automatic and tinted
  icons, a custom tint, both styles, the frame in both colours, both
  appearances, without labels, and with the status-bar flags: 782 outputs;
* text stress scenes in nine variants each: truncated and tightened labels,
  Polish, Czech, Slovak, Turkish, Romanian, Vietnamese, Russian, Ukrainian,
  Greek (monotonic and polytonic), Icelandic, NFD combining marks, `calt`
  and kerning strings, arrows, operators, fractions, super- and subscripts,
  currency, status-bar texts and badges, circled digits, modifier letters,
  characters Inter has no glyph for (CJK, Arabic, emoji: the same boxes in
  both), user SVGs with small caps and other text attributes;
* sheets holding every one of the 2857 characters, the Private Use Area
  included, and 307 x 307 kerning pairs, in all eight faces, as wallpapers
  and through the SVG rasterizer directly;
* every widget kind with its defaults and with non-English parameters, in
  three sizes and both appearances (PNG and SVG), and every parameter set in
  `examples/widgets/`.

1638 PNG and 362 SVG files each; **all 2000 are byte-identical**. Against a
build of the commit before the size work the 1690 outputs both can produce
(it lacks four devices and one example) are identical too.

The static musl build gives the same PNGs as the musl build of the reverted
tree for 94 renders (47 scenes: the examples, the text stress scenes and
every widget kind, each plain and framed on another device). The
wasm module gives the same PNG, SVG and flattened SVG as the module from
before for every example and stress scene (309 outputs), with and without
LTO and after `wasm-opt`. `cargo test --workspace` passes (81 tests).

One thing the comparison is not: a proof that glibc, musl and wasm builds
agree with each other. They do for most scenes, but a few tinted and dark
renders differ by a handful of pixels between targets (a platform maths
function somewhere in colour or geometry code); that predates the size work
and is the same before and after on each target.

## Considered and left alone

* **Inter as one variable font** (`InterVariable.ttf`, 0.86 MB for every
  weight and both optical sizes): the outlines become interpolated quadratic
  curves, so every glyph would rasterize slightly differently.
* **A font collection (`.ttc`)** sharing `cmap` and `GSUB` between the
  faces: about 0.1 MB, but `core/src/text.rs` opens the faces as separate
  files.
* **Dropping a face, a script or the Private Use Area**: all eight faces are
  reachable, and dropping characters changes how user text draws (see
  Fonts).
* **`native-tls`** instead of rustls: small on macOS and Windows, but needs
  the system's OpenSSL on Linux, which the static musl build exists to avoid.
* **Shelling out to `curl`** for `icons fetch`: would remove the 1.33 MB
  HTTPS stack, and changes how a core command behaves; the `net` feature
  gives a network-free build to whoever wants one.
* **`-Z build-std` with `panic_immediate_abort`**: needs a nightly
  toolchain. 0.49 MB of unwind tables and about 0.17 MB of backtrace code
  remain in the binary; building with `RUSTFLAGS="-C force-unwind-tables=no"`
  on stable gave a binary of exactly the same size.
* **A hand-written argument parser** in place of clap: clap and its derive
  glue are about 0.3 MB of the code.
* **`.tar.xz` release archives**: 2.89 MB against 3.99 MB for `.tar.gz`, but
  `xz` is not on every minimal Linux image and the install script would need
  it.
* **UPX**: smaller on disk, but it unpacks the whole binary into memory at
  every start, breaks macOS code signing and trips virus scanners.
* **Minifying the embedded SVG icons at build time**: 19 KB of 709 KB is
  whitespace between tags.
* **A lower PNG compression level**: PNG encoding is a quarter of the render
  time, but it changes the output bytes, and it is not a size question.

## Measuring again

```sh
CARGO_TARGET_DIR=target-size cargo build --release -p springshot-cli
ls -l target-size/release/springshot                 # stripped by the profile
gzip -9 -c target-size/release/springshot | wc -c
valgrind --tool=callgrind target-size/release/springshot render examples/home-social.json -o /tmp/x.png   # instruction count: the noise-free timing
tools/subset-fonts.sh --check                        # the fonts in the tree are what the script makes
```

Per-crate numbers come from a build with `--config 'profile.release.strip=false'`
and `nm -S --size-sort -C`.
