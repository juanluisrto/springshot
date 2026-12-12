//! Shared helpers for the system widgets: text, params, colours, dates.

use serde_json::Value;
use springshot_kit::shapes::{esc, num};
use springshot_kit::{Appearance, Moment, WidgetCtx, UI_DISPLAY, UI_ROUNDED, UI_TEXT};

pub const GREY: &str = "#8E8E93";

/// Compact coordinate.
pub fn n(v: f32) -> String {
    if v.is_finite() {
        num(v)
    } else {
        "0".to_string()
    }
}

pub fn is_dark(ctx: &WidgetCtx) -> bool {
    ctx.appearance == Appearance::Dark
}

/// Picks the light or dark variant.
pub fn pick<'a>(ctx: &WidgetCtx, light: &'a str, dark: &'a str) -> &'a str {
    if is_dark(ctx) {
        dark
    } else {
        light
    }
}

pub fn card(ctx: &WidgetCtx) -> &'static str {
    pick(ctx, "#FFFFFF", "#1C1C1E")
}
pub fn label(ctx: &WidgetCtx) -> &'static str {
    pick(ctx, "#000000", "#FFFFFF")
}
pub fn secondary(ctx: &WidgetCtx) -> &'static str {
    pick(ctx, "#8A8A8E", "#98989F")
}
pub fn separator(ctx: &WidgetCtx) -> &'static str {
    pick(ctx, "#E3E3E8", "#38383A")
}
pub fn red(ctx: &WidgetCtx) -> &'static str {
    pick(ctx, "#FF3B30", "#FF453A")
}
pub fn blue(ctx: &WidgetCtx) -> &'static str {
    pick(ctx, "#007AFF", "#0A84FF")
}
pub fn green(ctx: &WidgetCtx) -> &'static str {
    pick(ctx, "#34C759", "#30D158")
}

/// Full-bleed background rect.
pub fn bg(ctx: &WidgetCtx, fill: &str) -> String {
    format!(r#"<rect width="{}" height="{}" fill="{}"/>"#, n(ctx.width), n(ctx.height), fill)
}

/// `<text>`; the family follows the size (display from 20 pt up). `extra` is
/// raw attributes such as `text-anchor="end" opacity="0.6"`.
pub fn text(x: f32, y: f32, size: f32, weight: u32, fill: &str, s: &str, extra: &str) -> String {
    let family = if size >= 20.0 { UI_DISPLAY } else { UI_TEXT };
    text_in(family, x, y, size, weight, fill, s, extra)
}

/// `<text>` in the rounded family.
pub fn text_r(x: f32, y: f32, size: f32, weight: u32, fill: &str, s: &str, extra: &str) -> String {
    text_in(UI_ROUNDED, x, y, size, weight, fill, s, extra)
}

#[allow(clippy::too_many_arguments)]
fn text_in(family: &str, x: f32, y: f32, size: f32, weight: u32, fill: &str, s: &str, extra: &str) -> String {
    // SF-like optical tracking: tighter as the size grows.
    let track = if extra.contains("letter-spacing") {
        String::new()
    } else if size >= 28.0 {
        format!(r#" letter-spacing="{}""#, n(-size * 0.022))
    } else if size >= 17.0 {
        format!(r#" letter-spacing="{}""#, n(-size * 0.015))
    } else {
        String::new()
    };
    format!(
        r#"<text x="{}" y="{}" font-family="{}" font-size="{}" font-weight="{}" fill="{}"{} {}>{}</text>"#,
        n(x),
        n(y),
        family,
        n(size),
        weight,
        esc(fill),
        track,
        extra,
        esc(s)
    )
}

/// Rough advance width of `s` (Inter metrics, good to a few percent).
pub fn width(s: &str, size: f32, weight: u32) -> f32 {
    let mut em = 0.0f32;
    for c in s.chars() {
        em += match c {
            ' ' => 0.26,
            'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | 'I' => 0.27,
            'f' | 't' | 'r' | '(' | ')' | '-' | '/' | '°' => 0.37,
            'm' | 'w' => 0.84,
            'M' | 'W' => 0.9,
            '%' | '@' => 0.88,
            '0'..='9' | '+' | '$' | '−' => 0.63,
            'A'..='Z' => 0.69,
            '…' => 0.8,
            '–' | '—' => 0.7,
            _ => 0.555,
        };
    }
    let w = if weight >= 600 { 1.045 } else { 1.0 };
    let track = if size >= 28.0 { -0.022 } else if size >= 17.0 { -0.015 } else { 0.0 };
    em * size * w + track * size * s.chars().count() as f32
}

/// Truncates with an ellipsis so the text fits `max_w`.
pub fn fit(s: &str, size: f32, weight: u32, max_w: f32) -> String {
    if width(s, size, weight) <= max_w {
        return s.to_string();
    }
    let mut out: String = s.to_string();
    while !out.is_empty() {
        out.pop();
        let t = format!("{}…", out.trim_end());
        if width(&t, size, weight) <= max_w {
            return t;
        }
    }
    "…".to_string()
}

/// Word-wraps into at most `max_lines` lines, the last one ellipsized.
pub fn wrap(s: &str, size: f32, weight: u32, max_w: f32, max_lines: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    if max_lines == 0 {
        return lines;
    }
    let mut cur = String::new();
    let words: Vec<&str> = s.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        let cand = if cur.is_empty() { words[i].to_string() } else { format!("{} {}", cur, words[i]) };
        if width(&cand, size, weight) <= max_w || cur.is_empty() {
            cur = cand;
            i += 1;
        } else if lines.len() + 1 == max_lines {
            // Last line: take the rest and ellipsize.
            let rest = format!("{} {}", cur, words[i..].join(" "));
            lines.push(fit(&rest, size, weight, max_w));
            return lines;
        } else {
            lines.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        lines.push(fit(&cur, size, weight, max_w));
    }
    lines
}

// ---- params ----------------------------------------------------------------

pub fn p_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(|x| x.as_str()).filter(|s| !s.is_empty())
}

/// A number, also accepted as a numeric string.
pub fn p_num(v: &Value, key: &str) -> Option<f64> {
    val_num(v.get(key)?)
}

pub fn val_num(x: &Value) -> Option<f64> {
    match x {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().trim_end_matches(['°', '%']).replace(',', "").parse().ok(),
        _ => None,
    }
    .filter(|f| f.is_finite())
}

pub fn p_bool(v: &Value, key: &str) -> Option<bool> {
    v.get(key).and_then(|x| x.as_bool())
}

pub fn p_arr<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[])
}

/// A safe colour: `#rgb`/`#rrggbb` or a system colour name; anything else is
/// replaced by `default` (so params can never inject markup).
pub fn color(s: Option<&str>, default: &str, dark: bool) -> String {
    let Some(s) = s else { return default.to_string() };
    let t = s.trim();
    if let Some(hex) = t.strip_prefix('#') {
        if matches!(hex.len(), 3 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return format!("#{}", &hex[..hex.len().min(6)]);
        }
    }
    let (l, d) = match t.to_ascii_lowercase().as_str() {
        "red" => ("#FF3B30", "#FF453A"),
        "orange" => ("#FF9500", "#FF9F0A"),
        "yellow" => ("#FFCC00", "#FFD60A"),
        "green" => ("#34C759", "#30D158"),
        "mint" => ("#00C7BE", "#63E6E2"),
        "teal" => ("#30B0C7", "#40C8E0"),
        "cyan" => ("#32ADE6", "#64D2FF"),
        "blue" => ("#007AFF", "#0A84FF"),
        "indigo" => ("#5856D6", "#5E5CE6"),
        "purple" => ("#AF52DE", "#BF5AF2"),
        "pink" => ("#FF2D55", "#FF375F"),
        "brown" => ("#A2845E", "#AC8E68"),
        "grey" | "gray" => ("#8E8E93", "#8E8E93"),
        _ => return default.to_string(),
    };
    (if dark { d } else { l }).to_string()
}

// ---- dates -----------------------------------------------------------------

pub const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];

/// `9:41` style 12-hour time without the period.
pub fn hm12(hour: u32, minute: u32) -> String {
    let h = match hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{}:{:02}", h, minute)
}

pub fn ampm(hour: u32) -> &'static str {
    if hour % 24 < 12 {
        "AM"
    } else {
        "PM"
    }
}

/// `10AM` style hour label.
pub fn hour_label(hour: u32) -> String {
    let h = match hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{}{}", h, ampm(hour))
}

/// Thousands-separated number with `decimals` places.
pub fn money(v: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, v.abs());
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i.to_string(), format!(".{}", f)),
        None => (s.clone(), String::new()),
    };
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}{}{}", if v < 0.0 { "-" } else { "" }, out, frac)
}

/// Whole number without a trailing `.0`.
pub fn whole(v: f64) -> String {
    format!("{}", v.round() as i64)
}

/// Deterministic pseudo-random stream (for sparklines and placeholders).
pub struct Rng(pub u64);
impl Rng {
    pub fn seeded(s: &str) -> Rng {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in s.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        Rng(h | 1)
    }
    /// 0..1
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % 10_000) as f32 / 10_000.0
    }
}

/// Day of week (0 = Monday) for a date `days` after `m`.
pub fn weekday_after(m: &Moment, days: u32) -> u32 {
    (m.weekday() + days) % 7
}

/// Arc of a circle from `a0` to `a1` degrees (clockwise from 12 o'clock).
pub fn arc(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> String {
    let pt = |a: f32| {
        let t = (a - 90.0).to_radians();
        (cx + r * t.cos(), cy + r * t.sin())
    };
    let sweep = (a1 - a0).clamp(0.0, 359.99);
    let (x0, y0) = pt(a0);
    let (x1, y1) = pt(a0 + sweep);
    format!(
        "M{} {}A{} {} 0 {} 1 {} {}",
        n(x0),
        n(y0),
        n(r),
        n(r),
        if sweep > 180.0 { 1 } else { 0 },
        n(x1),
        n(y1)
    )
}
