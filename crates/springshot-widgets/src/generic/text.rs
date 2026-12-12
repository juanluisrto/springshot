//! "text": a quote or big-number card (eyebrow, big text, footnote) with an
//! optional solid or gradient background.

use super::util::*;
use serde_json::{json, Value};
use springshot_kit::shapes::{esc, num};
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

fn demo() -> Value {
    json!({
        "eyebrow": "Daily quote", "symbol": "star", "tint": "indigo",
        "text": "The secret of getting ahead is getting started.",
        "footnote": "Mark Twain"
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
        return Err("text: params must be an object".into());
    }
    let th = Theme::of(ctx);
    let tint = Tint::from_params(p, "blue", &th);
    let (w, h) = (ctx.width, ctx.height);
    let m = MARGIN;
    let mut defs = String::new();
    let mut o = String::new();

    // Background: colour, [c1, c2, ...], {gradient: [...], angle}, or "tint".
    let bg = p.get("background").or_else(|| p.get("gradient"));
    let mut stops: Vec<Rgb> = Vec::new();
    let mut angle = 135.0f32;
    match bg {
        Some(Value::String(s)) if s.eq_ignore_ascii_case("tint") => {
            stops = vec![tint.base.mix(Rgb::WHITE, 0.16), tint.base.mix(Rgb::BLACK, 0.18)];
        }
        Some(Value::String(s)) => stops.extend(Rgb::parse(s)),
        Some(Value::Array(a)) => stops = a.iter().filter_map(|c| c.as_str().and_then(Rgb::parse)).collect(),
        Some(o @ Value::Object(_)) => {
            if let Some(a) = o.get("gradient").or_else(|| o.get("colors")).and_then(Value::as_array) {
                stops = a.iter().filter_map(|c| c.as_str().and_then(Rgb::parse)).collect();
            } else if let Some(c) = pstr(o, "color").and_then(Rgb::parse) {
                stops.push(c);
            }
            angle = pnum(o, "angle").unwrap_or(angle);
        }
        _ => {}
    }
    let coloured = !stops.is_empty();
    let (fg, sub_op, sym_color): (String, f32, String) = if coloured {
        let avg = stops.iter().map(|c| c.luma()).sum::<f32>() / stops.len() as f32;
        let fg = if avg > 0.72 { "#0B0B0C".to_string() } else { "#FFFFFF".to_string() };
        (fg.clone(), 0.74, fg)
    } else {
        (th.primary.to_string(), 1.0, tint.symbol.clone())
    };
    let sub_color: String = if coloured { fg.clone() } else { th.secondary.to_string() };
    if stops.len() >= 2 {
        let id = format!("{}-bg", ctx.id_prefix);
        let a = angle.to_radians();
        let (dx, dy) = (a.sin() * 0.5, -a.cos() * 0.5);
        defs.push_str(&format!(
            r#"<linearGradient id="{id}" x1="{}" y1="{}" x2="{}" y2="{}">"#,
            num(0.5 - dx),
            num(0.5 - dy),
            num(0.5 + dx),
            num(0.5 + dy)
        ));
        for (i, c) in stops.iter().enumerate() {
            defs.push_str(&format!(r#"<stop offset="{}" stop-color="{}"/>"#, num(i as f32 / (stops.len() - 1) as f32), c.hex()));
        }
        defs.push_str("</linearGradient>");
        o.push_str(&format!(r#"<rect width="{}" height="{}" fill="url(#{id})"/>"#, num(w), num(h)));
    } else if let Some(c) = stops.first() {
        o.push_str(&format!(r#"<rect width="{}" height="{}" fill="{}"/>"#, num(w), num(h), c.hex()));
    } else {
        o.push_str(&th.background(ctx));
    }

    let centered = pstr(p, "align").map(|a| a.eq_ignore_ascii_case("center")).unwrap_or(false);
    let (ax, anchor) = if centered { (w / 2.0, "middle") } else { (m, "start") };
    let inner_w = w - 2.0 * m;

    let header_bottom = header(&mut o, p, m, m, inner_w, &sym_color, &sub_color, sub_op);
    let mut bottom = h - m;
    if let Some(f) = pstr(p, "footnote") {
        let f = ellipsize(f, inner_w, 12.0, 500);
        o.push_str(&text_op(ax, h - m - 2.0, 12.0, 500, &sub_color, anchor, 0.0, sub_op, &f));
        bottom = h - m - 18.0;
    }

    let body = disp(p.get("text").or_else(|| p.get("value"))).unwrap_or_default();
    if body.is_empty() {
        return Ok(WidgetSvg { defs, body: o });
    }
    let top = header_bottom + 6.0;
    let region = (bottom - top).max(10.0);
    let big = p.get("big").and_then(Value::as_bool).unwrap_or_else(|| body.chars().count() <= 7 && !body.contains(' '));

    if big {
        // One huge line hugging the footnote.
        let max_fs: f32 = match ctx.family {
            WidgetFamily::Small => 56.0,
            WidgetFamily::Medium => 64.0,
            WidgetFamily::Large => 96.0,
        };
        let unit = pstr(p, "unit");
        let mut fs = max_fs.min(region * 1.15);
        let width = |fs: f32| tw(&body, fs, 700) + unit.map(|u| fs * 0.12 + tw(u, fs * 0.4, 600)).unwrap_or(0.0);
        if width(fs) > inner_w {
            fs *= inner_w / width(fs);
        }
        let tail = unit
            .map(|u| {
                format!(
                    r#"<tspan dx="{}" font-size="{}" font-weight="600" fill-opacity="{}" letter-spacing="0">{}</tspan>"#,
                    num(fs * 0.1),
                    num(fs * 0.4),
                    num(if coloured { 0.8 } else { 0.55 }),
                    esc(u)
                )
            })
            .unwrap_or_default();
        let anchor_attr = if centered { r#" text-anchor="middle""# } else { "" };
        o.push_str(&format!(
            r#"<text x="{}" y="{}" font-family="{}" font-size="{}" font-weight="700" fill="{}" letter-spacing="{}"{}>{}{}</text>"#,
            num(if centered { ax } else { m - fs * 0.04 }),
            num(bottom - 4.0),
            font_for(fs),
            num(fs),
            fg,
            num(-fs * 0.02),
            anchor_attr,
            esc(&body),
            tail
        ));
        if let Some(c) = pstr(p, "caption") {
            let c = ellipsize(c, inner_w, 13.0, 500);
            let y = bottom - 4.0 - fs * 0.74 - 8.0;
            if y > header_bottom + 12.0 {
                o.push_str(&text_op(ax, y, 13.0, 500, &sub_color, anchor, 0.0, sub_op, &c));
            }
        }
    } else {
        let max_fs = match ctx.family {
            WidgetFamily::Small => 17.0,
            WidgetFamily::Medium => 20.0,
            WidgetFamily::Large => 28.0,
        };
        let weight = 600;
        let mut fs = max_fs;
        let mut lines;
        loop {
            lines = wrap(&body, inner_w, fs, weight);
            let fits = lines.len() as f32 * fs * 1.24 <= region && lines.iter().all(|l| tw(l, fs, weight) <= inner_w + 1.0);
            if fits || fs <= 10.5 {
                break;
            }
            fs -= 0.5;
        }
        let lh = fs * 1.24;
        let max_lines = ((region / lh).floor() as usize).max(1);
        if lines.len() > max_lines {
            lines.truncate(max_lines);
            if let Some(last) = lines.last_mut() {
                let cut = last.trim_end_matches(|c: char| c == '.' || c == ',' || c == ' ' || c == '\u{2026}');
                *last = ellipsize(&format!("{cut}\u{2026}"), inner_w, fs, weight);
            }
        }
        let block = lines.len() as f32 * lh;
        // Sit just above the footnote when there is one, else centre.
        let start = if p.get("footnote").is_some() { bottom - block } else { top + (region - block) / 2.0 };
        let start = start.max(top);
        for (i, l) in lines.iter().enumerate() {
            let y = start + i as f32 * lh + fs * 0.92;
            o.push_str(&text(ax, y, fs, weight, &fg, anchor, -fs * 0.012, l));
        }
    }

    Ok(WidgetSvg { defs, body: o })
}
