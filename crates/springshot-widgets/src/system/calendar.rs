//! Calendar: date + events, with a month grid from medium up.

use super::util::*;
use serde_json::Value;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

struct Event {
    title: String,
    time: String,
    color: String,
}

fn events(params: &Value, ctx: &WidgetCtx) -> Vec<Event> {
    let palette = ["blue", "red", "green", "orange", "purple"];
    p_arr(params, "events")
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let (title, time, col) = match e {
                Value::String(s) => (s.clone(), String::new(), None),
                Value::Object(_) => {
                    let title = p_str(e, "title").or(p_str(e, "name"))?.to_string();
                    let time = match (p_str(e, "time"), p_str(e, "start"), p_str(e, "end")) {
                        (Some(t), _, _) => t.to_string(),
                        (None, Some(s), Some(en)) => format!("{} – {}", s, en),
                        (None, Some(s), None) => s.to_string(),
                        _ => "all-day".to_string(),
                    };
                    (title, time, p_str(e, "color"))
                }
                _ => return None,
            };
            let default = color(Some(palette[i % palette.len()]), "#007AFF", is_dark(ctx));
            Some(Event { title, time, color: color(col, &default, is_dark(ctx)) })
        })
        .collect()
}

/// Believable day used when the scene does not mention `events` at all.
fn sample(ctx: &WidgetCtx) -> Vec<Event> {
    [("Team standup", "10:00 – 10:30 AM", "blue"), ("Lunch with Sam", "12:30 – 1:30 PM", "green"), ("Dentist", "4:00 – 4:45 PM", "orange")]
        .iter()
        .map(|(t, time, c)| Event { title: t.to_string(), time: time.to_string(), color: color(Some(c), "#007AFF", is_dark(ctx)) })
        .collect()
}

/// Weekday caption + day number; returns the y where content continues.
fn header(b: &mut String, ctx: &WidgetCtx, x: f32) -> f32 {
    let wd = WEEKDAYS[ctx.now.weekday() as usize].to_uppercase();
    b.push_str(&text(x, 27.5, 11.0, 600, red(ctx), &wd, r#"letter-spacing="0.1""#));
    b.push_str(&text(x - 1.5, 61.0, 34.0, 400, label(ctx), &ctx.now.day.to_string(), ""));
    70.0
}

fn event_rows(b: &mut String, ctx: &WidgetCtx, evs: &[Event], x: f32, y: f32, max_w: f32, max_h: f32) {
    if evs.is_empty() {
        b.push_str(&text(x, y + 16.0, 13.0, 500, secondary(ctx), "No events today", ""));
        return;
    }
    let row = 33.0;
    let fits = ((max_h + 4.0) / row).floor().max(1.0) as usize;
    for (i, e) in evs.iter().take(fits).enumerate() {
        let top = y + 3.0 + i as f32 * row;
        b.push_str(&format!(
            r#"<rect x="{}" y="{}" width="3.5" height="28" rx="1.75" fill="{}"/>"#,
            n(x),
            n(top),
            e.color
        ));
        b.push_str(&text(x + 9.0, top + 11.5, 12.5, 600, label(ctx), &fit(&e.title, 12.5, 600, max_w - 9.0), ""));
        b.push_str(&text(x + 9.0, top + 25.5, 11.5, 400, secondary(ctx), &fit(&e.time, 11.5, 400, max_w - 9.0), ""));
    }
}

/// Month grid in the box (x, y, w, h).
fn month_grid(b: &mut String, ctx: &WidgetCtx, params: &Value, x: f32, y: f32, w: f32, h: f32) {
    let now = ctx.now;
    let monday_first = matches!(p_str(params, "weekStart"), Some("monday") | Some("mon"));
    let letters: [&str; 7] = if monday_first { ["M", "T", "W", "T", "F", "S", "S"] } else { ["S", "M", "T", "W", "T", "F", "S"] };
    // Weekday (0 = Monday) of the 1st of the month.
    let first_wd = (now.weekday() + 7 * 6 - (now.day - 1) % 7) % 7;
    let lead = if monday_first { first_wd } else { (first_wd + 1) % 7 };
    let dim = now.days_in_month();
    let weeks = ((lead + dim) as f32 / 7.0).ceil();
    let col = w / 7.0;
    b.push_str(&text(
        x + col / 2.0 - 3.5,
        y + 11.5,
        11.0,
        600,
        red(ctx),
        &MONTHS[(now.month as usize - 1) % 12].to_uppercase(),
        r#"letter-spacing="0.1""#,
    ));
    let head_y = y + 28.0;
    let row = ((h - 36.0) / weeks).min(19.0);
    let fs = (row * 0.66).clamp(9.5, 12.0);
    for (i, l) in letters.iter().enumerate() {
        let weekend = if monday_first { i >= 5 } else { i == 0 || i == 6 };
        b.push_str(&text(
            x + col * (i as f32 + 0.5),
            head_y,
            fs - 0.5,
            600,
            if weekend { secondary(ctx) } else { label(ctx) },
            l,
            if weekend { r#"text-anchor="middle" opacity="0.75""# } else { r#"text-anchor="middle""# },
        ));
    }
    for d in 1..=dim {
        let idx = lead + d - 1;
        let (c, r) = (idx % 7, idx / 7);
        let cx = x + col * (c as f32 + 0.5);
        let cy = head_y + 6.0 + row * (r as f32 + 0.5);
        let weekend = if monday_first { c >= 5 } else { c == 0 || c == 6 };
        let today = d == now.day;
        if today {
            b.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#,
                n(cx),
                n(cy),
                n((row * 0.5).min(col * 0.5).min(9.5)),
                red(ctx)
            ));
        }
        let fill = if today { "#FFFFFF" } else if weekend { secondary(ctx) } else { label(ctx) };
        b.push_str(&text(cx, cy + fs * 0.36, fs, if today { 700 } else { 500 }, fill, &d.to_string(), r#"text-anchor="middle""#));
    }
}

pub fn render(params: &Value, ctx: &WidgetCtx) -> WidgetSvg {
    let (w, h) = (ctx.width, ctx.height);
    let m = 16.0;
    // Absent key: sample day. Explicit `[]`: the empty state.
    let evs = if matches!(params.get("events"), None | Some(Value::Null)) { sample(ctx) } else { events(params, ctx) };
    let mut b = bg(ctx, card(ctx));
    match ctx.family {
        WidgetFamily::Small => {
            let y = header(&mut b, ctx, m);
            event_rows(&mut b, ctx, &evs, m, y, w - 2.0 * m, h - y - 12.0);
        }
        WidgetFamily::Medium => {
            let half = (w / 2.0).floor();
            let y = header(&mut b, ctx, m);
            event_rows(&mut b, ctx, &evs, m, y, half - m - 8.0, h - y - 12.0);
            month_grid(&mut b, ctx, params, half + 4.0, 16.0, w - half - 4.0 - 12.0, h - 16.0 - 10.0);
        }
        WidgetFamily::Large => {
            let half = (w / 2.0).floor();
            let top = 158.0f32.min(h * 0.46);
            header(&mut b, ctx, m);
            let month = format!("{} {}", MONTHS[(ctx.now.month as usize - 1) % 12], ctx.now.year);
            b.push_str(&text(m, 84.0, 13.0, 500, secondary(ctx), &month, ""));
            month_grid(&mut b, ctx, params, half + 4.0, 16.0, w - half - 4.0 - 12.0, top - 16.0 - 10.0);
            b.push_str(&format!(
                r#"<rect x="{}" y="{}" width="{}" height="0.5" fill="{}"/>"#,
                n(m),
                n(top + 4.0),
                n(w - 2.0 * m),
                separator(ctx)
            ));
            let y0 = top + 16.0;
            if evs.is_empty() {
                b.push_str(&text(m, y0 + 14.0, 13.0, 500, secondary(ctx), "No events today", ""));
            } else {
                // The last row only needs its 35 pt bar, not a whole pitch.
                let fits = ((((h - y0 - 8.0 - 35.0) / 44.0).floor().max(0.0) as usize) + 1).min(evs.len());
                // A full list spreads so it ends 14 pt above the bottom edge.
                let row = if fits > 1 && fits < evs.len() { ((h - y0 - 14.0 - 35.0) / (fits as f32 - 1.0)).clamp(44.0, 50.0) } else { 44.0 };
                for (i, e) in evs.iter().take(fits).enumerate() {
                    let ty = y0 + i as f32 * row;
                    b.push_str(&format!(
                        r#"<rect x="{}" y="{}" width="4" height="35" rx="2" fill="{}"/>"#,
                        n(m),
                        n(ty),
                        e.color
                    ));
                    b.push_str(&text(m + 11.0, ty + 14.5, 15.0, 600, label(ctx), &fit(&e.title, 15.0, 600, w - 2.0 * m - 11.0), ""));
                    b.push_str(&text(m + 11.0, ty + 31.5, 13.0, 400, secondary(ctx), &fit(&e.time, 13.0, 400, w - 2.0 * m - 11.0), ""));
                }
            }
        }
    }
    WidgetSvg { defs: String::new(), body: b }
}
