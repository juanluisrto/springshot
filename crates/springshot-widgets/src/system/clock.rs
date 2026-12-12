//! Clock: analog city dials.

use super::util::*;
use serde_json::Value;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

struct City {
    name: String,
    code: String,
    offset: f64,
}

fn city_of(v: &Value, default_name: &str, default_offset: f64) -> City {
    let name = p_str(v, "city").or(p_str(v, "name")).unwrap_or(default_name).to_string();
    let code = p_str(v, "code")
        .map(|s| s.to_string())
        .unwrap_or_else(|| name.chars().filter(|c| c.is_alphabetic()).take(3).collect::<String>());
    City { name, code: code.to_uppercase(), offset: p_num(v, "offsetHours").or(p_num(v, "offset")).unwrap_or(default_offset) }
}

/// Local (hour, minute, second, day shift) at `offset` hours from the scene time.
fn local(ctx: &WidgetCtx, offset: f64) -> (f32, f32, f32, i32) {
    let secs = ctx.now.hour as f64 * 3600.0 + ctx.now.minute as f64 * 60.0 + ctx.now.second as f64 + offset * 3600.0;
    let day = (secs / 86400.0).floor();
    let s = secs - day * 86400.0;
    ((s / 3600.0) as f32, ((s % 3600.0) / 60.0) as f32, (s % 60.0) as f32, day as i32)
}

/// Second-hand position. A scene time with no seconds ("09:41") would park the
/// hand on 12, straight through the numeral, so derive a stable off-axis value.
fn second(ctx: &WidgetCtx, ss: f32) -> f32 {
    if ctx.now.second == 0 {
        ((ctx.now.minute * 7 + 26) % 60) as f32
    } else {
        ss
    }
}

fn dial(b: &mut String, cx: f32, cy: f32, r: f32, dark: bool, code: &str, hms: (f32, f32, f32), accent: &str) {
    let (face, ink, dim) = if dark { ("#262628", "#FFFFFF", "#8E8E93") } else { ("#FFFFFF", "#000000", "#8E8E93") };
    b.push_str(&format!(r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#, n(cx), n(cy), n(r), face));
    let fs = r * 0.215;
    for i in 1..=12 {
        let a = (i as f32 * 30.0 - 90.0).to_radians();
        b.push_str(&text_r(
            cx + a.cos() * r * 0.795,
            cy + a.sin() * r * 0.795 + fs * 0.355,
            fs,
            600,
            ink,
            &i.to_string(),
            r#"text-anchor="middle""#,
        ));
    }
    if !code.is_empty() && r > 24.0 {
        b.push_str(&text(cx, cy - r * 0.30, r * 0.16, 600, dim, code, r#"text-anchor="middle" letter-spacing="0.3""#));
    }
    let (h, m, s) = hms;
    let hand = |b: &mut String, deg: f32, len: f32, wide: f32| {
        b.push_str(&format!(
            r#"<g transform="rotate({} {} {})" stroke="{}" stroke-linecap="round"><line x1="{cx}" y1="{cy}" x2="{cx}" y2="{}" stroke-width="{}"/><line x1="{cx}" y1="{}" x2="{cx}" y2="{}" stroke-width="{}"/></g>"#,
            n(deg),
            n(cx),
            n(cy),
            ink,
            n(cy - r * 0.2),
            n(r * 0.04),
            n(cy - r * 0.17),
            n(cy - len),
            n(wide),
            cx = n(cx),
            cy = n(cy)
        ));
    };
    hand(b, (h % 12.0) * 30.0, r * 0.50, r * 0.075);
    hand(b, m * 6.0, r * 0.86, r * 0.075);
    b.push_str(&format!(r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#, n(cx), n(cy), n(r * 0.05), ink));
    b.push_str(&format!(
        r#"<g transform="rotate({} {} {})"><line x1="{cx}" y1="{}" x2="{cx}" y2="{}" stroke="{accent}" stroke-width="{}" stroke-linecap="round"/></g><circle cx="{cx}" cy="{cy}" r="{}" fill="{accent}"/><circle cx="{cx}" cy="{cy}" r="{}" fill="{face}"/>"#,
        n(s.floor() * 6.0),
        n(cx),
        n(cy),
        n(cy + r * 0.16),
        n(cy - r * 0.88),
        n((r * 0.02).max(0.7)),
        n(r * 0.033),
        n(r * 0.013),
        cx = n(cx),
        cy = n(cy)
    ));
}

pub fn render(params: &Value, ctx: &WidgetCtx) -> WidgetSvg {
    let (w, h) = (ctx.width, ctx.height);
    let accent = color(p_str(params, "accent"), red(ctx), is_dark(ctx));
    let mut b = bg(ctx, "#000000");
    let listed = p_arr(params, "cities");
    if ctx.family == WidgetFamily::Small {
        let c = city_of(params, "Cupertino", 0.0);
        let (hh, mm, ss, _) = local(ctx, c.offset);
        let ss = second(ctx, ss);
        let r = w.min(h) / 2.0 - 10.5;
        dial(&mut b, w / 2.0, h / 2.0, r, is_dark(ctx), &c.code, (hh, mm, ss), &accent);
        return WidgetSvg { defs: String::new(), body: b };
    }

    // World clock: several dials with captions.
    let defaults = [("Cupertino", 0.0), ("New York", 3.0), ("London", 8.0), ("Tokyo", 16.0)];
    let mut cities: Vec<City> = listed.iter().map(|v| city_of(v, "Cupertino", 0.0)).collect();
    if cities.is_empty() {
        let first = city_of(params, defaults[0].0, defaults[0].1);
        cities.push(first);
        for (name, off) in &defaults[1..] {
            cities.push(City { name: name.to_string(), code: String::new(), offset: *off });
        }
    }
    cities.truncate(4);
    let large = ctx.family == WidgetFamily::Large;
    let (cols, rows) = if large { (2usize, cities.len().div_ceil(2).max(1)) } else { (cities.len().max(1), 1usize) };
    let cell_w = (w - 20.0) / cols as f32;
    let cell_h = (h - 16.0) / rows as f32;
    let caption = if large { 44.0 } else { 46.0 };
    let r = ((cell_w - 12.0) / 2.0).min((cell_h - caption - 8.0) / 2.0);
    for (i, c) in cities.iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let cx = 10.0 + cell_w * (col as f32 + 0.5);
        let top = 8.0 + cell_h * row as f32 + (cell_h - caption - 2.0 * r) / 2.0;
        let cy = top + r;
        let (hh, mm, ss, day) = local(ctx, c.offset);
        let ss = second(ctx, ss);
        let night = !(6.0..18.0).contains(&hh);
        dial(&mut b, cx, cy, r, night, "", (hh, mm, ss), &accent);
        let fs = if large { 15.0 } else { 12.5 };
        b.push_str(&text(cx, cy + r + fs + 5.0, fs, 600, "#FFFFFF", &fit(&c.name, fs, 600, cell_w - 4.0), r#"text-anchor="middle""#));
        let when = match day {
            d if d < 0 => "Yesterday",
            0 => "Today",
            _ => "Tomorrow",
        };
        let off = c.offset.round() as i64;
        let sub = if large {
            format!("{}, {}{}HRS", when, if off >= 0 { "+" } else { "-" }, off.abs())
        } else {
            format!("{}{}HRS", if off >= 0 { "+" } else { "-" }, off.abs())
        };
        let (line1, line2) = if large { (sub, String::new()) } else { (when.to_string(), sub) };
        let ss_ = fs - 2.0;
        b.push_str(&text(cx, cy + r + fs + 5.0 + ss_ + 3.0, ss_, 500, GREY, &line1, r#"text-anchor="middle""#));
        if !line2.is_empty() && caption > 40.0 {
            b.push_str(&text(cx, cy + r + fs + 5.0 + 2.0 * (ss_ + 3.0), ss_, 500, GREY, &line2, r#"text-anchor="middle""#));
        }
    }
    WidgetSvg { defs: String::new(), body: b }
}
