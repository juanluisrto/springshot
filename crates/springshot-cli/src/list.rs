//! `springshot list apps|devices|wallpapers|widgets [--json]`.

use serde_json::json;
use springshot_kit::WidgetProvider;
use springshot_widgets::BuiltinWidgets;

use crate::{Failure, ListArgs, ListWhat};

/// Widget kinds the engine itself draws for every host.
pub const ENGINE_WIDGETS: &[(&str, &str)] = &[
    ("image", "any PNG/JPEG/WebP/SVG, aspect-filled: {\"kind\":\"image\",\"src\":\"widget.png\"}"),
    ("svg", "alias of image for SVG sources"),
    ("color", "flat placeholder: {\"kind\":\"color\",\"color\":\"#1c1c1e\"}"),
];

pub fn run(args: &ListArgs) -> Result<(), Failure> {
    let value = match args.what {
        ListWhat::Apps => {
            let apps = springshot_core::catalog();
            if !args.json {
                let w = apps.iter().map(|a| a.id.len()).max().unwrap_or(2).max(2);
                let n = apps.iter().map(|a| a.name.chars().count()).max().unwrap_or(4).max(4);
                println!("{:<w$}  {:<n$}  {:<8}  {}", "ID", "NAME", "ARTWORK", "ALIASES");
                for a in apps {
                    let store = if a.bundle_id.is_some() || a.app_store_id.is_some() { "store" } else { "drawn" };
                    println!("{:<w$}  {:<n$}  {:<8}  {}", a.id, a.name, store, a.aliases.join(", "));
                }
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
                println!("{:<w$}  {:<n$}  {:<9}  {}", "ID", "NAME", "POINTS", "PIXELS");
                for d in devices {
                    println!(
                        "{:<w$}  {:<n$}  {:<9}  {}x{}",
                        d.id,
                        d.name,
                        format!("{}x{}", d.width, d.height),
                        (d.width * d.scale).round(),
                        (d.height * d.scale).round()
                    );
                }
                return Ok(());
            }
            serde_json::to_value(devices).unwrap_or_default()
        }
        ListWhat::Wallpapers => {
            let presets = springshot_core::wallpapers();
            if !args.json {
                for p in presets {
                    println!("{p}");
                }
                return Ok(());
            }
            json!(presets)
        }
        ListWhat::Widgets => {
            let kinds = BuiltinWidgets.kinds();
            if !args.json {
                for k in &kinds {
                    println!("{k}");
                }
                for (k, about) in ENGINE_WIDGETS {
                    println!("{k:<8}  {about}");
                }
                return Ok(());
            }
            let mut all: Vec<serde_json::Value> = kinds.iter().map(|k| json!({ "kind": k, "source": "builtin" })).collect();
            all.extend(ENGINE_WIDGETS.iter().map(|(k, about)| json!({ "kind": k, "source": "engine", "about": about })));
            json!(all)
        }
    };
    println!("{}", serde_json::to_string_pretty(&value).unwrap_or_default());
    Ok(())
}
