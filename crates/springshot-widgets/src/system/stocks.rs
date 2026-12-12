//! Stocks: symbols with price, change pill and sparkline (always dark, like the app).

use super::util::*;
use serde_json::Value;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

struct Quote {
    symbol: String,
    name: String,
    price: f64,
    pct: f64,
    points: Vec<f32>,
}

const DEFAULTS: [(&str, &str, f64, f64); 6] = [
    ("AAPL", "Apple Inc.", 229.87, 1.24),
    ("^DJI", "Dow Jones", 42_840.26, 0.31),
    ("TSLA", "Tesla, Inc.", 248.42, -2.07),
    ("GOOGL", "Alphabet Inc.", 176.33, 0.68),
    ("AMZN", "Amazon.com, Inc.", 197.12, -0.45),
    ("MSFT", "Microsoft Corporation", 431.95, 0.92),
];

fn quotes(params: &Value) -> Vec<Quote> {
    let mut out: Vec<Quote> = p_arr(params, "symbols")
        .iter()
        .filter_map(|v| {
            let (symbol, obj) = match v {
                Value::String(s) => (s.to_uppercase(), None),
                Value::Object(_) => (p_str(v, "symbol").or(p_str(v, "ticker"))?.to_uppercase(), Some(v)),
                _ => return None,
            };
            let known = DEFAULTS.iter().find(|d| d.0 == symbol);
            let get = |k: &str| obj.and_then(|o| p_num(o, k));
            let price = get("price").unwrap_or(known.map(|d| d.2).unwrap_or(100.0));
            let pct = get("changePercent").or(get("percent")).unwrap_or_else(|| match get("change") {
                Some(c) if price - c != 0.0 => c / (price - c) * 100.0,
                _ => known.map(|d| d.3).unwrap_or(0.5),
            });
            let name = obj
                .and_then(|o| p_str(o, "name"))
                .map(|s| s.to_string())
                .unwrap_or_else(|| known.map(|d| d.1.to_string()).unwrap_or_default());
            let points: Vec<f32> =
                obj.map(|o| p_arr(o, "points").iter().filter_map(val_num).map(|f| f as f32).collect()).unwrap_or_default();
            Some(Quote { symbol, name, price, pct, points })
        })
        .collect();
    if out.is_empty() {
        out = DEFAULTS
            .iter()
            .map(|d| Quote { symbol: d.0.to_string(), name: d.1.to_string(), price: d.2, pct: d.3, points: vec![] })
            .collect();
    }
    for q in &mut out {
        if q.points.len() < 2 {
            q.points = walk(&q.symbol, q.pct);
        }
    }
    out
}

/// A believable intraday walk ending `pct` away from the open.
fn walk(seed: &str, pct: f64) -> Vec<f32> {
    let mut rng = Rng::seeded(seed);
    let steps = 30;
    let mut v = 0.0f32;
    let mut raw = vec![0.0f32];
    for _ in 0..steps {
        v += rng.next() - 0.5;
        raw.push(v);
    }
    let target = (pct as f32).clamp(-6.0, 6.0) * 0.9 + if pct >= 0.0 { 0.6 } else { -0.6 };
    let last = *raw.last().unwrap_or(&0.0);
    raw.iter().enumerate().map(|(i, r)| r * 0.55 + (target - last * 0.55) * i as f32 / steps as f32).collect()
}

/// Sparkline in the box, with the open drawn as a dotted baseline.
#[allow(clippy::too_many_arguments)]
fn spark(b: &mut String, defs: &mut String, id: &str, q: &Quote, x: f32, y: f32, w: f32, h: f32, col: &str, fill: bool) {
    let (lo, hi) = q.points.iter().fold((f32::MAX, f32::MIN), |(l, hh), p| (l.min(*p), hh.max(*p)));
    let span = (hi - lo).max(1e-3);
    let px = |i: usize| x + w * i as f32 / (q.points.len() - 1) as f32;
    let py = |v: f32| y + h - (v - lo) / span * h;
    let mut d = String::new();
    for (i, p) in q.points.iter().enumerate() {
        d.push_str(&format!("{}{} {}", if i == 0 { "M" } else { "L" }, n(px(i)), n(py(*p))));
    }
    let base = py(q.points[0]);
    b.push_str(&format!(
        r##"<path d="M{} {}H{}" stroke="#8E8E93" stroke-width="0.8" stroke-dasharray="1.2 2.2" opacity="0.8" fill="none"/>"##,
        n(x),
        n(base),
        n(x + w)
    ));
    if fill {
        defs.push_str(&format!(
            r#"<linearGradient id="{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{col}" stop-opacity="0.38"/><stop offset="1" stop-color="{col}" stop-opacity="0"/></linearGradient>"#
        ));
        b.push_str(&format!(r#"<path d="{}V{}H{}Z" fill="url(#{id})"/>"#, d, n(y + h + 3.0), n(x)));
    }
    b.push_str(&format!(
        r#"<path d="{}" fill="none" stroke="{}" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/>"#,
        d, col
    ));
}

fn price(q: &Quote) -> String {
    money(q.price, 2)
}

fn pct(q: &Quote) -> String {
    format!("{}{:.2}%", if q.pct >= 0.0 { "+" } else { "−" }, q.pct.abs())
}

pub fn render(params: &Value, ctx: &WidgetCtx) -> WidgetSvg {
    let (w, h) = (ctx.width, ctx.height);
    let m = 16.0;
    let qs = quotes(params);
    let (up, down) = ("#30D158", "#FF453A");
    let mut defs = String::new();
    let mut b = bg(ctx, "#1C1C1E");
    let white = "#FFFFFF";
    let grey = "#98989F";
    if ctx.family == WidgetFamily::Small {
        let q = &qs[0];
        let col = if q.pct >= 0.0 { up } else { down };
        // Direction triangle + symbol.
        let (tx, ty) = (m + 5.0, 27.0);
        let tri = if q.pct >= 0.0 {
            format!("M{} {}l5 8.4h-10z", n(tx), n(ty - 5.0))
        } else {
            format!("M{} {}l5 -8.4h-10z", n(tx), n(ty + 3.4))
        };
        b.push_str(&format!(r#"<path d="{}" fill="{}"/>"#, tri, col));
        b.push_str(&text(m + 14.0, 32.0, 16.0, 700, white, &fit(&q.symbol, 16.0, 700, w - 2.0 * m - 14.0), ""));
        b.push_str(&text(m, 48.0, 12.0, 400, grey, &fit(&q.name, 12.0, 400, w - 2.0 * m), ""));
        spark(&mut b, &mut defs, &format!("{}-stk-0", ctx.id_prefix), q, m, 60.0, w - 2.0 * m, h - 60.0 - 62.0, col, true);
        b.push_str(&text(m, h - 33.0, 22.0, 600, white, &price(q), ""));
        b.push_str(&text(m, h - 15.0, 13.0, 600, col, &pct(q), ""));
        return WidgetSvg { defs, body: b };
    }
    let rows = if ctx.family == WidgetFamily::Medium { 3 } else { 6 };
    let row = (h - 16.0) / rows as f32;
    // Right column first (widest price or pill on show), then the name column,
    // and the sparkline takes what is left between them.
    let price_w = qs
        .iter()
        .take(rows)
        .map(|q| width(&price(q), 15.0, 600).max((width(&pct(q), 12.0, 600) + 12.0).max(58.0)))
        .fold(58.0f32, f32::max);
    let name_w = (w * 0.36).min(w - 2.0 * m - price_w - 60.0).max(44.0);
    let sx = m + name_w + 14.0;
    let sw = (w - m - price_w - 12.0 - sx).min(w * 0.24);
    for (i, q) in qs.iter().take(rows).enumerate() {
        let cy = 8.0 + row * (i as f32 + 0.5);
        let col = if q.pct >= 0.0 { up } else { down };
        if i > 0 {
            b.push_str(&format!(
                r##"<rect x="{}" y="{}" width="{}" height="0.5" fill="#38383A"/>"##,
                n(m),
                n(cy - row / 2.0),
                n(w - 2.0 * m)
            ));
        }
        b.push_str(&text(m, cy - 2.0, 15.0, 700, white, &fit(&q.symbol, 15.0, 700, name_w), ""));
        b.push_str(&text(m, cy + 13.5, 11.5, 400, grey, &fit(&q.name, 11.5, 400, name_w), ""));
        if sw >= 18.0 {
            spark(&mut b, &mut defs, &format!("{}-stk-{}", ctx.id_prefix, i), q, sx, cy - row * 0.26, sw, row * 0.52, col, false);
        }
        b.push_str(&text(w - m, cy - 2.5, 15.0, 600, white, &price(q), r#"text-anchor="end""#));
        let p = pct(q);
        let pw = (width(&p, 12.0, 600) + 12.0).max(58.0);
        b.push_str(&format!(
            r#"<rect x="{}" y="{}" width="{}" height="17" rx="4.5" fill="{}"/>"#,
            n(w - m - pw),
            n(cy + 2.5),
            n(pw),
            col
        ));
        b.push_str(&text(w - m - 5.5, cy + 15.3, 12.0, 600, white, &p, r#"text-anchor="end""#));
    }
    WidgetSvg { defs, body: b }
}
