//! "countdown": a big day count to `params.date` from `ctx.now`, with a title
//! and a thin progress ring or bar.

use super::util::*;
use serde_json::Value;
use springshot_kit::shapes::{esc, num};
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

pub fn render(p: &Value, ctx: &WidgetCtx) -> Result<WidgetSvg, String> {
    if !(p.is_object() || p.is_null()) {
        return Err("countdown: params must be an object".into());
    }
    let th = Theme::of(ctx);
    let tint = Tint::from_params(p, "red", &th);
    let (w, h) = (ctx.width, ctx.height);
    let m = MARGIN;
    let mut o = th.background(ctx);
    let now = &ctx.now;
    let today = today_number(now);

    // Target date: default is the next 25 December.
    let (ty, tm, td) = match p.get("date").and_then(Value::as_str) {
        Some(s) => parse_date(s).ok_or_else(|| format!("countdown: invalid date {s:?} (want YYYY-MM-DD)"))?,
        None => {
            let y = if (now.month, now.day) > (12, 25) { now.year + 1 } else { now.year };
            (y, 12, 25)
        }
    };
    let target = day_number(ty, tm, td);
    let days = target - today;
    let title_default = if p.get("date").is_none() { Some("Christmas") } else { None };
    let title = pstr(p, "title").or(title_default);

    // Progress from `start` (default: 100 days out, or the count if larger).
    let start = pstr(p, "start").and_then(parse_date).map(|(y, mo, d)| day_number(y, mo, d));
    let frac = pnum(p, "progress").unwrap_or_else(|| {
        let s = start.unwrap_or_else(|| target - (days.max(0) * 100 / 55).clamp(100, 366));
        let total = (target - s).max(1) as f32;
        ((today - s) as f32 / total).clamp(0.0, 1.0)
    });
    let frac = if days <= 0 { 1.0 } else { frac.clamp(0.0, 1.0) };

    let count = days.abs().to_string();
    let unit = pstr(p, "unit").map(str::to_string).unwrap_or_else(|| if days.abs() == 1 { "day".into() } else { "days".into() });
    let ring = pstr(p, "style").map(|s| s.eq_ignore_ascii_case("ring")).unwrap_or(false);
    let short_date = format!("{} {}, {}", &MONTHS[(tm - 1) as usize][..3], td, ty);
    let long_date = format!("{} {}, {}", MONTHS[(tm - 1) as usize], td, ty);
    let rel = if days > 0 {
        "to go"
    } else if days == 0 {
        "today"
    } else {
        "ago"
    };

    // Header glyph + uppercase title.
    let mut hp = serde_json::Map::new();
    if let Some(t) = title {
        hp.insert("title".into(), Value::from(t));
    }
    for k in ["symbol", "symbolPath"] {
        if let Some(v) = p.get(k) {
            hp.insert(k.into(), v.clone());
        }
    }
    if !hp.contains_key("symbol") && !hp.contains_key("symbolPath") {
        hp.insert("symbol".into(), Value::from("calendar"));
    }
    let hp = Value::Object(hp);

    let ring_svg = |cx: f32, cy: f32, d: f32, sw: f32| -> String {
        let r = (d - sw) / 2.0;
        let circ = 2.0 * std::f32::consts::PI * r;
        let mut s = format!(
            r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="{}"/>"#,
            num(cx),
            num(cy),
            num(r),
            tint.track,
            num(sw)
        );
        if frac > 0.003 {
            s.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-dasharray="{} {}" transform="rotate(-90 {} {})"/>"#,
                num(cx),
                num(cy),
                num(r),
                tint.fill,
                num(sw),
                num(circ * frac.min(0.9999)),
                num(circ),
                num(cx),
                num(cy)
            ));
        }
        s
    };
    let centre_count = |o: &mut String, cx: f32, cy: f32, inner: f32| {
        let mut fs = inner * 0.42;
        let est = tw(&count, fs, 700);
        if est > inner * 0.78 {
            fs *= inner * 0.78 / est;
        }
        let us = (fs * 0.34).clamp(9.0, 15.0);
        o.push_str(&text(cx, cy + fs * 0.22, fs, 700, th.primary, "middle", -fs * 0.02, &count));
        o.push_str(&text(cx, cy + fs * 0.22 + us * 1.35, us, 600, th.secondary, "middle", 0.2, &format!("{unit} {rel}").replace(" today", "")));
    };

    if ring {
        match ctx.family {
            WidgetFamily::Small => {
                let hb = header(&mut o, &hp, m, m, w - 2.0 * m, &tint.symbol, th.secondary, 1.0);
                let d = (h - m - hb - 8.0).min(w - 2.0 * m);
                let (cx, cy) = (w / 2.0, hb + 8.0 + d / 2.0);
                o.push_str(&ring_svg(cx, cy, d, 6.0));
                centre_count(&mut o, cx, cy - 3.0, d - 12.0);
            }
            WidgetFamily::Medium => {
                let d = h - 2.0 * m;
                let (cx, cy) = (w - m - d / 2.0, h / 2.0);
                o.push_str(&ring_svg(cx, cy, d, 8.0));
                centre_count(&mut o, cx, cy - 4.0, d - 16.0);
                let lw = w - 2.0 * m - d - 14.0;
                header(&mut o, &hp, m, m, lw, &tint.symbol, th.secondary, 1.0);
                // The header already names the event: the body is the date.
                let date = if tw(&long_date, 20.0, 700) <= lw { &long_date } else { &short_date };
                let dfs = if tw(date, 22.0, 700) <= lw { 22.0 } else { 20.0 };
                let date = ellipsize(date, lw, dfs, 700);
                o.push_str(&text(m, h - m - 25.0, dfs, 700, th.primary, "start", -0.3, &date));
                o.push_str(&text(m, h - m - 2.0, 13.0, 600, &tint.ink, "start", 0.0, &format!("{}% of the way", (frac * 100.0).round() as i32)));
            }
            WidgetFamily::Large => {
                header(&mut o, &hp, m, m, w - 2.0 * m, &tint.symbol, th.secondary, 1.0);
                let d = (h - 2.0 * m - 110.0).min(w - 2.0 * m - 40.0);
                let (cx, cy) = (w / 2.0, m + 30.0 + d / 2.0);
                o.push_str(&ring_svg(cx, cy, d, 12.0));
                centre_count(&mut o, cx, cy - 6.0, d - 24.0);
                o.push_str(&text(w / 2.0, h - m - 30.0, 24.0, 700, th.primary, "middle", -0.3, &long_date));
                o.push_str(&text(
                    w / 2.0,
                    h - m - 6.0,
                    14.0,
                    600,
                    &tint.ink,
                    "middle",
                    0.0,
                    &format!("{}% of the way", (frac * 100.0).round() as i32),
                ));
            }
        }
        return Ok(WidgetSvg { defs: String::new(), body: o });
    }

    // Bar style: header, big count, date, thin bar along the bottom.
    let inner_w = w - 2.0 * m;
    header(&mut o, &hp, m, m, inner_w, &tint.symbol, th.secondary, 1.0);
    let bar_h = 5.0;
    let bar_y = h - m - bar_h;
    o.push_str(&rrect(m, bar_y, inner_w, bar_h, bar_h / 2.0, &tint.track));
    if frac > 0.0 {
        o.push_str(&rrect(m, bar_y, (inner_w * frac).max(bar_h), bar_h, bar_h / 2.0, &tint.fill));
    }
    let large = ctx.family == WidgetFamily::Large;
    let date_base = bar_y - 12.0;
    let date_txt = if ctx.family == WidgetFamily::Small { short_date.clone() } else { long_date.clone() };
    o.push_str(&text(m, date_base, 12.0, 500, th.secondary, "start", 0.0, &date_txt));
    if ctx.family != WidgetFamily::Small {
        o.push_str(&text(w - m, date_base, 12.0, 600, &tint.ink, "end", 0.0, &format!("{}%", (frac * 100.0).round() as i32)));
    }
    let mut fs: f32 = match ctx.family {
        WidgetFamily::Small => 46.0,
        WidgetFamily::Medium => 50.0,
        WidgetFamily::Large => 96.0,
    };
    let max_fs = fs;
    let unit_size = |fs: f32| (fs * 0.36).clamp(11.0, 24.0);
    let est = |fs: f32, suffix: &str| tw(&count, fs, 700) + fs * 0.12 + tw(suffix, unit_size(fs), 600) + 2.0;
    let fit = |suffix: &str| {
        let mut fs = max_fs;
        for _ in 0..6 {
            let e = est(fs, suffix);
            if e <= inner_w {
                break;
            }
            fs *= inner_w / e;
        }
        fs
    };
    let suffix = if rel == "today" { unit.clone() } else { format!("{unit} {rel}") };
    let mut suffix = if ctx.family == WidgetFamily::Small { unit.clone() } else { suffix };
    fs = fit(&suffix);
    if fs < max_fs * 0.7 && suffix != unit {
        // Too long: drop "to go" before shrinking the count further.
        suffix = unit.clone();
        fs = fit(&suffix);
    }
    let us = unit_size(fs);
    let suffix = ellipsize(&suffix, (inner_w - tw(&count, fs, 700) - fs * 0.12).max(0.0), us, 600);
    let count_base = if large { m + 40.0 + fs * 0.74 } else { date_base - 20.0 };
    o.push_str(&format!(
        r#"<text x="{}" y="{}" font-family="{}" font-size="{}" font-weight="700" fill="{}" letter-spacing="{}">{}<tspan dx="{}" font-size="{}" font-weight="600" fill="{}" letter-spacing="0">{}</tspan></text>"#,
        num(m - fs * 0.04),
        num(count_base),
        font_for(fs),
        num(fs),
        th.primary,
        num(-fs * 0.02),
        esc(&count),
        num(fs * 0.1),
        num(us),
        th.secondary,
        esc(&suffix)
    ));
    if large {
        // Breakdown rows fill the middle.
        let weeks = days.abs() / 7;
        let rows = [
            ("Weeks", format!("{}", weeks)),
            ("Weekdays", format!("{}", weekdays_between(today.min(target), today.max(target)))),
            ("Hours", format!("{}", (days.abs() * 24 - if days > 0 { now.hour as i64 } else { 0 }).max(0))),
        ];
        let top = count_base + 26.0;
        let row_h = ((date_base - 18.0 - top) / 3.0).min(34.0);
        for (i, (k, v)) in rows.iter().enumerate() {
            let cy = top + row_h * (i as f32 + 0.5);
            o.push_str(&text(m, cy + 5.0, 14.0, 500, th.secondary, "start", 0.0, k));
            o.push_str(&text(w - m, cy + 5.0, 14.0, 600, th.primary, "end", 0.0, v));
            if i < 2 {
                o.push_str(&format!(
                    r#"<rect x="{}" y="{}" width="{}" height="0.5" fill="{}"/>"#,
                    num(m),
                    num(top + row_h * (i as f32 + 1.0)),
                    num(inner_w),
                    th.separator
                ));
            }
        }
    }

    Ok(WidgetSvg { defs: String::new(), body: o })
}

/// Monday-Friday days in `[a, b)` (day numbers; 1970-01-01 was a Thursday).
fn weekdays_between(a: i64, b: i64) -> i64 {
    (a..b).filter(|d| (d + 3).rem_euclid(7) < 5).count() as i64
}
