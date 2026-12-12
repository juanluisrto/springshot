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

pub use device::{devices, find_device, Device, Rect, Size};
pub use embedded::{catalog, find_app, AppInfo};
pub use scene::{
    Badge, Foreground, Frame, Gradient, GradientStop, Item, PageIndicator, Scene, StatusBar, Style, Wallpaper,
    WidgetSpec,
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
}
