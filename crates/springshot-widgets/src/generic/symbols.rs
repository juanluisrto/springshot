//! A small built-in glyph set, drawn on a 24x24 grid.

use serde_json::Value;
use springshot_kit::shapes::{esc, num};

pub enum Part {
    Fill(&'static str),
    /// Round-capped stroke of the given width (in 24-grid units).
    Stroke(&'static str, f32),
    /// Filled and stroked (softens corners).
    Both(&'static str, f32),
}
use Part::*;

const FIGURE: &[Part] = &[
    Stroke("M3.2 3.4h17.6", 1.9),
    Stroke("M6.8 3.6L9.6 12h4.8l2.8-8.4", 2.1),
    Fill("M9.8 7.7a2.2 2.2 0 1 0 4.4 0a2.2 2.2 0 1 0-4.4 0Z"),
    Both("M9.9 12h4.2v4.6H9.9Z", 1.4),
    Stroke("M10.5 16.8l-.6 4.6M13.5 16.8l.6 4.6", 2.1),
];
const STAND: &[Part] = &[
    Fill("M9.6 4.2a2.4 2.4 0 1 0 4.8 0a2.4 2.4 0 1 0-4.8 0Z"),
    Stroke("M5.2 7.6L12 10.4l6.8-2.8", 2.2),
    Stroke("M12 10.4v5.4M12 15.6l-3.4 6M12 15.6l3.4 6", 2.2),
];
const PERSON: &[Part] = &[
    Fill("M12 3a4 4 0 1 0 0 8a4 4 0 1 0 0-8Z"),
    Fill("M4 21c0-4.4 3.6-7.5 8-7.5s8 3.1 8 7.5Z"),
];
const DROP: &[Part] = &[Fill("M12 2.3C12 2.3 5.4 9.9 5.4 14.6a6.6 6.6 0 0 0 13.2 0C18.6 9.9 12 2.3 12 2.3Z")];
const BOOK: &[Part] = &[
    Fill("M11.1 6.3C9.5 5.1 7.3 4.5 4.6 4.5c-.9 0-1.6.6-1.6 1.4v11.5c0 .8.7 1.4 1.5 1.4 2.6 0 4.8.5 6.6 1.7Z"),
    Fill("M12.9 6.3c1.6-1.2 3.8-1.8 6.5-1.8.9 0 1.6.6 1.6 1.4v11.5c0 .8-.7 1.4-1.5 1.4-2.6 0-4.8.5-6.6 1.7Z"),
];
const DUMBBELL: &[Part] = &[
    Fill("M8.6 10.9h6.8v2.2H8.6Z"),
    Fill("M6.2 5.5h.6a1.2 1.2 0 0 1 1.2 1.2v10.6a1.2 1.2 0 0 1-1.2 1.2h-.6a1.2 1.2 0 0 1-1.2-1.2V6.7a1.2 1.2 0 0 1 1.2-1.2Z"),
    Fill("M2.6 8.5H3a1.1 1.1 0 0 1 1.1 1.1v4.8A1.1 1.1 0 0 1 3 15.5h-.4a1.1 1.1 0 0 1-1.1-1.1V9.6a1.1 1.1 0 0 1 1.1-1.1Z"),
    Fill("M17.2 5.5h.6A1.2 1.2 0 0 1 19 6.7v10.6a1.2 1.2 0 0 1-1.2 1.2h-.6a1.2 1.2 0 0 1-1.2-1.2V6.7a1.2 1.2 0 0 1 1.2-1.2Z"),
    Fill("M21 8.5h.4a1.1 1.1 0 0 1 1.1 1.1v4.8a1.1 1.1 0 0 1-1.1 1.1H21a1.1 1.1 0 0 1-1.1-1.1V9.6A1.1 1.1 0 0 1 21 8.5Z"),
];
const FLAME: &[Part] = &[Fill(
    "M12.6 2c.5 3-.9 4.8-2.5 6.6-1.7 1.9-3.6 3.9-3.6 6.9 0 3.4 2.5 6 5.7 6s5.8-2.6 5.8-6c0-2.3-1-4.2-2.2-5.5-.3 1.4-.9 2.3-1.9 2.9.5-3.7-.1-7.5-1.3-10.9Z",
)];
const STAR: &[Part] = &[Both("M12 2.8L14.5 9.2L21.3 9.6L16 13.9L17.8 20.5L12 16.8L6.2 20.5L8 13.9L2.7 9.6L9.5 9.2Z", 1.4)];
const HEART: &[Part] = &[Fill(
    "M12 20.8s-8.5-5.1-8.5-11.2C3.5 6.6 5.8 4.4 8.4 4.4c1.5 0 2.8.7 3.6 1.9.8-1.2 2.1-1.9 3.6-1.9 2.6 0 4.9 2.2 4.9 5.2 0 6.1-8.5 11.2-8.5 11.2Z",
)];
const CHECK: &[Part] = &[Stroke("M5 12.6l4.6 4.6L19 7.4", 2.5)];
const MOON: &[Part] = &[Fill("M20.2 14.6A8.6 8.6 0 0 1 9.4 3.8a8.6 8.6 0 1 0 10.8 10.8Z")];
const CUP: &[Part] = &[
    Fill("M4.5 8.5h12V15a4.5 4.5 0 0 1-4.5 4.5H9A4.5 4.5 0 0 1 4.5 15Z"),
    Stroke("M16.5 10.5h1.2a2.4 2.4 0 0 1 0 4.8h-1.2", 1.8),
    Stroke("M8.3 3v2.6M12.3 3v2.6", 1.7),
];
const BOLT: &[Part] = &[Both("M13.6 2.6L5.6 13.4h5.2l-1 8 8.6-11.2h-5.6Z", 1.2)];
const LEAF: &[Part] = &[
    Fill("M19.6 4.4C12 3.8 5.4 7.4 5.4 14c0 1.2.3 2.3.8 3.3 2-4 5-6.6 8.8-8.3-3.3 2.3-5.8 5.4-7.3 9.6 1 .6 2 .9 3.2.9 6.6 0 9.5-6.6 8.7-15.1Z"),
    Stroke("M4.5 20.5l3.2-3.4", 1.7),
];
const COIN: &[Part] = &[Stroke("M12 3.6a8.4 8.4 0 1 0 0 16.8a8.4 8.4 0 1 0 0-16.8Z", 2.0), Stroke("M12 8.4v7.2", 2.0)];
const PENCIL: &[Part] = &[
    Both("M15.2 5.6l3.2 3.2L8.6 18.6l-4 .8.8-4Z", 1.3),
    Both("M17.2 3.6l3.2 3.2-.9.9-3.2-3.2Z", 1.3),
];
const RUN: &[Part] = &[
    Fill("M13.3 4.4a2.2 2.2 0 1 0 4.4 0a2.2 2.2 0 1 0-4.4 0Z"),
    Stroke("M13.4 8.8L11 14.2l3.6 2.4-.6 5", 2.1),
    Stroke("M11 14.2l-2.4 3.6-4.2.4", 2.1),
    Stroke("M7.6 11.2l5.8-2.4 3.2 3 3.2-.4", 2.1),
];
const BED: &[Part] = &[
    Stroke("M3 6v13M3 16h18M21 19v-5.5a3 3 0 0 0-3-3h-6.5V16", 1.9),
    Fill("M5.3 12.1a1.9 1.9 0 1 0 3.8 0a1.9 1.9 0 1 0-3.8 0Z"),
];
const PLUS: &[Part] = &[Stroke("M12 5v14M5 12h14", 2.3)];
const MINUS: &[Part] = &[Stroke("M5 12h14", 2.3)];
const CHEVRON_LEFT: &[Part] = &[Stroke("M14.6 5.4L8 12l6.6 6.6", 2.5)];
const CHEVRON_RIGHT: &[Part] = &[Stroke("M9.4 5.4L16 12l-6.6 6.6", 2.5)];
const CIRCLE: &[Part] = &[Fill("M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16Z")];
const CLOCK: &[Part] = &[Stroke("M12 3.6a8.4 8.4 0 1 0 0 16.8a8.4 8.4 0 1 0 0-16.8Z", 2.0), Stroke("M12 7.6V12l3 2", 2.0)];
const CALENDAR: &[Part] = &[
    Stroke("M5.5 5.5h13a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2v-10a2 2 0 0 1 2-2Z", 1.9),
    Stroke("M3.8 10h16.4M8 3.4v3.4M16 3.4v3.4", 1.9),
];

pub const NAMES: &[&str] = &[
    "figure", "pullup", "person", "drop", "book", "dumbbell", "flame", "star", "heart", "check", "moon", "cup", "bolt", "leaf", "coin",
    "pencil", "run", "bed", "plus", "minus", "chevron-left", "chevron-right", "circle", "clock", "calendar",
];

pub fn glyph(name: &str) -> Option<&'static [Part]> {
    Some(match name.to_ascii_lowercase().as_str() {
        "figure" => STAND,
        "pullup" | "pull-up" => FIGURE,
        "person" => PERSON,
        "drop" | "water" => DROP,
        "book" => BOOK,
        "dumbbell" => DUMBBELL,
        "flame" | "fire" => FLAME,
        "star" => STAR,
        "heart" => HEART,
        "check" | "checkmark" => CHECK,
        "moon" => MOON,
        "cup" | "coffee" => CUP,
        "bolt" => BOLT,
        "leaf" => LEAF,
        "coin" => COIN,
        "pencil" => PENCIL,
        "run" => RUN,
        "bed" => BED,
        "plus" => PLUS,
        "minus" => MINUS,
        "chevron-left" | "back" => CHEVRON_LEFT,
        "chevron-right" => CHEVRON_RIGHT,
        "circle" | "dot" => CIRCLE,
        "clock" => CLOCK,
        "calendar" => CALENDAR,
        _ => return None,
    })
}

/// Draws a named glyph in a `size` box at (`x`, `y`).
pub fn draw(name: &str, x: f32, y: f32, size: f32, color: &str) -> Option<String> {
    let parts = glyph(name)?;
    let mut o = format!(r#"<g transform="translate({} {}) scale({})">"#, num(x), num(y), num(size / 24.0));
    for p in parts {
        match p {
            Fill(d) => o.push_str(&format!(r#"<path d="{d}" fill="{color}"/>"#)),
            Stroke(d, w) => o.push_str(&format!(
                r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#,
                num(*w)
            )),
            Both(d, w) => o.push_str(&format!(
                r#"<path d="{d}" fill="{color}" stroke="{color}" stroke-width="{}" stroke-linejoin="round"/>"#,
                num(*w)
            )),
        }
    }
    o.push_str("</g>");
    Some(o)
}

/// Like [`draw`] with an explicit stroke opacity/weight override for chrome
/// glyphs (stepper signs, chevrons).
pub fn draw_op(name: &str, x: f32, y: f32, size: f32, color: &str, opacity: f32) -> String {
    match draw(name, x, y, size, color) {
        Some(g) => format!(r#"<g opacity="{}">{}</g>"#, num(opacity), g),
        None => String::new(),
    }
}

/// Custom 24x24 path data (`symbolPath`), filled.
pub fn draw_path(d: &str, x: f32, y: f32, size: f32, color: &str) -> String {
    format!(
        r#"<path transform="translate({} {}) scale({})" d="{}" fill="{}" fill-rule="evenodd"/>"#,
        num(x),
        num(y),
        num(size / 24.0),
        esc(d),
        color
    )
}

/// Resolves `symbolPath` / `symbol` from widget params.
pub fn from_params(p: &Value, x: f32, y: f32, size: f32, color: &str) -> Option<String> {
    if let Some(d) = p.get("symbolPath").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        return Some(draw_path(d, x, y, size, color));
    }
    let name = p.get("symbol").and_then(Value::as_str)?;
    draw(name, x, y, size, color)
}
