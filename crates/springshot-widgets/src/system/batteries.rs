//! Batteries: circular gauges with a device glyph in the centre.

use super::util::*;
use serde_json::Value;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

struct Device {
    kind: String,
    name: String,
    level: f32,
    charging: bool,
}

fn devices(params: &Value) -> Vec<Device> {
    let mut out: Vec<Device> = p_arr(params, "devices")
        .iter()
        .filter_map(|v| {
            let kind = p_str(v, "kind").unwrap_or("iphone").to_ascii_lowercase();
            let name = p_str(v, "name").map(|s| s.to_string()).unwrap_or_else(|| default_name(&kind).to_string());
            let mut level = p_num(v, "level").unwrap_or(100.0) as f32;
            if level <= 1.0 && v.get("level").map(|l| l.is_f64()).unwrap_or(false) {
                level *= 100.0;
            }
            Some(Device { kind, name, level: level.clamp(0.0, 100.0), charging: p_bool(v, "charging").unwrap_or(false) })
        })
        .collect();
    if out.is_empty() {
        for (k, l, c) in [("iphone", 82.0, false), ("watch", 64.0, true), ("airpods", 100.0, false), ("case", 45.0, false)] {
            out.push(Device { kind: k.to_string(), name: default_name(k).to_string(), level: l, charging: c });
        }
    }
    out.truncate(4);
    out
}

fn default_name(kind: &str) -> &'static str {
    match kind {
        "watch" => "Apple Watch",
        "airpods" => "AirPods",
        "case" => "AirPods Case",
        "ipad" => "iPad",
        _ => "iPhone",
    }
}

/// Device glyph centred on (cx, cy); `s` is the half-height.
fn glyph(kind: &str, cx: f32, cy: f32, s: f32, ink: &str, paper: &str) -> String {
    let x = |v: f32| n(cx + v * s);
    let y = |v: f32| n(cy + v * s);
    let l = |v: f32| n(v * s);
    match kind {
        "watch" => format!(
            r#"<g fill="{ink}"><rect x="{}" y="{}" width="{}" height="{}" rx="{}"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}"/></g><rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{paper}"/>"#,
            x(-0.36), y(-1.0), l(0.72), l(0.6), l(0.14),
            x(-0.36), y(0.4), l(0.72), l(0.6), l(0.14),
            x(-0.56), y(-0.66), l(1.12), l(1.32), l(0.30),
            x(0.54), y(-0.26), l(0.12), l(0.3), l(0.05),
            x(-0.42), y(-0.52), l(0.84), l(1.04), l(0.20),
        ),
        "airpods" => format!(
            r#"<g fill="{ink}"><circle cx="{}" cy="{}" r="{}"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}"/><circle cx="{}" cy="{}" r="{}"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}"/></g>"#,
            x(-0.50), y(-0.52), l(0.34),
            x(-0.42), y(-0.56), l(0.26), l(1.48), l(0.13),
            x(0.50), y(-0.52), l(0.34),
            x(0.16), y(-0.56), l(0.26), l(1.48), l(0.13),
        ),
        "case" => format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{ink}"/><rect x="{}" y="{}" width="{}" height="{}" fill="{paper}"/><circle cx="{}" cy="{}" r="{}" fill="{paper}"/>"#,
            x(-0.88), y(-0.72), l(1.76), l(1.44), l(0.42),
            x(-0.88), y(-0.24), l(1.76), l(0.09),
            x(0.0), y(0.10), l(0.09),
        ),
        _ => format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{ink}"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{paper}"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{ink}"/>"#,
            x(-0.52), y(-1.0), l(1.04), l(2.0), l(0.26),
            x(-0.40), y(-0.88), l(0.80), l(1.76), l(0.16),
            x(-0.17), y(-0.80), l(0.34), l(0.13), l(0.065),
        ),
    }
}

/// One gauge; `None` draws the empty placeholder ring.
fn ring(b: &mut String, ctx: &WidgetCtx, d: Option<&Device>, cx: f32, cy: f32, r: f32) {
    let sw = (r * 0.2).clamp(3.5, 7.0);
    let track = pick(ctx, "#E4E4E9", "#39393D");
    b.push_str(&format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="{}"/>"#,
        n(cx),
        n(cy),
        n(r),
        track,
        n(sw)
    ));
    let Some(d) = d else { return };
    let col = if d.level <= 20.0 && !d.charging { red(ctx) } else { green(ctx) };
    // A charging gauge leaves a gap at 12 o'clock for the bolt.
    let gap = if d.charging { (sw * 1.9 / r).to_degrees() } else { 0.0 };
    let end = (d.level / 100.0 * 360.0).min(360.0 - gap);
    if end > gap + 1.0 {
        if d.level >= 99.5 && !d.charging {
            b.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="{}"/>"#,
                n(cx),
                n(cy),
                n(r),
                col,
                n(sw)
            ));
        } else {
            b.push_str(&format!(
                r#"<path d="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round"/>"#,
                arc(cx, cy, r, gap, end),
                col,
                n(sw)
            ));
        }
    }
    if d.charging {
        // Cut the track under the bolt, then draw the bolt.
        b.push_str(&format!(
            r#"<path d="{}" fill="none" stroke="{}" stroke-width="{}"/>"#,
            arc(cx, cy, r, 360.0 - gap * 0.72, 360.0 + gap * 0.72).replace(" 0 1 1 ", " 0 0 1 "),
            card(ctx),
            n(sw + 1.5)
        ));
        let (bx, by, s) = (cx, cy - r, sw * 1.15);
        let p = |x: f32, y: f32| format!("{} {}", n(bx + x * s), n(by + y * s));
        b.push_str(&format!(
            r#"<path d="M{}L{}L{}L{}L{}L{}Z" fill="{}"/>"#,
            p(0.22, -1.0),
            p(-0.62, 0.16),
            p(-0.06, 0.16),
            p(-0.22, 1.0),
            p(0.62, -0.16),
            p(0.06, -0.16),
            col
        ));
    }
    b.push_str(&glyph(&d.kind, cx, cy, r * 0.42, label(ctx), card(ctx)));
}

pub fn render(params: &Value, ctx: &WidgetCtx) -> WidgetSvg {
    let (w, h) = (ctx.width, ctx.height);
    let m = 16.0;
    let devs = devices(params);
    let mut b = bg(ctx, card(ctx));
    let pct = |d: &Device| format!("{}%", d.level.round() as i32);
    match ctx.family {
        WidgetFamily::Small if devs.len() == 1 => {
            let d = &devs[0];
            let r = (w.min(h) * 0.19).min(32.0);
            ring(&mut b, ctx, Some(d), m + r + 2.0, m + r + 2.0, r);
            b.push_str(&text(m, h - 18.0, 34.0, 500, label(ctx), &pct(d), ""));
        }
        WidgetFamily::Small => {
            let gap = 14.0;
            let cell = (w.min(h) - 2.0 * m - gap) / 2.0;
            let r = cell / 2.0 - 3.0;
            let (ox, oy) = ((w - 2.0 * cell - gap) / 2.0, (h - 2.0 * cell - gap) / 2.0);
            for i in 0..4 {
                let cx = ox + cell / 2.0 + (i % 2) as f32 * (cell + gap);
                let cy = oy + cell / 2.0 + (i / 2) as f32 * (cell + gap);
                ring(&mut b, ctx, devs.get(i), cx, cy, r);
            }
        }
        WidgetFamily::Medium => {
            let cell = (w - 2.0 * m) / 4.0;
            let r = (cell / 2.0 - 9.0).min((h - 2.0 * m - 38.0) / 2.0);
            let cy = (h - 30.0) / 2.0 + 1.0;
            for i in 0..4 {
                let cx = m + cell * (i as f32 + 0.5);
                ring(&mut b, ctx, devs.get(i), cx, cy, r);
                if let Some(d) = devs.get(i) {
                    b.push_str(&text(cx + 1.0, cy + r + 33.0, 22.0, 500, label(ctx), &pct(d), r#"text-anchor="middle""#));
                }
            }
        }
        WidgetFamily::Large => {
            let rows = 4usize;
            let row = (h - 2.0 * 10.0) / rows as f32;
            for i in 0..rows {
                let cy = 10.0 + row * (i as f32 + 0.5);
                let r = (row * 0.30).min(26.0);
                ring(&mut b, ctx, devs.get(i), m + r + 3.0, cy, r);
                if i > 0 {
                    b.push_str(&format!(
                        r#"<rect x="{}" y="{}" width="{}" height="0.5" fill="{}"/>"#,
                        n(m + 2.0 * r + 20.0),
                        n(cy - row / 2.0),
                        n(w - m - (m + 2.0 * r + 20.0)),
                        separator(ctx)
                    ));
                }
                if let Some(d) = devs.get(i) {
                    let tx = m + 2.0 * r + 20.0;
                    b.push_str(&text(tx, cy + 6.0, 17.0, 600, label(ctx), &fit(&d.name, 17.0, 600, w - tx - m - 70.0), ""));
                    b.push_str(&text(w - m, cy + 8.5, 26.0, 500, label(ctx), &pct(d), r#"text-anchor="end""#));
                }
            }
        }
    }
    WidgetSvg { defs: String::new(), body: b }
}
