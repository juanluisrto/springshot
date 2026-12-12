//! Look-alikes of the stock iOS widgets. Each kind is a pure function of
//! (`params`, `WidgetCtx`); `{}` renders a believable default.

use springshot_kit::{WidgetCtx, WidgetSvg};

mod batteries;
mod calendar;
mod clock;
mod fitness;
mod music;
mod notes;
mod reminders;
mod stocks;
mod util;
mod weather;

const KINDS: [&str; 9] = ["calendar", "weather", "clock", "batteries", "fitness", "reminders", "stocks", "music", "notes"];

/// `None` when `kind` is not one of this module's kinds.
pub fn render(kind: &str, params: &serde_json::Value, ctx: &WidgetCtx) -> Option<Result<WidgetSvg, String>> {
    if !KINDS.contains(&kind) {
        return None;
    }
    if !(params.is_object() || params.is_null()) {
        return Some(Err(format!("widget \"{kind}\": params must be a JSON object")));
    }
    if !(ctx.width.is_finite() && ctx.height.is_finite() && ctx.width >= 40.0 && ctx.height >= 40.0) {
        return Some(Err(format!("widget \"{kind}\": size {}x{} is too small", ctx.width, ctx.height)));
    }
    Some(Ok(match kind {
        "calendar" => calendar::render(params, ctx),
        "weather" => weather::render(params, ctx),
        "clock" => clock::render(params, ctx),
        "batteries" => batteries::render(params, ctx),
        "fitness" => fitness::render(params, ctx),
        "reminders" => reminders::render(params, ctx),
        "stocks" => stocks::render(params, ctx),
        "music" => music::render(params, ctx),
        _ => notes::render(params, ctx),
    }))
}

pub fn kinds() -> Vec<&'static str> {
    KINDS.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use springshot_kit::{render_png, widget, Appearance, Fonts, Moment, WidgetFamily};

    fn ctx(family: WidgetFamily, appearance: Appearance, w: f32, h: f32) -> WidgetCtx {
        WidgetCtx { width: w, height: h, family, appearance, now: Moment::default(), id_prefix: "t1".into(), corner_radius: 24.0 }
    }

    fn check(kind: &str, params: &serde_json::Value, c: &WidgetCtx) {
        let svg = render(kind, params, c).unwrap_or_else(|| panic!("{kind} unknown")).unwrap_or_else(|e| panic!("{kind}: {e}"));
        let doc = widget::standalone(&svg, c);
        let png = render_png(&doc, 1.0, &Fonts::default()).unwrap_or_else(|e| panic!("{kind} {:?}: {e}\n{doc}", c.family));
        assert!(png.len() > 200, "{kind}: empty render");
        for part in [&svg.defs, &svg.body] {
            let mut rest = part.as_str();
            while let Some(i) = rest.find(" id=\"") {
                rest = &rest[i + 5..];
                assert!(rest.starts_with("t1-"), "{kind}: id without prefix: {}", &rest[..rest.len().min(30)]);
            }
        }
    }

    const SIZES: [(WidgetFamily, f32, f32); 6] = [
        (WidgetFamily::Small, 158.0, 158.0),
        (WidgetFamily::Medium, 338.0, 158.0),
        (WidgetFamily::Large, 338.0, 354.0),
        (WidgetFamily::Small, 170.0, 170.0),
        (WidgetFamily::Medium, 364.0, 170.0),
        (WidgetFamily::Large, 364.0, 382.0),
    ];

    #[test]
    fn every_kind_renders_everywhere_with_defaults() {
        for kind in kinds() {
            for (f, w, h) in SIZES {
                for a in [Appearance::Light, Appearance::Dark] {
                    check(kind, &json!({}), &ctx(f, a, w, h));
                }
            }
        }
    }

    #[test]
    fn unknown_kind_is_none_and_bad_params_err() {
        let c = ctx(WidgetFamily::Small, Appearance::Light, 158.0, 158.0);
        assert!(render("nope", &json!({}), &c).is_none());
        assert!(matches!(render("calendar", &json!([1, 2]), &c), Some(Err(_))));
    }

    #[test]
    fn rich_and_hostile_params_render() {
        let cases = [
            ("calendar", json!({"events": [{"title": "Design <review> & \"sync\"", "time": "10:00 – 11:00 AM", "color": "purple"}, {"title": "Lunch with Sam", "start": "12:30", "end": "1:30 PM"}, "Gym", {"title": "Flight to SFO", "color": "\"/><script>"}], "weekStart": "monday"})),
            ("weather", json!({"city": "San Francisco International", "temp": 18, "unit": "c", "condition": "rain", "high": "21", "low": 12, "hourly": [{"time": "Now", "temp": 18, "condition": "storm"}, {"time": "1PM", "temp": 19, "condition": "snow"}], "daily": [{"day": "Today", "high": 21, "low": 12, "condition": "night-clear"}]})),
            ("weather", json!({"condition": "partly-cloudy"})),
            ("weather", json!({"condition": "cloudy"})),
            ("weather", json!({"condition": "snow"})),
            ("weather", json!({"condition": "storm"})),
            ("weather", json!({"condition": "night-clear"})),
            ("clock", json!({"city": "Tokyo", "offsetHours": 16, "cities": [{"city": "Paris", "offsetHours": 9}, {"city": "Sydney", "offsetHours": -30.5}]})),
            ("batteries", json!({"devices": [{"kind": "iphone", "level": 12}, {"kind": "watch", "level": 0.5, "charging": true}, {"kind": "airpods", "level": 100, "charging": true}, {"kind": "case", "level": 0}, {"kind": "ipad", "level": 300}]})),
            ("batteries", json!({"devices": [{"kind": "iphone", "level": 80, "charging": true}]})),
            ("fitness", json!({"move": {"value": 900, "goal": 500}, "exercise": [0, 30], "stand": 12})),
            ("reminders", json!({"list": "Groceries & <things>", "color": "orange", "items": ["Milk", {"title": "Eggs"}, {"title": "Done", "done": true}], "count": 14})),
            ("reminders", json!({"items": []})),
            ("stocks", json!({"symbols": ["NVDA", {"symbol": "aapl", "price": 1234567.891, "change": -3.2}, {"symbol": "X", "points": [1, 2, 1.5, 3, "4"]}, {"symbol": "FLAT", "points": [1, 1, 1]}]})),
            ("music", json!({"title": "A very long song title that will not fit", "artist": "Somebody", "colors": ["#123", "bogus\"<"], "playing": true, "recent": [{"title": "One"}]})),
            ("notes", json!({"folder": "Work", "title": "Standup", "snippet": "Supercalifragilisticexpialidocious-unbreakable-word and more words to wrap around the card", "notes": []})),
            ("notes", json!({"notes": [{"title": "Only one", "text": "x"}]})),
        ];
        for (kind, params) in &cases {
            for (f, w, h) in SIZES {
                for a in [Appearance::Light, Appearance::Dark] {
                    check(kind, params, &ctx(f, a, w, h));
                }
            }
        }
    }

    #[test]
    fn review_fixes_hold() {
        // Clock: a scene time without seconds must not park the red hand on 12.
        for (f, w, h) in SIZES {
            let c = ctx(f, Appearance::Light, w, h);
            let clock = render("clock", &json!({}), &c).unwrap().unwrap();
            assert!(!clock.body.contains("<g transform=\"rotate(0 "), "second hand on 12 at {w}x{h}");
        }
        // Calendar: sample day when `events` is absent, empty state when it is `[]`.
        let five = json!({"events": ["One", "Two", "Three", "Four", "Five"]});
        for (f, w, h) in SIZES {
            let c = ctx(f, Appearance::Light, w, h);
            let cal = render("calendar", &json!({}), &c).unwrap().unwrap();
            assert!(cal.body.contains("Team standup") && !cal.body.contains("No events today"));
            let empty = render("calendar", &json!({"events": []}), &c).unwrap().unwrap();
            assert!(empty.body.contains("No events today"));
            if f == WidgetFamily::Large {
                let cal = render("calendar", &five, &c).unwrap().unwrap();
                assert!(cal.body.contains(">Four<") && !cal.body.contains(">Five<"), "large shows 4 of 5 at {w}x{h}");
            }
        }
        // Stocks: narrow and tiny sizes, long prices.
        let big = json!({"symbols": [{"symbol": "BRK.A", "price": 1104233.12, "change": -3200}, "AAPL", "TSLA"]});
        for (w, h) in [(338.0, 158.0), (321.0, 148.0), (200.0, 120.0), (60.0, 60.0)] {
            check("stocks", &big, &ctx(WidgetFamily::Medium, Appearance::Dark, w, h));
        }
        // Weather: the medium hourly row follows the bottom edge.
        let wx = render("weather", &json!({}), &ctx(WidgetFamily::Medium, Appearance::Light, 372.0, 172.0)).unwrap().unwrap();
        assert!(wx.body.contains("y=\"158.5\""), "hourly temperatures sit 13.5 pt above the bottom");
    }

    #[test]
    fn follows_the_scene_clock() {
        let mut c = ctx(WidgetFamily::Medium, Appearance::Light, 338.0, 158.0);
        c.now = Moment::parse("2027-02-28T23:59:30").unwrap();
        for kind in kinds() {
            check(kind, &json!({}), &c);
        }
        let cal = render("calendar", &json!({}), &c).unwrap().unwrap();
        assert!(cal.body.contains("SUNDAY") && cal.body.contains("FEBRUARY"));
    }
}
