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

/// Fits a one-line label into `max` points the way the Home Screen does: a
/// label that is only slightly too wide is tightened (letter-spacing down to
/// -0.045 em, then the font down to 92 %) before anything is cut; longer ones
/// are truncated with a single ellipsis character (U+2026) at the normal
/// size. Returns the text to draw, its font size and its letter-spacing.
pub fn fit_label(text: &str, size: f32, weight: u32, max: f32) -> (String, f32, f32) {
    let normal = -size / 120.0;
    let n = text.chars().count().max(1) as f32;
    // The last character's spacing trails the text, so it does not count.
    let gaps = (n - 1.0).max(1.0);
    let natural = width(text, size, weight, 0.0);
    if natural + n * normal <= max {
        return (text.to_string(), size, normal);
    }
    let floor2 = |v: f32| (v * 100.0).floor() / 100.0;
    let needed = (max - natural) / gaps;
    if needed >= -size * 0.045 {
        return (text.to_string(), size, floor2(needed));
    }
    // natural * k + gaps * (-0.045 * size * k) = max
    let k = max / (natural - gaps * 0.045 * size);
    if k >= 0.92 {
        let small = floor2(size * k);
        return (text.to_string(), small, floor2(-0.045 * small));
    }
    let spacing = floor2(-size * 0.02);
    (truncate(text, size, weight, spacing, max), size, spacing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_tighten_before_truncating() {
        // Column pitch minus 4 on the 393- and 402-wide phones.
        for max in [86.6, 88.4] {
            let (s, size, sp) = fit_label("Photos", 12.0, 500, max);
            assert_eq!((s.as_str(), size, sp), ("Photos", 12.0, -0.1));
            let (s, size, sp) = fit_label("Google Calendar", 12.0, 500, max);
            assert_eq!(s, "Google Calendar");
            assert!(size >= 11.0 && sp < -0.1 && sp >= -0.55, "{size} {sp}");
            assert!(width(&s, size, 500, 0.0) + 14.0 * sp <= max + 0.01);
            let (s, size, _) = fit_label("A Very Long Application Name", 12.0, 500, max);
            assert!(s.ends_with('\u{2026}') && !s.contains("..."), "{s}");
            assert!(s.chars().count() > 10 && size == 12.0, "{s}");
        }
    }
}
