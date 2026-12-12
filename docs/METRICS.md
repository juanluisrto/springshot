# iOS Home Screen metrics (ground truth for the engine and reviewers)

All values are in **points** (multiply by 3 for pixels on every device listed).
Origin is the top-left of the screen. Status of each number:

* **documented** — published by Apple or a cited reference (URL given)
* **measured** — taken from a native-resolution screenshot in `refs/` (file named)
* **derived** — follows arithmetically from documented/measured numbers
* **estimated** — best knowledge, not yet verified against pixels

> v1 (first pass, mostly documented + derived + estimated). Measured values are
> being added from `refs/` screenshots; see the "Measured" section at the end,
> which wins over anything above it when the two disagree.

## 1. Device classes

| Class | Devices | Points | Pixels (@3x) | Display corner radius | Safe area top | Dynamic Island (x, y, w, h) |
|---|---|---|---|---|---|---|
| A | iPhone 15, 15 Pro, 16, 16e-like 6.1" | 393 x 852 | 1179 x 2556 | 55 (documented, private `_displayCornerRadius`, [ScreenCorners](https://github.com/kylebashour/ScreenCorners)) | 59 | 133.67, 11, 125.67, 36.67 |
| B | iPhone 16 Pro, 17, 17 Pro | 402 x 874 | 1206 x 2622 | 62 | 62 | 138.17, 14, 125.67, 36.67 |
| C | iPhone 15 Plus, 15 Pro Max, 16 Plus | 430 x 932 | 1290 x 2796 | 55 | 59 | 152.17, 11, 125.67, 36.67 |
| D | iPhone 16 Pro Max, 17 Pro Max | 440 x 956 | 1320 x 2868 | 62 | 62 | 157.17, 14, 125.67, 36.67 |
| E | iPhone Air | 420 x 912 | 1260 x 2736 | 62 | 68 (estimated) | 147.17, 20, 125.67, 36.67 (estimated) |

Dynamic Island: a 125.67 x 36.67 pt capsule (377 x 110 px), corner radius
18.33, horizontally centred, pure black. Top edge 11 pt on 55-radius devices,
14 pt on 62-radius devices (estimated from safe-area insets 59 / 62; the
island is centred in the status bar band). A screenshot taken on the device
does **not** show the island (it is a hardware cut-out): real screenshots show
wallpaper there. Draw it only when the scene asks for a device frame / "as
seen on device" look.

Display corner radius is likewise invisible in a real screenshot (the PNG is a
full rectangle). Use it only for the optional frame/mask.

## 2. Icon grid

Grid is 4 columns x 6 rows on every iPhone class (plus the dock row).

| Class | Icon size | Left margin (icon edge) | Column pitch | Gap between icons | First row icon top | Row pitch |
|---|---|---|---|---|---|---|
| A 393 | 60 (estimated; iOS 18+ may use 64) | 31.5 (derived) | 90 (derived) | 30 | ~78 (estimated) | 98 (derived) |
| B 402 | 60-62 (estimated) | ~31.5 (estimated) | ~92.5 (estimated) | ~31 | ~82 (estimated) | ~100 (estimated) |
| C 430 | 64 (estimated) | 32 (derived) | 100.67 (derived: (364+ gap)/... see below) | ~36 | ~80 (estimated) | 106 (derived) |
| D 440 | 64-66 (estimated) | ~35 | ~102 (estimated) | ~37 | ~84 (estimated) | ~108 (estimated) |
| E 420 | 62-64 (estimated) | ~33 | ~97 (estimated) | ~34 | ~88 (estimated) | ~104 (estimated) |

How the derived numbers come out of the documented widget sizes: a small
widget covers a 2x2 block of icon cells and overhangs the icons by the same
amount `o` on every side, so

* `2 * colPitch = small.w + (medium.w - 2*small.w)` -> on 393: `158 + 22 = 180`, colPitch = 90
* `2 * rowPitch = large.h - small.h` -> on 393: `354 - 158 = 196`, rowPitch = 98
* widget left edge = `(screenW - medium.w) / 2` -> 27.5 on 393
* icon left margin = `(screenW - icon - 3*colPitch) / 2` -> 31.5 on 393 with 60 pt icons
* overhang `o = iconLeft - widgetLeft` -> 4 pt

Icon shape: continuous-corner "squircle". Equivalent corner radius ratio
**0.2237 x icon size** through iOS 18 (13.4 pt on a 60 pt icon; estimated from
Apple's icon grid, 10/57 scaled and the long-standing 0.225 template value).
iOS 26 icons are visibly rounder: use **~0.26 x size** (estimated, to be
measured).

Label: SF Pro Text **Regular? Medium** 11-12 pt (iOS 18: 11 pt Regular... see
measured section), white with a soft dark shadow in light and dark mode,
centred under the icon, single line, truncated with an ellipsis at about
icon width + 14 pt. Gap from icon bottom to label cap top ~7 pt; label
baseline ~ icon bottom + 16.

Badge: red (#FF3B30) capsule, height 24-26 pt (single digit = circle),
centre at the icon's top-right corner offset about (-3, +3) inward, i.e. the
badge overhangs the icon by ~10 pt on the top and right. Text SF Pro Regular
~16 pt white. (estimated)

## 3. Widgets

Documented by Apple, HIG "Widgets" > Specifications > iOS dimensions
(https://developer.apple.com/design/human-interface-guidelines/widgets#iOS-dimensions):

| Screen (pt) | Small | Medium | Large | Status |
|---|---|---|---|---|
| 393 x 852 | 158 x 158 | 338 x 158 | 338 x 354 | documented |
| 390 x 844 | 158 x 158 | 338 x 158 | 338 x 354 | documented |
| 430 x 932 | 170 x 170 | 364 x 170 | 364 x 382 | documented |
| 428 x 926 | 170 x 170 | 364 x 170 | 364 x 382 | documented |
| 414 x 896 | 169 x 169 | 360 x 169 | 360 x 379 | documented |
| 375 x 812 | 155 x 155 | 329 x 155 | 329 x 345 | documented |
| 402 x 874 | ~162 x 162 | ~344 x 162 | ~344 x 366 | **not in Apple's table** (checked 2026-12); estimated |
| 440 x 956 | ~170 x 170 | ~364 x 170 | ~364 x 382 | not in Apple's table; estimated (same as 430) |
| 420 x 912 | ~166 x 166 | ~355 x 166 | ~355 x 374 | not in Apple's table; estimated |

Widget corner radius: ~22-24 pt continuous corners through iOS 18 (estimated;
`ContainerRelativeShape` on a 158 pt widget reports ~22); iOS 26 widgets are
rounder, ~28-30 pt (estimated, to be measured). Widget label under the widget
uses the same font as icon labels and sits at the same distance as an icon
label would in the bottom row of cells the widget covers.

Widget placement: left edge at `(screenW - medium.w)/2`; widget top = icon-row
top minus overhang `o` (~4 pt on 393); two small widgets side by side are
separated by `medium.w - 2*small.w` (22 pt on 393, 24 pt on 430).

## 4. Dock

| Class | Platter rect (x, y, w, h) | Corner radius | Icon top | Icon x positions |
|---|---|---|---|---|
| A 393 | ~12, ~744, ~369, ~96 (estimated) | ~37 (iOS 18), ~40+ (iOS 26) | platter top + 18 | same columns as the grid |
| others | same insets, scaled with the grid | | | |

Dock icons have no labels. The dock platter bottom sits ~12 pt above the
screen bottom, and there is no home-indicator bar on the Home Screen.

## 5. Search pill / page dots

Between the last grid row and the dock, horizontally centred. iOS 16-18:
a "Search" capsule ~ 76 x 30 pt (magnifier glyph + "Search", SF Pro 13-14 pt
Medium), centre ~ 22 pt above the dock top. While swiping it turns into page
dots (7 pt dots, 9 pt apart... estimated). iOS 26: same position, Liquid Glass
capsule, slightly larger (~84 x 32).

## 6. Status bar

Dynamic Island devices, class A (393): status bar band 0..54, content centred
vertically on the island centre (y = 29.33); class B/D: centre y ~ 32.3.

* Time: SF Pro **Semibold 17 pt** (16 pt in iOS 16 and earlier), centred in the left "ear",
  centre x ~ 0.5 * island.x ... about x = 52..93 on 393; baseline = centre y + 6.
* Right cluster, right to left: battery (~27 x 13, r 4), Wi-Fi (~17 x 12.3),
  cellular bars (~18 x 12); gaps ~ 6-7 pt; battery right edge ~ screenW - 32.
* Colour: white on dark wallpapers, black on light ones.

## 7. iOS 26 "Liquid Glass" vs iOS 18 (visual changes)

* **Dock**: iOS 18 = frosted, uniformly blurred light/dark material platter.
  iOS 26 = clear Liquid Glass: much less blur/tint (wallpaper shows through
  nearly unblurred), bright specular rim highlight along the top-left and
  bottom-right edges, a subtle inner shadow and lensing/refraction at the
  border, slightly larger corner radius.
* **Icons**: layered glass look. Each icon gets a thin bright specular edge
  (light from the top-left, dimmer counter-highlight bottom-right), a faint
  inner translucency, and the glyph layers float with a tiny shadow. Corners
  are rounder than iOS 18. Many Apple icons were redrawn simpler and flatter
  in colour with more gradient.
* **Icon modes**: Default (light), Dark, **Clear** (new: icon becomes mostly
  transparent frosted glass with a monochrome white glyph, light and dark
  variants) and **Tinted** (now glass-based with a colour wash; light and dark
  variants). iOS 18 had Light / Dark / Automatic / Tinted only.
* **Search pill**: becomes a Liquid Glass capsule (clear, refractive rim),
  text and glyph white; same position.
* **Labels**: unchanged typography; still can be hidden with the "Large" icon
  setting (icons grow ~ 1.2x, labels disappear).
* **Widgets**: edges gain a thin specular glass rim; in Clear/Tinted mode the
  widget background becomes glass and content turns monochrome. Rounder corners.
* **Status bar**: unchanged glyph set; time still Semibold.
* **Wallpaper**: default iOS 26 wallpaper is the blue glass "swoosh"; Home
  Screen may be dimmed/blurred behind icons as before.

## 8. Measured values

(pending: filled from `refs/` screenshots)
