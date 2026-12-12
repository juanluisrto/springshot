//! Weather: the sky-gradient card with vector condition glyphs.

use super::util::*;
use serde_json::Value;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

#[derive(Clone, Copy, PartialEq)]
enum Cond {
    Sunny,
    Cloudy,
    PartlyCloudy,
    Rain,
    Snow,
    NightClear,
    Storm,
}

fn cond(s: Option<&str>) -> Option<Cond> {
    Some(match s?.to_ascii_lowercase().replace(['_', ' '], "-").as_str() {
        "sunny" | "clear" | "sun" => Cond::Sunny,
        "cloudy" | "overcast" | "clouds" => Cond::Cloudy,
        "partly-cloudy" | "mostly-sunny" | "mostly-cloudy" | "partlycloudy" => Cond::PartlyCloudy,
        "rain" | "rainy" | "showers" | "drizzle" => Cond::Rain,
        "snow" | "snowy" => Cond::Snow,
        "night-clear" | "clear-night" | "night" | "moon" => Cond::NightClear,
        "storm" | "thunderstorm" | "thunder" | "thunderstorms" => Cond::Storm,
        _ => return None,
    })
}

fn cond_text(c: Cond) -> &'static str {
    match c {
        Cond::Sunny => "Sunny",
        Cond::Cloudy => "Cloudy",
        Cond::PartlyCloudy => "Partly Cloudy",
        Cond::Rain => "Rain",
        Cond::Snow => "Snow",
        Cond::NightClear => "Clear",
        Cond::Storm => "Thunderstorms",
    }
}

fn sky(c: Cond) -> [&'static str; 3] {
    match c {
        Cond::Sunny => ["#1F6FCB", "#3F8FDD", "#7DBBEE"],
        Cond::PartlyCloudy => ["#2F74BF", "#5593D2", "#8FBCE4"],
        Cond::Cloudy => ["#4F6C8D", "#6E88A6", "#96A9BE"],
        Cond::Rain => ["#3E556F", "#5A728C", "#8195AB"],
        Cond::Snow => ["#6A829D", "#8AA0B8", "#B3C2D2"],
        Cond::NightClear => ["#070B24", "#131C47", "#2C3A72"],
        Cond::Storm => ["#252E40", "#3C4860", "#5F6E86"],
    }
}

fn cloud(cx: f32, cy: f32, s: f32, fill: &str) -> String {
    // Unit cloud spans x -0.80..0.90, y -0.60..0.62.
    let c = |x: f32, y: f32, r: f32| format!(r#"<circle cx="{}" cy="{}" r="{}"/>"#, n(cx + x * s), n(cy + y * s), n(r * s));
    format!(
        r#"<g fill="{}">{}{}{}<rect x="{}" y="{}" width="{}" height="{}"/></g>"#,
        fill,
        c(-0.40, 0.22, 0.40),
        c(0.04, -0.10, 0.50),
        c(0.54, 0.26, 0.36),
        n(cx - 0.40 * s),
        n(cy + 0.22 * s),
        n(0.94 * s),
        n(0.40 * s)
    )
}

fn sun(cx: f32, cy: f32, s: f32) -> String {
    let mut o = format!(r##"<circle cx="{}" cy="{}" r="{}" fill="#FFD426"/>"##, n(cx), n(cy), n(0.44 * s));
    let mut d = String::new();
    for i in 0..8 {
        let a = (i as f32 * 45.0).to_radians();
        d.push_str(&format!(
            "M{} {}L{} {}",
            n(cx + a.cos() * 0.66 * s),
            n(cy + a.sin() * 0.66 * s),
            n(cx + a.cos() * 0.92 * s),
            n(cy + a.sin() * 0.92 * s)
        ));
    }
    o.push_str(&format!(
        r##"<path d="{}" stroke="#FFD426" stroke-width="{}" stroke-linecap="round" fill="none"/>"##,
        d,
        n(0.15 * s)
    ));
    o
}

fn moon(cx: f32, cy: f32, s: f32) -> String {
    // Crescent = disc minus an offset disc, traced as a polygon.
    let (r0, r1) = (0.78f32, 0.66f32);
    let (dx, dy) = (0.42f32, -0.34f32);
    let d = (dx * dx + dy * dy).sqrt();
    let a = (r0 * r0 - r1 * r1 + d * d) / (2.0 * d);
    let alpha = (a / r0).clamp(-1.0, 1.0).acos();
    let beta = ((d - a) / r1).clamp(-1.0, 1.0).acos();
    let phi = dy.atan2(dx);
    let psi = phi + std::f32::consts::PI;
    let mut path = String::new();
    let steps = 28;
    for i in 0..=steps {
        let t = phi + alpha + (2.0 * std::f32::consts::PI - 2.0 * alpha) * i as f32 / steps as f32;
        path.push_str(&format!(
            "{}{} {}",
            if i == 0 { "M" } else { "L" },
            n(cx + (r0 * t.cos() - 0.12) * s),
            n(cy + (r0 * t.sin() + 0.08) * s)
        ));
    }
    for i in 0..=steps {
        let t = psi + beta - 2.0 * beta * i as f32 / steps as f32;
        path.push_str(&format!(
            "L{} {}",
            n(cx + (dx + r1 * t.cos() - 0.12) * s),
            n(cy + (dy + r1 * t.sin() + 0.08) * s)
        ));
    }
    let star = |x: f32, y: f32, r: f32| {
        let (x, y, r) = (cx + x * s, cy + y * s, r * s);
        format!(
            "M{} {}Q{x} {y} {} {y}Q{x} {y} {x} {}Q{x} {y} {} {y}Q{x} {y} {x} {}Z",
            n(x),
            n(y - r),
            n(x + r),
            n(y + r),
            n(x - r),
            n(y - r),
            x = n(x),
            y = n(y)
        )
    };
    format!(
        r##"<path d="{}Z" fill="#FFFFFF"/><path d="{}{}" fill="#FFFFFF" opacity="0.9"/>"##,
        path,
        star(0.52, -0.42, 0.30),
        star(0.78, 0.12, 0.18)
    )
}

/// A condition glyph centred on (cx, cy), about `size` points across.
fn glyph(c: Cond, cx: f32, cy: f32, size: f32) -> String {
    let s = size / 2.0;
    match c {
        Cond::Sunny => sun(cx, cy, s * 0.95),
        Cond::NightClear => moon(cx, cy, s),
        Cond::Cloudy => cloud(cx - 0.04 * s, cy, s * 1.02, "#FFFFFF"),
        Cond::PartlyCloudy => format!(
            "{}{}",
            sun(cx - 0.36 * s, cy - 0.30 * s, s * 0.62),
            cloud(cx + 0.16 * s, cy + 0.22 * s, s * 0.80, "#FFFFFF")
        ),
        Cond::Rain | Cond::Snow | Cond::Storm => {
            let mut o = cloud(cx - 0.04 * s, cy - 0.30 * s, s * 0.88, "#FFFFFF");
            match c {
                Cond::Rain => {
                    let mut d = String::new();
                    for i in 0..4 {
                        let x = cx + (-0.50 + i as f32 * 0.36) * s;
                        let y = cy + 0.46 * s;
                        d.push_str(&format!("M{} {}l{} {}", n(x + 0.12 * s), n(y), n(-0.14 * s), n(0.38 * s)));
                    }
                    o.push_str(&format!(
                        r##"<path d="{}" stroke="#6FD3FF" stroke-width="{}" stroke-linecap="round" fill="none"/>"##,
                        d,
                        n(0.13 * s)
                    ));
                }
                Cond::Snow => {
                    for (x, y) in [(-0.46, 0.56), (-0.02, 0.76), (0.42, 0.56)] {
                        let (px, py, r) = (cx + x * s, cy + y * s, 0.17 * s);
                        let mut d = String::new();
                        for k in 0..3 {
                            let a = (k as f32 * 60.0).to_radians();
                            d.push_str(&format!(
                                "M{} {}L{} {}",
                                n(px - a.cos() * r),
                                n(py - a.sin() * r),
                                n(px + a.cos() * r),
                                n(py + a.sin() * r)
                            ));
                        }
                        o.push_str(&format!(
                            r##"<path d="{}" stroke="#FFFFFF" stroke-width="{}" stroke-linecap="round" fill="none"/>"##,
                            d,
                            n(0.085 * s)
                        ));
                    }
                }
                _ => {
                    let p = |x: f32, y: f32| format!("{} {}", n(cx + x * s), n(cy + y * s));
                    o.push_str(&format!(
                        r##"<path d="M{}L{}L{}L{}L{}L{}Z" fill="#FFD426"/>"##,
                        p(0.10, 0.18),
                        p(-0.30, 0.66),
                        p(-0.04, 0.66),
                        p(-0.16, 1.04),
                        p(0.28, 0.52),
                        p(0.02, 0.52)
                    ));
                }
            }
            o
        }
    }
}

struct Slot {
    label: String,
    temp: f64,
    low: f64,
    cond: Cond,
}

pub fn render(params: &Value, ctx: &WidgetCtx) -> WidgetSvg {
    let (w, h) = (ctx.width, ctx.height);
    let m = 16.0;
    let now = ctx.now;
    let night_now = now.hour < 6 || now.hour >= 20;
    let c = cond(p_str(params, "condition")).unwrap_or(if night_now { Cond::NightClear } else { Cond::Sunny });
    let city = p_str(params, "city").unwrap_or("Cupertino");
    let temp = p_num(params, "temp").unwrap_or(72.0);
    let metric = matches!(p_str(params, "unit"), Some("c") | Some("C") | Some("celsius"));
    let spread = if metric { 4.0 } else { 7.0 };
    let high = p_num(params, "high").unwrap_or(temp + spread - 2.0);
    let low = p_num(params, "low").unwrap_or(temp - spread - 4.0);
    let ctext = p_str(params, "conditionText").unwrap_or(cond_text(c));
    let deg = |v: f64| format!("{}°", whole(v));
    let white = "#FFFFFF";

    let g = sky(c);
    let id = format!("{}-wx-sky", ctx.id_prefix);
    let defs = format!(
        r#"<linearGradient id="{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{}"/><stop offset="0.5" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient>"#,
        g[0], g[1], g[2]
    );
    let mut b = format!(r#"<rect width="{}" height="{}" fill="url(#{id})"/>"#, n(w), n(h));
    let hl = format!("H:{} L:{}", deg(high), deg(low));
    let small = ctx.family == WidgetFamily::Small;

    // City + temperature (top-left in every family).
    let city_w = if small { w - 2.0 * m } else { w * 0.52 };
    b.push_str(&text(m, 31.0, 16.0, 600, white, &fit(city, 16.0, 600, city_w), ""));
    b.push_str(&text(m - 1.0, 75.0, 46.0, 400, white, &deg(temp), r#"letter-spacing="-1.2""#));

    if small {
        b.push_str(&glyph(c, m + 10.0, h - 53.0, 19.0));
        b.push_str(&text(m, h - 31.5, 13.0, 600, white, &fit(ctext, 13.0, 600, w - 2.0 * m), ""));
        b.push_str(&text(m, h - 15.0, 13.0, 600, white, &hl, ""));
        return WidgetSvg { defs, body: b };
    }

    // Condition block, right-aligned.
    let rx = w - m;
    b.push_str(&glyph(c, rx - 10.0, 26.0, 19.0));
    b.push_str(&text(rx, 54.0, 13.0, 600, white, ctext, r#"text-anchor="end""#));
    b.push_str(&text(rx, 71.0, 13.0, 600, white, &hl, r#"text-anchor="end""#));

    // Hourly row.
    let mut hours: Vec<Slot> = p_arr(params, "hourly")
        .iter()
        .filter_map(|v| {
            Some(Slot {
                label: p_str(v, "time").or(p_str(v, "hour"))?.to_string(),
                temp: p_num(v, "temp")?,
                low: 0.0,
                cond: cond(p_str(v, "condition")).unwrap_or(c),
            })
        })
        .collect();
    if hours.is_empty() {
        let curve = [0.0, 1.0, 2.0, 2.0, 1.0, -1.0];
        for (i, dv) in curve.iter().enumerate() {
            let hr = (now.hour + i as u32) % 24;
            let mut hc = c;
            // Follow sunrise/sunset only when the condition agrees with the scene time.
            let night_hr = hr >= 20 || hr < 6;
            if night_hr && !night_now && (hc == Cond::Sunny || hc == Cond::PartlyCloudy) {
                hc = Cond::NightClear;
            } else if !night_hr && night_now && hc == Cond::NightClear {
                hc = Cond::Sunny;
            }
            hours.push(Slot {
                label: if i == 0 { "Now".to_string() } else { hour_label(hr) },
                temp: (temp + dv * if metric { 0.6 } else { 1.0 }).min(high.max(temp)),
                low: 0.0,
                cond: hc,
            });
        }
    }
    // Medium: the hourly row keeps its bottom inset on every device height.
    let top = if ctx.family == WidgetFamily::Medium { h } else { 158.0f32.min(h) };
    let cols = hours.len().min(6).max(1);
    let col_w = (w - 2.0 * m + 10.0) / cols as f32;
    for (i, s) in hours.iter().take(6).enumerate() {
        let cx = m - 5.0 + col_w * (i as f32 + 0.5);
        b.push_str(&text(cx, top - 55.0, 12.0, 600, white, &s.label, r#"text-anchor="middle" opacity="0.82""#));
        b.push_str(&glyph(s.cond, cx, top - 38.5, 17.0));
        b.push_str(&text(cx + 1.5, top - 13.5, 15.0, 600, white, &deg(s.temp), r#"text-anchor="middle""#));
    }
    if ctx.family == WidgetFamily::Medium {
        return WidgetSvg { defs, body: b };
    }

    // Daily list.
    b.push_str(&format!(
        r##"<rect x="{}" y="{}" width="{}" height="0.5" fill="#FFFFFF" opacity="0.35"/>"##,
        n(m),
        n(top + 3.0),
        n(w - 2.0 * m)
    ));
    let mut days: Vec<Slot> = p_arr(params, "daily")
        .iter()
        .filter_map(|v| {
            Some(Slot {
                label: p_str(v, "day")?.to_string(),
                temp: p_num(v, "high")?,
                low: p_num(v, "low")?,
                cond: cond(p_str(v, "condition")).unwrap_or(c),
            })
        })
        .collect();
    if days.is_empty() {
        let pattern = [c, c, Cond::PartlyCloudy, Cond::Cloudy, Cond::Rain];
        let dh = [0.0, 2.0, -1.0, -4.0, -6.0];
        let dl = [0.0, 1.0, 1.0, -2.0, -3.0];
        for i in 0..5 {
            let wd = WEEKDAYS[weekday_after(&now, i as u32) as usize];
            days.push(Slot {
                label: if i == 0 { "Today".to_string() } else { wd[..3].to_string() },
                temp: high + dh[i] * if metric { 0.6 } else { 1.0 },
                low: low + dl[i] * if metric { 0.6 } else { 1.0 },
                cond: if pattern[i] == Cond::NightClear { Cond::Sunny } else { pattern[i] },
            });
        }
    }
    let nd = days.len().min(5).max(1);
    let lo_all = days.iter().take(5).map(|d| d.low).fold(f64::MAX, f64::min);
    let hi_all = days.iter().take(5).map(|d| d.temp).fold(f64::MIN, f64::max);
    let span = (hi_all - lo_all).max(1.0);
    let row = (h - top - 12.0) / nd as f32;
    let (bar_x0, bar_x1) = (w * 0.50, w - m - 40.0);
    let gid = format!("{}-wx-bar", ctx.id_prefix);
    let defs = format!(
        r##"{defs}<linearGradient id="{gid}" gradientUnits="userSpaceOnUse" x1="{}" y1="0" x2="{}" y2="0"><stop offset="0" stop-color="#8BE0A5"/><stop offset="0.5" stop-color="#F7D046"/><stop offset="1" stop-color="#FF9F2E"/></linearGradient>"##,
        n(bar_x0),
        n(bar_x1)
    );
    for (i, d) in days.iter().take(5).enumerate() {
        let cy = top + 9.0 + row * (i as f32 + 0.5);
        if i > 0 {
            b.push_str(&format!(
                r##"<rect x="{}" y="{}" width="{}" height="0.5" fill="#FFFFFF" opacity="0.2"/>"##,
                n(m),
                n(cy - row / 2.0),
                n(w - 2.0 * m)
            ));
        }
        b.push_str(&text(m, cy + 5.5, 16.0, 600, white, &fit(&d.label, 16.0, 600, 62.0), ""));
        b.push_str(&glyph(d.cond, m + 84.0, cy, 19.0));
        b.push_str(&text(bar_x0 - 10.0, cy + 5.5, 16.0, 600, white, &deg(d.low), r#"text-anchor="end" opacity="0.6""#));
        b.push_str(&format!(
            r##"<rect x="{}" y="{}" width="{}" height="4.5" rx="2.25" fill="#000000" opacity="0.18"/>"##,
            n(bar_x0),
            n(cy - 2.25),
            n(bar_x1 - bar_x0)
        ));
        let f0 = ((d.low - lo_all) / span) as f32;
        let f1 = ((d.temp - lo_all) / span) as f32;
        let (sx0, sx1) = (bar_x0 + (bar_x1 - bar_x0) * f0, bar_x0 + (bar_x1 - bar_x0) * f1);
        b.push_str(&format!(
            r#"<rect x="{}" y="{}" width="{}" height="4.5" rx="2.25" fill="url(#{gid})"/>"#,
            n(sx0),
            n(cy - 2.25),
            n((sx1 - sx0).max(6.0))
        ));
        b.push_str(&text(w - m, cy + 5.5, 16.0, 600, white, &deg(d.temp), r#"text-anchor="end""#));
    }
    WidgetSvg { defs, body: b }
}
