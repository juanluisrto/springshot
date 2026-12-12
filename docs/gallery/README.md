# Gallery

Every image here is rendered by `tools/gallery.sh` from a scene in
`examples/`: `<name>.png` is the full-resolution output, `<name>.webp` a
half-size preview. Do not edit them by hand; change the scene and run the
script again.

| Preview | Scene | Shows |
|---|---|---|
| ![](home-classic.webp) | [`home-classic.json`](../../examples/home-classic.json) | The stock first Home Screen: Apple apps in their default order, Search pill, light `glacier` wallpaper with dark labels. |
| ![](home-widgets.webp) | [`home-widgets.json`](../../examples/home-widgets.json) | System widgets with apps: Weather and Calendar (small), Reminders (medium), a badge. |
| ![](home-tracker.webp) | [`home-tracker.json`](../../examples/home-tracker.json) | A habit tracker's widgets built with the generic `stat` kind (medium, two small, medium), page dots. |
| ![](home-dark.webp) | [`home-dark.json`](../../examples/home-dark.json) | Dark appearance: `midnight` wallpaper, Music, Fitness and Stocks widgets, third-party apps, battery percentage. |
| ![](home-social.webp) | [`home-social.json`](../../examples/home-social.json) | A full 24-app page of third-party apps with numeric and text badges, a dock badge, 5G status bar, page dots. |
| ![](home-photo.webp) | [`home-photo.json`](../../examples/home-photo.json) | A photo wallpaper (`"wallpaper": {"image": ..., "blur": 8, "dim": 0.15}`) with icons pinned to the lower rows using `at`, dark status bar text forced with `statusBar.color` over the pale sky. |
| ![](home-promax-framed.webp) | [`home-promax-framed.json`](../../examples/home-promax-framed.json) | `iphone-17-pro-max` with `"frame": "orange"`, a large Calendar widget, charging battery. |
| ![](home-ios18.webp) | [`home-ios18.json`](../../examples/home-ios18.json) | `"style": "ios18"` on `iphone-16`: flat icons, frosted dock, Batteries and Clock widgets. |
| ![](home-custom.webp) | [`home-custom.json`](../../examples/home-custom.json) | Extension points: an app with its own `icon` file and `label`, `image` widgets from an SVG and a JPEG, a gradient wallpaper. |
| ![](home-planner.webp) | [`home-planner.json`](../../examples/home-planner.json) | The other generic widget kinds (`countdown`, `ring`, `list`, `text`) on `iphone-air`, dark, 24-hour clock, `roundedCorners`. |
| ![](home-large-icons.webp) | [`home-large-icons.json`](../../examples/home-large-icons.json) | Large icons (`"icons": {"size": "large"}`): bigger icons and no labels, a small Weather widget on the same grid, badges, page dots. |
| ![](home-dark-icons.webp) | [`home-dark-icons.json`](../../examples/home-dark-icons.json) | Dark icons (`"icons": {"appearance": "dark"}`) in dark appearance on the `graphite` wallpaper: the dark variant of every Apple app icon. |
| ![](home-tinted.webp) | [`home-tinted.json`](../../examples/home-tinted.json) | Tinted icons (`"icons": {"appearance": "tinted", "tint": "#4f8cff"}`): every icon redrawn in one colour on dark tiles, `midnight` wallpaper. |
| ![](home-iphone-18.webp) | [`home-iphone-18.json`](../../examples/home-iphone-18.json) | `iphone-18-pro` with `"frame": "silver"`: the narrower Dynamic Island (its width is an estimate), Weather and Fitness widgets (small), Calendar (medium), a badge, `lilac` wallpaper. |
