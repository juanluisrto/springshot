//! Shared helpers for the generic widgets: colours, tints, text, params.

use serde_json::Value;
use springshot_kit::shapes::{esc, num};
use springshot_kit::{Appearance, Moment, WidgetCtx, UI_DISPLAY, UI_TEXT};

pub const MARGIN: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub f32, pub f32, pub f32);

impl Rgb {
    pub const WHITE: Rgb = Rgb(255.0, 255.0, 255.0);
    pub const BLACK: Rgb = Rgb(0.0, 0.0, 0.0);

    pub fn hex(self) -> String {
        let c = |v: f32| v.round().clamp(0.0, 255.0) as u8;
        format!("#{:02X}{:02X}{:02X}", c(self.0), c(self.1), c(self.2))
    }

    /// `t` = 0 keeps self, 1 gives `o`.
    pub fn mix(self, o: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        Rgb(self.0 + (o.0 - self.0) * t, self.1 + (o.1 - self.1) * t, self.2 + (o.2 - self.2) * t)
    }

    /// Perceived lightness, 0..1.
    pub fn luma(self) -> f32 {
        (0.299 * self.0 + 0.587 * self.1 + 0.114 * self.2) / 255.0
    }

    pub fn from_hex(s: &str) -> Option<Rgb> {
        let h = s.strip_prefix('#')?;
        if !h.is_ascii() {
            return None;
        }
        let p = |a: &str| u8::from_str_radix(a, 16).ok().map(|v| v as f32);
        match h.len() {
            3 => {
                let d = |i: usize| p(&h[i..i + 1]).map(|v| v * 17.0);
                Some(Rgb(d(0)?, d(1)?, d(2)?))
            }
            6 | 8 => Some(Rgb(p(&h[0..2])?, p(&h[2..4])?, p(&h[4..6])?)),
            _ => None,
        }
    }

    pub fn named(s: &str) -> Option<Rgb> {
        let hex = match s.to_ascii_lowercase().as_str() {
            "green" => "#12A06A",
            "blue" => "#2F7BF6",
            "purple" => "#7B5BE8",
            "red" => "#E5484D",
            "orange" => "#F5820B",
            "yellow" => "#E8AE0C",
            "teal" => "#14A3B8",
            "pink" => "#EC4C8C",
            "grey" | "gray" => "#8E8E93",
            "indigo" => "#5856D6",
            "mint" => "#1FBFA8",
            "cyan" => "#2AA9E0",
            "brown" => "#A2845E",
            "black" => "#1C1C1E",
            "white" => "#FFFFFF",
            _ => return None,
        };
        Rgb::from_hex(hex)
    }

    pub fn parse(s: &str) -> Option<Rgb> {
        let s = s.trim();
        Rgb::from_hex(s).or_else(|| Rgb::named(s))
    }
}

pub const TINT_NAMES: &[&str] =
    &["green", "blue", "purple", "red", "orange", "yellow", "teal", "pink", "grey", "indigo", "mint", "cyan", "brown"];

/// Card colours for the current appearance.
pub struct Theme {
    pub dark: bool,
    pub card: Rgb,
    pub primary: &'static str,
    pub secondary: &'static str,
    pub tertiary: &'static str,
    pub separator: &'static str,
}

impl Theme {
    pub fn of(ctx: &WidgetCtx) -> Theme {
        if ctx.appearance == Appearance::Dark {
            Theme {
                dark: true,
                card: Rgb(28.0, 28.0, 30.0),
                primary: "#FFFFFF",
                secondary: "#98989F",
                tertiary: "#48484A",
                separator: "#38383A",
            }
        } else {
            Theme {
                dark: false,
                card: Rgb::WHITE,
                primary: "#0B0B0C",
                secondary: "#8E8E93",
                tertiary: "#C7C7CC",
                separator: "#E5E5EA",
            }
        }
    }

    pub fn background(&self, ctx: &WidgetCtx) -> String {
        format!(r#"<rect width="{}" height="{}" fill="{}"/>"#, num(ctx.width), num(ctx.height), self.card.hex())
    }
}

/// A tint and the shades derived from it for the current appearance.
pub struct Tint {
    pub base: Rgb,
    /// Solid fills: progress, bars, rings.
    pub fill: String,
    /// Pale track behind a fill.
    pub track: String,
    /// Pale button background.
    pub btn: String,
    /// Text on the pale button background.
    pub ink: String,
    /// Header glyph colour.
    pub symbol: String,
    pub shade_dark: String,
    pub shade_light: String,
}

impl Tint {
    pub fn new(base: Rgb, th: &Theme) -> Tint {
        if th.dark {
            Tint {
                base,
                fill: base.mix(Rgb::WHITE, 0.10).hex(),
                track: base.mix(th.card, 0.82).hex(),
                btn: base.mix(th.card, 0.80).hex(),
                ink: base.mix(Rgb::WHITE, 0.42).hex(),
                symbol: base.mix(Rgb::WHITE, 0.18).hex(),
                shade_dark: base.mix(th.card, 0.28).hex(),
                shade_light: base.mix(Rgb::WHITE, 0.45).hex(),
            }
        } else {
            Tint {
                base,
                fill: base.hex(),
                track: base.mix(Rgb::WHITE, 0.80).hex(),
                btn: base.mix(Rgb::WHITE, 0.80).hex(),
                ink: base.mix(Rgb::BLACK, 0.40).hex(),
                symbol: base.mix(Rgb::BLACK, 0.16).hex(),
                shade_dark: base.mix(Rgb::BLACK, 0.42).hex(),
                shade_light: base.mix(Rgb::WHITE, 0.42).hex(),
            }
        }
    }

    pub fn from_value(v: Option<&Value>, default: &str, th: &Theme) -> Tint {
        let base = v
            .and_then(Value::as_str)
            .and_then(Rgb::parse)
            .or_else(|| Rgb::named(default))
            .unwrap_or(Rgb(18.0, 160.0, 106.0));
        Tint::new(base, th)
    }

    pub fn from_params(p: &Value, default: &str, th: &Theme) -> Tint {
        Tint::from_value(p.get("tint").or_else(|| p.get("color")), default, th)
    }

    /// Resolves a shade name ("dark", "base", "light", "track"), an index
    /// (0 = dark, 1 = base, 2 = light) or any colour to a fill.
    pub fn shade(&self, v: &Value) -> String {
        match v {
            Value::Number(n) => match n.as_i64().unwrap_or(1).rem_euclid(3) {
                0 => self.shade_dark.clone(),
                1 => self.fill.clone(),
                _ => self.shade_light.clone(),
            },
            Value::String(s) => match s.to_ascii_lowercase().as_str() {
                "dark" | "deep" => self.shade_dark.clone(),
                "base" | "mid" | "tint" | "" => self.fill.clone(),
                "light" | "pale" => self.shade_light.clone(),
                "track" | "empty" => self.track.clone(),
                other => Rgb::parse(other).map(Rgb::hex).unwrap_or_else(|| self.fill.clone()),
            },
            _ => self.fill.clone(),
        }
    }
}

// ---------- params ----------

pub fn is_empty(p: &Value) -> bool {
    match p {
        Value::Null => true,
        Value::Object(m) => m.is_empty(),
        _ => false,
    }
}

pub fn pstr<'a>(p: &'a Value, key: &str) -> Option<&'a str> {
    p.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

pub fn pnum(p: &Value, key: &str) -> Option<f32> {
    p.get(key).and_then(as_num)
}

pub fn as_num(v: &Value) -> Option<f32> {
    match v {
        Value::Number(n) => n.as_f64().map(|f| f as f32),
        Value::String(s) => s.trim().parse::<f32>().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

/// A value as display text: strings as-is, whole numbers without decimals.
pub fn disp(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(i.to_string())
            } else {
                n.as_f64().map(|f| fmt_num(f as f32))
            }
        }
        _ => None,
    }
}

pub fn fmt_num(f: f32) -> String {
    if (f - f.round()).abs() < 0.005 {
        format!("{}", f.round() as i64)
    } else {
        let s = format!("{:.2}", f);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

// ---------- text ----------

/// Approximate advance width of `s` in Inter at `size`/`weight`.
pub fn tw(s: &str, size: f32, weight: u32) -> f32 {
    let mut em = 0.0f32;
    for c in s.chars() {
        em += match c {
            ' ' => 0.27,
            '1' => 0.46,
            '0'..='9' => 0.63,
            'i' | 'l' | 'j' | '\'' | '.' | ',' | ':' | ';' | '|' | '!' => 0.26,
            'I' => 0.28,
            'f' | 't' | 'r' => 0.37,
            'm' => 0.87,
            'w' => 0.79,
            'M' => 0.88,
            'W' => 0.96,
            'J' | 'L' | 'E' | 'F' => 0.59,
            '-' => 0.45,
            '+' | '=' | '<' | '>' | '~' => 0.65,
            '/' => 0.38,
            '%' => 0.86,
            '(' | ')' => 0.36,
            '\u{2013}' | '\u{2212}' => 0.6,
            '\u{2014}' | '\u{2026}' => 0.9,
            '\u{201C}' | '\u{201D}' | '"' => 0.42,
            'a'..='z' => 0.57,
            'A'..='Z' => 0.69,
            _ => 0.6,
        };
    }
    let wf = match weight {
        0..=450 => 1.0,
        451..=550 => 1.02,
        551..=650 => 1.045,
        _ => 1.075,
    };
    let df = if size >= 20.0 { 0.97 } else { 1.0 };
    em * size * wf * df
}

pub fn ellipsize(s: &str, max_w: f32, size: f32, weight: u32) -> String {
    if tw(s, size, weight) <= max_w {
        return s.to_string();
    }
    let mut out: Vec<char> = s.chars().collect();
    while !out.is_empty() {
        out.pop();
        let t: String = out.iter().collect::<String>().trim_end().to_string() + "\u{2026}";
        if tw(&t, size, weight) <= max_w {
            return t;
        }
    }
    String::new()
}

/// Greedy word wrap by estimated width.
pub fn wrap(s: &str, max_w: f32, size: f32, weight: u32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            // A word wider than the line is broken by characters.
            let mut word = word.to_string();
            while tw(&word, size, weight) > max_w && word.chars().count() > 1 {
                if !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                let chars: Vec<char> = word.chars().collect();
                let mut k = chars.len() - 1;
                while k > 1 && tw(&chars[..k].iter().collect::<String>(), size, weight) > max_w {
                    k -= 1;
                }
                // Prefer breaking after a separator, and never strand a
                // couple of characters on the next line.
                if let Some(j) = (k / 2 + 1..=k).rev().find(|j| matches!(chars[j - 1], '-' | '/' | '_' | '.' | '?' | '&' | '=')) {
                    k = j;
                } else if chars.len() - k <= 2 && k > 4 {
                    k = chars.len() - 3;
                }
                lines.push(chars[..k].iter().collect());
                word = chars[k..].iter().collect();
            }
            let word = word.as_str();
            let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if tw(&cand, size, weight) <= max_w || cur.is_empty() {
                cur = cand;
            } else {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            }
        }
        lines.push(cur);
    }
    lines
}

pub fn font_for(size: f32) -> &'static str {
    if size >= 20.0 {
        UI_DISPLAY
    } else {
        UI_TEXT
    }
}

/// One `<text>` element. `anchor` is start | middle | end.
#[allow(clippy::too_many_arguments)]
pub fn text(x: f32, y: f32, size: f32, weight: u32, fill: &str, anchor: &str, ls: f32, s: &str) -> String {
    text_op(x, y, size, weight, fill, anchor, ls, 1.0, s)
}

#[allow(clippy::too_many_arguments)]
pub fn text_op(x: f32, y: f32, size: f32, weight: u32, fill: &str, anchor: &str, ls: f32, opacity: f32, s: &str) -> String {
    let mut extra = String::new();
    if anchor != "start" {
        extra.push_str(&format!(r#" text-anchor="{anchor}""#));
    }
    if ls != 0.0 {
        extra.push_str(&format!(r#" letter-spacing="{}""#, num(ls)));
    }
    if opacity < 1.0 {
        extra.push_str(&format!(r#" fill-opacity="{}""#, num(opacity)));
    }
    format!(
        r#"<text x="{}" y="{}" font-family="{}" font-size="{}" font-weight="{}" fill="{}"{}>{}</text>"#,
        num(x),
        num(y),
        font_for(size),
        num(size),
        weight,
        fill,
        extra,
        esc(s)
    )
}

pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32, fill: &str) -> String {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{}"/>"#,
        num(x),
        num(y),
        num(w.max(0.0)),
        num(h.max(0.0)),
        num(r),
        fill
    )
}

/// Header row shared by the cards: optional glyph and an uppercase,
/// letter-spaced grey title. Returns the y of the header's bottom edge.
#[allow(clippy::too_many_arguments)]
pub fn header(o: &mut String, p: &Value, x: f32, y: f32, max_w: f32, sym_color: &str, title_color: &str, opacity: f32) -> f32 {
    let mut tx = x;
    let mut any = false;
    if let Some(s) = super::symbols::from_params(p, x, y - 0.5, 14.0, sym_color) {
        o.push_str(&s);
        tx += 20.0;
        any = true;
    }
    let title = pstr(p, "title").or_else(|| pstr(p, "eyebrow"));
    if let Some(t) = title {
        let t = ellipsize(&t.to_uppercase(), max_w - (tx - x) - 4.0, 12.3, 600);
        o.push_str(&text_op(tx, y + 10.8, 11.0, 600, title_color, "start", 1.3, opacity, &t));
        any = true;
    }
    if any {
        y + 14.0
    } else {
        y - 6.0
    }
}

// ---------- dates ----------

/// Days since 1970-01-01 for a civil date.
pub fn day_number(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y as i64 - 1 } else { y as i64 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parses `YYYY-MM-DD` (anything after the date is ignored).
pub fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let s = s.trim();
    if s.len() < 10 || !s.is_ascii() {
        return None;
    }
    let y: i32 = s.get(0..4)?.parse().ok()?;
    let m: u32 = s.get(5..7)?.parse().ok()?;
    let d: u32 = s.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

pub fn today_number(now: &Moment) -> i64 {
    day_number(now.year, now.month, now.day)
}

pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

pub const WEEKDAY_INITIALS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
