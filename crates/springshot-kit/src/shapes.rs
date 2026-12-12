//! Shapes shared by the engine and widgets.

fn n(v: f32) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

/// SVG path data for an iOS "continuous corner" rounded rectangle (the
/// squircle of app icons, widgets and the dock). `r` is the nominal corner
/// radius in the same units as the rect. Falls back to circular arcs when the
/// radius is too large for the smooth corner to fit (pills, circles).
pub fn continuous_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let r = r.max(0.0).min(w.min(h) / 2.0);
    if r <= 0.0 {
        return format!("M{} {}h{}v{}h{}Z", n(x), n(y), n(w), n(h), n(-w));
    }
    // The smooth corner occupies 1.528665*r along each edge.
    if 1.528_665 * r > w.min(h) / 2.0 {
        let (x1, y1) = (x + w, y + h);
        return format!(
            "M{} {}H{}A{r} {r} 0 0 1 {} {}V{}A{r} {r} 0 0 1 {} {}H{}A{r} {r} 0 0 1 {} {}V{}A{r} {r} 0 0 1 {} {}Z",
            n(x + r),
            n(y),
            n(x1 - r),
            n(x1),
            n(y + r),
            n(y1 - r),
            n(x1 - r),
            n(y1),
            n(x + r),
            n(x),
            n(y1 - r),
            n(y + r),
            n(x + r),
            n(y),
            r = n(r)
        );
    }
    let (l, t, rt, b) = (x, y, x + w, y + h);
    // Constants from UIBezierPath(roundedRect:cornerRadius:) continuous corners.
    const A: f32 = 1.528_665;
    const B: f32 = 1.088_493;
    const C: f32 = 0.868_407;
    const D: f32 = 0.631_494;
    const E: f32 = 0.074_911;
    const F: f32 = 0.372_824;
    const G: f32 = 0.169_060;
    let c = |x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32| {
        format!("C{} {} {} {} {} {}", n(x1), n(y1), n(x2), n(y2), n(x3), n(y3))
    };
    let mut d = String::new();
    d.push_str(&format!("M{} {}", n(l + A * r), n(t)));
    // top edge -> top-right corner
    d.push_str(&format!("L{} {}", n(rt - A * r), n(t)));
    d.push_str(&c(rt - B * r, t, rt - C * r, t, rt - D * r, t + E * r));
    d.push_str(&c(rt - F * r, t + G * r, rt - G * r, t + F * r, rt - E * r, t + D * r));
    d.push_str(&c(rt, t + C * r, rt, t + B * r, rt, t + A * r));
    // right edge -> bottom-right corner
    d.push_str(&format!("L{} {}", n(rt), n(b - A * r)));
    d.push_str(&c(rt, b - B * r, rt, b - C * r, rt - E * r, b - D * r));
    d.push_str(&c(rt - G * r, b - F * r, rt - F * r, b - G * r, rt - D * r, b - E * r));
    d.push_str(&c(rt - C * r, b, rt - B * r, b, rt - A * r, b));
    // bottom edge -> bottom-left corner
    d.push_str(&format!("L{} {}", n(l + A * r), n(b)));
    d.push_str(&c(l + B * r, b, l + C * r, b, l + D * r, b - E * r));
    d.push_str(&c(l + F * r, b - G * r, l + G * r, b - F * r, l + E * r, b - D * r));
    d.push_str(&c(l, b - C * r, l, b - B * r, l, b - A * r));
    // left edge -> top-left corner
    d.push_str(&format!("L{} {}", n(l), n(t + A * r)));
    d.push_str(&c(l, t + B * r, l, t + C * r, l + E * r, t + D * r));
    d.push_str(&c(l + G * r, t + F * r, l + F * r, t + G * r, l + D * r, t + E * r));
    d.push_str(&c(l + C * r, t, l + B * r, t, l + A * r, t));
    d.push('Z');
    d
}

/// Corner radius of an app icon as a fraction of its side.
pub const ICON_RADIUS_RATIO: f32 = 0.2237;

/// Path data for an app-icon mask of side `size` at (`x`, `y`).
pub fn icon_mask(x: f32, y: f32, size: f32) -> String {
    continuous_rect(x, y, size, size, size * ICON_RADIUS_RATIO)
}

/// Escape text for use inside SVG text nodes and attribute values.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Formats a coordinate compactly (3 decimals, trailing zeros trimmed).
pub fn num(v: f32) -> String {
    n(v)
}
