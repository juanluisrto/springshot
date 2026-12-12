# iOS Home Screen metrics (ground truth for the engine and reviewers)

All values are in **points**; every device here is @3x. Origin = top-left of
the screen. Status tags:

* **documented** — published by Apple or a cited reference (URL given)
* **measured** — taken from an image in `refs/` (file number given). None of
  the references we could download is an untouched native-resolution capture;
  they are press composites at 1.3–2.2 px/pt, so measured values carry
  **±1 pt** (±0.5 pt for pitches, which average over several icons)
* **derived** — arithmetic on documented/measured numbers (formula given)
* **estimated** — best knowledge, not verified against pixels

Reference images used below (see `refs/README.md`):
`[R1]` = `refs/01_…` MacStories iOS 18 vs iOS 26, iPhone 16 Pro Max 440x956, *Large icons* mode;
`[R3]` = `refs/03_…` MacStories iOS 18, iPhone 15 Pro Max 430x932, normal icons with labels;
`[R9]` = `refs/09_…` Apple press image, iOS 26, iPhone 16 Pro 402x874, default + clear.

## 0. The numbers most likely to differ from a naive guess

1. **Icons are not 60 pt everywhere**: 60 on 393, **~62 on 402** (measured 63±1, `[R9]`), **64 on 430/440** (measured 63.9, `[R3]`).
2. **Left margin equals the gap between icons**: `margin = gap = (screenW − 4·icon)/5`
   (430: measured 34.75 / 34.7). So column pitch = `(screenW + icon)/5`: 90.6 / 92.4 / 98.8 / 100.8.
3. **Row pitch is larger than column pitch**: 98 (393), 100.2 (402), 106 (430). Exactly `small.h = rowPitch + icon` (158 = 98+60, 170 = 106+64).
4. **First icon row starts low**: icon top ≈ 85 on 430x932 (iOS 18) and ≈ 92 on 402x874 (iOS 26), not ~60–70.
5. **iOS 26 dock is inset more and its icons are squeezed**: platter inset 17.5 pt on left/right/bottom, uniform 17.5 pt padding, so dock icons sit at x = 34.8 with pitch ≈ 89.7 and do **not** line up with the grid columns (30.8, pitch 92.4). iOS 18: inset 14.4, padding 20.5, dock icons exactly on the grid columns.
6. **iOS 26 icon corners are rounder**: equivalent corner radius 0.26·size (measured) vs 0.2237·size on iOS 18. Widgets likewise (~0.17·width ≈ 28 pt vs ~22 pt).
7. **Label baseline is 17 pt below the icon bottom**, 12 pt Medium, and widget labels sit the same 17 pt under the widget.
8. **A real screenshot never shows the Dynamic Island or rounded display corners.** Draw them only for a framed/"on device" look.
9. **The 402/440/420 widget sizes are not in Apple's table.** 402 measures ≈ 164 / 349x164 / 349x364, i.e. not the 393 row.
10. Status bar time is **Semibold 17 pt**, centred at ≈ 0.525 × (island left x), baseline ≈ island centre y + 6; battery glyph is ~27.5 pt wide including the nub.

## 1. Device classes

| Class | Devices | Points | Pixels | Display corner radius | Safe-area top | Dynamic Island x, y, w, h |
|---|---|---|---|---|---|---|
| A | iPhone 15 / 15 Pro / 16 | 393 x 852 | 1179 x 2556 | 55 | 59 | 133.67, 11, 125.67, 36.67 |
| B | iPhone 16 Pro / 17 / 17 Pro | 402 x 874 | 1206 x 2622 | 62 | 62 | 138.17, 14, 125.67, 36.67 |
| C | iPhone 15 Plus / 15 Pro Max / 16 Plus | 430 x 932 | 1290 x 2796 | 55 | 59 | 152.17, 11, 125.67, 36.67 |
| D | iPhone 16 Pro Max / 17 Pro Max | 440 x 956 | 1320 x 2868 | 62 | 62 | 157.17, 14, 125.67, 36.67 |
| E | iPhone Air | 420 x 912 | 1260 x 2736 | 62 (estimated) | 68 (estimated) | 147.17, 20, 125.67, 36.67 (estimated) |

* Point/pixel sizes: documented (Apple HIG Layout, https://developer.apple.com/design/human-interface-guidelines/layout ).
* Corner radii 55 / 62: documented by community measurement of the private `_displayCornerRadius` (https://github.com/kylebashour/ScreenCorners ); class E estimated.
* Island: 125.67 x 36.67 capsule (377 x 110 px), radius 18.33, centred. Size and top = 11 (55-radius devices): estimated from the well-known 14 Pro values and consistent with measurement (`[R3]` 430: top 11.5, bottom 48.0; `[R9]` 402: top 14.4, height 36.1, width 124.1 → measured). Class E estimated.
* Island centre y (= status bar content centre): 29.33 (A, C), 32.33 (B, D).

## 2. Icon grid (normal icon size, labels shown)

4 columns x 6 rows on every class, plus a 4-icon dock.

| Class | Icon | Left margin | Column pitch | First-row icon top | Row pitch | Status |
|---|---|---|---|---|---|---|
| A 393 | 60 | 30.6 | 90.6 | ~78 | 98 | icon: derived (158 = 98 + 60); margin/pitch: derived from rule 2; row pitch: derived from documented widgets (354 − 158)/2; top: estimated |
| B 402 | 62 | 30.8 | 92.4 | 92 | 100.2 | measured `[R9]` (iOS 26): icon 63±1, left edge 30.1, right margin 31.5, pitch 92.3 (icons) and 92.4 (widgets), rows 292.3 → 100.2 apart |
| C 430 | 64 | 34.8 | 98.8 | 85 | 106 | measured `[R3]` (iOS 18): icon 63.9, margin 34.75, pitch 98.7, row pitch 105.6, top 84.9; row pitch also derived (382 − 170)/2 = 106 |
| D 440 | 64 | 36.8 | 100.8 | ~88 | ~108 | estimated from C (+ rule 2) |
| E 420 | 64 | 32.8 | 96.8 | ~92 | ~104 | estimated |

Icon x for column c (0..3) = `margin + c·colPitch`; icon y for row r (0..5) =
`top + r·rowPitch`. (Widget-derived alternative for 393: margin 31.5, pitch
90; either is within 1 pt.)

**Large icons mode** (iOS 18+, labels hidden) is a different grid, measured on
class D, iOS 26 `[R1]`: icon 81.5 (≈1.275 x 64), margin 23.5, column pitch
103.5, row pitch 103.3, first-row top ≈ 94, small widget 185 x 185, dock
platter 411 x 117 at x 14.3 with bottom margin ≈ 13.6.

### Icon shape

* iOS 18 and earlier: continuous-corner squircle, nominal radius **0.2237 x size**
  (13.4 on 60 pt) — estimated (long-standing template value); the `[R3]` icons
  look consistent with it (~0.23).
* iOS 26: **0.26 x size** equivalent circular radius — measured `[R1]`
  (diagonal inset 10–11 px on a 131.5 px icon, four icons, all 0.259–0.261).
  16.1 on a 62 pt icon.

### Labels

* Font: SF Pro Text **12 pt, Medium (500)** — measured cap height 8.4–8.5 pt in
  `[R3]` and `[R9]`; weight judged by eye (heavier than Regular). Class A may
  use 11 pt (estimated; use 12 if unsure).
* Colour white, with a soft dark shadow (≈ 0 1 pt offset, 2–3 pt blur, 30–40 %
  black) so it stays readable on light wallpapers; on iOS 26 light wallpapers
  the label stays white.
* Baseline = icon bottom + **17** (measured 16.6 `[R3]`, 17.1 `[R9]`); cap top
  ≈ icon bottom + 8. Centred on the icon. Single line; truncate with an
  ellipsis at about `colPitch − 6` wide (estimated).
* Widget label: same font, baseline = widget bottom + 17 (measured 17.1 `[R9]`),
  centred under the widget.

### Notification badge

* Red `#FF3B30` circle/capsule, height ~24–26 (single digit = circle), white SF
  Pro ~16 pt Regular text. Overhangs the icon by ≈ 9 pt above and ≈ 8 pt to
  the right, i.e. badge centre ≈ (icon right − 4, icon top + 3). Derived from
  `[R1]` large-mode measurement (overhang 11.4 / 9.9 at 1.275x); size estimated.

## 3. Widgets

Documented — Apple HIG "Widgets" > Specifications > iOS dimensions
(https://developer.apple.com/design/human-interface-guidelines/widgets ,
table fetched 2026-12 from the page's JSON; last changed 2026-10-13):

| Screen (pt) | Small | Medium | Large | Status |
|---|---|---|---|---|
| 393 x 852 | 158 x 158 | 338 x 158 | 338 x 354 | documented |
| 390 x 844 | 158 x 158 | 338 x 158 | 338 x 354 | documented |
| 430 x 932 | 170 x 170 | 364 x 170 | 364 x 382 | documented |
| 428 x 926 | 170 x 170 | 364 x 170 | 364 x 382 | documented |
| 414 x 896 | 169 x 169 | 360 x 169 | 360 x 379 | documented |
| 375 x 812 | 155 x 155 | 329 x 155 | 329 x 345 | documented |
| 402 x 874 | 164 x 164 | 349 x 164 | 349 x 364 | **measured** `[R9]` (163–164 square, pair spans 348.8, large derived as small.h + 2·rowPitch); not in Apple's table |
| 440 x 956 | 170 x 170 | 364 x 170 | 364 x 382 | estimated (reuse the 430 row; Apple's table has no 440 row); expect up to ~174 / 372 |
| 420 x 912 | 169 x 169 | 360 x 169 | 360 x 379 | estimated (reuse the 414 row) |

Placement rules (derived, checked against `[R9]`):

* medium/large left edge = `(screenW − medium.w)/2` (27.5 on 393, 26.5 on 402, 33 on 430).
* a small widget in columns 0–1 starts at that same left edge; one in columns 2–3 ends at the mirrored right edge. Gap between two smalls = `medium.w − 2·small.w` (22 / 21 / 24).
* widget top = icon-row top (measured: widget top 91.2 vs row top 91.9 on 402); height = `rowPitch + icon` for 2 rows, `3·rowPitch + icon` for 4 rows. Horizontally the widget overhangs the icon columns by ≈ 4 pt per side.
* Corner radius: iOS 18 ≈ **22 pt** continuous (estimated, commonly reported `ContainerRelativeShape` value on 158–170 pt widgets). iOS 26 ≈ **0.17 x small width ≈ 27–28 pt** (measured 32 on a 185 pt large-mode widget `[R1]`; ~26 by eye on 164 `[R9]`).
* Shadow: very soft, almost invisible (0 4 pt offset, ~12 pt blur, ≤ 12 % black); estimated.

## 4. Dock

| | iOS 26, class B 402x874 — measured `[R9]` | iOS 18, class C 430x932 — measured `[R3]` |
|---|---|---|
| Platter rect x, y, w, h | 17.6, 758.2, 367.3, 98.2 | 14.4, 813.0, 401.0, 105.5 |
| Side inset / bottom margin | 17.5 / 17.6 | 14.5 / 13.5 |
| Corner radius | ≈ 44 (by eye 42–46; = display radius 62 − inset 17.5, concentric) | ≈ 38 (by eye); use 0.36 x height |
| Padding around icons | 17.5 all round | 20.5 all round |
| Icon top | platter top + 17.6 (≈ 776) | platter top + 20.8 (833.8) |
| Icon x positions | 34.8 + i·89.7 (measured 34.7, 124.1, 213.5, 302.9) — tighter than the grid | 34.75 + i·98.9 — same as grid columns |

General rule (derived): `platter.h = icon + 2·pad`, `platter.w = screenW − 2·inset`,
dock icons spaced evenly inside `pad`. iOS 18: inset ≈ 14.5, pad ≈ 20.5 (which
makes `inset + pad = grid margin`). iOS 26: inset = pad = 17.5.
Other classes (estimated from the rule, not measured): 393 iOS 26 → rect
17.5, 739, 358, 95.5 (icon 60 + 2·17.5, bottom margin 17.5); 393 iOS 18 →
rect 14.5, 737.5, 364, 101 (bottom margin 13.5); 440 iOS 26 → rect 17.5,
839.5, 405, 99.

No labels in the dock. No home-indicator bar on the Home Screen.

## 5. Search pill / page dots

* iOS 26 Search pill, class B, measured `[R9]`: capsule **77.4 x 28.7**, centred
  horizontally (x 161.6..239.0), y 707.3..736.0 → centre = **dock top − 36.6**.
  Content: magnifier glyph + "Search", SF Pro ~13 pt Semibold, white.
  Liquid Glass capsule (clear, bright rim).
* iOS 16–18 Search pill: same place, ~76 x 30, frosted dark/light material
  (estimated).
* Page dots (shown instead of the pill while paging, or always when Search is
  turned off in Settings): diameter ≈ 7.5–8, centre-to-centre ≈ 17, centre y
  = **dock top − 46**; current page white 100 %, others white ~35 %. Measured
  `[R3]` (iOS 18, 430: y 767.4, pitch 16.5, dia ~7) and `[R1]` (iOS 26, 440:
  dia 7.4–8.1, pitch 17.4, dock top − 46.4).

## 6. Status bar

Content is vertically centred on the island centre (29.33 on A/C, 32.33 on B/D).

| | Class B 402, iOS 26 — measured `[R9]` | Class C 430, iOS 18 — measured `[R3]` | Class A 393 — estimated by analogy |
|---|---|---|---|
| Time: font | SF Pro Semibold 17 (cap height 12.5) | same (cap 12–12.8) | same |
| Time: x extent of "9:41"-length text / centre x | 55.6..89.4 / **72.5** | 60.8..100.5 / **80.7** | centre ≈ 70 |
| Time: baseline y | 38.0 | 36.3 | ≈ 35.5 |
| Cellular bars x, w x h | 287.2..307.1, 20 x 12.5 | 305..327 (blur-inflated; ~20 wide) | 281..300 |
| Wi-Fi x, w x h | 314.5..331.2, 16.7 x 12.5 | 335.2..353.1 | 307.5..324.5 |
| Battery x (incl. nub), body | 338.6..366.4; body ~25 x 12.5, nub ~2.5 | 361.5..392.8; body ~27.5 x 13.5 | 331.5..359 |
| Gaps between glyphs | ≈ 7.4 | ≈ 8 | 7.5 |
| Right margin (screen edge to nub) | 35.6 | 37.2 | ≈ 34 |

Rules of thumb (derived): time centre x ≈ 0.525 × island.x; the right cluster's
centre mirrors it (screenW − that, ±3). Battery: rounded rect body radius ~4,
1 pt outline at 35–40 % opacity, inner fill inset 2 pt with radius 2.5, nub
1.5 x 4.5 at +1 pt. Glyph colour is white on dark/medium wallpapers and black
on light ones (the system picks per wallpaper luminance).

## 7. iOS 26 "Liquid Glass" vs iOS 18 — what visibly changed

Look at `refs/09` (Apple press: default and Clear), `refs/01` and `refs/02`
(side by side with iOS 18), `refs/05–07`, `refs/12` (Clear icons close-up).

* **Dock** — iOS 18: frosted material, heavily blurred, slightly lightened or
  darkened wallpaper, no visible edge. iOS 26: nearly clear glass; wallpaper
  shows through with light blur and a faint brightening; a thin bright
  specular rim (strongest top-left and bottom-right), soft inner glow/shadow
  just inside the edge, larger radius (concentric with the display corner),
  inset further from the screen edges, icons packed tighter.
* **Icons** — layered glass. Thin light specular edge all round (brighter at
  top-left, dimmer counter-light bottom-right), a subtle inner gradient/bevel,
  foreground glyph layer with a small soft shadow and translucency. Rounder
  corners (0.26 vs 0.2237). Apple's own icons were redrawn simpler with
  brighter gradients and frosted white elements. Icon drop shadow on the
  wallpaper is slightly more visible than iOS 18 (soft, ~2 pt y, ~6 pt blur,
  ≤ 20 %).
* **Icon modes** — iOS 18: Light, Dark, Automatic, Tinted (dark glyph tiles
  with a colour wash). iOS 26: Default, Dark, **Clear** (new: icon tile
  becomes frosted clear glass tinted by the wallpaper, glyph white/light
  monochrome; light and dark variants) and **Tinted** (glass with a chosen
  colour; light and dark variants). Widgets follow the mode (in Clear they
  become glass panels with monochrome content, see `refs/09` left phone).
* **Search pill** — Liquid Glass capsule with a bright rim instead of a
  frosted pill; same position and size.
* **Labels** — same size and position; white with shadow. Still hidden in
  Large icons mode.
* **Widgets** — rounder corners (~28 vs ~22), a thin glass specular rim, and
  the same soft shadow.
* **Status bar** — same layout and glyphs; unchanged.
* **Wallpaper** — the default iOS 26 wallpaper is the blue/teal layered glass
  "swoosh" (`refs/09`); iOS 18's is the multi-colour blob gradient.

## 8. Measurement log

* `[R9]` (1637 px wide JPEG, right phone, crop upscaled 2.3x): screen 868 px
  wide → 2.159 px/pt at the upscale (0.94 px/pt native). Device identified as
  402-class by island width (124.1 pt at this scale).
* `[R3]` (2048 x 1320 PNG, middle phone): screen 560.5 px wide; island 163.2
  px → 1.2986 px/pt → 431.6 pt wide → class C; scale used 1.3035 px/pt.
* `[R1]` (1886 x 2048 PNG, right phone, solid-colour wallpaper, measured by
  script `refs/measure.py` + `refs/corner.py`): screen 710 px wide; island
  202 px → class D (440); 1.6136 px/pt. This phone is in Large icons mode, so
  only shape ratios, dock, dots, badge overhang and status bar were taken.
* No untouched native-resolution Home Screen capture (1179x2556, 1206x2622,
  1290x2796, 1320x2868) was found online in the time available; class A, D, E
  grid tops and the class A status bar x positions therefore remain estimates.
