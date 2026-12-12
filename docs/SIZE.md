# Binary size

How big the `springshot` binary and the WebAssembly module are, where the
bytes go, and what was done about it. Everything here was measured; the rule
throughout was that **no render may change**: the same scene must give the
same PNG bytes before and after.

## Where it stands

`x86_64-unknown-linux-gnu`, Rust 1.97, `cargo build --release -p springshot-cli`:

| | before | after | |
|---|---:|---:|---:|
| `springshot`, as built | 20,936,008 | 7,582,464 | -63.8% |
| `springshot`, stripped | 18,648,184 | 7,582,464 | -59.3% |
| stripped, `gzip -9` (a `.tar.gz` release archive) | 7,468,587 | 3,602,789 | -51.8% |
| stripped, `xz -9` | 4,394,940 | 2,727,172 | -37.9% |
| static musl build (`x86_64-unknown-linux-musl`), stripped | 18,770,064 | 7,735,120 | -58.8% |
| static musl build, `gzip -9` | 7,575,179 | 3,692,629 | -51.3% |
| wasm (`wasm-bindgen` output, no `wasm-opt`) | 11,860,110 | 5,741,239 | -51.6% |
| wasm, `gzip -9` | 4,415,649 | 2,519,161 | -43.0% |
| wasm, brotli 11 | | 1,449,720 | |
| wasm after `wasm-opt -O3` | 11,422,784 | 5,578,495 | -51.2% |
| render `examples/home-social.json`, CPU time, median | 673-683 ms | 665-674 ms | same |
| the same render, instructions executed (callgrind) | 7.607 G | 7.183 G | -5.6% |
| the same render in the wasm module (Node 22) | 1352 ms | 1311 ms (1191 ms with `wasm-opt -O3`) | |

"Before" and "after" in this table are two builds of the same source
snapshot, one with the changes below reverted. All 567 files of the render
comparison (see [Verification](#verification)) are byte-identical between
the two.

What is in the 7.58 MB: 3.89 MB of code, 1.33 MB of fonts, 0.73 MB of
icons, wallpapers and catalogue, 0.75 MB of other constant data (the Mozilla
root certificates, Unicode and shaping tables, strings), 0.49 MB of unwind
tables and 0.37 MB of relocations. The HTTPS stack that `icons fetch` and
`--allow-net` need (ureq, rustls, ring, the roots) accounts for 1.33 MB
across those.

## Step by step

Cumulative, in the order the changes were made. Sizes in bytes; the binary is
the stripped `x86_64-unknown-linux-gnu` one. Render time is the CPU time of
`springshot render examples/home-social.json`, median of 5 runs after 2
warm-ups, on a shared 4-core machine: treat differences under 5% as noise
(the instruction counts above are the noise-free comparison).

| Step | binary | gzip -9 | wasm | wasm gzip -9 | render |
|---|---:|---:|---:|---:|---:|
| 0. Baseline: default release profile (20,934,352 unstripped) | 18,646,488 | 7,467,852 | 11,860,110 | 4,415,649 | 714 ms |
| 1. Release profile (below) | 12,036,832 | 5,024,815 | 11,167,627 | 4,195,980 | 679 ms |
| 2. Fonts subset | 8,422,624 | 3,911,745 | 5,741,321 | 2,519,314 | 694 ms |
| 3a. resvg without `system-fonts` | 8,423,072 | 3,911,455 | 5,741,239 | 2,519,161 | 711 ms |
| 3b. HTTPS on ring instead of aws-lc-rs, one copy of the roots | 7,582,464 | 3,602,788 | (not in wasm) | | 739 ms |
| Final, rebuilt and measured against the reverted build in one session | 7,582,464 | 3,602,789 | 5,741,239 | 2,519,161 | 665-674 ms (reverted build: 673-683 ms) |

Other agents changed the engine while the steps were measured (a device was
added and one was re-laid out), which is why step 2 is 0.1 MB more than the
fonts alone explain, and why the first table, not this one, is the
before/after comparison.

Measured and not adopted:

| Variant | binary | gzip -9 | |
|---|---:|---:|---|
| No network: `cargo build --release -p springshot-cli --no-default-features` | 6,257,160 | 2,888,201 | available, not the default |
| clap without `color` and `suggestions` | 7,566,192 | 3,595,693 | -16 KB for losing coloured help and "did you mean" |
| One `base64` and one `miniz_oxide` in the tree (bump base64, pin flate2 1.1.9) | 7,575,472 | 3,599,586 | -7 KB |
| `-C force-unwind-tables=no` | 7,582,464 | 3,602,789 | no change |
| Embedded assets and fonts stored deflated (simulated, see below) | 6,462,687 | 3,567,932 | -1.12 MB installed, `xz` download +0.33 MB |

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
  measuring; only fat LTO merges the two copies.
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
  affected.
* **`strip = true`** needs one exception: the wasm build. Without the
  `target_features` section wasm-bindgen cannot see that multi-value is
  available and emits different (working, slightly longer) JavaScript glue.
  `tools/build-wasm.sh` should set `CARGO_PROFILE_RELEASE_STRIP=false` for
  its `cargo build`; wasm-bindgen drops the name and debug sections itself,
  so the `.wasm` is 398 bytes larger and the glue is what it was before.

## 2. Fonts

`assets/fonts/` held the eight static OpenType files of **Inter 4.0**
(`extras/otf/` of `Inter-4.0.zip`, release v4.0 of
<https://github.com/rsms/inter>, byte-identical to upstream): 4,840,400
bytes, a quarter of the binary, and 7.4 MB counting the second copy. They are
now subsets made by `tools/subset-fonts.sh`: **1,326,168 bytes** (156-170 KB
each).

Licence: SIL Open Font License 1.1, Copyright (c) 2016 The Inter Project
Authors. The licence text shipped with Inter 4.0 declares **no Reserved Font
Name**, so a Modified Version may keep the name; the subsets keep the family
names "Inter" and "Inter Display" (fonts are looked up by family name), carry
the copyright, trademark and licence records, and say they are subsets in
their version string. `NOTICE` and `assets/fonts/README.md` record this.

Kept:

* **1701 characters** (of 2857): U+0000-024F (Basic Latin, Latin-1, Latin
  Extended-A and -B), U+0250-02AF (IPA Extensions), U+02B0-02FF (Spacing
  Modifier Letters), U+0300-036F (Combining Diacritical Marks), U+0370-03FF
  (Greek and Coptic), U+0400-052F (Cyrillic and Supplement), U+0E3F (baht),
  U+1E00-1EFF (Latin Extended Additional: Vietnamese), U+2000-206F (General
  Punctuation), U+2070-209F (Superscripts and Subscripts), U+20A0-20CF
  (Currency Symbols), U+2100-214F (Letterlike Symbols), U+2150-218F (Number
  Forms), U+2190-21FF (Arrows), U+2200-22FF (Mathematical Operators),
  U+2300-23FF (Miscellaneous Technical), U+25A0-25FF (Geometric Shapes),
  U+2600-26FF (Miscellaneous Symbols), U+2700-27BF (Dingbats), U+27C0-27FF,
  U+2900-297F, U+2A00-2AFF, U+2B00-2BFF (supplemental arrows and operators),
  U+FEFF.
* **Features**: `ccmp`, `locl`, `mark`, `mkmk`, `kern`, `calt`, `frac`,
  `numr`, `dnom`. These are the features of Inter that the shaper (harfrust,
  with HarfBuzz's defaults) applies without being asked; usvg asks for
  nothing more unless an SVG says `font-variant: small-caps`, and nothing in
  the engine or the widgets sets `font-variant` or `font-feature-settings`.
* All eight faces. Text below 20 pt uses the Inter cut and text from 20 pt
  the Inter Display cut (`UI_TEXT` / `UI_DISPLAY` / `UI_ROUNDED` in kit), the
  widgets pass any weight from 400 to 700 to both, and user SVGs placed as
  widgets may contain `<text>` too, so no face is unreachable.

Dropped: hinting (resvg draws unhinted outlines), glyph names, the optional
features (`ss01`-`ss08`, `cv01`-`cv13`, `tnum`, `pnum`, `case`, `zero`,
`smcp`, `c2sc`, `sups`, `subs`, `sinf`, `ordn`, `dlig`, `salt`, `aalt`,
`cpsp`) with their alternates, and these blocks: Greek Extended (polytonic
Greek, 233 characters, would cost 110 KB), Phonetic Extensions, the Combining
Diacritical Marks supplements, Enclosed Alphanumerics, Latin Extended-C/D,
Cyrillic Extended-A/B, Supplemental Arrows-C, and the Private Use Area (764
code points that only expose the alternates). A character outside the kept
set now draws as a missing glyph where it used to draw. Nothing in the
examples, the catalogue or the widgets uses one.

How the bytes went: dropping hinting, features and glyphs takes a face from
605 KB to 276 KB, but removing hints flattens the CFF subroutines;
rebuilding them (`cffsubr`) gives 161 KB, short glyph names and compact
kerning classes the rest.

The upstream files are no longer in the repository. `tools/subset-fonts.sh`
downloads `Inter-4.0.zip` (SHA-256 pinned), produces the eight files with
pinned `fonttools` and `cffsubr` versions, and is deterministic
(`assets/fonts/SHA256SUMS`, `tools/subset-fonts.sh --check`).

That the subsets render the same was checked three ways:

1. The script itself compares, for every kept character of every face, the
   outline and the advance width with upstream, and the metrics and names
   fonts are matched and laid out by.
2. 18,512 lines of text (every kept character alone and between neutral
   letters, all ordered pairs of Basic Latin and Latin-1, over 300,000
   random neighbours across and within the scripts, every letter with every
   combining mark, stacked marks, NFD forms, digit/punctuation/arrow
   sequences that trigger `calt` and `frac`, every string of every example,
   and a sample of all of these again with negative and positive
   letter-spacing)
   were shaped and converted to outlines with the same usvg, harfrust and
   skrifa versions the binary uses, once per face with the upstream file and
   once with the subset: 148,096 results. All are identical except 53 lines
   per face, each of which contains a Greek letter followed by a combining
   mark that upstream composes into a Greek Extended character: the dropped
   block, by another route.
3. The render comparison below, which includes four scenes written for this
   (Polish, Czech, Turkish, German, Spanish, Vietnamese, Russian, Greek,
   currency signs, fractions, arrows, operators, bullets, dashes) in every
   variant.

Text measuring (`core/src/text.rs`, skrifa on the four Inter files) reads the
same embedded bytes and agrees: advance widths are unchanged, and the SVG
documents the engine emits (fitted and truncated labels included) are
byte-identical.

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
  getrandom, r-efi, webpki-roots). rustls
  marks the ring provider deprecated because it has no post-quantum key
  exchange; fetching public App Store artwork does not need one. `icons
  fetch` was run against the App Store with the new build, through a proxy
  with a private CA in `SSL_CERT_FILE`.
* **`net` feature** (default on) of `springshot-cli`: `--no-default-features`
  builds a binary with no HTTP or TLS code, 6,257,160 bytes (2.89 MB
  gzipped). `icons fetch` and `--allow-net` then fail with "built without
  network support"; everything else is unchanged. The default build has the
  network.

## 4. Embedded assets: compress them in the binary?

Not done. Storing the fonts, icons, wallpapers and catalogue deflated and
inflating them on first use helps the installed size and nothing else
(simulated on the final binary by replacing the embedded bytes; compressed
with zlib and lzma from Python, so the first row is 12 KB off the `gzip -9`
figure above):

| | installed | `.tar.gz` download | `.tar.xz` download |
|---|---:|---:|---:|
| as built | 7,582,464 | 3,590,648 | 2,727,084 |
| fonts deflated, one stream per face | 7,095,694 | 3,569,721 | 3,032,976 |
| icons, wallpapers, catalogue deflated per file | 7,079,895 | 3,720,431 | 2,876,900 |
| the same as one stream | 6,949,457 | 3,589,702 | 2,746,508 |
| fonts per face + the rest as one stream | 6,462,687 | 3,567,932 | 3,053,752 |

* Installed size would drop by 1.12 MB (15%) at best, 0.63 MB without the
  fonts.
* The download does not get smaller (the archive compresses the same bytes
  anyway) and gets 0.33 MB larger with `xz`, which can no longer see what
  the eight faces have in common.
* Every render would inflate 1.3 MB of fonts first (7-10 ms; a render is
  about 670 ms) and hold a second copy in memory; the icon stream is 1-2 ms.
* The fonts cannot be compressed in kit alone: `core/src/text.rs` embeds the
  same files with `include_bytes!`, so core would have to take them from kit
  first.

If the unpacked size ever matters more than this (an npm package page shows
it), the part worth doing is the icons, wallpapers and catalogue as one
stream: it can be done in `core/build.rs` plus a lazily initialised table,
needs only miniz_oxide (already in the tree), and costs nothing in download
size.

## WebAssembly

The same profile, fonts and features apply. The module went from 11.86 MB to
5.74 MB (gzip 4.42 MB to 2.52 MB), and its PNG output for every example is
byte-identical to the old module's.

`wasm-opt` (binaryen 132) on the new module:

| | bytes | gzip -9 | brotli 11 | render in Node 22 |
|---|---:|---:|---:|---:|
| wasm-bindgen output | 5,741,239 | 2,519,161 | 1,449,720 | 1311 ms |
| `wasm-opt -O3` | 5,578,495 | 2,542,773 | 1,478,985 | 1191 ms |
| `wasm-opt -Oz` | 5,531,268 | 2,539,491 | 1,477,692 | 1239 ms |
| `wasm-opt -Os` | 5,509,143 | 2,539,263 | 1,478,866 | 1248 ms |

`wasm-opt` makes the file 3-4% smaller on disk and about 1% larger over the
wire; what it buys is speed. `-O3`, which `tools/build-wasm.sh` already runs
when `wasm-opt` is installed, is the fastest (9% faster than no `wasm-opt`)
and 47 KB larger than `-Oz`: keep `-O3`, and make sure `wasm-opt` is
installed where the package is built (`npm install -g binaryen`).

## Verification

Two binaries were built from one snapshot of the tree: one as it is, one
with the fonts, manifests, lock file and `net.rs` put back as they were
(default release profile, upstream fonts). Each rendered:

* every `examples/*.json` and four multi-script scenes, 21 scenes, each as
  is (PNG and SVG), with `--icon-size large`, `--icons dark`, `--style
  ios18`, `--frame`, and `--device` for each of the 13 devices;
* every parameter set in `examples/widgets/` with `springshot widget`, in
  three sizes and both appearances, and every built-in widget kind with its
  defaults in three sizes (PNG and SVG).

501 PNG and 66 SVG files each; all 567 are byte-identical. The static musl
builds (before and after) give the same PNG as the glibc ones for the scene
that was timed, with the same render time before and after (median CPU time
of 11 runs, three rounds: 715 / 744 / 759 ms before, 707 / 726 / 741 ms
after), and the wasm module gives the same PNG for every example before and
after. `cargo test --workspace` passes (81 tests).

## Considered and left alone

* **Inter as one variable font** (`InterVariable.ttf`, 0.86 MB for every
  weight and both optical sizes): the outlines become interpolated quadratic
  curves, so every glyph would rasterize slightly differently.
* **A font collection (`.ttc`)** sharing `cmap` and `GSUB` between the
  faces: about 0.1 MB, but `core/src/text.rs` opens the faces as separate
  files.
* **Dropping a face**: all eight are reachable (see Fonts).
* **`native-tls`** instead of rustls: small on macOS and Windows, but needs
  the system's OpenSSL on Linux, which the static musl build exists to avoid.
* **Shelling out to `curl`** for `icons fetch`: would remove the 1.33 MB
  HTTPS stack, and changes how a core command behaves; the `net` feature
  gives a network-free build to whoever wants one.
* **`-Z build-std` with `panic_immediate_abort`**: needs a nightly
  toolchain. 0.49 MB of unwind tables remain in the binary; building with
  `RUSTFLAGS="-C force-unwind-tables=no"` on stable gave a binary of exactly
  the same size.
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
```

Per-crate numbers come from a build with `--config 'profile.release.strip=false'`
and `nm -S --size-sort -C`.
