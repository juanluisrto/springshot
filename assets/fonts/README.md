# Embedded fonts

The eight `.otf` files here are **subsets of Inter 4.0**
(<https://github.com/rsms/inter>, release
[v4.0](https://github.com/rsms/inter/releases/tag/v4.0), the static
OpenType/CFF files in `extras/otf/` of `Inter-4.0.zip`): Inter and Inter
Display in Regular, Medium, SemiBold and Bold. They are compiled into every
springshot binary and into the WebAssembly module
(`crates/springshot-kit/src/lib.rs`), and `crates/springshot-core/src/text.rs`
measures text with the four Inter (text) files.

They are generated, not edited by hand:

```sh
python3 -m pip install fonttools==4.69.1 cffsubr==0.4.0
tools/subset-fonts.sh            # downloads Inter-4.0.zip, checks its SHA-256, rewrites this directory
tools/subset-fonts.sh --check    # verifies the files here against a fresh run
```

`SHA256SUMS` lists what the script produces. The upstream files (4.9 MB) are
not kept in the repository; the script names the release and its checksum.

## What a subset keeps

* **Every character** upstream maps: all 2857 code points, the Private Use
  Area alternates included.
* **Every OpenType feature the renderer can apply**: the ones the shaper
  applies by default (`ccmp`, `locl`, `mark`, `mkmk`, `kern`, `calt`, and
  `frac` / `numr` / `dnom`, the automatic fractions around U+2044) and
  `smcp`, which an SVG can ask for with `font-variant: small-caps`.
* Family and style names, copyright, trademark and licence records.

Dropped: hinting (the rasterizer draws unhinted outlines), glyph names, the
lookups of the features nothing in the renderer can ask for (`ss01`-`ss08`,
`cv01`-`cv13`, `tnum`, `pnum`, `case`, `zero`, `c2sc`, `sups`, `subs`,
`sinf`, `ordn`, `dlig`, `salt`, `aalt`, `cpsp`) and the 83 glyphs per face
that have no code point and are reachable only through those.

So text renders exactly as it does with the full files, whatever the string:
the script checks the character set, every outline and advance width and the
feature list against upstream, and `docs/SIZE.md` describes the shaping
comparison (391,904 shaped lines, none different). A font editor that opens
these files will not find the stylistic sets or tabular figures: use the
upstream release for anything but rendering with springshot.

## Licence

Inter is Copyright (c) 2016 The Inter Project Authors and is licensed under
the SIL Open Font License, Version 1.1 (full text in `/NOTICE`). The licence
declares no Reserved Font Name, so these Modified Versions keep the family
names "Inter" and "Inter Display", which the renderer looks fonts up by. Each
file says it is a subset in its version string (name ID 5).
