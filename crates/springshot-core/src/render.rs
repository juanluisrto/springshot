//! Composition: wallpaper, widgets, icons, page indicator, dock, status bar,
//! optional device frame -> one SVG document.

use springshot_kit::shapes::{continuous_rect, esc, icon_mask, num};
use springshot_kit::{Appearance, Moment, WidgetCtx, WidgetFamily, WidgetSvg, UI_TEXT};

use crate::device::{find_device_styled, Device, Rect};
use crate::layout::{self, Placement};
use crate::scene::{Foreground, Frame, IconAppearance, Item, PageIndicator, Scene, Style, DEFAULT_TINT};
use crate::wallpaper::{self, data_uri, Backdrop};
use crate::{embedded, icons, text, Error, Host, Rendered};

const WHITE: &str = "#ffffff";
const INK: &str = "#0b0b0c";
/// Pixels per point of the wallpaper copy used for glass crops and contrast.
const BACKDROP_SCALE: f32 = 2.0 / 3.0;
/// Distance between the two glyph rows of a side-column status bar.
const SIDE_STATUS_ROW: f32 = 20.0;

struct Cx<'a> {
    scene: &'a Scene,
    host: &'a Host<'a>,
    dev: &'static Device,
    now: Moment,
    dark: bool,
    ios26: bool,
    photo: bool,
    backdrop: Backdrop,
    defs: String,
    warnings: Vec<String>,
    uid: u32,
    label_fg: &'static str,
    /// `icons.tint`, normalised.
    tint: String,
    /// (tile brightness, dead zone) buckets, in 1/20 and 1/100, whose tint
    /// filter is already defined.
    tint_filters: Vec<(i32, i32)>,
    /// Icon size of the regular layout: badges do not grow in Large mode.
    badge_base: f32,
}

impl<'a> Cx<'a> {
    fn next_id(&mut self, prefix: &str) -> String {
        self.uid += 1;
        format!("{prefix}{}", self.uid)
    }

    fn auto_fg(&self, choice: Foreground, region: Rect, threshold: f32) -> &'static str {
        match choice {
            Foreground::Light => WHITE,
            Foreground::Dark => INK,
            Foreground::Auto => {
                if self.backdrop.luminance(region) > threshold {
                    INK
                } else {
                    WHITE
                }
            }
        }
    }

    /// A glass surface: blurred wallpaper + tint + specular rim. `pill` is the
    /// small Search capsule (lighter material, softer shadow).
    fn glass(&mut self, d: &str, bbox: Rect, pill: bool) -> String {
        let id = self.next_id("gl");
        let crop = self.backdrop.crop_image(bbox);
        // On a near-white backdrop a white tint and rim vanish: shade instead.
        let very_light = !self.dark && self.backdrop.luminance(bbox) > 0.85;
        let mut out = String::new();
        self.defs.push_str(&format!(r#"<clipPath id="{id}"><path d="{d}"/></clipPath>"#));
        if self.ios26 {
            let (shadow_op, dy) = if pill { (0.12, 3.0) } else { (0.18, 5.0) };
            // A side Dock is narrow and tall: the shared filter region
            // (20% of the width) would cut its shadow off beside it.
            let filter = if !pill && self.dev.side_column > 0.0 { "glass-shadow-side" } else { "glass-shadow" };
            out.push_str(&format!(
                r##"<path d="{d}" fill="#000" fill-opacity="{shadow_op}" transform="translate(0 {dy})" filter="url(#{filter})"/>"##
            ));
        }
        out.push_str(&format!(r#"<g clip-path="url(#{id})">{crop}"#));
        let (x, y, w, h) = (num(bbox.x), num(bbox.y), num(bbox.w), num(bbox.h));
        if self.ios26 {
            let (tint, op) = if self.dark {
                ("#000", 0.26)
            } else if very_light {
                ("#000", 0.05)
            } else {
                ("#fff", 0.10)
            };
            out.push_str(&format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{tint}" fill-opacity="{op}"/>"#));
            // Soft light pooling at the top, faint shade at the bottom.
            let sheen = format!("{id}s");
            self.defs.push_str(&format!(
                r##"<linearGradient id="{sheen}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="{a}"/><stop offset="0.5" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.05"/></linearGradient>"##,
                a = if self.dark { 0.06 } else { 0.08 }
            ));
            out.push_str(&format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="url(#{sheen})"/>"#));
            // Inner glow hugging the top-left edge, then the specular rim:
            // bright top-left, fading out, faint again at bottom-right.
            let (x1, y1, x2, y2) = (
                num(bbox.x + bbox.w * 0.2),
                num(bbox.y - bbox.h * 0.3),
                num(bbox.x + bbox.w * 0.8),
                num(bbox.y + bbox.h * 1.3),
            );
            let (glow, rim) = (format!("{id}g"), format!("{id}r"));
            let a = if self.dark { [0.5, 0.11, 0.03, 0.25] } else { [0.7, 0.15, 0.04, 0.35] };
            self.defs.push_str(&format!(
                r##"<linearGradient id="{glow}" gradientUnits="userSpaceOnUse" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"><stop offset="0" stop-color="#fff" stop-opacity="1"/><stop offset="0.5" stop-color="#fff" stop-opacity="0"/></linearGradient><linearGradient id="{rim}" gradientUnits="userSpaceOnUse" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"><stop offset="0" stop-color="#fff" stop-opacity="{}"/><stop offset="0.3" stop-color="#fff" stop-opacity="{}"/><stop offset="0.7" stop-color="#fff" stop-opacity="{}"/><stop offset="1" stop-color="#fff" stop-opacity="{}"/></linearGradient>"##,
                a[0], a[1], a[2], a[3]
            ));
            out.push_str(&format!(
                r#"<path d="{d}" fill="none" stroke="url(#{glow})" stroke-width="6" opacity="{}" filter="url(#glass-glow)"/>"#,
                if self.dark { 0.07 } else { 0.11 }
            ));
            if very_light {
                out.push_str(&format!(r##"<path d="{d}" fill="none" stroke="#000" stroke-opacity="0.08" stroke-width="1.5"/>"##));
            }
            out.push_str(&format!(r#"<path d="{d}" fill="none" stroke="url(#{rim})" stroke-width="1.5"/>"#));
        } else {
            // iOS 18: a neutral frost, only moderately lighter than the wallpaper.
            let (tint, op) = if self.dark {
                // A dark frost that still reads lighter than a dark wallpaper.
                ("#48484a", 0.40)
            } else if very_light {
                ("#000", 0.05)
            } else if pill {
                ("#fff", 0.16)
            } else {
                ("#fff", 0.20)
            };
            out.push_str(&format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{tint}" fill-opacity="{op}"/>"#));
            if very_light {
                out.push_str(&format!(r##"<path d="{d}" fill="none" stroke="#000" stroke-opacity="0.08" stroke-width="1.5"/>"##));
            }
        }
        out.push_str("</g>");
        out
    }

    /// The filter that turns an icon whose tile has brightness `tile` (in the
    /// weights of [`icons::TINT_WEIGHTS`]) into tint-coloured glyph coverage:
    /// alpha grows with the distance from the tile, so the tile itself becomes
    /// transparent and whatever stands out from it becomes shades of the tint.
    /// `spread` is how far the tile's own gradient strays from `tile`.
    fn tint_filter(&mut self, tile: f32, spread: f32) -> String {
        let q = (tile.clamp(0.0, 1.0) * 20.0).round() as i32;
        // Nothing inside the tile's own range may show: dead zone.
        let dz = ((spread + 0.03).clamp(0.09, 0.3) * 100.0).round() as i32;
        let id = format!("icon-tint-{q}-{dz}");
        if !self.tint_filters.contains(&(q, dz)) {
            self.tint_filters.push((q, dz));
            let b = q as f32 / 20.0;
            let dead = dz as f32 / 100.0;
            let table: Vec<String> = (0..=40)
                .map(|i| {
                    // Coverage: none near the tile, full once clearly apart from
                    // it; then shaded so that what differs most from the tile
                    // is the strongest tint (keeps detail inside the glyph).
                    let d = (i as f32 / 40.0 - b).abs();
                    let t = ((d - dead) / 0.14).clamp(0.0, 1.0);
                    let shade = 0.6 + 0.4 * (d / b.max(1.0 - b)).min(1.0);
                    num(t * t * (3.0 - 2.0 * t) * shade)
                })
                .collect();
            let ch = |i: usize| num(u8::from_str_radix(&self.tint[i..i + 2], 16).unwrap_or(128) as f32 / 255.0);
            let [wr, wg, wb] = icons::TINT_WEIGHTS;
            self.defs.push_str(&format!(
                r#"<filter id="{id}" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB"><feColorMatrix type="matrix" values="0 0 0 0 {} 0 0 0 0 {} 0 0 0 0 {} {wr} {wg} {wb} 0 0"/><feComponentTransfer><feFuncA type="table" tableValues="{}"/></feComponentTransfer></filter>"#,
                ch(1),
                ch(3),
                ch(5),
                table.join(" ")
            ));
        }
        id
    }

    /// A single-line label centred on `cx` with its baseline at `y`.
    fn label(&mut self, label: &str, cx: f32, y: f32, max: f32) -> String {
        // Large icons mode has no labels at all.
        if label.trim().is_empty() || !self.scene.labels || self.dev.large_icons {
            return String::new();
        }
        let (shown, size, spacing) = text::fit_label(label.trim(), self.dev.label_size, 500, max);
        let filter = if self.label_fg == WHITE && self.photo { r#" filter="url(#label-shadow)""# } else { "" };
        format!(
            r#"<text x="{}" y="{}" text-anchor="middle" font-family="{UI_TEXT}" font-size="{}" font-weight="500" letter-spacing="{}" fill="{}"{filter}>{}</text>"#,
            num(cx),
            num(y),
            num(size),
            num(spacing),
            self.label_fg,
            esc(&shown)
        )
    }

    /// One app icon at (`x`, `y`): shadow, clipped art, glass edge, badge.
    /// It is drawn at the grid icon size and scaled to `size` (a side Dock
    /// holds smaller icons than the grid).
    fn icon(&mut self, item: &Item, x: f32, y: f32, with_label: bool, size: f32) -> String {
        let s = self.dev.icon_size;
        let mode = item.icon_appearance.unwrap_or(self.scene.icons.appearance).resolved(self.scene.appearance);
        let uid = self.next_id("i");
        let mut res = icons::resolve(item, s, &self.now, mode, self.ios26, &uid, self.host, &mut self.warnings);
        if mode == IconAppearance::Tinted {
            let (tile, spread) = if res.dark_tile {
                (icons::DARK_TILE_LUMA, icons::DARK_TILE_SPREAD)
            } else {
                icons::edge_luma(&res.art, s, self.host).unwrap_or((0.5, 0.0))
            };
            let filter = self.tint_filter(tile, spread);
            res.art = format!(
                r##"<rect width="{s}" height="{s}" fill="url(#icon-tint-tile)"/><g filter="url(#{filter})">{}</g>"##,
                res.art,
                s = num(s)
            );
        }
        let mut out = if size == s {
            format!(r#"<g transform="translate({} {})">"#, num(x), num(y))
        } else {
            format!(r#"<g transform="translate({} {}) scale({})">"#, num(x), num(y), num(size / s))
        };
        if self.ios26 {
            out.push_str(r##"<use xlink:href="#icon-shape" fill="#000" fill-opacity="0.2" transform="translate(0 2.5)" filter="url(#icon-shadow)"/>"##);
        }
        out.push_str(&format!(r##"<g clip-path="url(#icon-clip)">{}"##, res.art));
        if self.ios26 {
            out.push_str(r##"<use xlink:href="#icon-shape" fill="none" stroke="url(#icon-rim)" stroke-width="1.3"/>"##);
        } else {
            out.push_str(r##"<use xlink:href="#icon-shape" fill="none" stroke="#000" stroke-opacity="0.06" stroke-width="1"/>"##);
        }
        out.push_str("</g>");
        if let Some(b) = &item.badge {
            let t = b.text();
            if !t.is_empty() && t != "0" {
                // Sized from the regular icon: badges stay ~25 pt in Large mode
                // (measured 25.4 pt, overhang ~10.5 pt above and to the right).
                let base = self.badge_base;
                let fs = base * 0.262;
                let h = (base * 0.4).round();
                let w = (text::width(&t, fs, 400, 0.0) + h * 0.40).max(h);
                let over = if self.dev.large_icons { 10.5 } else { h * 0.36 };
                let right = s + over;
                let top = -over;
                out.push_str(&format!(
                    r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="#ff3b30"/><text x="{}" y="{}" text-anchor="middle" font-family="{UI_TEXT}" font-size="{}" font-weight="400" fill="#fff">{}</text>"##,
                    num(right - w),
                    num(top),
                    num(w),
                    num(h),
                    num(h / 2.0),
                    num(right - w / 2.0),
                    num(top + h / 2.0 + fs * 0.36),
                    num(fs),
                    esc(&t)
                ));
            }
        }
        out.push_str("</g>");
        if with_label {
            let max = self.dev.col_pitch - 4.0;
            out.push_str(&self.label(&res.label, x + s / 2.0, y + s + 17.0, max));
        }
        out
    }

    fn widget_size(&self, family: WidgetFamily) -> (f32, f32) {
        let s = match family {
            WidgetFamily::Small => self.dev.widget_small,
            WidgetFamily::Medium => self.dev.widget_medium,
            WidgetFamily::Large => self.dev.widget_large,
        };
        (s.w, s.h)
    }

    fn widget(&mut self, item: &Item, index: usize, p: &Placement) -> String {
        let dev = self.dev;
        let spec = item.widget.as_ref().expect("widget item");
        let family = item.size.unwrap_or(WidgetFamily::Small);
        let (w, h) = self.widget_size(family);
        // Centre on the block of cells the widget covers.
        let bx0 = dev.grid_x + p.col as f32 * dev.col_pitch;
        let bx1 = dev.grid_x + (p.col + p.cols - 1) as f32 * dev.col_pitch + dev.icon_size;
        let by0 = dev.grid_y + p.row as f32 * dev.row_pitch;
        let by1 = dev.grid_y + (p.row + p.rows - 1) as f32 * dev.row_pitch + dev.icon_size;
        // Small widgets hug the medium widget's left/right edge; everything
        // else is centred on its block. The top sits on the icon-row top.
        let edge = dev.grid_center_x() - dev.widget_medium.w / 2.0;
        let x = match (family, p.col) {
            (WidgetFamily::Small, 0) => edge,
            (WidgetFamily::Small, 2) => 2.0 * dev.grid_center_x() - edge - w,
            _ => (bx0 + bx1 - w) / 2.0,
        };
        let y = by0 + ((by1 - by0 - h) / 2.0).min(0.0);
        let r = if self.ios26 {
            dev.widget_radius
        } else if dev.large_icons {
            24.0
        } else {
            22.0
        };
        let ctx = WidgetCtx {
            width: w,
            height: h,
            family,
            appearance: self.scene.appearance,
            now: self.now,
            id_prefix: format!("w{index}-"),
            corner_radius: r,
        };
        let params = serde_json::Value::Object(spec.params.clone());
        let kind = spec.kind.trim().to_ascii_lowercase();
        let svg = match kind.as_str() {
            "image" | "svg" => self.image_widget(&kind, &params, &ctx),
            "color" => {
                let c = params.get("color").and_then(|v| v.as_str()).and_then(wallpaper::hex).unwrap_or_else(|| {
                    if self.dark { "#1c1c1e".into() } else { "#ffffff".into() }
                });
                WidgetSvg { defs: String::new(), body: format!(r#"<rect width="{}" height="{}" fill="{c}"/>"#, num(w), num(h)) }
            }
            _ => {
                let mut found = None;
                for provider in self.host.widgets {
                    if let Some(res) = provider.render(&spec.kind, &params, &ctx) {
                        found = Some(res);
                        break;
                    }
                }
                match found {
                    Some(Ok(svg)) => svg,
                    Some(Err(msg)) => {
                        self.warnings.push(format!("widget \"{}\": {msg}", spec.kind));
                        self.placeholder_widget(&spec.kind, &ctx)
                    }
                    None => {
                        self.warnings.push(format!("unknown widget kind \"{}\": drew a placeholder", spec.kind));
                        self.placeholder_widget(&spec.kind, &ctx)
                    }
                }
            }
        };
        let shape = continuous_rect(x, y, w, h, r);
        let local = continuous_rect(0.0, 0.0, w, h, r);
        let p = &ctx.id_prefix;
        let mut out = format!(
            r##"<path d="{shape}" fill="#000" fill-opacity="{op}" transform="translate(0 4)" filter="url(#widget-shadow)"/>"##,
            op = if self.ios26 { 0.16 } else { 0.12 }
        );
        out.push_str(&format!(
            r#"<svg x="{}" y="{}" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs><clipPath id="{p}shape"><path d="{local}"/></clipPath>{}</defs><g clip-path="url(#{p}shape)">{}</g></svg>"#,
            num(x),
            num(y),
            svg.defs,
            svg.body,
            w = num(w),
            h = num(h),
        ));
        if self.ios26 {
            let clip = self.next_id("wc");
            self.defs.push_str(&format!(r#"<clipPath id="{clip}"><path d="{shape}"/></clipPath>"#));
            out.push_str(&format!(
                r##"<path d="{shape}" fill="none" stroke="url(#widget-rim)" stroke-width="1.6" clip-path="url(#{clip})"/>"##
            ));
        }
        if let Some(label) = &item.label {
            out.push_str(&self.label(label, x + w / 2.0, y + h + 17.0, w - 16.0));
        }
        out
    }

    fn image_widget(&mut self, kind: &str, params: &serde_json::Value, ctx: &WidgetCtx) -> WidgetSvg {
        let src = params.get("src").and_then(|v| v.as_str()).unwrap_or("");
        let uri = if src.is_empty() {
            self.warnings.push(format!("widget \"{kind}\" has no \"src\""));
            None
        } else {
            match self.host.assets.load(src) {
                Some(bytes) => {
                    let uri = data_uri(&bytes);
                    if uri.is_none() {
                        self.warnings.push(format!("widget source \"{src}\" is not a PNG/JPEG/WebP/SVG"));
                    }
                    uri
                }
                None => {
                    self.warnings.push(format!("widget source \"{src}\" not found"));
                    None
                }
            }
        };
        match uri {
            Some(uri) => {
                let bg = params.get("background").and_then(|v| v.as_str()).and_then(wallpaper::hex);
                let fit = match params.get("fit").and_then(|v| v.as_str()) {
                    Some("contain") | Some("fit") => "xMidYMid meet",
                    Some("stretch") => "none",
                    _ => "xMidYMid slice",
                };
                let (w, h) = (num(ctx.width), num(ctx.height));
                let mut body = String::new();
                if let Some(bg) = bg {
                    body.push_str(&format!(r#"<rect width="{w}" height="{h}" fill="{bg}"/>"#));
                }
                body.push_str(&format!(
                    r#"<image x="0" y="0" width="{w}" height="{h}" preserveAspectRatio="{fit}" xlink:href="{uri}"/>"#
                ));
                WidgetSvg { defs: String::new(), body }
            }
            None => self.placeholder_widget(kind, ctx),
        }
    }

    /// A neutral card naming the kind, for unknown or failed widgets.
    fn placeholder_widget(&self, kind: &str, ctx: &WidgetCtx) -> WidgetSvg {
        let (bg, fg, sub) = if self.dark { ("#1c1c1e", "#ffffff", "#8e8e93") } else { ("#ffffff", "#1c1c1e", "#8e8e93") };
        let (w, h) = (ctx.width, ctx.height);
        let title = text::truncate(&embedded::title_case(kind), 15.0, 600, 0.0, w - 32.0);
        let body = format!(
            r#"<rect width="{}" height="{}" fill="{bg}"/><rect x="16" y="16" width="30" height="30" rx="8" fill="{sub}" fill-opacity="0.25"/><text x="16" y="{}" font-family="{UI_TEXT}" font-size="15" font-weight="600" fill="{fg}">{}</text><text x="16" y="{}" font-family="{UI_TEXT}" font-size="12" font-weight="400" fill="{sub}">Widget</text>"#,
            num(w),
            num(h),
            num(h - 34.0),
            esc(&title),
            num(h - 17.0),
        );
        WidgetSvg { defs: String::new(), body }
    }

    fn dock(&mut self) -> String {
        let dev = self.dev;
        let apps: Vec<&Item> = self.scene.dock.iter().filter(|i| i.app.is_some()).collect();
        if apps.len() != self.scene.dock.len() {
            self.warnings.push("dock: only apps are allowed; other entries were skipped".into());
        }
        if apps.is_empty() {
            return String::new();
        }
        if apps.len() > 4 {
            self.warnings.push(format!("dock holds 4 apps; {} extra ignored", apps.len() - 4));
        }
        let apps = &apps[..apps.len().min(4)];
        let (rect, radius, at) = dev.dock_layout(self.ios26, apps.len());
        let d = continuous_rect(rect.x, rect.y, rect.w, rect.h, radius);
        let mut out = self.glass(&d, rect, false);
        for (item, (x, y)) in apps.iter().zip(at) {
            out.push_str(&self.icon(item, x, y, false, dev.dock_icon_size));
        }
        out
    }

    fn page_indicator(&mut self) -> String {
        let dev = self.dev;
        let cy = dev.page_indicator_y;
        match self.scene.page_indicator {
            PageIndicator::None => String::new(),
            PageIndicator::Dots => {
                let n = self.scene.pages.clamp(1, 15);
                let fg = self.label_fg;
                let pitch = 17.0;
                let cy = dev.page_dots_y;
                let x0 = dev.grid_center_x() - (n - 1) as f32 * pitch / 2.0;
                let mut out = String::new();
                for i in 0..n {
                    let active = i == self.scene.current_page.min(n - 1);
                    out.push_str(&format!(
                        r#"<circle cx="{}" cy="{}" r="3.8" fill="{fg}" fill-opacity="{}"/>"#,
                        num(x0 + i as f32 * pitch),
                        num(cy),
                        if active { 1.0 } else { 0.35 }
                    ));
                }
                out
            }
            PageIndicator::Search => {
                let fs = 13.0;
                let tw = text::width("Search", fs, 600, 0.0);
                let glyph = 10.5;
                let gap = 4.5;
                let (w, h) = if self.ios26 { ((tw + glyph + gap + 21.0).round(), 28.7) } else { ((tw + glyph + gap + 20.0).round(), 30.0) };
                let bbox = Rect::new(dev.grid_center_x() - w / 2.0, cy - h / 2.0, w, h);
                let d = continuous_rect(bbox.x, bbox.y, bbox.w, bbox.h, h / 2.0);
                let mut out = self.glass(&d, bbox, true);
                // Same rule as the labels: white, or near-black on light glass.
                let fg = match self.scene.label_color {
                    Foreground::Auto if self.dark => self.auto_fg(Foreground::Auto, bbox, 0.92),
                    Foreground::Auto if self.label_fg == INK => INK,
                    choice => self.auto_fg(choice, bbox, 0.80),
                };
                let (fg, fg_op) = if fg == WHITE { (WHITE, if self.ios26 { 0.95 } else { 0.9 }) } else { ("#1c1c1e", 0.85) };
                let gx = bbox.x + (w - (tw + glyph + gap)) / 2.0;
                // Magnifier: circle + handle.
                let r = glyph * 0.36;
                let (mcx, mcy) = (gx + r + 0.8, cy - 0.6);
                out.push_str(&format!(
                    r#"<g fill="none" stroke="{fg}" stroke-width="1.5" stroke-linecap="round" stroke-opacity="{fg_op}"><circle cx="{}" cy="{}" r="{}"/><path d="M{} {}L{} {}"/></g>"#,
                    num(mcx),
                    num(mcy),
                    num(r),
                    num(mcx + r * 0.72),
                    num(mcy + r * 0.72),
                    num(mcx + r * 0.72 + 2.6),
                    num(mcy + r * 0.72 + 2.6),
                ));
                out.push_str(&format!(
                    r#"<text x="{}" y="{}" font-family="{UI_TEXT}" font-size="{fs}" font-weight="600" fill="{fg}" fill-opacity="{fg_op}">Search</text>"#,
                    num(gx + glyph + gap),
                    num(cy + fs * 0.355),
                ));
                out
            }
        }
    }

    fn status_bar(&mut self) -> String {
        let dev = self.dev;
        let sb = &self.scene.status_bar;
        if sb.hidden {
            return String::new();
        }
        let cy = dev.status_center_y;
        let side = dev.side_column > 0.0;
        // Flip to black only on a near-white top band (or side column).
        let band = if side { Rect::new(dev.width - dev.side_column, 0.0, dev.side_column, cy + 40.0) } else { Rect::new(0.0, 0.0, dev.width, 60.0) };
        let fg = self.auto_fg(sb.color, band, 0.82);
        let time = sb.time.clone().unwrap_or_else(|| {
            if sb.hour24 {
                format!("{:02}:{:02}", self.now.hour, self.now.minute)
            } else {
                let h = match self.now.hour % 12 {
                    0 => 12,
                    h => h,
                };
                format!("{h}:{:02}", self.now.minute)
            }
        });
        let mut out = format!(
            r#"<text x="{}" y="{}" text-anchor="middle" font-family="{UI_TEXT}" font-size="17" font-weight="600" letter-spacing="-0.2" fill="{fg}">{}</text>"#,
            num(dev.status_time_x),
            num(dev.status_baseline),
            esc(&time)
        );
        let bw = 27.8;
        let bx = dev.status_right - bw;
        if side {
            // Side column, stacked under the time: the signal bars with Wi-Fi
            // (or the network name) centred on the column, the battery 20 pt
            // lower.
            let net = sb.network.as_deref().filter(|n| !n.is_empty());
            let extra = if sb.wifi > 0 {
                7.4 + 16.7
            } else {
                net.map_or(0.0, |n| 7.0 + text::width(n, 15.0, 600, 0.0))
            };
            let x = dev.status_time_x - (20.0 + extra) / 2.0;
            out.push_str(&cellular(x, cy, fg, sb.signal));
            if sb.wifi > 0 {
                out.push_str(&wifi(x + 20.0 + 7.4, cy, fg, sb.wifi));
            } else if let Some(net) = net {
                out.push_str(&format!(
                    r#"<text x="{}" y="{}" font-family="{UI_TEXT}" font-size="15" font-weight="600" fill="{fg}">{}</text>"#,
                    num(x + 20.0 + 7.0),
                    num(cy + 5.4),
                    esc(net)
                ));
            }
            out.push_str(&battery(bx, cy + SIDE_STATUS_ROW, fg, sb.battery, sb.charging, sb.show_percentage));
            return out;
        }
        // Right ear, laid out right to left: battery, Wi-Fi (or network text), cellular.
        out.push_str(&battery(bx, cy, fg, sb.battery, sb.charging, sb.show_percentage));
        let mut x = bx - 7.4;
        if sb.wifi > 0 {
            x -= 16.7;
            out.push_str(&wifi(x, cy, fg, sb.wifi));
            x -= 7.4;
        } else if let Some(net) = sb.network.as_deref().filter(|n| !n.is_empty()) {
            let fs = 15.0;
            let tw = text::width(net, fs, 600, 0.0);
            x -= tw;
            out.push_str(&format!(
                r#"<text x="{}" y="{}" font-family="{UI_TEXT}" font-size="{fs}" font-weight="600" fill="{fg}">{}</text>"#,
                num(x),
                num(cy + 5.4),
                esc(net)
            ));
            x -= 7.0;
        }
        x -= 20.0;
        out.push_str(&cellular(x, cy, fg, sb.signal));
        out
    }

    fn island(&self) -> String {
        let i = self.dev.island;
        if !self.dev.has_cutout() {
            return String::new();
        }
        format!(
            r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="#000"/>"##,
            num(i.x),
            num(i.y),
            num(i.w),
            num(i.h),
            num(i.w.min(i.h) / 2.0)
        )
    }
}

/// [`continuous_rect`] with one radius per corner, clockwise from the
/// top-left. Equal radii give exactly the shared shape.
fn continuous_rect4(x: f32, y: f32, w: f32, h: f32, radii: [f32; 4]) -> String {
    if radii.iter().all(|r| *r == radii[0]) {
        return continuous_rect(x, y, w, h, radii[0]);
    }
    // Same constants as the shared shape (UIBezierPath continuous corners).
    const A: f32 = 1.528_665;
    const B: f32 = 1.088_493;
    const C: f32 = 0.868_407;
    const D: f32 = 0.631_494;
    const E: f32 = 0.074_911;
    const F: f32 = 0.372_824;
    const G: f32 = 0.169_060;
    let limit = w.min(h) / 2.0 / A;
    let [tl, tr, br, bl] = radii.map(|r| r.clamp(0.0, limit));
    let (l, t, rt, b) = (x, y, x + w, y + h);
    let c = |x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32| {
        format!("C{} {} {} {} {} {}", num(x1), num(y1), num(x2), num(y2), num(x3), num(y3))
    };
    let mut d = format!("M{} {}L{} {}", num(l + A * tl), num(t), num(rt - A * tr), num(t));
    let r = tr;
    d.push_str(&c(rt - B * r, t, rt - C * r, t, rt - D * r, t + E * r));
    d.push_str(&c(rt - F * r, t + G * r, rt - G * r, t + F * r, rt - E * r, t + D * r));
    d.push_str(&c(rt, t + C * r, rt, t + B * r, rt, t + A * r));
    let r = br;
    d.push_str(&format!("L{} {}", num(rt), num(b - A * r)));
    d.push_str(&c(rt, b - B * r, rt, b - C * r, rt - E * r, b - D * r));
    d.push_str(&c(rt - G * r, b - F * r, rt - F * r, b - G * r, rt - D * r, b - E * r));
    d.push_str(&c(rt - C * r, b, rt - B * r, b, rt - A * r, b));
    let r = bl;
    d.push_str(&format!("L{} {}", num(l + A * r), num(b)));
    d.push_str(&c(l + B * r, b, l + C * r, b, l + D * r, b - E * r));
    d.push_str(&c(l + F * r, b - G * r, l + G * r, b - F * r, l + E * r, b - D * r));
    d.push_str(&c(l, b - C * r, l, b - B * r, l, b - A * r));
    let r = tl;
    d.push_str(&format!("L{} {}", num(l), num(t + A * r)));
    d.push_str(&c(l, t + B * r, l, t + C * r, l + E * r, t + D * r));
    d.push_str(&c(l + G * r, t + F * r, l + F * r, t + G * r, l + D * r, t + E * r));
    d.push_str(&c(l + C * r, t, l + B * r, t, l + A * r, t));
    d.push('Z');
    d
}

fn cellular(x: f32, cy: f32, fg: &str, level: u8) -> String {
    let heights = [4.6, 7.2, 9.9, 12.5];
    let bottom = cy + 6.25;
    let mut out = String::new();
    for (i, h) in heights.iter().enumerate() {
        out.push_str(&format!(
            r#"<rect x="{}" y="{}" width="3.5" height="{}" rx="1.1" fill="{fg}" fill-opacity="{}"/>"#,
            num(x + i as f32 * 5.5),
            num(bottom - h),
            num(*h),
            if (i as u8) < level { 1.0 } else { 0.3 }
        ));
    }
    out
}

fn wifi(x: f32, cy: f32, fg: &str, level: u8) -> String {
    // A fan of three bands with its apex at the bottom centre.
    let (ax, ay) = (x + 8.35, cy + 6.0);
    let half = 44.0f32.to_radians();
    let pt = |r: f32, a: f32| (ax + r * a.sin(), ay - r * a.cos());
    let bands = [(0.0, 3.5), (5.1, 7.7), (9.3, 11.9)];
    let mut out = String::new();
    for (i, (ri, ro)) in bands.iter().enumerate() {
        let (x0, y0) = pt(*ro, -half);
        let (x1, y1) = pt(*ro, half);
        let d = if *ri <= 0.0 {
            format!("M{} {}L{} {}A{ro} {ro} 0 0 1 {} {}Z", num(ax), num(ay + 0.6), num(x0), num(y0), num(x1), num(y1), ro = num(*ro))
        } else {
            let (x2, y2) = pt(*ri, half);
            let (x3, y3) = pt(*ri, -half);
            format!(
                "M{} {}A{ro} {ro} 0 0 1 {} {}L{} {}A{ri} {ri} 0 0 0 {} {}Z",
                num(x0),
                num(y0),
                num(x1),
                num(y1),
                num(x2),
                num(y2),
                num(x3),
                num(y3),
                ro = num(*ro),
                ri = num(*ri)
            )
        };
        out.push_str(&format!(
            r#"<path d="{d}" fill="{fg}" fill-opacity="{}" stroke="{fg}" stroke-opacity="{}" stroke-width="0.5" stroke-linejoin="round"/>"#,
            if (i as u8) < level { 1.0 } else { 0.3 },
            if (i as u8) < level { 1.0 } else { 0.3 },
        ));
    }
    out
}

fn battery(x: f32, cy: f32, fg: &str, level: f32, charging: bool, percentage: bool) -> String {
    let level = if level.is_finite() { level.clamp(0.0, 1.0) } else { 1.0 };
    let (w, h) = (25.0, 12.5);
    let y = cy - h / 2.0;
    let mut out = String::new();
    // Terminal nub.
    out.push_str(&format!(
        r#"<path d="M{} {}v4.4c0.9 -0.3 1.5 -1.2 1.5 -2.2s-0.6 -1.9 -1.5 -2.2z" fill="{fg}" fill-opacity="0.42"/>"#,
        num(x + w + 1.2),
        num(cy - 2.2)
    ));
    let fill = if charging {
        "#34c759"
    } else if level <= 0.2 {
        "#ff3b30"
    } else {
        fg
    };
    if percentage {
        // iOS percentage battery: the whole body looks filled, brighter up to
        // the charge level and dimmer beyond it, with the digits knocked out
        // in the contrast colour. The dim part stays opaque enough for the
        // digits to read at any level.
        let contrast = if fg == WHITE { "#000000" } else { "#ffffff" };
        let id = format!("batt-{}", (x * 10.0) as i32);
        let digits = format!("{}", (level * 100.0).round() as u32);
        let (fs, ls) = if digits.len() >= 3 { (9.6, -0.5) } else { (10.6, -0.3) };
        out.push_str(&format!(
            r#"<clipPath id="{id}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath><rect x="{}" y="{}" width="{w}" height="{h}" rx="4" fill="{fg}" fill-opacity="0.56"/><rect x="{}" y="{}" width="{w}" height="{h}" rx="4" fill="{fill}" clip-path="url(#{id})"/><text x="{}" y="{}" text-anchor="middle" font-family="{UI_TEXT}" font-size="{fs}" font-weight="700" letter-spacing="{ls}" fill="{contrast}">{digits}</text>"#,
            num(x),
            num(y),
            num(w * level),
            num(h),
            num(x),
            num(y),
            num(x),
            num(y),
            num(x + w / 2.0 + ls / 2.0 - if charging { 2.6 } else { 0.0 }),
            num(cy + fs * 0.365),
        ));
        if charging {
            out.push_str(&bolt(x + w - 4.6, cy, 0.6, contrast));
        }
    } else {
        out.push_str(&format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="3.9" fill="none" stroke="{fg}" stroke-opacity="0.42" stroke-width="1.05"/><rect x="{}" y="{}" width="{}" height="{}" rx="2.3" fill="{fill}"/>"#,
            num(x + 0.52),
            num(y + 0.52),
            num(w - 1.05),
            num(h - 1.05),
            num(x + 2.1),
            num(y + 2.1),
            num(((w - 4.2) * level).max(if level > 0.0 { 2.6 } else { 0.0 })),
            num(h - 4.2),
        ));
        if charging {
            out.push_str(&bolt(x + w / 2.0, cy, 0.8, if fg == WHITE { "#ffffff" } else { "#000000" }));
        }
    }
    out
}

fn bolt(cx: f32, cy: f32, scale: f32, color: &str) -> String {
    format!(
        r#"<path transform="translate({} {}) scale({})" d="M1.2 -6.2L-3.6 0.9H-0.5L-1.3 6.2L3.6 -0.9H0.5Z" fill="{color}" stroke="{}" stroke-opacity="0.35" stroke-width="0.6" stroke-linejoin="round"/>"#,
        num(cx),
        num(cy),
        num(scale),
        if color == "#ffffff" { "#000" } else { "#fff" }
    )
}

fn frame_colors(frame: &Frame) -> (String, String) {
    // (band light, band dark)
    let name = match frame {
        Frame::On(_) => "black".to_string(),
        Frame::Color(c) => c.trim().to_lowercase(),
    };
    let (a, b) = match name.as_str() {
        "silver" | "white" => ("#f1f2f3", "#b6b8bb"),
        "natural" | "titanium" => ("#c9c2b8", "#8a847b"),
        "gold" | "desert" => ("#e6cfb5", "#b0916f"),
        "blue" => ("#7a8aa6", "#3b4962"),
        "orange" => ("#f59a5c", "#c2602a"),
        "pink" => ("#f6cfd9", "#d79aab"),
        "green" | "sage" => ("#c3cfb9", "#8a9a80"),
        "black" | "true" | "" => ("#4a4a4d", "#1b1b1d"),
        other => match wallpaper::hex(other) {
            Some(h) => return (h.clone(), h),
            None => ("#4a4a4d", "#1b1b1d"),
        },
    };
    (a.to_string(), b.to_string())
}

pub fn render(scene: &Scene, host: &Host) -> Result<Rendered, Error> {
    let dev = find_device_styled(&scene.device, scene.icons.large(), scene.style == Style::Ios26)
        .ok_or_else(|| Error::UnknownDevice(scene.device.clone()))?;
    let mut warnings: Vec<String> = embedded::catalog_warnings().to_vec();
    let tint = match scene.icons.tint.as_deref() {
        None => DEFAULT_TINT.to_string(),
        Some(t) => match wallpaper::hex(t) {
            Some(hex) => {
                // iOS offers hue and saturation only: tinted glyphs are always bright.
                let lifted = icons::lift_tint(&hex);
                if lifted != hex && scene.icons.appearance == IconAppearance::Tinted {
                    warnings.push(format!("\"icons.tint\": \"{t}\" is too dark to read on the dark tiles; lightened to {lifted}"));
                }
                lifted
            }
            None => {
                warnings.push(format!("\"icons.tint\": \"{t}\" is not a #hex colour; used {DEFAULT_TINT}"));
                DEFAULT_TINT.to_string()
            }
        },
    };
    let now = match scene.now.as_deref() {
        None => Moment::default(),
        Some(s) => Moment::parse(s).unwrap_or_else(|| {
            warnings.push(format!("\"now\": \"{s}\" is not YYYY-MM-DDTHH:MM[:SS]; used the default"));
            Moment::default()
        }),
    };
    let dark = scene.appearance == Appearance::Dark;
    let ios26 = scene.style == Style::Ios26;
    let (w, h) = (dev.width, dev.height);

    // Wallpaper, and its low-resolution copy for glass and contrast decisions.
    let paint = wallpaper::paint(scene, host, dev, &mut warnings);
    let wp = scene.wallpaper.as_ref();
    let dim = wp.and_then(|w| w.dim).unwrap_or(if dark && paint.photo && wp.is_some() { 0.12 } else { 0.0 }).clamp(0.0, 1.0);
    let dim_rect = if dim > 0.0 {
        format!(r##"<rect width="{}" height="{}" fill="#000" fill-opacity="{}"/>"##, num(w), num(h), num(dim))
    } else {
        String::new()
    };
    let small_svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs>{}</defs>{}{dim_rect}</svg>"#,
        paint.defs,
        paint.body,
        w = num(w),
        h = num(h)
    );
    let mut backdrop = Backdrop::new(&small_svg, BACKDROP_SCALE, host).unwrap_or_else(|| {
        warnings.push("wallpaper could not be rasterized for glass effects".into());
        Backdrop::flat(dev)
    });
    let wall_blur = wp.and_then(|w| w.blur).unwrap_or(0.0).max(0.0);
    let mut wallpaper_body = format!("{}{dim_rect}", paint.body);
    if wall_blur > 0.0 {
        // The visible wallpaper: a true gaussian at 1 px/pt or more (light
        // blurs get a denser raster), upscaled smoothly by the rasterizer.
        let scale = if wall_blur < 3.0 { 2.0 } else { 1.0 };
        match Backdrop::new(&small_svg, scale, host) {
            Some(mut full) => {
                full.set_glass(wall_blur, 1.0);
                wallpaper_body = full.full_image(dev);
            }
            None => warnings.push("wallpaper could not be rasterized for \"blur\"".into()),
        }
    }
    // Glass samples the wallpaper as shown (blurred if the scene blurs it).
    let (sigma, saturation) = if ios26 { (4.5, 1.10) } else { (30.0, 1.15) };
    backdrop.set_glass((wall_blur * wall_blur + sigma * sigma).sqrt(), saturation);

    let mut cx = Cx {
        scene,
        host,
        dev,
        now,
        dark,
        ios26,
        photo: paint.photo,
        backdrop,
        defs: String::new(),
        warnings,
        uid: 0,
        label_fg: WHITE,
        tint,
        tint_filters: Vec::new(),
        badge_base: dev.regular().icon_size,
    };
    // The labels' backdrop: the grid down to the Dock, or, with a side Dock,
    // the page down to the Search pill.
    let grid_area = if dev.side_column > 0.0 {
        Rect::new(0.0, dev.grid_y, w - dev.side_column, dev.page_indicator_y - dev.grid_y)
    } else {
        Rect::new(0.0, dev.grid_y, w, dev.dock.y - dev.grid_y)
    };
    cx.label_fg = cx.auto_fg(scene.label_color, grid_area, 0.86);

    // Shared definitions.
    let s = dev.icon_size;
    cx.defs.push_str(&paint.defs);
    cx.defs.push_str(&format!(
        r##"<path id="icon-shape" d="{mask}"/><linearGradient id="icon-tint-tile" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#29292b"/><stop offset="1" stop-color="#0d0d0e"/></linearGradient><clipPath id="icon-clip"><path d="{mask}"/></clipPath><linearGradient id="icon-rim" x1="0.1" y1="0" x2="0.9" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0.6"/><stop offset="0.32" stop-color="#fff" stop-opacity="0.08"/><stop offset="0.7" stop-color="#fff" stop-opacity="0.04"/><stop offset="1" stop-color="#fff" stop-opacity="0.3"/></linearGradient><linearGradient id="widget-rim" x1="0.15" y1="0" x2="0.85" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0.55"/><stop offset="0.3" stop-color="#fff" stop-opacity="0.06"/><stop offset="0.7" stop-color="#fff" stop-opacity="0.03"/><stop offset="1" stop-color="#fff" stop-opacity="0.25"/></linearGradient><filter id="icon-shadow" x="-25%" y="-25%" width="150%" height="160%"><feGaussianBlur stdDeviation="3.5"/></filter><filter id="widget-shadow" x="-15%" y="-20%" width="130%" height="145%"><feGaussianBlur stdDeviation="10"/></filter><filter id="glass-shadow" x="-20%" y="-40%" width="140%" height="200%"><feGaussianBlur stdDeviation="8"/></filter><filter id="glass-glow" x="-10%" y="-30%" width="120%" height="160%"><feGaussianBlur stdDeviation="1.6"/></filter><filter id="label-shadow" x="-20%" y="-60%" width="140%" height="240%"><feGaussianBlur in="SourceAlpha" stdDeviation="1.4" result="b"/><feOffset in="b" dy="0.8" result="o"/><feComponentTransfer in="o" result="s"><feFuncA type="linear" slope="0.42"/></feComponentTransfer><feMerge><feMergeNode in="s"/><feMergeNode in="SourceGraphic"/></feMerge></filter>"##,
        mask = if ios26 { continuous_rect(0.0, 0.0, s, s, s * 0.26) } else { icon_mask(0.0, 0.0, s) }
    ));

    if dev.side_column > 0.0 {
        // The shadow of the side Dock: blur reach 24 pt plus the 5 pt offset
        // on a platter about 68 pt wide and 254 pt tall.
        cx.defs.push_str(r#"<filter id="glass-shadow-side" x="-50%" y="-15%" width="200%" height="130%"><feGaussianBlur stdDeviation="8"/></filter>"#);
    }

    // Grid.
    let placements = layout::flow(&scene.items, dev.columns, dev.rows)?;
    let mut body = String::new();
    body.push_str(&wallpaper_body);
    for (i, (item, p)) in scene.items.iter().zip(&placements).enumerate() {
        if item.widget.is_some() {
            body.push_str(&cx.widget(item, i, p));
        }
    }
    for (item, p) in scene.items.iter().zip(&placements) {
        if item.widget.is_none() {
            if item.app.is_none() {
                cx.warnings.push("an item has neither \"app\" nor \"widget\"; left its cell empty".into());
                continue;
            }
            let x = dev.grid_x + p.col as f32 * dev.col_pitch;
            let y = dev.grid_y + p.row as f32 * dev.row_pitch;
            body.push_str(&cx.icon(item, x, y, true, dev.icon_size));
        }
    }
    body.push_str(&cx.page_indicator());
    body.push_str(&cx.dock());
    body.push_str(&cx.status_bar());
    let framed = scene.frame.enabled();
    if scene.dynamic_island.unwrap_or(framed || scene.rounded_corners) {
        body.push_str(&cx.island());
    }

    // Output: bare screen, rounded screen, or screen inside a bezel.
    let head = |tw: f32, th: f32| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{tw}" height="{th}" viewBox="0 0 {tw} {th}">"#,
            tw = num(tw),
            th = num(th)
        )
    };
    let screen_clip = format!(
        r#"<clipPath id="screen-clip"><path d="{}"/></clipPath>"#,
        continuous_rect4(0.0, 0.0, w, h, dev.corner_radii)
    );
    let (svg, tw, th) = if framed {
        let margin = 4.0; // room for the side buttons
        let band = 3.2; // metal band
        let bezel = 8.8; // black border around the display
        let off = margin + band + bezel;
        let (tw, th) = (w + 2.0 * off, h + 2.0 * off);
        let (c0, c1) = frame_colors(&scene.frame);
        let outer = continuous_rect4(margin, margin, tw - 2.0 * margin, th - 2.0 * margin, dev.corner_radii.map(|r| r + band + bezel));
        let inner = continuous_rect4(margin + band, margin + band, w + 2.0 * bezel, h + 2.0 * bezel, dev.corner_radii.map(|r| r + bezel));
        let button = |x: f32, y: f32, len: f32| {
            format!(r#"<rect x="{}" y="{}" width="5" height="{}" rx="1.6" fill="url(#frame-band)"/>"#, num(x), num(y), num(len))
        };
        let mut f = head(tw, th);
        f.push_str(&format!(
            r##"<defs>{}{screen_clip}<linearGradient id="frame-band" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{c0}"/><stop offset="0.5" stop-color="{c1}"/><stop offset="1" stop-color="{c0}"/></linearGradient></defs>"##,
            cx.defs
        ));
        // Left: action button, volume up/down. Right: side button. The Duo
        // cover display has its hinge on the left; its inner display gets none.
        let (left, right) = dev.frame_buttons();
        if left {
            f.push_str(&button(margin - 2.2, off + h * 0.165, h * 0.036));
            f.push_str(&button(margin - 2.2, off + h * 0.235, h * 0.066));
            f.push_str(&button(margin - 2.2, off + h * 0.318, h * 0.066));
        }
        if right {
            f.push_str(&button(tw - margin - 2.8, off + h * 0.27, h * 0.105));
        }
        f.push_str(&format!(
            r##"<path d="{outer}" fill="url(#frame-band)"/><path d="{outer}" fill="none" stroke="#000" stroke-opacity="0.25" stroke-width="0.6"/><path d="{inner}" fill="#050505"/><path d="{inner}" fill="none" stroke="#fff" stroke-opacity="0.12" stroke-width="0.5"/>"##
        ));
        f.push_str(&format!(
            r#"<g transform="translate({o} {o})"><g clip-path="url(#screen-clip)">{body}</g></g></svg>"#,
            o = num(off)
        ));
        (f, tw, th)
    } else if scene.rounded_corners {
        let mut f = head(w, h);
        f.push_str(&format!(r#"<defs>{}{screen_clip}</defs><g clip-path="url(#screen-clip)">{body}</g></svg>"#, cx.defs));
        (f, w, h)
    } else {
        let mut f = head(w, h);
        f.push_str(&format!("<defs>{}</defs>{body}</svg>", cx.defs));
        (f, w, h)
    };
    Ok(Rendered { svg, width: tw, height: th, scale: dev.scale, warnings: cx.warnings })
}
