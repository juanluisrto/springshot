//! App icon resolution and the icons the engine draws itself.

use springshot_kit::shapes::{esc, num};
use springshot_kit::{Moment, UI_DISPLAY, UI_TEXT};

use crate::embedded::{self, find_app};
use crate::scene::{IconAppearance, Item};
use crate::wallpaper::data_uri;
use crate::Host;

/// A resolved app: artwork markup for a `size` x `size` box at the origin
/// (unclipped) and the label to show.
pub struct Resolved {
    pub art: String,
    pub label: String,
    /// The artwork is a Dark variant on the standard dark tile.
    pub dark_tile: bool,
}

fn image(uri: &str, size: f32) -> String {
    format!(
        r#"<image x="0" y="0" width="{s}" height="{s}" preserveAspectRatio="xMidYMid slice" xlink:href="{uri}"/>"#,
        s = num(size)
    )
}

/// Resolution order.
///
/// Light: explicit `icon` -> `appicon://<id>` from the host -> engine-drawn
/// dynamic icon -> embedded drawn SVG -> generated placeholder.
///
/// Dark / tinted: explicit `icon` -> embedded Dark variant (or the dark
/// dynamic Calendar/Clock) -> `appicon://<id>` -> embedded light SVG ->
/// placeholder. Tinting itself is applied by the caller.
///
/// `mode` must already be resolved (not `Auto`). `uid` is unique per drawn
/// icon and suffixes every id the artwork defines.
pub fn resolve(
    item: &Item,
    size: f32,
    now: &Moment,
    mode: IconAppearance,
    uid: &str,
    host: &Host,
    warnings: &mut Vec<String>,
) -> Resolved {
    let raw = item.app.clone().unwrap_or_default();
    let info = find_app(&raw);
    let id = info.map(|a| a.id.clone()).unwrap_or_else(|| embedded::normalize(&raw));
    let label = match (&item.label, info) {
        (Some(l), _) => l.clone(),
        (None, Some(a)) => a.name.clone(),
        (None, None) => embedded::title_case(&raw),
    };
    let dark = mode != IconAppearance::Light;
    let done = |art: String, dark_tile: bool, label: String| Resolved { art, label, dark_tile };
    if let Some(src) = &item.icon {
        match host.assets.load(src).as_deref().map(data_uri) {
            Some(Some(uri)) => return done(image(&uri, size), false, label),
            Some(None) => warnings.push(format!("icon \"{src}\" for app \"{raw}\" is not a PNG/JPEG/WebP/SVG")),
            None => warnings.push(format!("icon \"{src}\" for app \"{raw}\" not found")),
        }
    }
    if dark {
        match id.as_str() {
            "calendar" => return done(calendar(size, now, true, uid), true, label),
            "clock" => return done(clock(size, now, true, uid), true, label),
            _ => {}
        }
        if let Some(uri) = embedded::embedded_icon_dark(&id).and_then(data_uri) {
            return done(image(&uri, size), true, label);
        }
    }
    if !id.is_empty() {
        if let Some(uri) = host.assets.load(&format!("appicon://{id}")).as_deref().and_then(data_uri) {
            return done(image(&uri, size), false, label);
        }
    }
    match id.as_str() {
        "calendar" => return done(calendar(size, now, false, uid), false, label),
        "clock" => return done(clock(size, now, false, uid), false, label),
        _ => {}
    }
    if let Some(bytes) = embedded::embedded_icon(&id) {
        match data_uri(bytes) {
            Some(uri) => return done(image(&uri, size), false, label),
            None => warnings.push(format!("embedded icon for \"{id}\" is not a valid image")),
        }
    }
    if item.icon.is_none() {
        warnings.push(format!("no icon for app \"{raw}\": drew a placeholder"));
    }
    done(placeholder(&id, &label, size, dark, uid), dark, label)
}

/// Luma (0-1) of the standard dark tile (`#313131` to `#141414`).
pub const DARK_TILE_LUMA: f32 = 0.13;

/// Mean brightness (0-1, the weights of the tint filter) of the outer ring of an icon's artwork: its tile colour,
/// which tinting turns into the dark background.
pub fn edge_luma(art: &str, size: f32, host: &Host) -> Option<f32> {
    const PX: f32 = 20.0;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{s}" height="{s}" viewBox="0 0 {s} {s}">{art}</svg>"#,
        s = num(size)
    );
    let pm = springshot_kit::render_pixmap(&svg, PX / size, &host.fonts).ok()?;
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    if w < 6 || h < 6 {
        return None;
    }
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for (i, p) in pm.pixels().iter().enumerate() {
        let (x, y) = (i % w, i / w);
        let ring = x < 2 || y < 2 || x >= w - 2 || y >= h - 2;
        // Skip the corners: the icon mask removes them.
        let corner = (x < 3 || x >= w - 3) && (y < 3 || y >= h - 3);
        if ring && !corner {
            // Premultiplied: a transparent edge counts as black.
            sum += (0.3 * p.red() as f32 + 0.45 * p.green() as f32 + 0.25 * p.blue() as f32) / 255.0;
            n += 1.0;
        }
    }
    (n > 0.0).then(|| sum / n)
}

const WEEKDAYS: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];

/// The Calendar icon for the scene date, light or on the standard dark tile.
pub fn calendar(s: f32, now: &Moment, dark: bool, uid: &str) -> String {
    let (bg0, bg1, fg, red) =
        if dark { ("#313131", "#141414", "#ffffff", "#ff453a") } else { ("#ffffff", "#ffffff", "#000000", "#ff3b30") };
    let wd = WEEKDAYS[now.weekday() as usize % 7];
    format!(
        r#"<linearGradient id="dyn-cal-{uid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{bg0}"/><stop offset="1" stop-color="{bg1}"/></linearGradient><rect width="{s}" height="{s}" fill="url(#dyn-cal-{uid})"/><text x="{cx}" y="{wy}" text-anchor="middle" font-family="{UI_TEXT}" font-weight="600" font-size="{ws}" letter-spacing="{ls}" fill="{red}">{wd}</text><text x="{cx}" y="{dy}" text-anchor="middle" font-family="{UI_DISPLAY}" font-weight="400" font-size="{ds}" fill="{fg}">{day}</text>"#,
        s = num(s),
        cx = num(s / 2.0),
        wy = num(s * 0.268),
        ws = num(s * 0.168),
        ls = num(s * 0.004),
        dy = num(s * 0.815),
        ds = num(s * 0.585),
        day = now.day
    )
}

/// The Clock icon with hands at the scene time. Light: white face on black.
/// Dark: black face with white numerals and hands on the standard dark tile.
pub fn clock(s: f32, now: &Moment, dark: bool, uid: &str) -> String {
    let c = s / 2.0;
    let r = s * 0.43;
    let (face, ink) = if dark { ("#000", "#fff") } else { ("#fff", "#000") };
    let mut out = if dark {
        format!(
            r##"<linearGradient id="dyn-clk-{uid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#313131"/><stop offset="1" stop-color="#141414"/></linearGradient><rect width="{s}" height="{s}" fill="url(#dyn-clk-{uid})"/><circle cx="{c}" cy="{c}" r="{r}" fill="{face}"/>"##,
            s = num(s),
            c = num(c),
            r = num(r)
        )
    } else {
        format!(
            r##"<rect width="{s}" height="{s}" fill="#000"/><circle cx="{c}" cy="{c}" r="{r}" fill="{face}"/>"##,
            s = num(s),
            c = num(c),
            r = num(r)
        )
    };
    let nr = s * 0.335;
    let fs = s * 0.098;
    for i in 1..=12 {
        let a = (i as f32) * std::f32::consts::PI / 6.0;
        out.push_str(&format!(
            r##"<text x="{}" y="{}" text-anchor="middle" font-family="{UI_TEXT}" font-weight="600" font-size="{}" fill="{ink}">{i}</text>"##,
            num(c + nr * a.sin()),
            num(c - nr * a.cos() + fs * 0.36),
            num(fs)
        ));
    }
    let sec = now.second as f32;
    let min = now.minute as f32 + sec / 60.0;
    let hour = (now.hour % 12) as f32 + min / 60.0;
    let hand = |deg: f32, from: f32, to: f32, width: f32, color: &str| {
        let a = deg.to_radians();
        format!(
            r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{color}" stroke-width="{}" stroke-linecap="round"/>"#,
            num(c + from * a.sin()),
            num(c - from * a.cos()),
            num(c + to * a.sin()),
            num(c - to * a.cos()),
            num(width)
        )
    };
    out.push_str(&hand(hour * 30.0, 0.0, s * 0.2, s * 0.036, ink));
    out.push_str(&hand(min * 6.0, 0.0, s * 0.33, s * 0.03, ink));
    out.push_str(&format!(r##"<circle cx="{c}" cy="{c}" r="{}" fill="{ink}"/>"##, num(s * 0.028), c = num(c)));
    out.push_str(&hand(sec * 6.0, -s * 0.075, s * 0.37, s * 0.013, "#ff9500"));
    out.push_str(&format!(
        r##"<circle cx="{c}" cy="{c}" r="{}" fill="#ff9500"/><circle cx="{c}" cy="{c}" r="{}" fill="{face}"/>"##,
        num(s * 0.018),
        num(s * 0.007),
        c = num(c)
    ));
    out
}

fn fnv(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn hsl(h: f32, s: f32, l: f32) -> String {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", to(r), to(g), to(b))
}

/// A pleasant gradient tile with the label's initial; in the dark set, the
/// standard dark tile with the initial in the app's colour.
pub fn placeholder(id: &str, label: &str, s: f32, dark: bool, uid: &str) -> String {
    let h = fnv(id);
    let hue = (h % 360) as f32;
    let (top, bottom, ink) = if dark {
        ("#313131".to_string(), "#141414".to_string(), hsl(hue + 6.0, 0.8, 0.64))
    } else {
        (hsl(hue + 18.0, 0.72, 0.62), hsl(hue - 12.0, 0.78, 0.44), "#ffffff".to_string())
    };
    let initial: String = label
        .chars()
        .chain(id.chars())
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    let gid = format!("ph-{:08x}-{uid}", h);
    format!(
        r##"<linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient><rect width="{s}" height="{s}" fill="url(#{gid})"/><text x="{cx}" y="{y}" text-anchor="middle" font-family="{UI_DISPLAY}" font-weight="600" font-size="{fs}" fill="{ink}" fill-opacity="0.96">{t}</text>"##,
        s = num(s),
        cx = num(s / 2.0),
        y = num(s * 0.5 + s * 0.52 * 0.36),
        fs = num(s * 0.52),
        t = esc(&initial)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedded::{catalog, embedded_icon, embedded_icon_dark};

    fn art(app: &str, mode: IconAppearance) -> Resolved {
        resolve(&Item::app(app), 60.0, &Moment::default(), mode, "t1", &Host::bare(), &mut Vec::new())
    }

    #[test]
    fn dark_mode_uses_the_dark_variant_and_falls_back_to_light() {
        let uri = |b: &[u8]| data_uri(b).unwrap();
        // An app with a Dark variant: dark and tinted use it, light does not.
        let dark = embedded_icon_dark("mail").expect("assets/icons/apple/mail.dark.svg");
        let light = embedded_icon("mail").unwrap();
        assert_ne!(dark, light);
        for mode in [IconAppearance::Dark, IconAppearance::Tinted] {
            let r = art("mail", mode);
            assert!(r.dark_tile && r.art.contains(&uri(dark)));
        }
        let r = art("Mail", IconAppearance::Light);
        assert!(!r.dark_tile && r.art.contains(&uri(light)));
        // Every app without one keeps its light icon in dark mode.
        let mut checked = 0;
        for app in catalog() {
            if app.id == "calendar" || app.id == "clock" {
                continue;
            }
            if let (Some(light), None) = (embedded_icon(&app.id), embedded_icon_dark(&app.id)) {
                let r = art(&app.id, IconAppearance::Dark);
                assert!(!r.dark_tile && r.art.contains(&uri(light)), "{}", app.id);
                checked += 1;
            }
        }
        let _ = checked; // may be 0 once every icon has a Dark variant
        // ".dark" files are variants, not apps of their own.
        assert!(catalog().iter().all(|a| !a.id.ends_with(".dark")));
        // No embedded icon at all: a placeholder, on the dark tile in dark mode.
        let mut warnings = Vec::new();
        let item = Item::app("no-such-app-xyz");
        let r = resolve(&item, 60.0, &Moment::default(), IconAppearance::Dark, "t2", &Host::bare(), &mut warnings);
        assert!(r.dark_tile && r.art.contains("#313131") && warnings.len() == 1);
    }

    #[test]
    fn explicit_icon_wins_in_dark_mode() {
        struct One;
        impl crate::Assets for One {
            fn load(&self, src: &str) -> Option<Vec<u8>> {
                (src == "mine.svg").then(|| b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 8 8\"/>".to_vec())
            }
        }
        let host = Host { assets: &One, widgets: &[], fonts: Default::default() };
        let item = Item { icon: Some("mine.svg".into()), ..Item::app("mail") };
        let r = resolve(&item, 60.0, &Moment::default(), IconAppearance::Dark, "t3", &host, &mut Vec::new());
        assert!(!r.dark_tile && r.art.contains("image/svg+xml"));
        assert!(!r.art.contains(&data_uri(embedded_icon_dark("mail").unwrap()).unwrap()));
    }

    #[test]
    fn dynamic_icons_have_dark_variants_and_unique_ids() {
        let now = Moment::default();
        let light = calendar(60.0, &now, false, "a");
        let dark = calendar(60.0, &now, true, "b");
        assert!(light.contains("dyn-cal-a") && dark.contains("dyn-cal-b"));
        assert!(dark.contains("#313131") && dark.contains("#ffffff") && !light.contains("#313131"));
        assert!(art("calendar", IconAppearance::Dark).dark_tile);
        assert!(art("clock", IconAppearance::Dark).art.contains("dyn-clk-t1"));
        assert!(!art("clock", IconAppearance::Light).dark_tile);
    }
}
