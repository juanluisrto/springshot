//! `springshot widget <kind>`: one widget on a neutral backdrop.

use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use springshot_core::Assets as _;
use springshot_kit::shapes::{continuous_rect, num};
use springshot_kit::{widget, Appearance, Moment, WidgetCtx, WidgetFamily, WidgetProvider, WidgetSvg};
use springshot_widgets::BuiltinWidgets;

use crate::assets::FsAssets;
use crate::list::ENGINE_WIDGETS;
use crate::render::{check_device, check_now, load_fonts, write_out};
use crate::{AppearanceArg, Failure, SizeArg, WidgetArgs};

/// Space around the widget on the backdrop, in points.
const PAD: f32 = 28.0;

pub fn run(args: &WidgetArgs) -> Result<(), Failure> {
    if args.output.is_none() && args.svg.is_none() {
        return Err(Failure::usage("nothing to write: pass -o <out.png> and/or --svg <out.svg>"));
    }
    let device = check_device(&args.device)?;
    let now = match &args.now {
        Some(s) => check_now(s)?,
        None => Moment::default(),
    };
    let (family, size) = match args.size {
        SizeArg::Small => (WidgetFamily::Small, device.widget_small),
        SizeArg::Medium => (WidgetFamily::Medium, device.widget_medium),
        SizeArg::Large => (WidgetFamily::Large, device.widget_large),
    };
    let appearance = match args.appearance {
        AppearanceArg::Light => Appearance::Light,
        AppearanceArg::Dark => Appearance::Dark,
    };
    let (params, base) = read_params(args.params.as_deref())?;
    let ctx = WidgetCtx {
        width: size.w,
        height: size.h,
        family,
        appearance,
        now,
        id_prefix: "w0".to_string(),
        corner_radius: device.widget_radius,
    };

    let kind = args.kind.trim();
    let drawn = match BuiltinWidgets.render(kind, &params, &ctx) {
        Some(Ok(svg)) => svg,
        Some(Err(e)) => return Err(Failure::scene(format!("widget {kind:?}: {e}"))),
        None => engine_widget(kind, &params, &ctx, &base)?,
    };

    let inner = widget::standalone(&drawn, &ctx);
    let doc = if args.bare { inner } else { on_backdrop(&inner, &ctx) };

    let fonts = load_fonts(&args.font_dir)?;
    if let Some(path) = &args.svg {
        write_out(path, doc.as_bytes())?;
    }
    if let Some(path) = &args.output {
        let png = springshot_kit::render_png(&doc, device.scale, &fonts).map_err(|e| Failure::render(e.to_string()))?;
        write_out(path, &png)?;
    }
    Ok(())
}

/// Parameters as a JSON object, and the directory `src` paths resolve against.
fn read_params(arg: Option<&str>) -> Result<(serde_json::Value, PathBuf), Failure> {
    let here = PathBuf::from(".");
    let (text, name, base) = match arg {
        None => return Ok((serde_json::json!({}), here)),
        Some("-") => {
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s).map_err(|e| Failure::io(format!("<stdin>: {e}")))?;
            (s, "<stdin>".to_string(), here)
        }
        Some(inline) if inline.trim_start().starts_with('{') => (inline.to_string(), "--params".to_string(), here),
        Some(file) => {
            let text = std::fs::read_to_string(file).map_err(|e| Failure::io(format!("{file}: {e}")))?;
            let base = Path::new(file).parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or(here);
            (text, file.to_string(), base)
        }
    };
    let mut value: serde_json::Value = serde_json::from_str(&text).map_err(|e| Failure::scene(format!("{name}: invalid JSON: {e}")))?;
    // Accept a whole scene item ({"widget": {...}}) or a widget spec ({"kind": ..., ...}) too.
    if let Some(w) = value.get("widget").filter(|w| w.is_object()).cloned() {
        value = w;
    }
    match value.as_object_mut() {
        Some(o) => {
            o.remove("kind");
        }
        None => return Err(Failure::scene(format!("{name}: widget parameters are a JSON object"))),
    }
    Ok((value, base))
}

/// The kinds the engine draws itself (`image`, `svg`, `color`), so they can be previewed too.
fn engine_widget(kind: &str, params: &serde_json::Value, ctx: &WidgetCtx, base: &Path) -> Result<WidgetSvg, Failure> {
    let (w, h) = (num(ctx.width), num(ctx.height));
    match kind {
        "color" => {
            // Same default as the engine: white, or #1c1c1e in dark appearance.
            let color = params.get("color").and_then(|c| c.as_str()).and_then(hex).unwrap_or_else(|| {
                if ctx.appearance == Appearance::Dark { "#1c1c1e".into() } else { "#ffffff".into() }
            });
            Ok(WidgetSvg { defs: String::new(), body: format!(r#"<rect width="{w}" height="{h}" fill="{color}"/>"#) })
        }
        "image" | "svg" => {
            let src = params
                .get("src")
                .and_then(|s| s.as_str())
                .ok_or_else(|| Failure::scene(format!("widget {kind:?} needs \"src\": --params '{{\"src\":\"widget.png\"}}'")))?;
            let bytes = FsAssets::new(base.to_path_buf(), None, false)
                .load(src)
                .ok_or_else(|| Failure::io(format!("widget {kind:?}: cannot read {src:?}")))?;
            let mime = sniff(&bytes).ok_or_else(|| Failure::scene(format!("{src}: not a PNG, JPEG, WebP or SVG image")))?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
            // Same reading of `fit` and `background` as the engine's image widget (docs/SCENE.md).
            let fit = match params.get("fit").and_then(|v| v.as_str()) {
                Some("contain") | Some("fit") => "xMidYMid meet",
                Some("stretch") => "none",
                _ => "xMidYMid slice",
            };
            let mut body = String::new();
            if let Some(bg) = params.get("background").and_then(|v| v.as_str()).and_then(hex) {
                body.push_str(&format!(r#"<rect width="{w}" height="{h}" fill="{bg}"/>"#));
            }
            body.push_str(&format!(
                r#"<image x="0" y="0" width="{w}" height="{h}" preserveAspectRatio="{fit}" xlink:href="data:{mime};base64,{b64}"/>"#
            ));
            Ok(WidgetSvg { defs: String::new(), body })
        }
        _ => {
            let mut kinds: Vec<&str> = BuiltinWidgets.kinds();
            kinds.extend(ENGINE_WIDGETS.iter().map(|(k, _)| *k));
            Err(Failure::usage(format!("unknown widget kind {kind:?}; kinds: {}", kinds.join(", "))))
        }
    }
}

/// `#rgb`, `#rrggbb` or `#rrggbbaa` (alpha dropped) as `#rrggbb`, like the engine.
fn hex(s: &str) -> Option<String> {
    let h = s.trim().strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        3 => Some(format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>().to_lowercase())),
        6 => Some(format!("#{}", h.to_lowercase())),
        8 => Some(format!("#{}", h[..6].to_lowercase())),
        _ => None,
    }
}

fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else if String::from_utf8_lossy(&b[..b.len().min(4096)]).contains("<svg") {
        Some("image/svg+xml")
    } else {
        None
    }
}

/// The widget (a standalone SVG document) with its shadow on a quiet backdrop.
fn on_backdrop(inner: &str, ctx: &WidgetCtx) -> String {
    let (bw, bh) = (ctx.width + PAD * 2.0, ctx.height + PAD * 2.0);
    let (top, bottom, shadow) = match ctx.appearance {
        Appearance::Light => ("#eef0f4", "#cdd2db", 0.22),
        Appearance::Dark => ("#3a3d47", "#17181d", 0.5),
    };
    let shape = continuous_rect(PAD, PAD + 6.0, ctx.width, ctx.height, ctx.corner_radius);
    // Nested <svg>: the widget's ids stay isolated from ours, as in the engine.
    let nested = inner.replacen("<svg ", &format!(r#"<svg x="{}" y="{}" "#, num(PAD), num(PAD)), 1);
    format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{bw}" height="{bh}" viewBox="0 0 {bw} {bh}">"##,
            r##"<defs><linearGradient id="bk-bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient>"##,
            r##"<filter id="bk-blur" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="10"/></filter></defs>"##,
            r##"<rect width="{bw}" height="{bh}" fill="url(#bk-bg)"/>"##,
            r##"<path d="{shape}" fill="#000" opacity="{shadow}" filter="url(#bk-blur)"/>"##,
            r##"{nested}</svg>"##
        ),
        bw = num(bw),
        bh = num(bh),
        top = top,
        bottom = bottom,
        shape = shape,
        shadow = shadow,
        nested = nested
    )
}
