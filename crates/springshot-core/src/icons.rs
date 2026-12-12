//! App icon resolution and the icons the engine draws itself.

use springshot_kit::shapes::{esc, num};
use springshot_kit::{Appearance, Moment, UI_DISPLAY, UI_TEXT};

use crate::embedded::{self, find_app};
use crate::scene::Item;
use crate::wallpaper::data_uri;
use crate::Host;

/// A resolved app: artwork markup for a `size` x `size` box at the origin
/// (unclipped) and the label to show.
pub struct Resolved {
    pub art: String,
    pub label: String,
}

fn image(uri: &str, size: f32) -> String {
    format!(
        r#"<image x="0" y="0" width="{s}" height="{s}" preserveAspectRatio="xMidYMid slice" xlink:href="{uri}"/>"#,
        s = num(size)
    )
}

/// Resolution order: explicit `icon` -> `appicon://<id>` from the host ->
/// engine-drawn dynamic icon -> embedded drawn SVG -> generated placeholder.
pub fn resolve(
    item: &Item,
    size: f32,
    now: &Moment,
    appearance: Appearance,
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
    if let Some(src) = &item.icon {
        match host.assets.load(src).as_deref().map(data_uri) {
            Some(Some(uri)) => return Resolved { art: image(&uri, size), label },
            Some(None) => warnings.push(format!("icon \"{src}\" for app \"{raw}\" is not a PNG/JPEG/WebP/SVG")),
            None => warnings.push(format!("icon \"{src}\" for app \"{raw}\" not found")),
        }
    }
    if !id.is_empty() {
        if let Some(uri) = host.assets.load(&format!("appicon://{id}")).as_deref().and_then(data_uri) {
            return Resolved { art: image(&uri, size), label };
        }
    }
    match id.as_str() {
        "calendar" => return Resolved { art: calendar(size, now, appearance), label },
        "clock" => return Resolved { art: clock(size, now), label },
        _ => {}
    }
    if let Some(bytes) = embedded::embedded_icon(&id) {
        match data_uri(bytes) {
            Some(uri) => return Resolved { art: image(&uri, size), label },
            None => warnings.push(format!("embedded icon for \"{id}\" is not a valid image")),
        }
    }
    if item.icon.is_none() {
        warnings.push(format!("no icon for app \"{raw}\": drew a placeholder"));
    }
    Resolved { art: placeholder(&id, &label, size), label }
}

const WEEKDAYS: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];

/// The Calendar icon for the scene date.
pub fn calendar(s: f32, now: &Moment, appearance: Appearance) -> String {
    // Always the light tile: iOS keeps Light icons in dark appearance, and
    // the engine has no all-icons "Dark" mode, so a lone dark Calendar would
    // be a mismatch.
    let _ = appearance;
    let (bg0, bg1, fg) = ("#ffffff", "#ffffff", "#000000");
    let red = "#ff3b30";
    let wd = WEEKDAYS[now.weekday() as usize % 7];
    format!(
        r#"<linearGradient id="dyn-cal" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{bg0}"/><stop offset="1" stop-color="{bg1}"/></linearGradient><rect width="{s}" height="{s}" fill="url(#dyn-cal)"/><text x="{cx}" y="{wy}" text-anchor="middle" font-family="{UI_TEXT}" font-weight="600" font-size="{ws}" letter-spacing="{ls}" fill="{red}">{wd}</text><text x="{cx}" y="{dy}" text-anchor="middle" font-family="{UI_DISPLAY}" font-weight="400" font-size="{ds}" fill="{fg}">{day}</text>"#,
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

/// The Clock icon with hands at the scene time.
pub fn clock(s: f32, now: &Moment) -> String {
    let c = s / 2.0;
    let r = s * 0.43;
    let mut out = format!(
        r##"<rect width="{s}" height="{s}" fill="#000"/><circle cx="{c}" cy="{c}" r="{r}" fill="#fff"/>"##,
        s = num(s),
        c = num(c),
        r = num(r)
    );
    let nr = s * 0.335;
    let fs = s * 0.098;
    for i in 1..=12 {
        let a = (i as f32) * std::f32::consts::PI / 6.0;
        out.push_str(&format!(
            r##"<text x="{}" y="{}" text-anchor="middle" font-family="{UI_TEXT}" font-weight="600" font-size="{}" fill="#000">{i}</text>"##,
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
    out.push_str(&hand(hour * 30.0, 0.0, s * 0.2, s * 0.036, "#000"));
    out.push_str(&hand(min * 6.0, 0.0, s * 0.33, s * 0.03, "#000"));
    out.push_str(&format!(r##"<circle cx="{c}" cy="{c}" r="{}" fill="#000"/>"##, num(s * 0.028), c = num(c)));
    out.push_str(&hand(sec * 6.0, -s * 0.075, s * 0.37, s * 0.013, "#ff9500"));
    out.push_str(&format!(
        r##"<circle cx="{c}" cy="{c}" r="{}" fill="#ff9500"/><circle cx="{c}" cy="{c}" r="{}" fill="#fff"/>"##,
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

/// A pleasant gradient tile with the label's initial.
pub fn placeholder(id: &str, label: &str, s: f32) -> String {
    let h = fnv(id);
    let hue = (h % 360) as f32;
    let top = hsl(hue + 18.0, 0.72, 0.62);
    let bottom = hsl(hue - 12.0, 0.78, 0.44);
    let initial: String = label
        .chars()
        .chain(id.chars())
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    let gid = format!("ph-{:08x}", h);
    format!(
        r##"<linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient><rect width="{s}" height="{s}" fill="url(#{gid})"/><text x="{cx}" y="{y}" text-anchor="middle" font-family="{UI_DISPLAY}" font-weight="600" font-size="{fs}" fill="#fff" fill-opacity="0.96">{t}</text>"##,
        s = num(s),
        cx = num(s / 2.0),
        y = num(s * 0.5 + s * 0.52 * 0.36),
        fs = num(s * 0.52),
        t = esc(&initial)
    )
}
