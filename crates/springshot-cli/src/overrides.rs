//! `springshot render` overrides: command-line flags merged into the scene's
//! JSON before the engine parses it, so a flag behaves exactly as if the
//! scene file had said so. Works on `serde_json::Value` only: the CLI does not
//! need to know the engine's Rust types for these fields.

use std::path::Path;

use serde_json::{json, Map, Value};

use crate::render::{check_device, check_now};
use crate::{Failure, RenderArgs};

/// Largest `--wallpaper-blur`, in points (a 402 pt wide screen is a flat
/// colour long before this).
pub const MAX_BLUR: f64 = 200.0;

pub fn apply_overrides(json: &mut Value, args: &RenderArgs) -> Result<(), Failure> {
    let Some(scene) = json.as_object_mut() else {
        return Err(Failure::scene("a scene is a JSON object ({\"device\": ..., \"items\": [...]})"));
    };
    if let Some(d) = &args.device {
        check_device(d)?;
        scene.insert("device".into(), d.clone().into());
    }
    if let Some(a) = args.appearance {
        scene.insert("appearance".into(), a.as_str().into());
    }
    if let Some(s) = args.style {
        scene.insert("style".into(), s.as_str().into());
    }
    if let Some(now) = &args.now {
        check_now(now)?;
        scene.insert("now".into(), now.clone().into());
    }
    if let Some(f) = &args.frame {
        let v = match f.as_str() {
            "true" | "on" | "yes" => Value::Bool(true),
            "false" | "off" | "no" => Value::Bool(false),
            colour => colour.into(),
        };
        scene.insert("frame".into(), v);
    }
    icons(scene, args)?;
    wallpaper(scene, args)?;
    status_bar(scene, args)?;
    Ok(())
}

/// `--icons`, `--icon-size`, `--tint` -> `icons`; `--no-labels` -> `labels`.
fn icons(scene: &mut Map<String, Value>, args: &RenderArgs) -> Result<(), Failure> {
    if args.no_labels {
        scene.insert("labels".into(), false.into());
    }
    if let (Some(mode), Some(_)) = (args.icons, &args.tint) {
        if mode != crate::IconsArg::Tinted {
            return Err(Failure::usage(format!(
                "--tint only applies to tinted icons: drop --icons {} or use --icons tinted",
                mode.as_str()
            )));
        }
    }
    if args.icons.is_none() && args.icon_size.is_none() && args.tint.is_none() {
        return Ok(());
    }
    let icons = object_field(scene, "icons", Some(icons_shorthand))?;
    if let Some(mode) = args.icons {
        icons.insert("appearance".into(), mode.as_str().into());
    }
    if let Some(size) = args.icon_size {
        icons.insert("size".into(), size.as_str().into());
    }
    if let Some(tint) = &args.tint {
        icons.insert("appearance".into(), "tinted".into());
        icons.insert("tint".into(), tint.clone().into());
    }
    Ok(())
}

/// `--wallpaper` replaces the wallpaper; `--wallpaper-blur` / `--wallpaper-dim`
/// are added to whatever wallpaper there is then (the scene's, or the default).
fn wallpaper(scene: &mut Map<String, Value>, args: &RenderArgs) -> Result<(), Failure> {
    if let Some(w) = &args.wallpaper {
        scene.insert("wallpaper".into(), wallpaper_override(w)?);
    }
    if args.wallpaper_blur.is_none() && args.wallpaper_dim.is_none() {
        return Ok(());
    }
    // A scene without a wallpaper gets the default one, undimmed. Once there
    // is a wallpaper object the engine dims it by 12% in dark appearance
    // unless it says otherwise, so the object made here says `"dim": 0`:
    // --wallpaper-blur must not darken the default wallpaper as well.
    let had_none = matches!(scene.get("wallpaper"), None | Some(Value::Null));
    let wp = object_field(scene, "wallpaper", Some(wallpaper_shorthand))?;
    if let Some(blur) = args.wallpaper_blur {
        wp.insert("blur".into(), number(blur));
    }
    if let Some(dim) = args.wallpaper_dim {
        wp.insert("dim".into(), number(dim));
    } else if had_none {
        wp.insert("dim".into(), 0.into());
    }
    Ok(())
}

/// `--time`, `--hour24`, `--battery`, `--charging`, `--battery-percentage`,
/// `--signal`, `--wifi`, `--network` -> `statusBar`.
fn status_bar(scene: &mut Map<String, Value>, args: &RenderArgs) -> Result<(), Failure> {
    let any = args.time.is_some()
        || args.hour24
        || args.battery.is_some()
        || args.charging
        || args.battery_percentage
        || args.signal.is_some()
        || args.wifi.is_some()
        || args.network.is_some();
    if !any {
        return Ok(());
    }
    let sb = object_field(scene, "statusBar", None)?;
    if let Some(t) = &args.time {
        sb.insert("time".into(), t.clone().into());
    }
    if args.hour24 {
        sb.insert("hour24".into(), true.into());
    }
    if let Some(b) = args.battery {
        sb.insert("battery".into(), number(b));
    }
    if args.charging {
        sb.insert("charging".into(), true.into());
    }
    if args.battery_percentage {
        sb.insert("showPercentage".into(), true.into());
    }
    if let Some(s) = args.signal {
        sb.insert("signal".into(), s.into());
    }
    if let Some(n) = &args.network {
        sb.insert("network".into(), n.clone().into());
        // The network name is drawn in place of the Wi-Fi glyph.
        if args.wifi.is_none() {
            sb.insert("wifi".into(), 0.into());
        }
    }
    if let Some(w) = args.wifi {
        sb.insert("wifi".into(), w.into());
    }
    Ok(())
}

/// The object at `scene[key]`, created when missing or `null`. A bare string
/// (the scene shorthand) is expanded by `shorthand` first; `shorthand` is
/// `None` for a field that has no string form. Anything else is not
/// something a flag can be merged into.
fn object_field<'a>(
    scene: &'a mut Map<String, Value>,
    key: &str,
    shorthand: Option<fn(&str) -> Option<Value>>,
) -> Result<&'a mut Map<String, Value>, Failure> {
    let expected = if shorthand.is_some() { "an object or a string" } else { "an object" };
    let slot = scene.entry(key.to_string()).or_insert(Value::Null);
    let expanded = match (&*slot, shorthand) {
        (Value::Null, _) => Some(json!({})),
        (Value::String(s), Some(expand)) => {
            Some(expand(s).ok_or_else(|| Failure::scene(format!("\"{key}\": {s:?} is not a value the scene format knows")))?)
        }
        (Value::Object(_), _) => None,
        (other, _) => return Err(Failure::scene(format!("\"{key}\" must be {expected}, found {}", kind(other)))),
    };
    if let Some(v) = expanded {
        *slot = v;
    }
    Ok(slot.as_object_mut().expect("an object by now"))
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// `"aurora"` = `{"preset": "aurora"}`, `"#112233"` = `{"color": "#112233"}` (docs/SCENE.md).
fn wallpaper_shorthand(s: &str) -> Option<Value> {
    Some(if s.starts_with('#') { json!({ "color": s }) } else { json!({ "preset": s }) })
}

/// `"large"` / `"regular"` are a size, `"light"` / `"dark"` / `"auto"` /
/// `"tinted"` an appearance, `"#rrggbb"` is tinted with that colour.
fn icons_shorthand(s: &str) -> Option<Value> {
    let key = s.trim().to_ascii_lowercase();
    Some(match key.as_str() {
        "large" => json!({ "size": "large" }),
        "regular" | "small" | "normal" => json!({ "size": "regular" }),
        "light" | "default" => json!({ "appearance": "light" }),
        "dark" => json!({ "appearance": "dark" }),
        "auto" | "automatic" => json!({ "appearance": "auto" }),
        "tinted" => json!({ "appearance": "tinted" }),
        k if k.starts_with('#') => json!({ "appearance": "tinted", "tint": k }),
        _ => return None,
    })
}

/// Whole numbers stay whole in the JSON (`12`, not `12.0`); fractions are
/// rounded to what an `f32` in the engine can tell apart anyway.
fn number(v: f64) -> Value {
    let v = (v * 1e6).round() / 1e6;
    if v.fract() == 0.0 && v.abs() < 1e15 {
        Value::from(v as i64)
    } else {
        Value::from(v)
    }
}

/// A preset id, a `#hex` colour, or an image file (relative to the working
/// directory, since it comes from the command line and not from the scene).
fn wallpaper_override(value: &str) -> Result<Value, Failure> {
    let presets = springshot_core::wallpapers();
    if presets.iter().any(|p| *p == value) {
        return Ok(json!({ "preset": value }));
    }
    if value.starts_with('#') {
        return Ok(json!({ "color": value }));
    }
    if value.starts_with("http://") || value.starts_with("https://") || value.starts_with("data:") {
        return Ok(json!({ "image": value }));
    }
    let path = Path::new(value);
    if path.is_file() {
        let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        return Ok(json!({ "image": abs.to_string_lossy() }));
    }
    Err(Failure::usage(format!(
        "--wallpaper {value:?} is neither a preset nor an image file; presets: {}",
        presets.join(", ")
    )))
}

// ---- value parsers (clap reports their message and exits with 2) ----

fn finite(s: &str) -> Result<f64, String> {
    match s.trim().parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err("not a number".to_string()),
    }
}

/// `--battery`: a fraction `0..1` or a percentage `0..100`. A value above 1
/// is a percentage, and so is anything written with `%` (`1%` is 0.01).
pub fn parse_battery(s: &str) -> Result<f64, String> {
    let t = s.trim();
    let (text, percent) = match t.strip_suffix('%') {
        Some(p) => (p, true),
        None => (t, false),
    };
    let expected = "expected a percentage 0-100 (35, 35%) or a fraction 0-1 (0.35)";
    let v = finite(text).map_err(|_| expected.to_string())?;
    if !(0.0..=100.0).contains(&v) {
        return Err(format!("out of range: {expected}"));
    }
    Ok(if percent || v > 1.0 { v / 100.0 } else { v })
}

/// `--wallpaper-blur`: points, 0 to [`MAX_BLUR`].
pub fn parse_blur(s: &str) -> Result<f64, String> {
    let expected = format!("expected a blur radius in points, 0-{MAX_BLUR} (e.g. 12)");
    let v = finite(s.trim().trim_end_matches("pt")).map_err(|_| expected.clone())?;
    if !(0.0..=MAX_BLUR).contains(&v) {
        return Err(format!("out of range: {expected}"));
    }
    Ok(v)
}

/// `--wallpaper-dim`: 0 (off) to 1 (black).
pub fn parse_dim(s: &str) -> Result<f64, String> {
    let expected = "expected a number from 0 (no dimming) to 1 (black), e.g. 0.3";
    let v = finite(s).map_err(|_| expected.to_string())?;
    if !(0.0..=1.0).contains(&v) {
        return Err(format!("out of range: {expected}"));
    }
    Ok(v)
}

/// `--tint`: `#rgb` or `#rrggbb`, with or without the `#` (an unquoted `#`
/// starts a comment in most shells). Returned as `#rrggbb`.
pub fn parse_tint(s: &str) -> Result<String, String> {
    let h = s.trim().trim_start_matches('#');
    if !h.is_ascii() || !h.bytes().all(|b| b.is_ascii_hexdigit()) || !matches!(h.len(), 3 | 6) {
        return Err("expected a colour as #rrggbb or #rgb (the # may be left out: ff9500)".to_string());
    }
    let h = h.to_ascii_lowercase();
    Ok(if h.len() == 3 { format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>()) } else { format!("#{h}") })
}

/// `--time`, `--network`: short status bar text, one line. The 12 characters
/// are a sanity bound, not what fits: that depends on the device, the other
/// text and the Dynamic Island, and `statusbar::fit_warnings` reports it.
pub fn parse_label(s: &str) -> Result<String, String> {
    let t = s.trim();
    if t.is_empty() {
        return Err("expected some text".to_string());
    }
    if t.chars().any(char::is_control) {
        return Err("expected one line of plain text".to_string());
    }
    if t.chars().count() > 12 {
        return Err("too long: at most 12 characters are accepted (a clock time, a network name such as 5G or LTE)".to_string());
    }
    Ok(t.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    /// Parses `springshot render scene.json -o x.png <flags>` and merges the flags into `scene`.
    fn merged(scene: Value, flags: &[&str]) -> Result<Value, Failure> {
        let mut argv = vec!["springshot", "render", "scene.json", "-o", "x.png"];
        argv.extend_from_slice(flags);
        let cli = crate::Cli::try_parse_from(argv).map_err(|e| Failure::usage(e.to_string()))?;
        let crate::Command::Render(args) = cli.command else { unreachable!() };
        let mut json = scene;
        apply_overrides(&mut json, &args)?;
        Ok(json)
    }

    fn ok(scene: Value, flags: &[&str]) -> Value {
        merged(scene, flags).unwrap_or_else(|f| panic!("{flags:?}: {}", f.message))
    }

    fn usage_error(flags: &[&str]) -> String {
        let f = merged(json!({}), flags).err().unwrap_or_else(|| panic!("{flags:?} should be rejected"));
        assert_eq!(f.code, 2, "{flags:?}: {}", f.message);
        f.message
    }

    #[test]
    fn no_flags_leave_the_scene_alone() {
        let scene = json!({ "wallpaper": "aurora", "icons": "large", "statusBar": { "battery": 0.5 }, "items": ["phone"] });
        assert_eq!(ok(scene.clone(), &[]), scene);
    }

    #[test]
    fn icon_flags() {
        assert_eq!(ok(json!({}), &["--icons", "dark"]), json!({ "icons": { "appearance": "dark" } }));
        assert_eq!(ok(json!({}), &["--icon-size", "large"]), json!({ "icons": { "size": "large" } }));
        assert_eq!(
            ok(json!({}), &["--icons", "auto", "--icon-size", "regular", "--no-labels"]),
            json!({ "icons": { "appearance": "auto", "size": "regular" }, "labels": false })
        );
        // Merged into what the scene has, field by field.
        assert_eq!(
            ok(json!({ "icons": { "size": "large", "appearance": "tinted", "tint": "#ff0000" } }), &["--icons", "light"]),
            json!({ "icons": { "size": "large", "appearance": "light", "tint": "#ff0000" } })
        );
        // The scene's string shorthand becomes an object first.
        assert_eq!(ok(json!({ "icons": "large" }), &["--icons", "dark"]), json!({ "icons": { "size": "large", "appearance": "dark" } }));
        assert_eq!(ok(json!({ "icons": "dark" }), &["--icon-size", "large"]), json!({ "icons": { "appearance": "dark", "size": "large" } }));
        assert_eq!(
            ok(json!({ "icons": "#AABBCC" }), &["--icon-size", "large"]),
            json!({ "icons": { "appearance": "tinted", "tint": "#aabbcc", "size": "large" } })
        );
        assert_eq!(ok(json!({ "icons": null }), &["--icons", "tinted"]), json!({ "icons": { "appearance": "tinted" } }));
        assert_eq!(ok(json!({ "labels": true }), &["--no-labels"]), json!({ "labels": false }));
    }

    #[test]
    fn tint_implies_tinted_icons() {
        assert_eq!(ok(json!({}), &["--tint", "#FF9500"]), json!({ "icons": { "appearance": "tinted", "tint": "#ff9500" } }));
        assert_eq!(ok(json!({}), &["--tint", "f90"]), json!({ "icons": { "appearance": "tinted", "tint": "#ff9900" } }));
        assert_eq!(
            ok(json!({ "icons": { "appearance": "dark", "size": "large" } }), &["--icons", "tinted", "--tint", "00c7be"]),
            json!({ "icons": { "appearance": "tinted", "size": "large", "tint": "#00c7be" } })
        );
        assert!(usage_error(&["--icons", "dark", "--tint", "#ff9500"]).contains("--icons tinted"));
        for bad in ["red", "#12345", "#gggggg", "", "#1234567"] {
            assert!(usage_error(&["--tint", bad]).contains("#rrggbb"), "--tint {bad:?}");
        }
    }

    #[test]
    fn wallpaper_flags() {
        // No wallpaper in the scene: the default one, which is not dimmed, is blurred.
        // Without "dim": 0 the engine would dim the new object by 12% in dark appearance.
        assert_eq!(ok(json!({}), &["--wallpaper-blur", "12"]), json!({ "wallpaper": { "blur": 12, "dim": 0 } }));
        assert_eq!(ok(json!({ "wallpaper": null }), &["--wallpaper-blur", "0"]), json!({ "wallpaper": { "blur": 0, "dim": 0 } }));
        assert_eq!(ok(json!({}), &["--wallpaper-blur", "12", "--wallpaper-dim", "0.3"]), json!({ "wallpaper": { "blur": 12, "dim": 0.3 } }));
        assert_eq!(ok(json!({}), &["--wallpaper-dim", "0.3"]), json!({ "wallpaper": { "dim": 0.3 } }));
        // A wallpaper the scene has keeps its own dimming, also the implicit one of an empty object.
        assert_eq!(ok(json!({ "wallpaper": {} }), &["--wallpaper-blur", "12"]), json!({ "wallpaper": { "blur": 12 } }));
        assert_eq!(ok(json!({ "wallpaper": "midnight" }), &["--wallpaper-blur", "12"]), json!({ "wallpaper": { "preset": "midnight", "blur": 12 } }));
        assert_eq!(
            ok(json!({ "wallpaper": { "image": "a.jpg", "blur": 8, "dim": 0.15 } }), &["--wallpaper-blur", "0"]),
            json!({ "wallpaper": { "image": "a.jpg", "blur": 0, "dim": 0.15 } })
        );
        // A bare string wallpaper is normalised to an object first.
        assert_eq!(
            ok(json!({ "wallpaper": "aurora" }), &["--wallpaper-blur", "7.5", "--wallpaper-dim", "0.3"]),
            json!({ "wallpaper": { "preset": "aurora", "blur": 7.5, "dim": 0.3 } })
        );
        assert_eq!(ok(json!({ "wallpaper": "#112233" }), &["--wallpaper-dim", "1"]), json!({ "wallpaper": { "color": "#112233", "dim": 1 } }));
        // --wallpaper still replaces the scene's wallpaper; blur and dim apply to the new one.
        assert_eq!(
            ok(json!({ "wallpaper": { "image": "a.jpg", "blur": 8 } }), &["--wallpaper", "#204060", "--wallpaper-blur", "3"]),
            json!({ "wallpaper": { "color": "#204060", "blur": 3 } })
        );
        assert_eq!(ok(json!({ "wallpaper": { "image": "a.jpg", "blur": 8 } }), &["--wallpaper", "#204060"]), json!({ "wallpaper": { "color": "#204060" } }));
        let f = merged(json!({ "wallpaper": 7 }), &["--wallpaper-blur", "3"]).unwrap_err();
        assert_eq!(f.code, 3, "{}", f.message);
        assert_eq!(f.message, "\"wallpaper\" must be an object or a string, found a number");
        let f = merged(json!({ "icons": [] }), &["--icons", "dark"]).unwrap_err();
        assert_eq!((f.code, f.message.as_str()), (3, "\"icons\" must be an object or a string, found an array"));
        let f = merged(json!({ "icons": "sepia" }), &["--icons", "dark"]).unwrap_err();
        assert_eq!(f.code, 3, "{}", f.message);
    }

    #[test]
    fn status_bar_flags() {
        assert_eq!(
            ok(json!({}), &["--time", "18:30", "--hour24", "--battery", "35", "--charging", "--battery-percentage", "--signal", "2", "--wifi", "1"]),
            json!({ "statusBar": { "time": "18:30", "hour24": true, "battery": 0.35, "charging": true, "showPercentage": true, "signal": 2, "wifi": 1 } })
        );
        // Only what was asked for changes.
        assert_eq!(
            ok(json!({ "statusBar": { "battery": 0.91, "charging": true, "color": "dark" } }), &["--battery", "0.15"]),
            json!({ "statusBar": { "battery": 0.15, "charging": true, "color": "dark" } })
        );
        assert_eq!(ok(json!({ "statusBar": null }), &["--signal", "0"]), json!({ "statusBar": { "signal": 0 } }));
        let f = merged(json!({ "statusBar": [] }), &["--signal", "0"]).unwrap_err();
        assert_eq!((f.code, f.message.as_str()), (3, "\"statusBar\" must be an object, found an array"));
        let f = merged(json!({ "statusBar": "full" }), &["--signal", "0"]).unwrap_err();
        assert_eq!((f.code, f.message.as_str()), (3, "\"statusBar\" must be an object, found a string"));
    }

    #[test]
    fn network_hides_wifi_unless_wifi_is_given() {
        assert_eq!(ok(json!({}), &["--network", "5G"]), json!({ "statusBar": { "network": "5G", "wifi": 0 } }));
        assert_eq!(ok(json!({ "statusBar": { "wifi": 3 } }), &["--network", "LTE"]), json!({ "statusBar": { "network": "LTE", "wifi": 0 } }));
        assert_eq!(ok(json!({}), &["--network", "5G", "--wifi", "2"]), json!({ "statusBar": { "network": "5G", "wifi": 2 } }));
        assert_eq!(ok(json!({}), &["--wifi", "2", "--network", "5G"]), json!({ "statusBar": { "network": "5G", "wifi": 2 } }));
    }

    #[test]
    fn battery_values() {
        let close = |s: &str, want: f64| {
            let got = parse_battery(s).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert!((got - want).abs() < 1e-9, "--battery {s}: {got}, expected {want}");
        };
        close("35", 0.35);
        close("100", 1.0);
        close("0", 0.0);
        close("0.35", 0.35);
        close("1", 1.0); // a fraction: full
        close("1%", 0.01);
        close("15%", 0.15);
        close("1.5", 0.015);
        close("87.5", 0.875);
        for bad in ["101", "-1", "-0.1", "abc", "", "nan", "inf", "150%", "%"] {
            assert!(parse_battery(bad).is_err(), "--battery {bad:?} should be rejected");
        }
    }

    #[test]
    fn ranges_are_usage_errors() {
        for flags in [
            &["--battery", "101"][..],
            &["--battery", "-5"],
            &["--battery", "full"],
            &["--signal", "5"],
            &["--signal", "-1"],
            &["--signal", "x"],
            &["--wifi", "4"],
            &["--wifi", "1.5"],
            &["--wallpaper-blur", "-1"],
            &["--wallpaper-blur", "201"],
            &["--wallpaper-blur", "lots"],
            &["--wallpaper-dim", "1.5"],
            &["--wallpaper-dim", "-0.1"],
            &["--wallpaper-dim", "nan"],
            &["--icons", "sepia"],
            &["--icon-size", "huge"],
            &["--time", ""],
            &["--time", "half past nine"],
            &["--network", "  "],
        ] {
            usage_error(flags);
        }
        // Edges are fine.
        ok(json!({}), &["--signal", "0", "--wifi", "0", "--battery", "0", "--wallpaper-blur", "200", "--wallpaper-dim", "0"]);
        ok(json!({}), &["--signal", "4", "--wifi", "3", "--battery", "100", "--wallpaper-blur", "0", "--wallpaper-dim", "1"]);
        assert!(usage_error(&["--signal", "5"]).contains("--signal"));
        assert!(usage_error(&["--battery", "101"]).contains("0-100"));
    }

    #[test]
    fn merged_scenes_parse_in_the_engine() {
        let flags = [
            "--icons", "dark", "--icon-size", "large", "--no-labels", "--wallpaper-blur", "10", "--wallpaper-dim", "0.2", "--time", "9:41", "--hour24",
            "--battery", "35", "--charging", "--battery-percentage", "--signal", "3", "--network", "5G",
        ];
        for scene in [json!({}), json!({ "wallpaper": "aurora", "icons": "large", "statusBar": { "wifi": 2 } })] {
            let json = ok(scene, &flags);
            let parsed = springshot_core::Scene::from_json(&json.to_string()).unwrap_or_else(|e| panic!("{json}: {e}"));
            assert!((parsed.status_bar.battery - 0.35).abs() < 1e-6);
            assert_eq!(parsed.status_bar.wifi, 0);
            assert_eq!(parsed.status_bar.network.as_deref(), Some("5G"));
            assert!(!parsed.labels);
            assert_eq!(parsed.wallpaper.as_ref().and_then(|w| w.blur), Some(10.0));
        }
    }
}
