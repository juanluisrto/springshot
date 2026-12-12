//! Text measurement with the embedded Inter faces (the same bytes the
//! rasterizer uses by default).

use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};

static REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.otf");
static MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.otf");
static SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.otf");
static BOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-Bold.otf");

fn face(weight: u32) -> &'static [u8] {
    match weight {
        0..=449 => REGULAR,
        450..=549 => MEDIUM,
        550..=649 => SEMIBOLD,
        _ => BOLD,
    }
}

/// Advance width of `text` at `size` points (no kerning), plus `spacing`
/// points of letter-spacing per character.
pub fn width(text: &str, size: f32, weight: u32, spacing: f32) -> f32 {
    let Ok(font) = FontRef::new(face(weight)) else {
        return text.chars().count() as f32 * size * 0.56;
    };
    let charmap = font.charmap();
    let metrics = font.glyph_metrics(Size::new(size), LocationRef::default());
    let mut w = 0.0;
    for ch in text.chars() {
        let adv = charmap.map(ch).and_then(|g| metrics.advance_width(g)).unwrap_or(size * 0.56);
        w += adv + spacing;
    }
    w
}

/// `text` shortened with an ellipsis so it fits in `max` points.
pub fn truncate(text: &str, size: f32, weight: u32, spacing: f32, max: f32) -> String {
    if width(text, size, weight, spacing) <= max {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    while n > 1 {
        n -= 1;
        let mut s: String = chars[..n].iter().collect();
        s.truncate(s.trim_end().len());
        s.push('\u{2026}');
        if width(&s, size, weight, spacing) <= max {
            return s;
        }
    }
    chars.first().map(|c| format!("{c}\u{2026}")).unwrap_or_default()
}
