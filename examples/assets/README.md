# Example assets

Files used by the `examples/home-*.json` scenes. Paths in a scene are resolved
relative to the scene file, so the scenes refer to them as `assets/<file>`.

| File | Used by | What it is | Source and licence |
|---|---|---|---|
| `oeschinen-lake.jpg` | `home-photo.json` (wallpaper `image`, with `blur` and `dim`), `home-custom.json` (small `image` widget) | Photograph of Oeschinen Lake, Kandersteg, Switzerland, by Kimon Maritz (2016). 807 x 1320 px JPEG, downscaled from the 2231 x 3648 px original. | Wikimedia Commons, <https://commons.wikimedia.org/wiki/File:Lake_Oeschinen_(Unsplash).jpg> (originally <https://unsplash.com/photos/PTkB0AvR4M0>). Creative Commons Zero (CC0 1.0), public domain dedication; no attribution required. |
| `fernway-icon.svg` | `home-custom.json` (app `icon`) | 1024 x 1024 full-bleed app icon of "Fernway", a made-up plant-care app. | Original artwork drawn for this repository. CC0 1.0. |
| `fernway-widget-medium.svg` | `home-custom.json` (`image` widget, medium) | A medium widget picture for the same made-up app, drawn at 344 x 162 pt (the default device's medium widget size). Its text uses the renderer's embedded Inter. | Original artwork drawn for this repository. CC0 1.0. |

To regenerate the photo:

    curl -o full.jpg "https://upload.wikimedia.org/wikipedia/commons/e/e3/Lake_Oeschinen_%28Unsplash%29.jpg"
    python3 -c "from PIL import Image; Image.open('full.jpg').convert('RGB').resize((807, 1320), Image.LANCZOS).save('oeschinen-lake.jpg', quality=86, optimize=True)"
