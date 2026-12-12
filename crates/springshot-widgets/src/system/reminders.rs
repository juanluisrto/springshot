//! Reminders: a list with open-circle bullets.

use super::util::*;
use serde_json::Value;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

fn items(params: &Value) -> Vec<String> {
    if params.get("items").is_none() {
        return ["Pick up dry cleaning", "Call the dentist", "Renew passport", "Book flights", "Water the plants", "Send invoice"]
            .iter()
            .map(|s| s.to_string())
            .collect();
    }
    p_arr(params, "items")
        .iter()
        .filter_map(|v| match v {
            Value::String(s) => Some(s.clone()),
            Value::Object(_) => {
                if p_bool(v, "done").unwrap_or(false) {
                    None
                } else {
                    p_str(v, "title").map(|s| s.to_string())
                }
            }
            _ => None,
        })
        .collect()
}

fn list_icon(b: &mut String, cx: f32, cy: f32, r: f32, col: &str) {
    b.push_str(&format!(r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#, n(cx), n(cy), n(r), col));
    for i in -1..=1 {
        let y = cy + i as f32 * r * 0.36;
        b.push_str(&format!(
            r##"<circle cx="{}" cy="{}" r="{}" fill="#FFFFFF"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="#FFFFFF"/>"##,
            n(cx - r * 0.44),
            n(y),
            n(r * 0.095),
            n(cx - r * 0.24),
            n(y - r * 0.075),
            n(r * 0.74),
            n(r * 0.15),
            n(r * 0.075)
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn rows(b: &mut String, ctx: &WidgetCtx, its: &[String], x: f32, y: f32, w: f32, h: f32, row: f32, fs: f32) {
    if its.is_empty() {
        b.push_str(&text(x, y + fs + 4.0, fs, 400, secondary(ctx), "No Reminders", ""));
        return;
    }
    let fits = (h / row + 0.15).floor().max(1.0) as usize;
    let cr = (fs * 0.56).min(8.5);
    for (i, t) in its.iter().take(fits).enumerate() {
        let cy = y + row * (i as f32 + 0.5);
        b.push_str(&format!(
            r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="1.3"/>"#,
            n(x + cr + 0.5),
            n(cy),
            n(cr),
            pick(ctx, "#C4C4C7", "#5A5A5E")
        ));
        let tx = x + 2.0 * cr + 8.0;
        b.push_str(&text(tx, cy + fs * 0.36, fs, 400, label(ctx), &fit(t, fs, 400, x + w - tx), ""));
        if i + 1 < fits.min(its.len()) {
            b.push_str(&format!(
                r#"<rect x="{}" y="{}" width="{}" height="0.5" fill="{}"/>"#,
                n(tx),
                n(cy + row / 2.0 - 0.25),
                n(x + w - tx),
                separator(ctx)
            ));
        }
    }
}

pub fn render(params: &Value, ctx: &WidgetCtx) -> WidgetSvg {
    let (w, h) = (ctx.width, ctx.height);
    let m = 16.0;
    let its = items(params);
    let name = p_str(params, "list").unwrap_or("Reminders");
    let col = color(p_str(params, "color"), blue(ctx), is_dark(ctx));
    let count = p_num(params, "count").map(|c| c.max(0.0) as usize).unwrap_or(its.len());
    let mut b = bg(ctx, card(ctx));
    match ctx.family {
        WidgetFamily::Small => {
            list_icon(&mut b, m + 14.0, m + 14.0, 14.0, &col);
            b.push_str(&text_r(w - m, m + 24.5, 28.0, 700, label(ctx), &count.to_string(), r#"text-anchor="end""#));
            b.push_str(&text(m, 65.0, 15.0, 700, &col, &fit(name, 15.0, 700, w - 2.0 * m), ""));
            rows(&mut b, ctx, &its, m, 74.0, w - 2.0 * m, h - 74.0 - 10.0, 24.0, 13.0);
        }
        WidgetFamily::Medium => {
            let left = (w * 0.34).round();
            list_icon(&mut b, m + 14.0, m + 14.0, 14.0, &col);
            b.push_str(&text_r(m - 1.0, h - 39.0, 34.0, 700, label(ctx), &count.to_string(), ""));
            b.push_str(&text(m, h - 18.0, 15.0, 700, &col, &fit(name, 15.0, 700, left - m - 6.0), ""));
            let row = (h - 20.0) / 4.0;
            rows(&mut b, ctx, &its, left, 10.0, w - left - m, h - 20.0, row, 14.0);
        }
        WidgetFamily::Large => {
            list_icon(&mut b, m + 16.0, m + 16.0, 16.0, &col);
            b.push_str(&text_r(w - m, m + 28.0, 32.0, 700, label(ctx), &count.to_string(), r#"text-anchor="end""#));
            b.push_str(&text(m, 78.0, 20.0, 700, &col, &fit(name, 20.0, 700, w - 2.0 * m), ""));
            rows(&mut b, ctx, &its, m, 92.0, w - 2.0 * m, h - 92.0 - 10.0, 36.0, 15.0);
        }
    }
    WidgetSvg { defs: String::new(), body: b }
}
