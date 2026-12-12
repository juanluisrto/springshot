//! Notes: folder card with a yellow header strip.

use super::util::*;
use serde_json::Value;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

struct Note {
    title: String,
    snippet: String,
    date: String,
}

fn notes(params: &Value, ctx: &WidgetCtx) -> Vec<Note> {
    let stamp = format!("{} {}", hm12(ctx.now.hour.saturating_sub(1), 12), ampm(ctx.now.hour.saturating_sub(1)));
    let one = |v: &Value, dt: &str, ds: &str, dd: &str| Note {
        title: p_str(v, "title").unwrap_or(dt).to_string(),
        snippet: p_str(v, "snippet").or(p_str(v, "text")).or(p_str(v, "body")).unwrap_or(ds).to_string(),
        date: p_str(v, "date").or(p_str(v, "time")).unwrap_or(dd).to_string(),
    };
    let listed = p_arr(params, "notes");
    if !listed.is_empty() {
        return listed.iter().map(|v| one(v, "New Note", "No additional text", &stamp)).collect();
    }
    let defaults = [
        ("Weekend trip", "Pack hiking boots, sunscreen and the good camera. Leave by 8 to beat traffic.", stamp.as_str()),
        ("Groceries", "Oat milk, eggs, sourdough, lemons, olive oil", "Yesterday"),
        ("Gift ideas", "Ceramic mug set, film camera, that cookbook", "Sunday"),
        ("Book list", "The Overstory, Piranesi, Tomorrow and Tomorrow", "Friday"),
        ("Apartment", "Measure the hallway before ordering shelves", "6/2/26"),
        ("Recipe: focaccia", "500 g flour, 400 g water, 10 g salt, overnight", "5/28/26"),
    ];
    let mut out: Vec<Note> = defaults.iter().map(|d| one(&Value::Null, d.0, d.1, d.2)).collect();
    if params.get("title").is_some() || params.get("snippet").is_some() {
        out[0] = one(params, defaults[0].0, defaults[0].1, defaults[0].2);
    }
    out
}

fn folder_glyph(x: f32, y: f32, s: f32, fill: &str) -> String {
    // 16 x 12.5 folder at scale s.
    format!(
        r#"<path transform="translate({} {}) scale({})" d="M0 2.2C0 1 .9 0 2.1 0h3.3c.6 0 1.1.2 1.5.7L8 1.9h5.9c1.2 0 2.1.9 2.1 2.1v6.4c0 1.2-.9 2.1-2.1 2.1H2.1C.9 12.5 0 11.6 0 10.4z" fill="{}"/>"#,
        n(x),
        n(y),
        n(s),
        fill
    )
}

pub fn render(params: &Value, ctx: &WidgetCtx) -> WidgetSvg {
    let (w, h) = (ctx.width, ctx.height);
    let m = 16.0;
    let ns = notes(params, ctx);
    let folder = p_str(params, "folder").unwrap_or("Notes");
    let id = format!("{}-notes-hd", ctx.id_prefix);
    let defs = format!(
        r##"<linearGradient id="{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFDF5C"/><stop offset="1" stop-color="#FFC91F"/></linearGradient>"##
    );
    let small = ctx.family == WidgetFamily::Small;
    let head = if small { 38.0 } else { 40.0 };
    let mut b = bg(ctx, card(ctx));
    b.push_str(&format!(r#"<rect width="{}" height="{}" fill="url(#{id})"/>"#, n(w), n(head)));
    let ink = "#4A3A00";
    b.push_str(&folder_glyph(m, head / 2.0 - 6.2, 1.0, ink));
    b.push_str(&text(m + 22.0, head / 2.0 + 5.3, 15.0, 700, ink, &fit(folder, 15.0, 700, w - 2.0 * m - 22.0), ""));
    let tw = w - 2.0 * m;
    if small {
        let nte = &ns[0];
        let title = wrap(&nte.title, 15.0, 600, tw, 2);
        let mut y = head + 22.0;
        for l in &title {
            b.push_str(&text(m, y, 15.0, 600, label(ctx), l, ""));
            y += 18.5;
        }
        let room = ((h - 30.0 - y + 14.0) / 16.5).floor().max(0.0) as usize;
        for l in wrap(&nte.snippet, 13.0, 400, tw, room) {
            b.push_str(&text(m, y - 1.0, 13.0, 400, secondary(ctx), &l, ""));
            y += 16.5;
        }
        b.push_str(&text(m, h - 14.0, 11.5, 500, secondary(ctx), &fit(&nte.date, 11.5, 500, tw), r#"opacity="0.85""#));
    } else {
        let avail = h - head - 6.0;
        let rows = if ctx.family == WidgetFamily::Medium { 2 } else { ((avail / 50.0).floor() as usize).max(1) };
        let row = avail / rows as f32;
        for (i, nte) in ns.iter().take(rows).enumerate() {
            let cy = head + 3.0 + row * (i as f32 + 0.5);
            if i > 0 {
                b.push_str(&format!(
                    r#"<rect x="{}" y="{}" width="{}" height="0.5" fill="{}"/>"#,
                    n(m),
                    n(cy - row / 2.0),
                    n(w - m),
                    separator(ctx)
                ));
            }
            b.push_str(&text(m, cy - 3.0, 15.0, 600, label(ctx), &fit(&nte.title, 15.0, 600, tw), ""));
            let dw = width(&nte.date, 13.0, 400) + 8.0;
            b.push_str(&text(m, cy + 15.0, 13.0, 400, label(ctx), &nte.date, r#"opacity="0.78""#));
            b.push_str(&text(m + dw, cy + 15.0, 13.0, 400, secondary(ctx), &fit(&nte.snippet, 13.0, 400, tw - dw - 6.0), ""));
        }
    }
    WidgetSvg { defs, body: b }
}
