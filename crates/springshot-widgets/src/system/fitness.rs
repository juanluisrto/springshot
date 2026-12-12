//! Fitness: Move / Exercise / Stand rings on black.

use super::util::*;
use serde_json::Value;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

struct Stat {
    name: &'static str,
    unit: &'static str,
    value: f64,
    goal: f64,
    color: &'static str,
}

fn stat(params: &Value, key: &'static str, name: &'static str, unit: &'static str, dv: f64, dg: f64, color: &'static str) -> Stat {
    let (value, goal) = match params.get(key) {
        Some(Value::Object(_)) => {
            let o = &params[key];
            (p_num(o, "value").unwrap_or(dv), p_num(o, "goal").unwrap_or(dg))
        }
        Some(Value::Array(a)) => (
            a.first().and_then(val_num).unwrap_or(dv),
            a.get(1).and_then(val_num).unwrap_or(dg),
        ),
        Some(v) => (val_num(v).unwrap_or(dv), p_num(params, &format!("{key}Goal")).unwrap_or(dg)),
        None => (dv, dg),
    };
    Stat { name, unit, value: value.max(0.0), goal: goal.max(1.0), color }
}

fn rings(b: &mut String, stats: &[Stat; 3], cx: f32, cy: f32, r: f32) {
    let gap = (r * 0.03).max(1.0);
    let sw = (r - 2.0 * gap) * 0.24;
    for (i, s) in stats.iter().enumerate() {
        let rr = r - sw / 2.0 - i as f32 * (sw + gap);
        b.push_str(&format!(
            r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="{}" opacity="0.22"/>"#,
            n(cx),
            n(cy),
            n(rr),
            s.color,
            n(sw)
        ));
        let p = (s.value / s.goal) as f32;
        if p >= 0.999 {
            b.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="{}"/>"#,
                n(cx),
                n(cy),
                n(rr),
                s.color,
                n(sw)
            ));
        } else {
            b.push_str(&format!(
                r#"<path d="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round"/>"#,
                arc(cx, cy, rr, 0.0, (p * 360.0).max(0.5)),
                s.color,
                n(sw)
            ));
        }
    }
}

/// `320/500` + small unit, left-aligned at x.
fn figure(b: &mut String, s: &Stat, x: f32, y: f32, size: f32) {
    let main = format!("{}/{}", whole(s.value), whole(s.goal));
    b.push_str(&format!(
        r#"<text x="{}" y="{}" font-family="{}" font-weight="600" fill="{}"><tspan font-size="{}">{}</tspan><tspan font-size="{}" dx="0.5">{}</tspan></text>"#,
        n(x),
        n(y),
        springshot_kit::UI_ROUNDED,
        s.color,
        n(size),
        main,
        n(size * 0.66),
        s.unit
    ));
}

pub fn render(params: &Value, ctx: &WidgetCtx) -> WidgetSvg {
    let (w, h) = (ctx.width, ctx.height);
    let m = 16.0;
    let stats = [
        stat(params, "move", "Move", "KCAL", 320.0, 500.0, "#FA114F"),
        stat(params, "exercise", "Exercise", "MIN", 18.0, 30.0, "#A6FF00"),
        stat(params, "stand", "Stand", "HRS", 7.0, 12.0, "#00E5F2"),
    ];
    let mut b = bg(ctx, "#000000");
    match ctx.family {
        WidgetFamily::Small => {
            let r = (h * 0.215).min(36.0);
            rings(&mut b, &stats, m + r, m - 1.0 + r, r);
            let size = 16.5;
            for (i, s) in stats.iter().enumerate() {
                figure(&mut b, s, m, h - 15.0 - (2 - i) as f32 * 19.0, size);
            }
        }
        WidgetFamily::Medium => {
            let r = (h - 2.0 * m) / 2.0;
            rings(&mut b, &stats, m + r, h / 2.0, r);
            let x = m + 2.0 * r + 22.0;
            let row = (h - 2.0 * m + 4.0) / 3.0;
            for (i, s) in stats.iter().enumerate() {
                let y = m - 2.0 + row * i as f32;
                b.push_str(&text(x, y + 13.0, 13.0, 500, "#FFFFFF", s.name, ""));
                figure(&mut b, s, x, y + 35.0, 22.0);
            }
        }
        WidgetFamily::Large => {
            let r = ((h - 2.0 * m - 78.0) / 2.0).min((w - 2.0 * m) / 2.0);
            rings(&mut b, &stats, w / 2.0, m + 4.0 + r, r);
            let col = (w - 2.0 * m) / 3.0;
            for (i, s) in stats.iter().enumerate() {
                let x = m + col * i as f32 + 4.0;
                b.push_str(&text(x, h - 47.0, 13.0, 500, "#FFFFFF", s.name, ""));
                let size = 20.0f32.min((col - 10.0) / (0.62 * 7.0 + 0.66 * 0.7 * 4.0) * 0.98);
                figure(&mut b, s, x, h - 23.0, size);
            }
        }
    }
    WidgetSvg { defs: String::new(), body: b }
}
