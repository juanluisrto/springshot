//! springshot engine: `Scene` (JSON) -> layout -> one SVG document -> PNG.
//!
//! Pure function of its inputs: no clock, no network, no filesystem. Hosts
//! hand bytes in through [`Assets`] and widget drawing through
//! [`springshot_kit::WidgetProvider`].
#![forbid(unsafe_code)]

pub mod device;
pub mod embedded;
mod icons;
pub mod layout;
mod render;
pub mod scene;
pub mod text;
mod wallpaper;

pub use device::{devices, find_device, find_device_for, find_device_styled, large_devices, large_devices_ios18, Device, Rect, Size};
pub use embedded::{catalog, find_app, AppInfo};
pub use scene::{
    Badge, Foreground, Frame, Gradient, GradientStop, IconAppearance, IconSize, Icons, Item, PageIndicator, Scene,
    StatusBar, Style, Wallpaper, WidgetSpec, DEFAULT_TINT,
};
pub use springshot_kit::{Appearance, Fonts, Moment, WidgetFamily, WidgetProvider};
pub use wallpaper::wallpapers;

/// Host I/O. `src` is whatever the scene says (`icon`, widget `src`,
/// wallpaper `image`), or `appicon://<app-id>` when the engine asks for real
/// artwork of a catalog app (return cached PNG/JPEG bytes, or `None`).
pub trait Assets {
    fn load(&self, src: &str) -> Option<Vec<u8>>;
}

/// An [`Assets`] that never finds anything.
pub struct NoAssets;

impl Assets for NoAssets {
    fn load(&self, _src: &str) -> Option<Vec<u8>> {
        None
    }
}

/// Everything the engine needs from its host.
pub struct Host<'a> {
    pub assets: &'a dyn Assets,
    pub widgets: &'a [&'a dyn springshot_kit::WidgetProvider],
    pub fonts: springshot_kit::Fonts,
}

impl Host<'static> {
    /// No assets, no widget providers, embedded fonts.
    pub fn bare() -> Host<'static> {
        Host { assets: &NoAssets, widgets: &[], fonts: springshot_kit::Fonts::default() }
    }
}

/// A rendered scene.
#[derive(Debug, Clone)]
pub struct Rendered {
    pub svg: String,
    /// Size in points, including the device frame if drawn.
    pub width: f32,
    pub height: f32,
    /// Pixels per point to rasterize at.
    pub scale: f32,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub enum Error {
    /// The scene JSON does not parse.
    Json(String),
    UnknownDevice(String),
    /// An item does not fit on the page.
    Layout(String),
    Render(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Json(m) => write!(f, "invalid scene: {m}"),
            Error::UnknownDevice(d) => {
                let known: Vec<&str> = devices().iter().map(|d| d.id).collect();
                write!(f, "unknown device \"{d}\" (known: {})", known.join(", "))
            }
            Error::Layout(m) => write!(f, "layout: {m}"),
            Error::Render(m) => write!(f, "render: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// Renders the scene to one self-contained SVG document.
pub fn render_svg(scene: &Scene, host: &Host) -> Result<Rendered, Error> {
    render::render(scene, host)
}

/// Renders the scene to PNG at the device scale.
pub fn render_png(scene: &Scene, host: &Host) -> Result<(Vec<u8>, Rendered), Error> {
    let rendered = render_svg(scene, host)?;
    let png = springshot_kit::render_png(&rendered.svg, rendered.scale, &host.fonts)
        .map_err(|e| Error::Render(e.to_string()))?;
    Ok((png, rendered))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_design_example() {
        let scene = Scene::from_json(
            r##"{
          "device": "iphone-17-pro", "appearance": "light", "style": "ios26",
          "now": "2026-06-09T09:41:00",
          "statusBar": { "signal": 4, "wifi": 3, "battery": 0.8, "charging": false, "carrier": null },
          "wallpaper": { "preset": "aurora" },
          "pages": 3, "currentPage": 0,
          "items": [
            { "widget": { "kind": "calendar" }, "size": "small", "label": "Calendar" },
            { "widget": { "kind": "image", "src": "squarecount-medium.png" }, "size": "medium", "label": "SquareCount" },
            { "app": "photos" }, { "app": "camera" },
            { "app": "whatsapp", "badge": 3 },
            { "app": "custom", "label": "SquareCount", "icon": "icon-1024.png" }
          ],
          "dock": ["phone", "safari", "messages", "music"],
          "frame": false
        }"##,
        )
        .unwrap();
        assert_eq!(scene.items.len(), 6);
        assert_eq!(scene.dock[1].app.as_deref(), Some("safari"));
        assert_eq!(scene.items[1].widget.as_ref().unwrap().params["src"], "squarecount-medium.png");
        assert!((scene.status_bar.battery - 0.8).abs() < 1e-6);
        let back = Scene::from_json(&scene.to_json()).unwrap();
        assert_eq!(back.items.len(), 6);
    }

    #[test]
    fn defaults_and_shorthands() {
        let scene = Scene::from_json(r##"{"wallpaper": "#112233", "frame": "silver", "items": ["photos"]}"##).unwrap();
        assert_eq!(scene.device, "iphone-17-pro");
        assert_eq!(scene.wallpaper.unwrap().color.as_deref(), Some("#112233"));
        assert!(scene.frame.enabled());
        assert_eq!(scene.items[0].app.as_deref(), Some("photos"));
        assert!(Scene::from_json("{").is_err());
    }

    #[test]
    fn renders_without_assets() {
        let scene = Scene::from_json(
            r#"{"items": ["photos", {"widget": {"kind": "nope"}}, {"app": "clock"}, {"app": "calendar", "badge": 2}], "dock": ["phone"], "frame": true}"#,
        )
        .unwrap();
        let out = render_svg(&scene, &Host::bare()).unwrap();
        assert!(out.svg.starts_with("<svg"));
        assert!(out.width > 402.0);
        assert!(out.warnings.iter().any(|w| w.contains("nope")));
        let (png, _) = render_png(&scene, &Host::bare()).unwrap();
        assert_eq!(&png[1..4], b"PNG");
    }

    #[test]
    fn devices_are_sane() {
        assert_eq!(devices()[0].id, "iphone-17-pro");
        for d in devices() {
            assert!(d.grid_x > 20.0 && d.grid_x + 3.0 * d.col_pitch + d.icon_size < d.width - 20.0, "{}", d.id);
            assert!(d.grid_y + 5.0 * d.row_pitch + d.icon_size + 20.0 < d.dock.y, "{}", d.id);
        }
        assert!(find_device("iPhone 16 Pro").is_some());
    }

    #[test]
    fn icons_field_defaults_and_shorthands() {
        // Absent: regular size, light appearance, no tint; not serialized.
        let scene = Scene::from_json("{}").unwrap();
        assert_eq!(scene.icons, Icons { size: IconSize::Regular, appearance: IconAppearance::Light, tint: None });
        assert!(!scene.to_json().contains("\"icons\""));
        // Partial objects keep the other defaults.
        let scene = Scene::from_json(r#"{"icons": {"size": "large"}}"#).unwrap();
        assert_eq!((scene.icons.size, scene.icons.appearance), (IconSize::Large, IconAppearance::Light));
        assert!(scene.icons.large());
        let scene = Scene::from_json(r##"{"icons": {"appearance": "tinted", "tint": "#ff9f0a"}}"##).unwrap();
        assert_eq!((scene.icons.size, scene.icons.appearance), (IconSize::Regular, IconAppearance::Tinted));
        assert_eq!(scene.icons.tint.as_deref(), Some("#ff9f0a"));
        let back = Scene::from_json(&scene.to_json()).unwrap();
        assert_eq!(back.icons, scene.icons);
        // Bare strings.
        let icons = |s: &str| Scene::from_json(&format!(r#"{{"icons": "{s}"}}"#)).unwrap().icons;
        assert_eq!(icons("large").size, IconSize::Large);
        assert_eq!(icons("dark").appearance, IconAppearance::Dark);
        assert_eq!(icons("auto").appearance, IconAppearance::Auto);
        assert_eq!(icons("#00ff88"), Icons { size: IconSize::Regular, appearance: IconAppearance::Tinted, tint: Some("#00ff88".into()) });
        assert!(Scene::from_json(r#"{"icons": "huge"}"#).is_err());
        assert!(Scene::from_json(r#"{"icons": {"size": "huge"}}"#).is_err());
        // "auto" follows the system appearance.
        assert_eq!(IconAppearance::Auto.resolved(Appearance::Dark), IconAppearance::Dark);
        assert_eq!(IconAppearance::Auto.resolved(Appearance::Light), IconAppearance::Light);
        assert_eq!(IconAppearance::Tinted.resolved(Appearance::Light), IconAppearance::Tinted);
        // Per-item override.
        let scene = Scene::from_json(r#"{"items": [{"app": "mail", "iconAppearance": "dark"}, "notes"]}"#).unwrap();
        assert_eq!(scene.items[0].icon_appearance, Some(IconAppearance::Dark));
        assert_eq!(scene.items[1].icon_appearance, None);
    }

    #[test]
    fn large_mode_fits_six_rows_and_has_no_labels() {
        assert_eq!(devices().len(), large_devices().len());
        for (d, l) in devices().iter().zip(large_devices()) {
            assert_eq!(d.id, l.id);
            assert!(l.large_icons && !d.large_icons);
            assert_eq!((l.columns, l.rows), (4, 6));
            assert!((l.icon_size - 81.6 / 440.0 * d.width).abs() < 0.01, "{}", l.id);
            // Four columns, symmetric margins, icons do not touch.
            let right = l.grid_x + 3.0 * l.col_pitch + l.icon_size;
            assert!((l.width - right - l.grid_x).abs() < 0.01, "{}", l.id);
            assert!(l.grid_x > 15.0 && l.col_pitch - l.icon_size > 12.0, "{}", l.id);
            // Six rows end above the page dots; the status bar stays clear.
            let bottom = l.grid_y + 5.0 * l.row_pitch + l.icon_size;
            assert!(bottom + 20.0 < l.dock.y - 46.0, "{}", l.id);
            assert!(l.grid_y > l.island.y + l.island.h + 20.0, "{}", l.id);
            // Widgets are exact blocks of cells.
            assert!((l.widget_small.w - (l.col_pitch + l.icon_size)).abs() < 0.01);
            assert!((l.widget_small.h - (l.row_pitch + l.icon_size)).abs() < 0.01);
            assert!((l.widget_medium.w - (3.0 * l.col_pitch + l.icon_size)).abs() < 0.01);
            assert!((l.widget_large.h - (3.0 * l.row_pitch + l.icon_size)).abs() < 0.01);
            // The dock holds four large icons, clearly apart, inside the screen.
            for ios26 in [true, false] {
                let ld = d.large_for(ios26);
                // Asking either layout gives the platter of the requested style.
                assert_eq!(l.dock_layout(ios26, 4), ld.dock_layout(ios26, 4));
                let (rect, _, xs) = ld.dock_layout(ios26, 4);
                assert!(xs[0] > rect.x + 6.0 && xs[3] + ld.icon_size < rect.x + rect.w - 6.0, "{}", l.id);
                assert!(xs[1] - xs[0] > ld.icon_size + 12.0, "{}", l.id);
                assert!(rect.y + rect.h < l.height - 8.0 && rect.h > ld.icon_size + 20.0);
            }
            // iOS 18 has its own Large layout: smaller icons, margin = gap,
            // dock icons on the grid columns.
            let o = d.large_for(false);
            assert!(o.large_icons && o.icon_size < l.icon_size + 0.01 && (o.icon_size - 1.1875 * d.icon_size).abs() < 0.01);
            assert!((o.grid_x - (o.col_pitch - o.icon_size)).abs() < 0.01 && o.row_pitch == o.col_pitch);
            assert!((o.dock_layout(false, 4).2[0] - o.grid_x).abs() < 0.01);
            assert!(o.grid_y + 5.0 * o.row_pitch + o.icon_size + 20.0 < o.dock.y - 46.0, "{}", o.id);
            assert!(std::ptr::eq(find_device_styled(d.id, true, false).unwrap(), o));
            assert!(std::ptr::eq(find_device_styled(d.id, false, false).unwrap(), d));
            assert!(std::ptr::eq(d.large(), l) && std::ptr::eq(l.regular(), d));
            assert!(std::ptr::eq(find_device_for(d.id, true).unwrap(), l));
        }
        // Measured on 440x956 (docs/METRICS.md): icon 81.5, pitch 103.5, small widget 185, dock 411 x 117.
        let l = find_device_for("iphone-17-pro-max", true).unwrap();
        assert!((l.icon_size - 81.5).abs() < 0.5 && (l.col_pitch - 103.5).abs() < 0.5);
        assert!((l.grid_x - 23.5).abs() < 1.0 && (l.grid_y - 94.0).abs() < 0.5);
        assert!((l.widget_small.w - 185.0).abs() < 1.0);
        assert!((l.dock.w - 411.0).abs() < 1.0 && (l.dock.h - 117.0).abs() < 1.0 && (l.dock.x - 14.3).abs() < 0.1);
        let xs = l.dock_layout(true, 4).2;
        assert!((xs[1] - xs[0] - 98.5).abs() < 0.5 && (xs[0] - l.dock.x - 17.0).abs() < 0.5);
        // Measured on 430x932, iOS 18 (refs/01): icon 76, margin 24.4, pitch 101.3, first row 82, platter 110.3 high.
        let o = find_device_styled("iphone-16-plus", true, false).unwrap();
        assert!((o.icon_size - 76.0).abs() < 0.1 && (o.grid_x - 24.4).abs() < 1.0 && (o.col_pitch - 101.3).abs() < 0.5);
        assert!((o.grid_y - 82.0).abs() < 0.5 && (o.dock.h - 110.3).abs() < 0.1 && (o.dock.y - 808.7).abs() < 0.5);

        // A full page (24 apps) renders on every device, with no label text.
        let apps: Vec<String> = (0..24).map(|i| if i % 2 == 0 { "\"photos\"".into() } else { format!("\"app{i}\"") }).collect();
        for d in devices() {
            let json = format!(
                r#"{{"device": "{}", "icons": {{"size": "large"}}, "items": [{}], "dock": ["phone", "safari", "messages", "music"]}}"#,
                d.id,
                apps.join(",")
            );
            let out = render_svg(&Scene::from_json(&json).unwrap(), &Host::bare()).unwrap();
            assert!(!out.svg.contains(">Photos<") && !out.svg.contains(">App1<"), "{}", d.id);
            assert!((out.width, out.height) == (d.width, d.height));
            let regular = render_svg(&Scene::from_json(&json.replace("large", "regular")).unwrap(), &Host::bare()).unwrap();
            assert!(regular.svg.contains(">Photos<"), "{}", d.id);
        }
        // Widget labels are hidden too.
        let scene = Scene::from_json(
            r#"{"icons": "large", "items": [{"widget": {"kind": "color"}, "size": "medium", "label": "My Widget"}]}"#,
        )
        .unwrap();
        assert!(!render_svg(&scene, &Host::bare()).unwrap().svg.contains("My Widget"));
    }

    #[test]
    fn repeated_icons_emit_unique_ids() {
        let scene = Scene::from_json(
            r##"{"icons": {"appearance": "tinted"}, "items": ["calendar", "calendar", "clock", "clock", "zzz", "zzz", "photos", "notes"],
                "dock": ["calendar", "zzz"], "statusBar": {"showPercentage": true}}"##,
        )
        .unwrap();
        for mode in ["tinted", "dark", "light"] {
            let mut scene = scene.clone();
            scene.icons.appearance = serde_json::from_str(&format!("\"{mode}\"")).unwrap();
            let svg = render_svg(&scene, &Host::bare()).unwrap().svg;
            let mut ids: Vec<&str> = svg.split(" id=\"").skip(1).filter_map(|s| s.split('"').next()).collect();
            let n = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), n, "duplicate ids in {mode} mode");
            assert_eq!(svg.matches("dyn-cal-").count() >= 6, true);
            let (png, _) = render_png(&scene, &Host::bare()).unwrap();
            assert_eq!(&png[1..4], b"PNG");
        }
    }
}
