//! Wallpaper markup and the low-resolution "backdrop" copy used for glass
//! (there is no backdrop-filter: glass shapes draw a pre-blurred crop of the
//! wallpaper) and for deciding the foreground colour.

use base64::Engine as _;
use springshot_kit::shapes::{esc, num};
use springshot_kit::tiny_skia;

use crate::device::{Device, Rect};
use crate::embedded;
use crate::scene::{Gradient, GradientStop, Scene, Wallpaper};
use crate::{Appearance, Host};

/// Procedural wallpapers that exist even with an empty `assets/wallpapers`.
const BUILTIN: [&str; 2] = ["glass-blue", "midnight"];

/// Ids usable as `{"wallpaper": {"preset": id}}`: embedded files first, then
/// the built-in procedural ones.
pub fn wallpapers() -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = embedded::FILES
        .iter()
        .filter(|(g, n, _)| *g == "wallpapers" && is_image_name(n))
        .map(|(_, n, _)| n.rsplit_once('.').map(|(a, _)| a).unwrap_or(n))
        .collect();
    for b in BUILTIN {
        if !ids.contains(&b) {
            ids.push(b);
        }
    }
    ids
}

fn is_image_name(n: &str) -> bool {
    [".svg", ".png", ".jpg", ".jpeg", ".webp"].iter().any(|e| n.ends_with(e))
}

fn embedded_wallpaper(id: &str) -> Option<&'static [u8]> {
    let key = embedded::normalize(id);
    embedded::FILES
        .iter()
        .find(|(g, n, _)| *g == "wallpapers" && is_image_name(n) && n.rsplit_once('.').map(|(a, _)| a) == Some(key.as_str()))
        .map(|(_, _, b)| *b)
}

pub fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// MIME type from magic bytes; `None` when it is not an image we can embed.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        Some("image/jpeg")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.starts_with(b"GIF8") {
        Some("image/gif")
    } else {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
        if head.contains("<svg") {
            Some("image/svg+xml")
        } else {
            None
        }
    }
}

pub fn data_uri(bytes: &[u8]) -> Option<String> {
    sniff(bytes).map(|mime| format!("data:{mime};base64,{}", b64(bytes)))
}

/// Parses `#rgb`, `#rrggbb`, `#rrggbbaa` into a normalised `#rrggbb`.
pub fn hex(s: &str) -> Option<String> {
    let h = s.trim().strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        3 => Some(format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>().to_lowercase())),
        6 => Some(format!("#{}", h.to_lowercase())),
        8 => Some(format!("#{}", h[..6].to_lowercase())),
        _ => None,
    }
}

/// Wallpaper as SVG: `defs` content and a `body` painting `0,0 .. w,h`.
pub struct Paint {
    pub defs: String,
    pub body: String,
    /// True for photos/presets (labels get a shadow, dark mode dims them).
    pub photo: bool,
}

fn image_paint(bytes: &[u8], w: f32, h: f32) -> Option<Paint> {
    let uri = data_uri(bytes)?;
    Some(Paint {
        defs: String::new(),
        body: format!(
            r##"<rect width="{w}" height="{h}" fill="#000"/><image x="0" y="0" width="{w}" height="{h}" preserveAspectRatio="xMidYMid slice" xlink:href="{uri}"/>"##,
            w = num(w),
            h = num(h)
        ),
        photo: true,
    })
}

fn gradient_paint(g: &Gradient, w: f32, h: f32, warnings: &mut Vec<String>) -> Paint {
    let a = g.angle.to_radians();
    let (dx, dy) = (a.sin(), -a.cos());
    let len = (w * dx).abs() + (h * dy).abs();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let n = g.stops.len().max(1);
    let mut stops = String::new();
    for (i, s) in g.stops.iter().enumerate() {
        let (color, offset) = match s {
            GradientStop::Color(c) => (c, None),
            GradientStop::Stop { color, offset } => (color, *offset),
        };
        let off = offset.unwrap_or(if n > 1 { i as f32 / (n - 1) as f32 } else { 0.0 });
        let col = hex(color).unwrap_or_else(|| {
            warnings.push(format!("wallpaper gradient: \"{color}\" is not a #hex colour"));
            "#808080".into()
        });
        stops.push_str(&format!(r#"<stop offset="{}" stop-color="{col}"/>"#, num(off)));
    }
    if g.stops.is_empty() {
        warnings.push("wallpaper gradient has no stops".into());
        stops.push_str(r##"<stop offset="0" stop-color="#808080"/>"##);
    }
    Paint {
        defs: format!(
            r#"<linearGradient id="wp-grad" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">{stops}</linearGradient>"#,
            num(cx - dx * len / 2.0),
            num(cy - dy * len / 2.0),
            num(cx + dx * len / 2.0),
            num(cy + dy * len / 2.0)
        ),
        body: format!(r#"<rect width="{}" height="{}" fill="url(#wp-grad)"/>"#, num(w), num(h)),
        photo: false,
    }
}

fn builtin_paint(id: &str, w: f32, h: f32) -> Paint {
    let (wn, hn) = (num(w), num(h));
    if id == "midnight" {
        let defs = r##"<linearGradient id="wp-a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0b1026"/><stop offset="0.55" stop-color="#16123a"/><stop offset="1" stop-color="#2a0f3d"/></linearGradient><radialGradient id="wp-b" cx="0.2" cy="0.25" r="0.75"><stop offset="0" stop-color="#3556d8" stop-opacity="0.75"/><stop offset="1" stop-color="#3556d8" stop-opacity="0"/></radialGradient><radialGradient id="wp-c" cx="0.9" cy="0.62" r="0.7"><stop offset="0" stop-color="#b0389a" stop-opacity="0.6"/><stop offset="1" stop-color="#b0389a" stop-opacity="0"/></radialGradient><radialGradient id="wp-d" cx="0.35" cy="1.02" r="0.6"><stop offset="0" stop-color="#f0683c" stop-opacity="0.5"/><stop offset="1" stop-color="#f0683c" stop-opacity="0"/></radialGradient>"##;
        let body = format!(
            r#"<rect width="{wn}" height="{hn}" fill="url(#wp-a)"/><rect width="{wn}" height="{hn}" fill="url(#wp-b)"/><rect width="{wn}" height="{hn}" fill="url(#wp-c)"/><rect width="{wn}" height="{hn}" fill="url(#wp-d)"/>"#
        );
        return Paint { defs: defs.into(), body, photo: true };
    }
    // glass-blue: soft blue field with translucent ribbons.
    let defs = r##"<linearGradient id="wp-a" x1="0" y1="0" x2="0.35" y2="1"><stop offset="0" stop-color="#8fd0ff"/><stop offset="0.42" stop-color="#2f8cf2"/><stop offset="1" stop-color="#0b2fa0"/></linearGradient><radialGradient id="wp-b" cx="0.12" cy="0.1" r="0.7"><stop offset="0" stop-color="#e4f6ff" stop-opacity="0.85"/><stop offset="1" stop-color="#e4f6ff" stop-opacity="0"/></radialGradient><radialGradient id="wp-c" cx="0.95" cy="0.55" r="0.65"><stop offset="0" stop-color="#27d3f5" stop-opacity="0.7"/><stop offset="1" stop-color="#27d3f5" stop-opacity="0"/></radialGradient><radialGradient id="wp-d" cx="0.2" cy="0.98" r="0.6"><stop offset="0" stop-color="#3b1fd0" stop-opacity="0.65"/><stop offset="1" stop-color="#3b1fd0" stop-opacity="0"/></radialGradient><linearGradient id="wp-e" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity="0.42"/><stop offset="0.55" stop-color="#ffffff" stop-opacity="0.06"/><stop offset="1" stop-color="#ffffff" stop-opacity="0"/></linearGradient><linearGradient id="wp-f" x1="1" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#bfe9ff" stop-opacity="0.38"/><stop offset="0.6" stop-color="#bfe9ff" stop-opacity="0.04"/><stop offset="1" stop-color="#bfe9ff" stop-opacity="0"/></linearGradient>"##;
    let body = format!(
        r#"<rect width="{wn}" height="{hn}" fill="url(#wp-a)"/><rect width="{wn}" height="{hn}" fill="url(#wp-b)"/><rect width="{wn}" height="{hn}" fill="url(#wp-c)"/><rect width="{wn}" height="{hn}" fill="url(#wp-d)"/><g transform="scale({sx} {sy})"><path d="M-40 520C60 330 250 250 460 300L460 470C290 420 130 480 -40 700Z" fill="url(#wp-e)"/><path d="M-40 760C120 560 300 520 460 590L460 720C320 660 160 720 -40 900Z" fill="url(#wp-f)"/><path d="M-40 250C90 120 280 90 460 150L460 215C300 170 120 210 -40 360Z" fill="url(#wp-f)" opacity="0.6"/></g>"#,
        sx = num(w / 402.0),
        sy = num(h / 874.0)
    );
    Paint { defs: defs.into(), body, photo: true }
}

/// Resolves the scene wallpaper into SVG paint.
pub fn paint(scene: &Scene, host: &Host, dev: &Device, warnings: &mut Vec<String>) -> Paint {
    let (w, h) = (dev.width, dev.height);
    let default_id = if scene.appearance == Appearance::Dark { "midnight" } else { "glass-blue" };
    let fallback = |warnings: &mut Vec<String>, msg: String| {
        warnings.push(msg);
        builtin_paint(default_id, w, h)
    };
    let Some(wp) = &scene.wallpaper else {
        return builtin_paint(default_id, w, h);
    };
    let Wallpaper { preset, image, color, gradient, .. } = wp;
    if let Some(src) = image {
        return match host.assets.load(src) {
            Some(bytes) => match image_paint(&bytes, w, h) {
                Some(p) => p,
                None => fallback(warnings, format!("wallpaper image \"{src}\" is not a PNG/JPEG/WebP/SVG; used the default")),
            },
            None => fallback(warnings, format!("wallpaper image \"{src}\" not found; used the default")),
        };
    }
    if let Some(id) = preset {
        if let Some(bytes) = embedded_wallpaper(id) {
            if let Some(p) = image_paint(bytes, w, h) {
                return p;
            }
            warnings.push(format!("wallpaper preset \"{id}\" is not a valid image"));
        }
        let key = embedded::normalize(id);
        if BUILTIN.contains(&key.as_str()) {
            return builtin_paint(&key, w, h);
        }
        return fallback(
            warnings,
            format!("unknown wallpaper preset \"{id}\" (known: {}); used the default", wallpapers().join(", ")),
        );
    }
    if let Some(c) = color {
        return match hex(c) {
            Some(col) => Paint {
                defs: String::new(),
                body: format!(r#"<rect width="{}" height="{}" fill="{col}"/>"#, num(w), num(h)),
                photo: false,
            },
            None => fallback(warnings, format!("wallpaper colour \"{}\" is not a #hex colour; used the default", esc(c))),
        };
    }
    if let Some(g) = gradient {
        return gradient_paint(g, w, h, warnings);
    }
    builtin_paint(default_id, w, h)
}

/// A low-resolution raster of the wallpaper: sharp (for luminance) and
/// blurred + saturated (for glass).
pub struct Backdrop {
    w: usize,
    h: usize,
    /// Pixels per point.
    scale: f32,
    sharp: Vec<[f32; 3]>,
    blurred: Vec<[f32; 3]>,
}

impl Backdrop {
    /// Rasterizes `svg` (a document of `dev` size in points) at `scale` px/pt.
    pub fn new(svg: &str, scale: f32, host: &Host) -> Option<Backdrop> {
        let pm = springshot_kit::render_pixmap(svg, scale, &host.fonts).ok()?;
        let (w, h) = (pm.width() as usize, pm.height() as usize);
        let sharp: Vec<[f32; 3]> = pm
            .pixels()
            .iter()
            .map(|p| {
                let c = p.demultiply();
                let a = c.alpha() as f32 / 255.0;
                [c.red() as f32 * a, c.green() as f32 * a, c.blue() as f32 * a]
            })
            .collect();
        Some(Backdrop { w, h, scale, blurred: sharp.clone(), sharp })
    }

    /// A flat backdrop, used when rasterizing fails.
    pub fn flat(dev: &Device) -> Backdrop {
        let (w, h) = ((dev.width / 4.0) as usize, (dev.height / 4.0) as usize);
        let px = vec![[110.0, 120.0, 140.0]; w * h];
        Backdrop { w, h, scale: 0.25, sharp: px.clone(), blurred: px }
    }

    /// Recomputes the glass copy: gaussian blur of `sigma` points, then saturation.
    pub fn set_glass(&mut self, sigma: f32, saturation: f32) {
        let mut px = self.sharp.clone();
        blur(&mut px, self.w, self.h, sigma * self.scale);
        for p in px.iter_mut() {
            let l = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
            for c in p.iter_mut() {
                *c = (l + (*c - l) * saturation).clamp(0.0, 255.0);
            }
        }
        self.blurred = px;
    }

    /// Mean relative luminance (0-1) of the wallpaper under `r` (points).
    pub fn luminance(&self, r: Rect) -> f32 {
        let (x0, y0, x1, y1) = self.px_rect(r, 0);
        let mut sum = 0.0;
        let mut n = 0.0;
        for y in y0..y1 {
            for x in x0..x1 {
                let p = self.sharp[y * self.w + x];
                sum += 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
                n += 1.0;
            }
        }
        if n == 0.0 {
            0.3
        } else {
            sum / n / 255.0
        }
    }

    fn px_rect(&self, r: Rect, pad: i32) -> (usize, usize, usize, usize) {
        let x0 = ((r.x * self.scale).floor() as i32 - pad).clamp(0, self.w as i32 - 1);
        let y0 = ((r.y * self.scale).floor() as i32 - pad).clamp(0, self.h as i32 - 1);
        let x1 = (((r.x + r.w) * self.scale).ceil() as i32 + pad).clamp(x0 + 1, self.w as i32);
        let y1 = (((r.y + r.h) * self.scale).ceil() as i32 + pad).clamp(y0 + 1, self.h as i32);
        (x0 as usize, y0 as usize, x1 as usize, y1 as usize)
    }

    /// An `<image>` element drawing the blurred wallpaper under `r` (points).
    /// Slightly larger than `r`; clip it to the glass shape.
    pub fn crop_image(&self, r: Rect) -> String {
        self.image(r, &self.blurred)
    }

    /// The whole wallpaper, blurred (for the wallpaper "blur" option).
    pub fn full_image(&self, dev: &Device) -> String {
        self.image(Rect::new(0.0, 0.0, dev.width, dev.height), &self.blurred)
    }

    fn image(&self, r: Rect, src: &[[f32; 3]]) -> String {
        // Pad so bicubic upscaling has neighbours at the edges.
        let (x0, y0, x1, y1) = self.px_rect(r, 2);
        let (cw, ch) = (x1 - x0, y1 - y0);
        let Some(mut pm) = tiny_skia::Pixmap::new(cw as u32, ch as u32) else {
            return String::new();
        };
        let data = pm.data_mut();
        for y in 0..ch {
            for x in 0..cw {
                let p = src[(y0 + y) * self.w + x0 + x];
                let i = (y * cw + x) * 4;
                data[i] = p[0].round() as u8;
                data[i + 1] = p[1].round() as u8;
                data[i + 2] = p[2].round() as u8;
                data[i + 3] = 255;
            }
        }
        let Ok(png) = pm.encode_png() else {
            return String::new();
        };
        format!(
            r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" xlink:href="data:image/png;base64,{}"/>"#,
            num(x0 as f32 / self.scale),
            num(y0 as f32 / self.scale),
            num(cw as f32 / self.scale),
            num(ch as f32 / self.scale),
            b64(&png)
        )
    }
}

/// Three box blurs approximating a gaussian of `sigma` pixels, edges clamped.
fn blur(px: &mut [[f32; 3]], w: usize, h: usize, sigma: f32) {
    if sigma < 0.3 || w == 0 || h == 0 {
        return;
    }
    // Box radii per pass (Kovesi's "fast almost-gaussian").
    let n = 3.0;
    let wi = ((12.0 * sigma * sigma / n + 1.0).sqrt()).floor() as i32;
    let wl = if wi % 2 == 0 { wi - 1 } else { wi };
    let wu = wl + 2;
    let m = ((12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n) / (-4.0 * wl as f32 - 4.0)).round() as i32;
    let mut tmp = vec![[0.0f32; 3]; px.len()];
    for pass in 0..3 {
        let r = ((if pass < m { wl } else { wu } - 1) / 2).max(0) as usize;
        if r == 0 {
            continue;
        }
        box_pass(px, &mut tmp, w, h, r, true);
        box_pass(&tmp, px, w, h, r, false);
    }
}

fn box_pass(src: &[[f32; 3]], dst: &mut [[f32; 3]], w: usize, h: usize, r: usize, horizontal: bool) {
    let (outer, inner) = if horizontal { (h, w) } else { (w, h) };
    let at = |o: usize, i: usize| if horizontal { o * w + i } else { i * w + o };
    let norm = 1.0 / (2 * r + 1) as f32;
    for o in 0..outer {
        let mut acc = [0.0f32; 3];
        for k in -(r as i32)..=(r as i32) {
            let i = k.clamp(0, inner as i32 - 1) as usize;
            let p = src[at(o, i)];
            acc[0] += p[0];
            acc[1] += p[1];
            acc[2] += p[2];
        }
        for i in 0..inner {
            dst[at(o, i)] = [acc[0] * norm, acc[1] * norm, acc[2] * norm];
            let add = src[at(o, (i + r + 1).min(inner - 1))];
            let sub = src[at(o, (i as i32 - r as i32).max(0) as usize)];
            acc[0] += add[0] - sub[0];
            acc[1] += add[1] - sub[1];
            acc[2] += add[2] - sub[2];
        }
    }
}
