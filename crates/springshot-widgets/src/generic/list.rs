//! "list": a title and rows with a leading circle / check / dot and an
//! optional trailing value.

use super::symbols;
use super::util::*;
use serde_json::{json, Value};
use springshot_kit::shapes::num;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

fn demo() -> Value {
    json!({
        "title": "Today", "tint": "orange", "count": 5,
        "rows": [
            {"text": "Morning run", "done": true, "value": "7:00"},
            {"text": "Call mum", "value": "10:30"},
            {"text": "Buy oat milk"},
            {"text": "Book flights", "value": "Fri"},
            {"text": "Water the plants"},
            {"text": "Send invoice", "value": "Mon"},
            {"text": "Renew passport"},
            {"text": "Plan the weekend"},
            {"text": "Read 20 pages", "done": true},
            {"text": "Backup photos"}
        ]
    })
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
        return Err("list: params must be an object".into());
    }
    let th = Theme::of(ctx);
    let tint = Tint::from_params(p, "blue", &th);
    let (w, h) = (ctx.width, ctx.height);
    let m = MARGIN;
    let mut o = th.background(ctx);

    // Header: title in the tint, count on the right.
    let title_color = if th.dark { &tint.fill } else { &tint.symbol };
    let mut tx = m;
    let mut top = m;
    let has_title = pstr(p, "title").is_some();
    if has_title || p.get("symbol").is_some() || p.get("count").is_some() {
        if let Some(s) = symbols::from_params(p, m, m - 0.5, 15.0, title_color) {
            o.push_str(&s);
            tx += 20.0;
        }
        let count = disp(p.get("count"));
        let cw = count.as_ref().map(|c| tw(c, 15.0, 700) + 8.0).unwrap_or(0.0);
        if let Some(t) = pstr(p, "title") {
            let t = ellipsize(t, w - m - tx - cw, 15.0, 700);
            o.push_str(&text(tx, m + 12.0, 15.0, 700, title_color, "start", -0.2, &t));
        }
        if let Some(c) = &count {
            o.push_str(&text(w - m, m + 12.0, 15.0, 700, th.primary, "end", -0.2, c));
        }
        top = m + 23.0;
    }

    let empty = Vec::new();
    let rows = p.get("rows").or_else(|| p.get("items")).and_then(Value::as_array).unwrap_or(&empty);
    // Only rows that have something to show.
    let row_text = |row: &Value| disp(row.get("text").or_else(|| row.get("label")).or_else(|| row.get("title")));
    let rows: Vec<&Value> = rows
        .iter()
        .filter(|row| match row {
            Value::String(s) => !s.trim().is_empty(),
            Value::Object(_) => row_text(row).is_some() || disp(row.get("value")).is_some(),
            _ => false,
        })
        .collect();
    let default_style = pstr(p, "style").unwrap_or("circle").to_ascii_lowercase();
    let large = ctx.family == WidgetFamily::Large;
    let fs = if large { 14.0 } else { 13.0 };
    let avail = h - m + 5.0 - top;
    let per_col = ((avail / if large { 27.0 } else { 21.6 }).floor() as usize).max(1);
    let pitch = (avail / per_col as f32).min(30.0);
    let two_col = ctx.family == WidgetFamily::Medium && rows.len() > per_col && p.get("columns").and_then(as_num) != Some(1.0);
    let cols = if two_col { 2 } else { 1 };
    let col_gap = 14.0;
    let col_w = (w - 2.0 * m - col_gap * (cols as f32 - 1.0)) / cols as f32;

    if rows.is_empty() {
        let msg = pstr(p, "empty").unwrap_or("Nothing to do");
        o.push_str(&text(m, top + 14.0, 13.0, 400, th.secondary, "start", 0.0, msg));
    }

    // Two columns are balanced rather than filled column by column.
    let shown = rows.len().min(per_col * cols);
    let per = if two_col { shown.div_ceil(2).max(1) } else { per_col };
    for (i, row) in rows.iter().copied().take(shown).enumerate() {
        let c = i / per;
        let r = i % per;
        let x0 = m + c as f32 * (col_w + col_gap);
        let x1 = x0 + col_w;
        let cy = top + r as f32 * pitch + pitch / 2.0;
        let (label, value, done) = match row {
            Value::String(s) => (s.clone(), None, false),
            _ => (
                row_text(row).unwrap_or_default(),
                disp(row.get("value")),
                row.get("done").and_then(Value::as_bool).unwrap_or(false),
            ),
        };
        let style = pstr(row, "style").map(|s| s.to_ascii_lowercase()).unwrap_or_else(|| default_style.clone());
        let color = row.get("color").or_else(|| row.get("dot")).map(|c| tint.shade(c)).unwrap_or_else(|| tint.fill.clone());
        let d = if large { 16.0 } else { 14.5 };
        let mut lx = x0 + d + 7.0;
        match style.as_str() {
            "none" => lx = x0,
            "dot" => {
                o.push_str(&format!(r#"<circle cx="{}" cy="{}" r="4" fill="{}"/>"#, num(x0 + 4.5), num(cy), color));
                lx = x0 + 16.0;
            }
            _ => {
                let check = style == "check" || done;
                if done || (style == "check" && row.get("done").is_none()) {
                    o.push_str(&format!(r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#, num(x0 + d / 2.0), num(cy), num(d / 2.0), color));
                    if check {
                        let g = d * 0.72;
                        if let Some(s) = symbols::draw("check", x0 + (d - g) / 2.0, cy - g / 2.0, g, "#FFFFFF") {
                            o.push_str(&s);
                        }
                    }
                } else {
                    o.push_str(&format!(
                        r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="1.4"/>"#,
                        num(x0 + d / 2.0),
                        num(cy),
                        num(d / 2.0 - 0.7),
                        th.tertiary
                    ));
                }
            }
        }
        // The value never takes more than about half the row (all of it
        // only when there is no label).
        let value_share = if label.is_empty() { 1.0 } else { 0.45 };
        let value = value.map(|v| ellipsize(&v, (x1 - lx) * value_share, fs - 1.0, 400)).filter(|v| !v.is_empty());
        let vw = value.as_ref().map(|v| tw(v, fs - 1.0, 400) + 5.0).unwrap_or(0.0);
        let label = ellipsize(&label, x1 - lx - vw, fs, 400);
        o.push_str(&text(lx, cy + fs * 0.35, fs, 400, if done { th.secondary } else { th.primary }, "start", -0.1, &label));
        if let Some(v) = &value {
            o.push_str(&text(x1, cy + fs * 0.35, fs - 1.0, 400, th.secondary, "end", 0.0, v));
        }
        let last_in_col = r + 1 == per || i + 1 == shown;
        if !last_in_col {
            o.push_str(&format!(
                r#"<rect x="{}" y="{}" width="{}" height="0.5" fill="{}"/>"#,
                num(lx),
                num(cy + pitch / 2.0 - 0.25),
                num(x1 - lx),
                th.separator
            ));
        }
    }

    Ok(WidgetSvg { defs: String::new(), body: o })
}
