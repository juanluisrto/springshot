//! The contract between the engine and anything that draws a widget.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetFamily {
    /// 2x2 icon cells.
    Small,
    /// 4x2 icon cells.
    Medium,
    /// 4x4 icon cells.
    Large,
}

/// A wall-clock moment the scene is "taken" at. No time zones: it is what the
/// phone shows. Supplied by the scene so renders are deterministic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    pub year: i32,
    /// 1-12
    pub month: u32,
    /// 1-31
    pub day: u32,
    /// 0-23
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Default for Moment {
    /// Tuesday 9 June 2026, 9:41:00.
    fn default() -> Self {
        Moment { year: 2026, month: 6, day: 9, hour: 9, minute: 41, second: 0 }
    }
}

impl Moment {
    /// Parses `YYYY-MM-DDTHH:MM[:SS]` (a trailing zone/offset is ignored).
    pub fn parse(s: &str) -> Option<Moment> {
        if s.len() < 16 || !s.is_ascii() {
            return None;
        }
        let num = |a: usize, z: usize| s.get(a..z)?.parse::<u32>().ok();
        let m = Moment {
            year: s.get(0..4)?.parse().ok()?,
            month: num(5, 7)?,
            day: num(8, 10)?,
            hour: num(11, 13)?,
            minute: num(14, 16)?,
            second: if s.len() >= 19 { num(17, 19).unwrap_or(0) } else { 0 },
        };
        if !(1..=12).contains(&m.month) || !(1..=31).contains(&m.day) || m.hour > 23 || m.minute > 59 {
            return None;
        }
        Some(m)
    }

    /// 0 = Monday .. 6 = Sunday.
    pub fn weekday(&self) -> u32 {
        // Sakamoto's algorithm (0 = Sunday), shifted to Monday-first.
        const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let mut y = self.year;
        if self.month < 3 {
            y -= 1;
        }
        let dow = (y + y / 4 - y / 100 + y / 400 + T[(self.month as usize - 1) % 12] + self.day as i32).rem_euclid(7);
        ((dow + 6) % 7) as u32
    }

    pub fn days_in_month(&self) -> u32 {
        match self.month {
            4 | 6 | 9 | 11 => 30,
            2 => {
                if (self.year % 4 == 0 && self.year % 100 != 0) || self.year % 400 == 0 {
                    29
                } else {
                    28
                }
            }
            _ => 31,
        }
    }
}

/// Everything a widget renderer may depend on. A renderer is a pure function
/// of (`kind`, `params`, `WidgetCtx`).
#[derive(Debug, Clone)]
pub struct WidgetCtx {
    /// Widget size in points. The renderer must fill exactly this box.
    pub width: f32,
    pub height: f32,
    pub family: WidgetFamily,
    pub appearance: Appearance,
    pub now: Moment,
    /// Unique per widget instance. Prefix every `id` you emit (gradients,
    /// clip paths, filters) with it so two widgets never collide.
    pub id_prefix: String,
    /// Nominal continuous corner radius the engine will clip the widget to,
    /// in points (for layouts that follow the corner).
    pub corner_radius: f32,
}

/// What a widget renderer returns: SVG markup in points, origin at the
/// widget's top-left corner, covering `0..width` x `0..height`.
///
/// * Draw your own full-bleed background (the engine does not).
/// * Do NOT round the corners or draw a shadow: the engine clips to the
///   continuous-corner shape and adds the shadow.
/// * `defs` holds gradient/clipPath/filter/mask definitions (the content of
///   a `<defs>` element, without the wrapper); `body` holds the drawing.
/// * Text: use `<text>` with `font-family` set to one of the `UI_*`
///   constants from this crate. No external references of any kind.
#[derive(Debug, Clone, Default)]
pub struct WidgetSvg {
    pub defs: String,
    pub body: String,
}

/// Something that knows how to draw some widget kinds. Hosts can register
/// their own providers next to the built-in ones.
pub trait WidgetProvider: Send + Sync {
    /// `None` when this provider does not know `kind`; `Some(Err(msg))` when
    /// it does but `params` are invalid.
    fn render(&self, kind: &str, params: &serde_json::Value, ctx: &WidgetCtx) -> Option<Result<WidgetSvg, String>>;

    /// The kinds this provider draws, for listings and error messages.
    fn kinds(&self) -> Vec<&'static str>;
}

/// Wraps a [`WidgetSvg`] into a standalone SVG document clipped to the widget
/// shape, for previews and tests.
pub fn standalone(svg: &WidgetSvg, ctx: &WidgetCtx) -> String {
    let d = crate::shapes::continuous_rect(0.0, 0.0, ctx.width, ctx.height, ctx.corner_radius);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs><clipPath id="{p}-shape"><path d="{d}"/></clipPath>{defs}</defs><g clip-path="url(#{p}-shape)">{body}</g></svg>"#,
        w = ctx.width,
        h = ctx.height,
        p = ctx.id_prefix,
        d = d,
        defs = svg.defs,
        body = svg.body
    )
}
