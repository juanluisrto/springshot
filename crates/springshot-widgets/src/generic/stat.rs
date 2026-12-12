//! "stat": a counter / tracker card (value over goal, progress, a week chart,
//! action buttons; large adds a heatmap and history rows).

use super::symbols;
use super::util::*;
use serde_json::{json, Value};
use springshot_kit::shapes::{esc, num};
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

fn demo(family: WidgetFamily) -> Value {
    match family {
        WidgetFamily::Small => json!({
            "title": "Water", "symbol": "drop", "tint": "blue", "value": 5, "goal": 8,
            "buttons": [{"type": "stepper", "label": "+1"}]
        }),
        WidgetFamily::Medium => json!({
            "title": "Pull-ups", "symbol": "pullup", "tint": "green", "value": 27, "goal": 50,
            "caption": "23 to go today",
            "chart": {"type": "bars", "days": [0, 26, 34, 50, 0, 42, 27]},
            "buttons": ["<", "+6", "+10", {"type": "stepper", "label": "+7"}]
        }),
        WidgetFamily::Large => json!({
            "title": "Pull-ups", "symbol": "pullup", "tint": "green", "value": 27, "goal": 50,
            "caption": "23 to go today",
            "chart": {"type": "bars", "days": [0, 26, 34, 50, 0, 42, 27]},
            "heatmap": true,
            "buttons": ["<", "+6", "+10", {"type": "stepper", "label": "+7"}]
        }),
    }
}

pub fn render(p: &Value, ctx: &WidgetCtx) -> Result<WidgetSvg, String> {
    let demo_params;
    let p = if is_empty(p) {
        demo_params = demo(ctx.family);
        &demo_params
    } else {
        p
    };
    if !p.is_object() {
        return Err("stat: params must be an object".into());
    }
    let th = Theme::of(ctx);
    let tint = Tint::from_params(p, "green", &th);
    let (w, h) = (ctx.width, ctx.height);
    let m = MARGIN;
    let fam = ctx.family;
    let mut o = th.background(ctx);
    let mut defs = String::new();

    // Buttons with nothing to show (null, {}, "") are skipped.
    let buttons: Vec<&Value> = p
        .get("buttons")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|b| match b {
                    Value::String(s) => !s.trim().is_empty(),
                    Value::Number(_) => true,
                    Value::Object(_) => {
                        ["label", "stepper", "symbol", "dot"].iter().any(|k| b.get(*k).is_some_and(|v| !v.is_null()))
                            || pstr(b, "type").is_some_and(|t| t.eq_ignore_ascii_case("back") || t.eq_ignore_ascii_case("stepper"))
                    }
                    _ => false,
                })
                .collect()
        })
        .unwrap_or_default();
    let has_btn = !buttons.is_empty();
    let btn_h = 32.0f32.min(h * 0.22);
    let btn_top = h - m - btn_h;
    let content_bottom = if has_btn { btn_top } else { h - m + 11.0 };

    let chart = p.get("chart").filter(|c| c.is_object());
    let heat = p.get("heatmap").filter(|v| !v.is_null() && v.as_bool() != Some(false));
    // History rows need a label or a value.
    let history: Vec<&Value> = p
        .get("history")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|r| match r {
                    Value::String(s) => !s.trim().is_empty(),
                    Value::Object(_) => ["label", "text", "value"].iter().any(|k| disp(r.get(*k)).is_some()),
                    _ => false,
                })
                .collect()
        })
        .unwrap_or_default();
    let history = Some(&history).filter(|a| !a.is_empty());
    let large = fam == WidgetFamily::Large;
    let extras = large && (heat.is_some() || history.is_some());
    let full_chart = large && chart.is_some() && !extras;
    let side_chart = chart.is_some() && !full_chart && fam != WidgetFamily::Small;
    // Large without heatmap/history: the top block grows to meet a full-width
    // chart of a sensible height, or fills the card when there is no chart.
    let plain_large = large && chart.is_none() && !extras;
    let full_label_base = if has_btn { content_bottom - 13.0 } else { h - m - 1.0 };
    let full_bottom = full_label_base - 14.0;
    let mut full_top = full_bottom;
    let top_bottom = if !large {
        content_bottom
    } else if let (true, Some(c)) = (full_chart, chart) {
        let min_tb = content_bottom.min(110.5);
        let region = (full_bottom - min_tb - 14.0).max(20.0);
        let chart_h = if is_squares(c) {
            let days = chart_days(c);
            let n = days.map(|d| d.len().min(14)).unwrap_or(7);
            let tallest = days
                .map(|d| d.iter().take(n).map(|v| v.as_array().map(|a| a.len()).or_else(|| as_num(v).map(|f| f.clamp(0.0, 99.0) as usize)).unwrap_or(1)).max().unwrap_or(1))
                .unwrap_or(2);
            let (sq, _, vgap, fit) = squares_geom(w - 2.0 * m, n, region, true);
            let rows = tallest.max(3).min(fit) as f32;
            rows * sq + (rows - 1.0) * vgap
        } else {
            region.min(120.0)
        };
        full_top = full_bottom - chart_h;
        (full_top - 14.0).max(min_tb)
    } else if extras {
        content_bottom.min(110.5)
    } else {
        content_bottom
    };

    let left_w = if side_chart { (w - 2.0 * m) * 0.477 } else { w - 2.0 * m };

    // Header.
    let header_bottom = header(&mut o, p, m, m, left_w, &tint.symbol, th.secondary, 1.0);

    // Value block, laid out upwards from `top_bottom`.
    let value = disp(p.get("value"));
    let goal = disp(p.get("goal"));
    let unit = pstr(p, "unit");
    let caption = pstr(p, "caption");
    let segments = p.get("segments").and_then(Value::as_array).filter(|a| !a.is_empty());
    let goal_num = pnum(p, "goal");
    let progress = pnum(p, "progress").or_else(|| match (pnum(p, "value"), goal_num) {
        (Some(v), Some(g)) if g > 0.0 => Some(v / g),
        _ => None,
    });
    let has_bar = progress.is_some() || segments.is_some();

    let mut y = top_bottom;
    if let Some(c) = caption {
        let base = y - 13.0;
        let cfs = if plain_large { 13.0 } else { 11.0 };
        let c = ellipsize(c, left_w, cfs + 0.3, 500);
        o.push_str(&text(m, base, cfs, 500, th.secondary, "start", 0.2, &c));
        y = base - 15.5 - (cfs - 11.0);
    } else {
        y -= 10.5;
    }
    if has_bar {
        let bar_h = if plain_large { 7.0 } else { 5.0 };
        let id = format!("{}-bar", ctx.id_prefix);
        progress_bar(&mut o, &mut defs, &id, m, y - bar_h, left_w, bar_h, progress.unwrap_or(0.0), segments, goal_num, &tint, &th);
        y -= bar_h + if plain_large { 27.0 } else if caption.is_some() { 16.0 } else { 20.0 };
    } else {
        y -= 4.0;
    }
    if let Some(v) = &value {
        let avail = y - header_bottom - 6.0;
        let max_fs = match (fam, has_btn) {
            _ if plain_large => 76.0,
            _ if full_chart => (avail * 0.75).clamp(34.0, 56.0),
            (WidgetFamily::Small, true) => 42.0,
            (WidgetFamily::Small, false) => 44.0,
            (_, true) => 34.0,
            (_, false) => 40.0,
        };
        let mut fs = (avail * 1.1).clamp(16.0, max_fs);
        let mut gs = (fs * 0.62).clamp(13.0, if fs > 44.0 { fs * 0.42 } else { 19.0 }).min(fs);
        let mut suffix = String::new();
        if let Some(g) = &goal {
            suffix.push_str(&format!("/ {g}"));
        }
        if let Some(u) = unit {
            if !suffix.is_empty() {
                suffix.push(' ');
            }
            suffix.push_str(u);
        }
        let est = tw(v, fs, 700) + if suffix.is_empty() { 0.0 } else { 6.0 + tw(&suffix, gs, 600) };
        if est > left_w {
            let k = left_w / est;
            fs *= k;
            gs *= k;
        }
        let tail = if suffix.is_empty() {
            String::new()
        } else {
            format!(
                r#"<tspan dx="{}" font-size="{}" font-weight="600" fill="{}" letter-spacing="0">{}</tspan>"#,
                num(fs * 0.17),
                num(gs),
                th.secondary,
                esc(&suffix)
            )
        };
        o.push_str(&format!(
            r#"<text x="{}" y="{}" font-family="{}" font-size="{}" font-weight="700" fill="{}" letter-spacing="{}">{}{}</text>"#,
            num(m - fs * 0.03),
            num(y),
            font_for(fs),
            num(fs),
            th.primary,
            num(-fs * 0.012),
            esc(v),
            tail
        ));
    }

    // Week chart.
    if let Some(c) = chart {
        if side_chart {
            let label_base = top_bottom - 12.5;
            draw_chart(&mut o, c, m + left_w + 16.0, w - m - 1.0, m, label_base - 13.5, label_base, &tint, &th, ctx, goal_num, false);
        } else if full_chart {
            draw_chart(&mut o, c, m, w - m, full_top, full_bottom, full_label_base, &tint, &th, ctx, goal_num, true);
        }
    }

    // Large: heatmap and/or history below the top block.
    if extras {
        let top = top_bottom + 10.0;
        let bottom = if has_btn { content_bottom - 12.0 } else { h - m };
        let span = bottom - top;
        match (heat, history) {
            (Some(hm), Some(rows)) => {
                // Three weeks of tiles; the history rows get the rest.
                let heat_h = (15.0 + 3.0 * 18.0 + 2.0 * 5.0f32).min(span * 0.6);
                let split = top + heat_h;
                draw_heatmap(&mut o, hm, m, w - m, top, split, &tint, &th, ctx, Some(3));
                draw_history(&mut o, rows, m, w - m, split + 8.0, bottom, &tint, &th);
            }
            (Some(hm), None) => draw_heatmap(&mut o, hm, m, w - m, top, bottom, &tint, &th, ctx, None),
            (None, Some(rows)) => draw_history(&mut o, rows, m, w - m, top, bottom, &tint, &th),
            _ => {}
        }
    }

    if has_btn {
        draw_buttons(&mut o, &buttons, m, btn_top, w - 2.0 * m, btn_h, &tint, fam == WidgetFamily::Small);
    }

    Ok(WidgetSvg { defs, body: o })
}

#[allow(clippy::too_many_arguments)]
fn progress_bar(
    o: &mut String,
    defs: &mut String,
    id: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    frac: f32,
    segments: Option<&Vec<Value>>,
    goal: Option<f32>,
    tint: &Tint,
    th: &Theme,
) {
    let r = h / 2.0;
    o.push_str(&rrect(x, y, w, h, r, &tint.track));
    match segments {
        None => {
            let f = frac.clamp(0.0, 1.0);
            if f > 0.0 {
                o.push_str(&rrect(x, y, (w * f).max(h), h, r, &tint.fill));
            }
        }
        Some(segs) => {
            // Each segment: a number, a shade name, or {value, shade|color}.
            let mut parts: Vec<(f32, String)> = Vec::new();
            for (i, s) in segs.iter().enumerate() {
                let (v, shade) = match s {
                    Value::Object(_) => (
                        s.get("value").and_then(as_num).unwrap_or(1.0),
                        s.get("shade").or_else(|| s.get("color")).cloned().unwrap_or_else(|| Value::from(i as i64)),
                    ),
                    Value::Number(_) => (as_num(s).unwrap_or(1.0), Value::from(i as i64)),
                    other => (1.0, other.clone()),
                };
                if v > 0.0 {
                    parts.push((v, tint.shade(&shade)));
                }
            }
            let sum: f32 = parts.iter().map(|p| p.0).sum();
            let total = goal.filter(|g| *g > 0.0).unwrap_or(sum).max(sum).max(0.0001);
            defs.push_str(&format!(
                r#"<clipPath id="{id}"><rect x="{}" y="{}" width="{}" height="{}" rx="{}"/></clipPath>"#,
                num(x),
                num(y),
                num(w),
                num(h),
                num(r)
            ));
            o.push_str(&format!(r#"<g clip-path="url(#{id})">"#));
            // Ends of each segment, drawn last-to-first so earlier ones overlap.
            let mut ends = Vec::new();
            let mut acc = 0.0;
            for (v, c) in &parts {
                acc += v;
                ends.push((x + w * (acc / total).min(1.0), c.clone()));
            }
            let n = ends.len();
            for (i, (end, c)) in ends.iter().enumerate().rev() {
                if i + 1 == n && *end < x + w - 0.5 {
                    o.push_str(&rrect(x - h, y, end - x + h, h, r, c));
                } else {
                    o.push_str(&format!(
                        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#,
                        num(x),
                        num(y),
                        num((end - x).max(0.0)),
                        num(h),
                        c
                    ));
                }
            }
            for (end, _) in ends.iter().take(n.saturating_sub(1)) {
                o.push_str(&format!(
                    r#"<rect x="{}" y="{}" width="1" height="{}" fill="{}"/>"#,
                    num(end - 0.5),
                    num(y),
                    num(h),
                    th.card.hex()
                ));
            }
            o.push_str("</g>");
        }
    }
}

fn is_squares(chart: &Value) -> bool {
    pstr(chart, "type").map(|t| t.eq_ignore_ascii_case("squares")).unwrap_or(false)
}

fn chart_days(chart: &Value) -> Option<&Vec<Value>> {
    chart.get("days").or_else(|| chart.get("values")).and_then(Value::as_array).filter(|a| !a.is_empty())
}

/// Square size, column pitch, vertical gap and the rows that fit in `hgt`.
fn squares_geom(total: f32, n: usize, hgt: f32, full: bool) -> (f32, f32, f32, usize) {
    let gap_k = 0.54;
    let nf = n.max(1) as f32;
    let sq = (total / (nf + (nf - 1.0) * gap_k)).min(if full { 36.0 } else { 18.0 });
    let pitch = if n > 1 { (total - sq) / (nf - 1.0) } else { 0.0 };
    let vgap = (sq * 0.22).max(2.0);
    let rows = (((hgt + vgap + 0.05) / (sq + vgap)).floor() as usize).max(1);
    (sq, pitch, vgap, rows)
}

fn day_labels(chart: &Value, n: usize, ctx: &WidgetCtx) -> Vec<String> {
    if let Some(a) = chart.get("labels").and_then(Value::as_array) {
        return (0..n).map(|i| a.get(i).and_then(|v| disp(Some(v))).unwrap_or_default()).collect();
    }
    let wd = ctx.now.weekday() as usize;
    (0..n).map(|i| WEEKDAY_INITIALS[(wd + 700 - (n - 1 - i)) % 7].to_string()).collect()
}

#[allow(clippy::too_many_arguments)]
fn draw_chart(
    o: &mut String,
    chart: &Value,
    x0: f32,
    x1: f32,
    top: f32,
    bottom: f32,
    label_base: f32,
    tint: &Tint,
    th: &Theme,
    ctx: &WidgetCtx,
    goal: Option<f32>,
    full: bool,
) {
    let squares = is_squares(chart);
    let default_days: Vec<Value> = if squares {
        vec![json!(["base", "light"]), json!([]), json!([]), json!(["dark"]), json!(["base"]), json!(["dark"]), json!(["base", "light"])]
    } else {
        [0.0, 0.52, 0.68, 1.0, 0.0, 0.84, 0.54].iter().map(|v| json!(v)).collect()
    };
    let days: &Vec<Value> = chart_days(chart).unwrap_or(&default_days);
    let n = days.len().min(14);
    let labels = day_labels(chart, n, ctx);
    let today: Option<usize> = match chart.get("today") {
        Some(Value::Bool(false)) => None,
        Some(v @ Value::Number(_)) => as_num(v).filter(|f| *f >= 0.0).map(|f| f as usize),
        _ => Some(n - 1),
    };
    let total = x1 - x0;
    let hgt = (bottom - top).max(4.0);
    let mut centers = Vec::with_capacity(n);

    if squares {
        let (sq, pitch, vgap, max_rows) = squares_geom(total, n, hgt, full);
        let r = sq * 0.3;
        let faint = Rgb::parse(&tint.track).unwrap_or(th.card).mix(th.card, 0.5).hex();
        for (i, d) in days.iter().take(n).enumerate() {
            let x = x0 + pitch * i as f32;
            centers.push(x + sq / 2.0);
            let stack: Vec<String> = match d {
                Value::Array(a) => a.iter().take(max_rows).map(|v| tint.shade(v)).collect(),
                Value::Number(_) => {
                    let c = (as_num(d).unwrap_or(0.0).max(0.0) as usize).min(max_rows);
                    (0..c).map(|_| tint.fill.clone()).collect()
                }
                Value::String(_) => vec![tint.shade(d)],
                _ => vec![],
            };
            // Empty slots: the whole grid when full width, else just an
            // empty day's base square.
            let empty_to = if full { max_rows } else { usize::from(stack.is_empty()) };
            for j in stack.len()..empty_to {
                let y = bottom - sq - j as f32 * (sq + vgap);
                o.push_str(&rrect(x, y, sq, sq, r, if full && j > 0 { &faint } else { &tint.track }));
            }
            for (j, c) in stack.iter().take(max_rows).enumerate() {
                let y = bottom - sq - j as f32 * (sq + vgap);
                o.push_str(&rrect(x, y, sq, sq, r, c));
            }
        }
    } else {
        let gap_k = 0.8;
        let bw = total / (n as f32 + (n as f32 - 1.0) * gap_k);
        let pitch = if n > 1 { (total - bw) / (n as f32 - 1.0) } else { 0.0 };
        let vals: Vec<f32> = days.iter().take(n).map(|d| d.get("value").and_then(as_num).or_else(|| as_num(d)).unwrap_or(0.0)).collect();
        let data_max = vals.iter().cloned().fold(0.0f32, f32::max);
        let max = pnum(chart, "max").or(goal).filter(|m| *m > 0.0).map(|m| m.max(data_max)).unwrap_or(data_max).max(0.0001);
        let r = (bw * 0.27).min(6.0);
        let col = |x: f32, y: f32, hh: f32| {
            let rr = r.min(hh);
            format!(
                "M{} {}V{}a{rr} {rr} 0 0 1 {rr} -{rr}h{}a{rr} {rr} 0 0 1 {rr} {rr}V{}Z",
                num(x),
                num(y + hh),
                num(y + rr),
                num(bw - 2.0 * rr),
                num(y + hh),
                rr = num(rr)
            )
        };
        for (i, v) in vals.iter().enumerate() {
            let x = x0 + pitch * i as f32;
            centers.push(x + bw / 2.0);
            o.push_str(&format!(r#"<path d="{}" fill="{}"/>"#, col(x, top, hgt), tint.track));
            let f = (v / max).clamp(0.0, 1.0);
            if f > 0.0 {
                let hh = (hgt * f).max(2.0);
                o.push_str(&format!(r#"<path d="{}" fill="{}"/>"#, col(x, bottom - hh, hh), tint.fill));
            }
        }
    }
    for (i, l) in labels.iter().enumerate() {
        if l.is_empty() {
            continue;
        }
        let is_today = today == Some(i);
        o.push_str(&text(
            centers[i],
            label_base,
            9.0,
            if is_today { 700 } else { 500 },
            if is_today { th.primary } else { th.tertiary_text() },
            "middle",
            0.0,
            l,
        ));
    }
}

impl Theme {
    /// Lighter grey used for chart axis labels.
    fn tertiary_text(&self) -> &'static str {
        if self.dark {
            "#7C7C82"
        } else {
            "#AEAEB2"
        }
    }
}

/// Weeks as rows (Monday first); `None` cells are in the future.
fn heat_weeks(v: &Value, ctx: &WidgetCtx) -> Vec<Vec<Option<f32>>> {
    let src = v.get("weeks").or_else(|| v.get("values")).unwrap_or(v);
    let cell = |c: &Value| if c.is_null() { None } else { Some(as_num(c).unwrap_or(0.0)) };
    if let Some(a) = src.as_array().filter(|a| !a.is_empty()) {
        if a.iter().all(Value::is_array) {
            return a
                .iter()
                .map(|wk| {
                    let wk = wk.as_array().map(|x| x.as_slice()).unwrap_or(&[]);
                    (0..7).map(|i| wk.get(i).and_then(cell)).collect()
                })
                .collect();
        }
        return a.chunks(7).map(|ch| (0..7).map(|i| ch.get(i).and_then(cell)).collect()).collect();
    }
    // Deterministic demo data: five weeks ending today.
    let rows = pnum(v, "rows").map(|r| r as usize).unwrap_or(5).clamp(1, 8);
    let wd = ctx.now.weekday() as usize;
    const PAT: [f32; 13] = [0.6, 1.0, 0.0, 0.8, 0.35, 1.0, 0.0, 0.5, 0.9, 0.2, 1.0, 0.7, 0.0];
    (0..rows)
        .map(|r| {
            (0..7)
                .map(|c| {
                    if r + 1 == rows && c > wd {
                        None
                    } else {
                        Some(PAT[(r * 7 + c * 3 + r * c) % PAT.len()])
                    }
                })
                .collect()
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn draw_heatmap(
    o: &mut String,
    v: &Value,
    x0: f32,
    x1: f32,
    top: f32,
    bottom: f32,
    tint: &Tint,
    th: &Theme,
    ctx: &WidgetCtx,
    max_weeks: Option<usize>,
) {
    let weeks = heat_weeks(v, ctx);
    let gap = 5.0;
    let label_h = 15.0;
    // Keep only the most recent weeks that fit as tiles.
    let min_ch = 12.0;
    let fit_rows = (((bottom - top - label_h + gap) / (min_ch + gap)).floor() as usize).max(1);
    let max_rows = max_weeks.map(|k| k.min(fit_rows)).unwrap_or(fit_rows).max(1);
    let weeks = &weeks[weeks.len().saturating_sub(max_rows)..];
    let rows = weeks.len().max(1);
    let cw = (x1 - x0 - gap * 6.0) / 7.0;
    let ch = ((bottom - top - label_h - gap * (rows as f32 - 1.0)) / rows as f32).min(cw).max(4.0);
    let r = (ch * 0.28).min(8.0);
    let track = Rgb::parse(&tint.track).unwrap_or(th.card);
    let fill = Rgb::parse(&tint.fill).unwrap_or(tint.base);
    let wd = ctx.now.weekday() as usize;
    let labels: Vec<String> = match v.get("labels").and_then(Value::as_array) {
        Some(a) => (0..7).map(|i| a.get(i).and_then(|x| disp(Some(x))).unwrap_or_default()).collect(),
        None => WEEKDAY_INITIALS.iter().map(|s| s.to_string()).collect(),
    };
    for (c, l) in labels.iter().enumerate() {
        let today = c == wd;
        o.push_str(&text(
            x0 + c as f32 * (cw + gap) + cw / 2.0,
            top + 8.0,
            9.0,
            if today { 700 } else { 500 },
            if today { th.primary } else { th.tertiary_text() },
            "middle",
            0.0,
            l,
        ));
    }
    let future = th.card.mix(if th.dark { Rgb::WHITE } else { Rgb::BLACK }, 0.045).hex();
    for (ri, wk) in weeks.iter().enumerate() {
        let y = top + label_h + ri as f32 * (ch + gap);
        for (c, cell) in wk.iter().enumerate() {
            let x = x0 + c as f32 * (cw + gap);
            let color = match cell {
                None => future.clone(),
                Some(val) if *val <= 0.0 => tint.track.clone(),
                Some(val) => {
                    let lo = if th.dark { 0.4 } else { 0.3 };
                    track.mix(fill, lo + (1.0 - lo) * val.clamp(0.0, 1.0)).hex()
                }
            };
            o.push_str(&rrect(x, y, cw, ch, r, &color));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_history(o: &mut String, rows: &[&Value], x0: f32, x1: f32, top: f32, bottom: f32, tint: &Tint, th: &Theme) {
    let row_h = 30.0f32;
    let n = (((bottom - top) / row_h).floor() as usize).clamp(1, rows.len());
    let row_h = ((bottom - top) / n as f32).min(36.0);
    for (i, row) in rows.iter().copied().take(n).enumerate() {
        let y = top + i as f32 * row_h;
        let cy = y + row_h / 2.0;
        let (label, value, detail) = match row {
            Value::String(s) => (s.clone(), None, None),
            _ => (
                disp(row.get("label").or_else(|| row.get("text"))).unwrap_or_default(),
                disp(row.get("value")),
                disp(row.get("detail")),
            ),
        };
        let dot = row.get("dot").or_else(|| row.get("shade")).map(|d| tint.shade(d)).unwrap_or_else(|| tint.fill.clone());
        o.push_str(&rrect(x0, cy - 4.0, 8.0, 8.0, 2.6, &dot));
        let vw = value.as_ref().map(|v| tw(v, 13.0, 600) + 10.0).unwrap_or(0.0);
        let label = ellipsize(&label, x1 - x0 - 16.0 - vw, 13.0, 500);
        o.push_str(&text(x0 + 16.0, cy + 4.6, 13.0, 500, th.primary, "start", -0.1, &label));
        if let Some(d) = &detail {
            let lx = x0 + 16.0 + tw(&label, 13.0, 500) + 8.0;
            let d = ellipsize(d, x1 - lx - vw, 12.0, 400);
            o.push_str(&text(lx, cy + 4.4, 12.0, 400, th.secondary, "start", 0.0, &d));
        }
        if let Some(v) = &value {
            o.push_str(&text(x1, cy + 4.6, 13.0, 600, &tint.ink, "end", 0.0, v));
        }
        if i + 1 < n {
            o.push_str(&format!(
                r#"<rect x="{}" y="{}" width="{}" height="0.5" fill="{}"/>"#,
                num(x0 + 16.0),
                num(y + row_h - 0.25),
                num(x1 - x0 - 16.0),
                th.separator
            ));
        }
    }
}

enum Btn {
    Back,
    Plain(String),
    Stepper(String, bool, bool),
    Dot(String, String),
    Symbol(String, Option<String>),
}

fn parse_button(b: &Value, tint: &Tint) -> Btn {
    match b {
        Value::String(s) if s == "<" || s.eq_ignore_ascii_case("back") => Btn::Back,
        Value::String(s) => Btn::Plain(s.clone()),
        Value::Number(_) => Btn::Plain(disp(Some(b)).unwrap_or_default()),
        Value::Object(_) => {
            let label = disp(b.get("label").or_else(|| b.get("stepper"))).unwrap_or_default();
            let ty = pstr(b, "type").unwrap_or("");
            if ty.eq_ignore_ascii_case("back") {
                Btn::Back
            } else if ty.eq_ignore_ascii_case("stepper") || b.get("stepper").is_some() {
                let dis = |k: &str| b.get(k).and_then(Value::as_bool).unwrap_or(false);
                Btn::Stepper(label, dis("minusDisabled"), dis("plusDisabled"))
            } else if let Some(d) = b.get("dot") {
                Btn::Dot(label, if d.as_bool() == Some(true) { tint.fill.clone() } else { tint.shade(d) })
            } else if let Some(s) = pstr(b, "symbol") {
                Btn::Symbol(s.to_string(), if label.is_empty() { None } else { Some(label) })
            } else {
                Btn::Plain(label)
            }
        }
        _ => Btn::Plain(String::new()),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_buttons(o: &mut String, buttons: &[&Value], x: f32, y: f32, w: f32, h: f32, tint: &Tint, small: bool) {
    let mut btns: Vec<Btn> = buttons.iter().take(4).map(|b| parse_button(b, tint)).collect();
    if small && btns.len() > 2 {
        // Small cards have room for two: the stepper (after Back) if any.
        if let Some(i) = btns.iter().position(|b| matches!(b, Btn::Stepper(..))) {
            let stepper = btns.swap_remove(i);
            let back = btns.iter().any(|b| matches!(b, Btn::Back));
            btns.clear();
            if back {
                btns.push(Btn::Back);
            }
            btns.push(stepper);
        } else {
            btns.truncate(2);
        }
    }
    let gap = 8.0;
    let n = btns.len() as f32;
    let fixed = |b: &Btn| match b {
        Btn::Back => Some(h),
        Btn::Symbol(_, None) => Some(h),
        _ => None,
    };
    let weight = |b: &Btn| match b {
        Btn::Stepper(..) => 1.57,
        _ => 1.0,
    };
    let all_fixed = btns.iter().all(|b| fixed(b).is_some());
    let fixed_sum: f32 = btns.iter().filter_map(fixed).sum();
    let weight_sum: f32 = btns.iter().filter(|b| fixed(b).is_none()).map(weight).sum();
    let flex = (w - gap * (n - 1.0) - fixed_sum).max(0.0);
    let r = (h * 0.32).min(10.5);
    let width = |b: &Btn| if all_fixed { (w - gap * (n - 1.0)) / n } else { fixed(b).unwrap_or_else(|| flex * weight(b) / weight_sum.max(0.001)) };
    let stepper_inset = |bw: f32| (h * 0.56).min(bw * 0.2);
    const STEP_G: f32 = 13.0;
    const DOT: f32 = 8.0;
    const SYM_G: f32 = 14.0;
    const SP: f32 = 5.0;
    // Room for each button's label, and its text.
    let label_room = |b: &Btn| -> Option<(f32, String)> {
        let bw = width(b);
        match b {
            Btn::Plain(l) => Some((bw - 10.0, l.clone())),
            Btn::Stepper(l, ..) => Some((bw - 2.0 * stepper_inset(bw) - STEP_G - 6.0, l.clone())),
            Btn::Dot(l, _) => Some((bw - 16.0 - DOT - SP, l.clone())),
            Btn::Symbol(_, Some(l)) => Some((bw - 12.0 - SYM_G - SP, l.clone())),
            _ => None,
        }
    };
    // One font size for the whole row; labels that still do not fit are
    // ellipsized (or dropped when nothing fits).
    let nominal = if btns.iter().any(|b| matches!(b, Btn::Dot(..))) { 14.0f32 } else { 15.0 };
    let k = btns
        .iter()
        .filter_map(label_room)
        .filter(|(_, l)| !l.is_empty())
        .map(|(room, l)| room.max(0.0) / tw(&l, nominal, 600).max(1.0))
        .fold(1.0f32, f32::min)
        .clamp(0.8, 1.0);
    let fs = nominal * k;
    let fit = |b: &Btn| -> String { label_room(b).map(|(room, l)| ellipsize(&l, room.max(0.0), fs, 600)).unwrap_or_default() };
    let mut bx = x;
    for b in &btns {
        let bw = width(b);
        o.push_str(&rrect(bx, y, bw, h, r, &tint.btn));
        let cx = bx + bw / 2.0;
        let cy = y + h / 2.0;
        let base = cy + fs * 0.36;
        let l = fit(b);
        match b {
            Btn::Back => o.push_str(&symbols::draw_op("chevron-left", cx - 7.5, cy - 7.0, 14.0, &tint.ink, 0.62)),
            Btn::Plain(_) => {
                if !l.is_empty() {
                    o.push_str(&text(cx, base, fs, 600, &tint.ink, "middle", 0.0, &l));
                }
            }
            Btn::Stepper(_, minus_off, plus_off) => {
                let inset = stepper_inset(bw);
                let g = STEP_G;
                o.push_str(&symbols::draw_op("minus", bx + inset - g / 2.0, cy - g / 2.0, g, &tint.ink, if *minus_off { 0.2 } else { 0.6 }));
                o.push_str(&symbols::draw_op("plus", bx + bw - inset - g / 2.0, cy - g / 2.0, g, &tint.ink, if *plus_off { 0.2 } else { 0.6 }));
                if !l.is_empty() {
                    o.push_str(&text(cx, base, fs, 600, &tint.ink, "middle", 0.0, &l));
                }
            }
            Btn::Dot(_, color) => {
                let total = if l.is_empty() { DOT } else { DOT + SP + tw(&l, fs, 600) };
                let sx = cx - total / 2.0;
                o.push_str(&rrect(sx, cy - DOT / 2.0, DOT, DOT, 2.6, color));
                if !l.is_empty() {
                    o.push_str(&text(sx + DOT + SP, base, fs, 600, &tint.ink, "start", 0.0, &l));
                }
            }
            Btn::Symbol(s, label) => match label {
                None => o.push_str(&symbols::draw_op(s, cx - 8.0, cy - 8.0, 16.0, &tint.ink, 0.9)),
                Some(_) => {
                    let g = SYM_G;
                    let total = if l.is_empty() { g } else { g + SP + tw(&l, fs, 600) };
                    let sx = cx - total / 2.0;
                    o.push_str(&symbols::draw_op(s, sx, cy - g / 2.0, g, &tint.ink, 0.9));
                    if !l.is_empty() {
                        o.push_str(&text(sx + g + SP, base, fs, 600, &tint.ink, "start", 0.0, &l));
                    }
                }
            },
        }
        bx += bw + gap;
    }
}
