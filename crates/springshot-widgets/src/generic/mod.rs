//! Brand-neutral widgets for mocking up a third-party app's widget from
//! plain JSON: `stat`, `list`, `text`, `countdown`, `ring`.
//!
//! Every renderer is a pure function of (`params`, `ctx`), lays out from
//! `ctx.width` / `ctx.height`, and falls back to a believable demo for `{}`.
//!
//! Params (all optional; examples in `examples/widgets/*.json`):
//!
//! * common: `title`, `symbol` (see [`symbol_names`]) or `symbolPath`
//!   (24x24 path data), `tint` (see [`tint_names`] or `#RRGGBB`).
//! * `stat`: `value`, `goal`, `unit`, `caption`, `progress` (0..1, default
//!   value/goal), `segments` (`["dark","base","light"]` or
//!   `[{value, shade}]`), `chart` `{type: "bars"|"squares", days, labels,
//!   max, today}` (bars: numbers; squares: an array of shades per day),
//!   `buttons` (1-4 of `"+6"`, `"<"`, `{type:"stepper", label,
//!   minusDisabled}`, `{label, dot}`, `{symbol, label}`), and for large
//!   `heatmap` (`true`, a flat 0..1 array in weeks of 7, Monday first, `null`
//!   = future) and `history` (`[{label, detail, value, dot}]`).
//! * `list`: `count`, `style` (`circle`|`check`|`dot`|`none`), `rows`
//!   (strings or `{text, value, done, style, color}`), `columns`, `empty`.
//! * `text`: `eyebrow`, `text`, `footnote`, `unit`, `caption`, `big`, `align`
//!   (`center`), `background` (colour, `"tint"`, `[c1, c2, ..]` or
//!   `{gradient, angle}`).
//! * `countdown`: `date` (`YYYY-MM-DD`), `start`, `progress`, `unit`, `style`
//!   (`bar`|`ring`).
//! * `ring`: `rings` (1-3 of `{label, value, goal, unit, progress, tint}`)
//!   or a single ring's fields at the top level, `center` (`{value, label}`).

mod countdown;
mod list;
mod ring;
mod stat;
pub mod symbols;
mod text;
mod util;

use springshot_kit::{WidgetCtx, WidgetSvg};

/// `None` when `kind` is not one of this module's kinds.
pub fn render(kind: &str, params: &serde_json::Value, ctx: &WidgetCtx) -> Option<Result<WidgetSvg, String>> {
    Some(match kind {
        "stat" => stat::render(params, ctx),
        "list" => list::render(params, ctx),
        "text" => text::render(params, ctx),
        "countdown" => countdown::render(params, ctx),
        "ring" => ring::render(params, ctx),
        _ => return None,
    })
}

pub fn kinds() -> Vec<&'static str> {
    vec!["stat", "list", "text", "countdown", "ring"]
}

/// Names accepted by `params.symbol`.
pub fn symbol_names() -> &'static [&'static str] {
    symbols::NAMES
}

/// Names accepted by `params.tint` (any `#RRGGBB` works too).
pub fn tint_names() -> &'static [&'static str] {
    util::TINT_NAMES
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use springshot_kit::{render_png, widget, Appearance, Fonts, Moment, WidgetFamily};

    fn ctx(family: WidgetFamily, appearance: Appearance) -> WidgetCtx {
        let (width, height) = match family {
            WidgetFamily::Small => (158.0, 158.0),
            WidgetFamily::Medium => (338.0, 158.0),
            WidgetFamily::Large => (338.0, 354.0),
        };
        WidgetCtx { width, height, family, appearance, now: Moment::default(), id_prefix: "t7".into(), corner_radius: 24.0 }
    }

    fn check(kind: &str, params: &Value) {
        let fonts = Fonts::default();
        for family in [WidgetFamily::Small, WidgetFamily::Medium, WidgetFamily::Large] {
            for appearance in [Appearance::Light, Appearance::Dark] {
                let c = ctx(family, appearance);
                let svg = render(kind, params, &c)
                    .unwrap_or_else(|| panic!("{kind} not handled"))
                    .unwrap_or_else(|e| panic!("{kind} {family:?}: {e}"));
                assert!(svg.body.contains("<rect"), "{kind}: no background");
                for part in [&svg.defs, &svg.body] {
                    for (i, _) in part.match_indices(" id=\"") {
                        assert!(part[i + 5..].starts_with("t7-"), "{kind}: id without prefix");
                    }
                    assert!(!part.contains("NaN") && !part.contains("inf"), "{kind} {family:?}: non-finite number");
                }
                let doc = widget::standalone(&svg, &c);
                let png = render_png(&doc, 1.0, &fonts).unwrap_or_else(|e| panic!("{kind} {family:?} {appearance:?}: {e}"));
                assert!(png.len() > 500, "{kind}: empty render");
            }
        }
    }

    #[test]
    fn every_kind_renders_with_defaults() {
        for kind in kinds() {
            check(kind, &json!({}));
            check(kind, &Value::Null);
        }
    }

    #[test]
    fn unknown_kind_is_none() {
        assert!(render("nope", &json!({}), &ctx(WidgetFamily::Small, Appearance::Light)).is_none());
    }

    #[test]
    fn stat_variants_render() {
        check(
            "stat",
            &json!({
                "title": "Workouts", "symbol": "dumbbell", "tint": "red", "value": 3, "goal": 5,
                "caption": "2 to go this week", "segments": ["dark", "base", "light"],
                "chart": {"type": "squares", "days": [["base", "light"], [], [], ["dark"], ["base"], ["dark"], ["base", "light"]]},
                "buttons": ["<", {"label": "Boxing", "dot": "dark"}, {"label": "Jiu-jitsu", "dot": "base"}, {"label": "Running", "dot": "light"}],
                "history": [{"label": "Boxing", "detail": "Mon", "value": "45 min"}, "Running"],
                "heatmap": [0, 1, 0.5, null, 0.2, 1, 0, 1, 1, 0]
            }),
        );
        check("stat", &json!({"value": "1,204", "unit": "steps", "tint": "#FF2D55", "symbolPath": "M2 2h20v20H2Z"}));
        check("stat", &json!({"title": "Empty"}));
        check("stat", &json!({"value": 5, "goal": 0, "chart": {"days": []}, "buttons": [{"symbol": "plus"}, 3]}));
    }

    #[test]
    fn other_variants_render() {
        check("list", &json!({"title": "Groceries", "style": "dot", "rows": ["Milk", {"text": "Eggs", "value": 12, "color": "red"}]}));
        check("list", &json!({"rows": []}));
        check("text", &json!({"text": "42", "unit": "km", "eyebrow": "This week", "background": ["#FF9500", "#FF2D55"]}));
        check("text", &json!({"text": "A very long quote that needs to wrap over several lines to fit in the card at all.", "background": "tint", "align": "center"}));
        check("countdown", &json!({"title": "Launch", "date": "2026-07-01", "start": "2026-05-01", "style": "ring"}));
        check("countdown", &json!({"date": "2020-01-01"}));
        check("ring", &json!({"value": 6, "goal": 8, "label": "Glasses", "tint": "blue", "center": {"value": "6", "label": "of 8"}}));
    }

    /// Every `<rect>` stays inside the card (catches rows running off the bottom).
    fn rects_inside(svg: &str, w: f32, h: f32) -> bool {
        svg.match_indices("<rect ").all(|(i, _)| {
            let tag = &svg[i..i + svg[i..].find('>').unwrap()];
            let attr = |k: &str| {
                tag.find(&format!(" {k}=\"")).map(|j| {
                    let v = &tag[j + k.len() + 3..];
                    v[..v.find('"').unwrap()].parse::<f32>().unwrap()
                })
            };
            let (x, y) = (attr("x").unwrap_or(0.0), attr("y").unwrap_or(0.0));
            x + attr("width").unwrap_or(0.0) <= w + 0.5 && y + attr("height").unwrap_or(0.0) <= h + 0.5
        })
    }

    #[test]
    fn odd_params_stay_bounded() {
        // A huge numeric day count must not allocate per unit.
        let huge = json!({"value": 1, "goal": 2, "chart": {"type": "squares", "days": [300000000u64, 1, [1, 2, 3, 4, 5, 6, 7, 8, 9]]}});
        check("stat", &huge);
        // Many heatmap weeks: only the recent ones that fit are drawn.
        let weeks: Vec<Value> = (0..30).map(|_| json!([1, 0, 1, 0, 1, 0, 1])).collect();
        let heat = json!({"value": 27, "goal": 50, "caption": "x", "heatmap": {"weeks": weeks}, "history": ["One", "Two", null, 5], "buttons": ["+1", null, {}]});
        check("stat", &heat);
        let c = ctx(WidgetFamily::Large, Appearance::Light);
        let svg = render("stat", &heat, &c).unwrap().unwrap();
        assert!(rects_inside(&svg.body, c.width, c.height));
        // No collapsed or negative type in a crowded small button row.
        let crowded = json!({"value": 1234567, "goal": 2000000, "unit": "steps", "buttons": ["<", "+6", "+10", {"type": "stepper", "label": "+7"}]});
        let dots = json!({"value": 3, "buttons": [{"label": "Brazilian jiu-jitsu", "dot": "dark"}, {"label": "Kickboxing", "dot": true}, {"label": "Run", "dot": "#00F"}, {"symbol": "plus"}]});
        for p in [&crowded, &dots] {
            check("stat", p);
            for family in [WidgetFamily::Small, WidgetFamily::Medium] {
                let svg = render("stat", p, &ctx(family, Appearance::Light)).unwrap().unwrap();
                assert!(!svg.body.contains("font-size=\"-"), "negative font size");
            }
        }
        let small = render("stat", &crowded, &ctx(WidgetFamily::Small, Appearance::Light)).unwrap().unwrap();
        assert!(small.body.contains(">+7<") && !small.body.contains(">+10<"));
        check("countdown", &json!({"date": "9999-12-31", "unit": "sleeps"}));
        check("ring", &json!({"rings": [0.5, {"label": "A very long ring label indeed", "value": 123456, "goal": 100, "unit": "kilometres"}, {"progress": -3}]}));
        check("list", &json!({"rows": [null, 5, {"text": "A really long row label that must be truncated", "value": "with a long value too"}, {"text": ""}]}));
    }

    #[test]
    fn long_words_wrap_and_truncate_once() {
        let lines = util::wrap("Supercalifragilisticexpialidocious-and-then-some ok", 120.0, 14.0, 600);
        assert!(lines.len() > 2 && lines.iter().all(|l| util::tw(l, 14.0, 600) <= 120.0), "{lines:?}");
        let p = json!({"text": "One two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty twenty-one twenty-two twenty-three twenty-four twenty-five twenty-six twenty-seven twenty-eight twenty-nine thirty.", "footnote": "x"});
        let svg = render("text", &p, &ctx(WidgetFamily::Small, Appearance::Light)).unwrap().unwrap();
        assert_eq!(svg.body.matches('\u{2026}').count(), 1);
        check("text", &p);
    }

    #[test]
    fn bad_params_are_errors() {
        let c = ctx(WidgetFamily::Small, Appearance::Light);
        assert!(render("countdown", &json!({"date": "soon"}), &c).unwrap().is_err());
        assert!(render("stat", &json!([1, 2]), &c).unwrap().is_err());
    }

    #[test]
    fn every_symbol_draws() {
        for name in symbol_names() {
            assert!(symbols::draw(name, 0.0, 0.0, 24.0, "#000").is_some(), "{name}");
        }
        assert!(symbols::draw("no-such-symbol", 0.0, 0.0, 24.0, "#000").is_none());
    }

    #[test]
    fn dates() {
        assert_eq!(util::day_number(1970, 1, 1), 0);
        assert_eq!(util::day_number(2026, 12, 25) - util::day_number(2026, 6, 9), 199);
    }
}
