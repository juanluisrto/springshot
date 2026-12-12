//! "ring": one to three concentric progress rings with a centre value and a
//! legend.

use super::util::*;
use serde_json::{json, Value};
use springshot_kit::shapes::{esc, num};
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

fn demo() -> Value {
    json!({
        "title": "Activity", "symbol": "flame",
        "rings": [
            {"label": "Move", "value": 420, "goal": 600, "unit": "kcal", "tint": "red"},
            {"label": "Exercise", "value": 24, "goal": 30, "unit": "min", "tint": "green"},
            {"label": "Stand", "value": 9, "goal": 12, "unit": "hr", "tint": "teal"}
        ]
    })
}

struct Ring {
    label: String,
    value: Option<String>,
    goal: Option<String>,
    unit: Option<String>,
    frac: f32,
    tint: Tint,
}

pub fn render(p: &Value, ctx: &WidgetCtx) -> Result<WidgetSvg, String> {
    let demo_params;
    let p = if is_empty(p) {
        demo_params = demo();
        &demo_params
    } else {
        p
    };
    if !p.is_object() {
        return Err("ring: params must be an object".into());
    }
    let th = Theme::of(ctx);
    let base_tint = Tint::from_params(p, "green", &th);
    let (w, h) = (ctx.width, ctx.height);
    let m = MARGIN;
    let mut o = th.background(ctx);

    let single = [p.clone()];
    let src: &[Value] = match p.get("rings").and_then(Value::as_array) {
        Some(a) if !a.is_empty() => a,
        _ => &single,
    };
    let fallback = ["green", "blue", "pink"];
    let rings: Vec<Ring> = src
        .iter()
        .take(3)
        .enumerate()
        .map(|(i, r)| {
            let frac = pnum(r, "progress").or_else(|| match (pnum(r, "value"), pnum(r, "goal")) {
                (Some(v), Some(g)) if g > 0.0 => Some(v / g),
                _ => None,
            });
            let own = r.get("tint").or_else(|| r.get("color"));
            let tint = if own.is_some() || src.len() > 1 {
                Tint::from_value(own, fallback[i % 3], &th)
            } else {
                Tint::new(base_tint.base, &th)
            };
            Ring {
                label: pstr(r, "label").unwrap_or("").to_string(),
                value: disp(r.get("value")),
                goal: disp(r.get("goal")),
                unit: pstr(r, "unit").map(str::to_string),
                frac: frac.unwrap_or(0.0).clamp(0.0, 1.0),
                tint,
            }
        })
        .collect();
    let n = rings.len();

    // Centre text: explicit, else the single ring's percentage.
    let centre = p.get("center").or_else(|| p.get("centre"));
    let (cv, cl) = match centre {
        Some(Value::Object(_)) => {
            let c = centre.unwrap();
            (disp(c.get("value")), pstr(c, "label").map(str::to_string))
        }
        Some(v) => (disp(Some(v)), None),
        None if n == 1 => (Some(format!("{}%", (rings[0].frac * 100.0).round() as i32)), None),
        None => (None, None),
    };

    let draw_rings = |o: &mut String, cx: f32, cy: f32, d: f32| {
        let sw = match n {
            1 => d * 0.105,
            2 => d * 0.10,
            _ => d * 0.094,
        };
        let gap = (sw * 0.16).max(1.2);
        for (i, r) in rings.iter().enumerate() {
            let rad = d / 2.0 - sw / 2.0 - i as f32 * (sw + gap);
            if rad <= sw / 2.0 {
                break;
            }
            let circ = 2.0 * std::f32::consts::PI * rad;
            o.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="{}"/>"#,
                num(cx),
                num(cy),
                num(rad),
                r.tint.track,
                num(sw)
            ));
            if r.frac > 0.003 {
                o.push_str(&format!(
                    r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-dasharray="{} {}" transform="rotate(-90 {} {})"/>"#,
                    num(cx),
                    num(cy),
                    num(rad),
                    r.tint.fill,
                    num(sw),
                    num(circ * r.frac.min(0.9999)),
                    num(circ),
                    num(cx),
                    num(cy)
                ));
            }
        }
        let inner = d - 2.0 * (n as f32 * (sw + gap));
        if let Some(v) = &cv {
            if inner >= 26.0 {
                let mut fs = (inner * 0.36).min(40.0);
                let est = tw(v, fs, 700);
                if est > inner * 0.8 {
                    fs *= inner * 0.8 / est;
                }
                let has_label = cl.is_some() && inner >= 50.0;
                let base = cy + fs * 0.36 - if has_label { fs * 0.2 } else { 0.0 };
                o.push_str(&text(cx, base, fs, 700, th.primary, "middle", -fs * 0.02, v));
                if has_label {
                    let ls = (fs * 0.42).clamp(8.5, 13.0);
                    o.push_str(&text(cx, base + ls * 1.35, ls, 600, th.secondary, "middle", 0.2, cl.as_deref().unwrap_or("")));
                }
            }
        }
    };

    let legend_value = |r: &Ring| -> Option<(String, String)> {
        let v = r.value.clone().or_else(|| Some(format!("{}%", (r.frac * 100.0).round() as i32)))?;
        let mut tail = String::new();
        if let Some(g) = &r.goal {
            tail.push_str(&format!("/{g}"));
        }
        if let Some(u) = &r.unit {
            tail.push_str(&format!(" {}", u.to_uppercase()));
        }
        Some((v, tail))
    };
    let value_w = |v: &str, tail: &str, fs: f32| tw(v, fs, 600) + tw(tail, fs * 0.68, 600) * 1.06;
    // One value size for the whole legend: the smallest any ring needs.
    let common_size = |fs: f32, max_w: f32, floor: f32| -> f32 {
        rings
            .iter()
            .filter_map(&legend_value)
            .map(|(v, tail)| {
                // Re-measure after scaling: the estimate is not linear in size.
                let mut f = fs;
                for _ in 0..3 {
                    let est = value_w(&v, &tail, f);
                    if est <= max_w {
                        break;
                    }
                    f *= max_w / est * 0.995;
                }
                f
            })
            .fold(fs, f32::min)
            .max(floor)
    };
    let value_text = |x: f32, y: f32, fs: f32, max_w: f32, anchor: &str, r: &Ring| -> String {
        let Some((v, mut tail)) = legend_value(r) else { return String::new() };
        if value_w(&v, &tail, fs) > max_w {
            // Still too wide at the common size: drop the unit, then shrink.
            tail = r.goal.as_ref().map(|g| format!("/{g}")).unwrap_or_default();
        }
        let est = value_w(&v, &tail, fs);
        let fs = if est > max_w { fs * max_w / est } else { fs };
        let a = if anchor == "start" { String::new() } else { format!(r#" text-anchor="{anchor}""#) };
        format!(
            r#"<text x="{}" y="{}" font-family="{}" font-size="{}" font-weight="600" fill="{}" letter-spacing="-0.2"{}>{}<tspan font-size="{}" letter-spacing="0.2">{}</tspan></text>"#,
            num(x),
            num(y),
            font_for(fs),
            num(fs),
            if th.dark { &r.tint.fill } else { &r.tint.symbol },
            a,
            esc(&v),
            num(fs * 0.68),
            esc(&tail)
        )
    };

    match ctx.family {
        WidgetFamily::Small => {
            let hb = header(&mut o, p, m, m, w - 2.0 * m, &base_tint.symbol, th.secondary, 1.0);
            let top = if hb > m { hb + 9.0 } else { m };
            let d = (h - m - top).min(w - 2.0 * m);
            draw_rings(&mut o, w / 2.0, top + d / 2.0, d);
        }
        WidgetFamily::Medium => {
            let d = h - 2.0 * m;
            draw_rings(&mut o, m + d / 2.0, h / 2.0, d);
            let lx = m + d + 20.0;
            let hb = header(&mut o, p, lx, m, w - m - lx, &base_tint.symbol, th.secondary, 1.0);
            let top = if hb > m { hb + 6.0 } else { m };
            let row_h = ((h - m - top) / n.max(1) as f32).min(40.0);
            let top = top + ((h - m - top) - row_h * n as f32) / 2.0;
            let compact = row_h < 30.0;
            let room = if compact { w - m - lx - 70.0 } else { w - m - lx };
            let vfs = common_size(if compact { 15.0 } else { 17.0 }, room, 12.0);
            for (i, r) in rings.iter().enumerate() {
                let y = top + i as f32 * row_h;
                if compact {
                    let cy = y + row_h / 2.0;
                    o.push_str(&format!(r#"<circle cx="{}" cy="{}" r="4" fill="{}"/>"#, num(lx + 4.0), num(cy), r.tint.fill));
                    let label = ellipsize(&r.label, 70.0 - 15.0 - 6.0, 13.0, 500);
                    o.push_str(&text(lx + 15.0, cy + 4.5, 13.0, 500, th.primary, "start", -0.1, &label));
                    o.push_str(&value_text(w - m, cy + 5.0, vfs, room, "end", r));
                } else {
                    let label = ellipsize(&r.label, room, 11.0, 500);
                    o.push_str(&text(lx, y + row_h / 2.0 - 4.5, 11.0, 500, th.secondary, "start", 0.1, &label));
                    o.push_str(&value_text(lx, y + row_h / 2.0 + 12.5, vfs, room, "start", r));
                }
            }
        }
        WidgetFamily::Large => {
            let hb = header(&mut o, p, m, m, w - 2.0 * m, &base_tint.symbol, th.secondary, 1.0);
            let top = if hb > m { hb + 12.0 } else { m };
            let legend_h = 58.0;
            let d = (h - m - top - legend_h - 14.0).min(w - 2.0 * m);
            draw_rings(&mut o, w / 2.0, top + d / 2.0, d);
            let ly = h - m - legend_h + 8.0;
            let col_w = (w - 2.0 * m) / n.max(1) as f32;
            let vfs = common_size(20.0, col_w - 12.0, 13.0);
            for (i, r) in rings.iter().enumerate() {
                let x = m + i as f32 * col_w;
                o.push_str(&format!(r#"<circle cx="{}" cy="{}" r="4" fill="{}"/>"#, num(x + 4.0), num(ly + 8.0), r.tint.fill));
                let label = ellipsize(&r.label, col_w - 13.0 - 8.0, 12.2, 500);
                o.push_str(&text(x + 13.0, ly + 12.0, 12.0, 500, th.secondary, "start", 0.1, &label));
                o.push_str(&value_text(x, ly + 38.0, vfs, col_w - 12.0, "start", r));
            }
        }
    }

    Ok(WidgetSvg { defs: String::new(), body: o })
}
