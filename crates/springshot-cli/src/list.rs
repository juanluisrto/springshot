//! `springshot list apps|devices|wallpapers|widgets [--json]`.

use serde_json::json;
use springshot_kit::WidgetProvider;
use springshot_widgets::BuiltinWidgets;

use crate::render::write_stdout;
use crate::{Failure, ListArgs, ListWhat};

/// Widget kinds the engine itself draws for every host.
pub const ENGINE_WIDGETS: &[(&str, &str)] = &[
    ("image", "any PNG/JPEG/WebP/SVG: {\"kind\":\"image\",\"src\":\"widget.png\"} (+ \"fit\": cover|contain|stretch, \"background\": \"#hex\")"),
    ("svg", "alias of image for SVG sources"),
    ("color", "flat placeholder: {\"kind\":\"color\",\"color\":\"#1c1c1e\"}"),
];

/// `println!` into a `String`, so the whole listing is one write that can
/// lose its reader (`| head`) without a panic.
macro_rules! outln {
    ($out:expr, $($arg:tt)*) => {{
        $out.push_str(&format!($($arg)*));
        $out.push('\n');
    }};
}

pub fn run(args: &ListArgs) -> Result<(), Failure> {
    let mut out = String::new();
    let value = match args.what {
        ListWhat::Apps => {
            let apps = springshot_core::catalog();
            if !args.json {
                let w = apps.iter().map(|a| a.id.len()).max().unwrap_or(2).max(2);
                let n = apps.iter().map(|a| a.name.chars().count()).max().unwrap_or(4).max(4);
                outln!(out, "{:<w$}  {:<n$}  {:<8}  {}", "ID", "NAME", "ARTWORK", "ALIASES");
                for a in apps {
                    // Apple's own apps keep their drawn icon even when they are on the App Store.
                    let on_store = a.bundle_id.is_some() || a.app_store_id.is_some();
                    let store = if on_store && !crate::catalog::is_apple(a) { "store" } else { "drawn" };
                    outln!(out, "{:<w$}  {:<n$}  {:<8}  {}", a.id, a.name, store, a.aliases.join(", "));
                }
                write_stdout(out.as_bytes())?;
                eprintln!("{} apps. ARTWORK store = `springshot icons fetch <id>` can download the real icon.", apps.len());
                return Ok(());
            }
            serde_json::to_value(apps).unwrap_or_default()
        }
        ListWhat::Devices => {
            let devices = springshot_core::devices();
            if !args.json {
                let w = devices.iter().map(|d| d.id.len()).max().unwrap_or(2).max(2);
                let n = devices.iter().map(|d| d.name.chars().count()).max().unwrap_or(4).max(4);
                outln!(out, "{:<w$}  {:<n$}  {:<9}  {}", "ID", "NAME", "POINTS", "PIXELS");
                for d in devices {
                    // A layout the engine approximates (the screen size is published, the Home Screen
                    // geometry is not), or a device whose cut-out alone is an estimate.
                    let note = if d.provisional {
                        "  (layout approximate)"
                    } else if d.island_estimated {
                        "  (Dynamic Island estimated)"
                    } else {
                        ""
                    };
                    outln!(out, 
                        "{:<w$}  {:<n$}  {:<9}  {}x{}{note}",
                        d.id,
                        d.name,
                        format!("{}x{}", d.width, d.height),
                        (d.width * d.scale).round(),
                        (d.height * d.scale).round()
                    );
                }
                return write_stdout(out.as_bytes());
            }
            serde_json::to_value(devices).unwrap_or_default()
        }
        ListWhat::Wallpapers => {
            let presets = springshot_core::wallpapers();
            if !args.json {
                for p in presets {
                    outln!(out, "{p}");
                }
                return write_stdout(out.as_bytes());
            }
            json!(presets)
        }
        ListWhat::Widgets => {
            let kinds = BuiltinWidgets.kinds();
            if !args.json {
                for k in &kinds {
                    outln!(out, "{k}");
                }
                for (k, about) in ENGINE_WIDGETS {
                    outln!(out, "{k:<8}  {about}");
                }
                return write_stdout(out.as_bytes());
            }
            let mut all: Vec<serde_json::Value> = kinds.iter().map(|k| json!({ "kind": k, "source": "builtin" })).collect();
            all.extend(ENGINE_WIDGETS.iter().map(|(k, about)| json!({ "kind": k, "source": "engine", "about": about })));
            json!(all)
        }
    };
    outln!(out, "{}", serde_json::to_string_pretty(&value).unwrap_or_default());
    write_stdout(out.as_bytes())
}
