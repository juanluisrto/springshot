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

    /// The part of the screen the grid is laid out in, as (left edge, width):
    /// the whole screen, what a side column leaves (iPhone Duo cover
    /// display), or the 440 pt page centred on the iPhone Duo inner display.
    fn page_of(d: &Device) -> (f32, f32) {
        if d.id == "iphone-duo-inner" {
            ((d.width - 440.0) / 2.0, 440.0)
        } else {
            (0.0, d.width - d.side_column)
        }
    }

    #[test]
    fn devices_are_sane() {
        assert_eq!(devices()[0].id, "iphone-17-pro");
        for d in devices() {
            assert!(d.grid_x > 20.0 && d.grid_x + 3.0 * d.col_pitch + d.icon_size < d.width - d.side_column - 20.0, "{}", d.id);
            let (x0, page) = page_of(d);
            assert!((d.grid_center_x() - (x0 + page / 2.0)).abs() < 0.01, "{}", d.id);
            // The grid ends above the Dock, or, beside a side Dock, above the Search pill.
            let below = if d.side_column > 0.0 { d.page_indicator_y - 15.0 } else { d.dock.y };
            assert!(d.grid_y + 5.0 * d.row_pitch + d.icon_size + 20.0 < below, "{}", d.id);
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
            // The page: the whole screen, what is left of a side column, or
            // a page centred on a wider screen.
            let (x0, page) = page_of(d);
            assert!((l.icon_size - 81.6 / 440.0 * page).abs() < 0.01, "{}", l.id);
            // Four columns, symmetric margins, icons do not touch.
            let right = l.grid_x - x0 + 3.0 * l.col_pitch + l.icon_size;
            assert!((page - right - (l.grid_x - x0)).abs() < 0.01, "{}", l.id);
            assert!(l.grid_x - x0 > 15.0 && l.col_pitch - l.icon_size > 12.0, "{}", l.id);
            // Six rows end above the page dots; the status bar stays clear.
            let bottom = l.grid_y + 5.0 * l.row_pitch + l.icon_size;
            assert!(bottom + 20.0 < l.page_dots_y, "{}", l.id);
            if d.side_column == 0.0 {
                assert_eq!(l.page_dots_y, l.dock.y - 46.0, "{}", l.id);
                assert!(l.grid_y > l.island.y + l.island.h + 20.0, "{}", l.id);
            }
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
                if d.side_column > 0.0 {
                    // A side Dock keeps its own, smaller icons in Large mode.
                    assert_eq!(ld.dock_layout(ios26, 4).0, d.dock_layout(ios26, 4).0, "{}", l.id);
                    assert_eq!(ld.dock_icon_size, d.dock_icon_size, "{}", l.id);
                    continue;
                }
                assert!(xs[0].0 > rect.x + 6.0 && xs[3].0 + ld.icon_size < rect.x + rect.w - 6.0, "{}", l.id);
                assert!(xs[1].0 - xs[0].0 > ld.icon_size + 12.0, "{}", l.id);
                assert!(rect.y + rect.h < l.height - 8.0 && rect.h > ld.icon_size + 20.0);
            }
            // iOS 18 has its own Large layout: smaller icons, margin = gap,
            // dock icons on the grid columns.
            let o = d.large_for(false);
            assert!(o.large_icons && (o.icon_size - 1.1875 * d.icon_size).abs() < 0.01);
            // (On the 382 pt page of the Duo cover display the two Large sizes are 0.4 pt apart.)
            assert!(o.icon_size < l.icon_size + if d.side_column > 0.0 { 0.5 } else { 0.01 }, "{}", o.id);
            assert!((o.grid_x - x0 - (o.col_pitch - o.icon_size)).abs() < 0.01 && o.row_pitch == o.col_pitch);
            if d.side_column == 0.0 {
                assert!((o.dock_layout(false, 4).2[0].0 - o.grid_x).abs() < 0.01);
            }
            assert!(o.grid_y + 5.0 * o.row_pitch + o.icon_size + 20.0 < o.page_dots_y, "{}", o.id);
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
        assert!((xs[1].0 - xs[0].0 - 98.5).abs() < 0.5 && (xs[0].0 - l.dock.x - 17.0).abs() < 0.5);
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

    /// 24 catalog apps for a full 4 x 6 page.
    const FULL_PAGE: [&str; 24] = [
        "facetime", "calendar", "photos", "camera", "mail", "notes", "reminders", "clock", "news", "tv", "podcasts",
        "app-store", "maps", "health", "wallet", "settings", "weather", "files", "books", "music", "safari", "messages",
        "phone", "fitness",
    ];

    /// Every device, old and new: a full page of 24 apps plus 4 Dock apps
    /// fits, in regular and Large icons mode, in both styles.
    #[test]
    fn every_device_fits_a_full_page_in_every_mode() {
        let apps: Vec<String> = FULL_PAGE.iter().map(|a| format!("\"{a}\"")).collect();
        for d in devices() {
            for large in [false, true] {
                for ios26 in [true, false] {
                    let l = find_device_styled(d.id, large, ios26).unwrap();
                    let at = format!("{} large={large} ios26={ios26}", d.id);
                    assert_eq!((l.columns, l.rows), (4, 6), "{at}");
                    assert_eq!((l.width, l.height, l.side_column), (d.width, d.height, d.side_column), "{at}");
                    let (x0, page) = page_of(l);
                    assert!(x0 >= 0.0 && x0 + page <= l.width - l.side_column, "{at}");

                    // Columns: inside the page, symmetric, icons apart; the
                    // widest label (pitch - 4) of the last column stays on the page.
                    let left = l.grid_x - x0;
                    let right = left + 3.0 * l.col_pitch + l.icon_size;
                    assert!(left >= 15.0 && (page - right - left).abs() < 0.01, "{at}");
                    assert!(l.col_pitch - l.icon_size >= 12.0, "{at}");
                    assert!(right - l.icon_size / 2.0 + (l.col_pitch - 4.0) / 2.0 <= page, "{at}");

                    // Rows: a label (baseline 17 pt under the icon) fits
                    // between two rows, and the sixth row with its label ends
                    // above the Search pill (28.7 to 30 pt tall) and the dots.
                    let label = if large { 0.0 } else { 21.0 };
                    assert!(l.row_pitch - l.icon_size >= label + 8.0, "{at}");
                    let bottom = l.grid_y + 5.0 * l.row_pitch + l.icon_size + label;
                    assert!(bottom + 8.0 <= l.page_indicator_y - 15.0, "{at}: rows end at {bottom}");
                    assert!(bottom + 8.0 <= l.page_dots_y - 4.0, "{at}: rows end at {bottom}");

                    // Dock: on the screen, its four icons inside it and apart.
                    let (dock, radius, icons) = l.dock_layout(ios26, 4);
                    let s = l.dock_icon_size;
                    assert!(dock.x >= 5.0 && dock.x + dock.w <= l.width - 5.0, "{at}");
                    assert!(dock.y + dock.h <= l.height - 8.0 && radius <= dock.w.min(dock.h) / 2.0, "{at}");
                    assert_eq!(icons.len(), 4, "{at}");
                    for (i, (x, y)) in icons.iter().enumerate() {
                        assert!(*x >= dock.x + 6.0 && x + s <= dock.x + dock.w - 6.0, "{at}: dock icon {i}");
                        assert!(*y >= dock.y + 6.0 && y + s <= dock.y + dock.h - 6.0, "{at}: dock icon {i}");
                        if i > 0 {
                            let (px, py) = icons[i - 1];
                            assert!((x - px).max(y - py) >= s + 8.0, "{at}: dock icons {i} touch");
                        }
                    }

                    if l.side_column == 0.0 {
                        // Status bar on top, Dock at the bottom, centred under the grid.
                        assert!(l.grid_y >= l.island.y + l.island.h + 20.0, "{at}");
                        assert!(l.grid_y >= l.status_baseline + 35.0, "{at}");
                        assert!(l.page_indicator_y + 15.0 <= dock.y, "{at}");
                        assert!((dock.cx() - l.grid_center_x()).abs() < 0.01, "{at}");
                        assert!(l.island.x > l.status_time_x + 25.0 && l.island.x + l.island.w < l.status_right - 80.0, "{at}");
                        assert!((l.island.cx() - l.width / 2.0).abs() < 0.01, "{at}");
                        // The time and the battery are as far from their side edges.
                        assert!(l.status_time_x > 60.0 && l.status_right < l.width - 30.0, "{at}");
                    } else {
                        // Camera, status bar and Dock in the side column,
                        // top to bottom, clear of the page.
                        assert!(l.island.x >= page + 8.0 && l.island.x + l.island.w <= l.width - 8.0, "{at}");
                        assert!(dock.x >= page + 4.0 && s < l.side_column, "{at}");
                        assert!(l.status_baseline - 13.0 >= l.island.y + l.island.h + 8.0, "{at}");
                        assert!(l.status_center_y + 20.0 + 7.0 + 20.0 <= dock.y, "{at}");
                        assert!(l.page_indicator_y + 15.0 <= l.height - 12.0, "{at}");
                    }

                    // Widgets: on the page, two small ones side by side; they
                    // cover their rows of icons (2 or 4) and, with a label,
                    // end above the next row.
                    let edge = l.grid_center_x() - l.widget_medium.w / 2.0 - x0;
                    assert!(edge >= 8.0 && edge + l.widget_medium.w <= page - 8.0, "{at}");
                    assert!(2.0 * l.widget_small.w + 10.0 <= l.widget_medium.w, "{at}");
                    for (widget, rows) in [(l.widget_small, 2.0), (l.widget_medium, 2.0), (l.widget_large, 4.0)] {
                        assert!(widget.h >= (rows - 1.0) * l.row_pitch + l.icon_size - 0.01, "{at}");
                        assert!(widget.h + label + 8.0 <= rows * l.row_pitch, "{at}");
                    }
                    assert!((l.widget_medium.h - l.widget_small.h).abs() < 0.01, "{at}");
                    assert!((l.widget_large.w - l.widget_medium.w).abs() < 0.01, "{at}");
                    assert!(l.grid_y + 4.0 * l.row_pitch + l.widget_small.h + label + 8.0 <= l.page_indicator_y - 15.0, "{at}");

                    // And the engine draws all 28 icons on a screen of the right size.
                    let json = format!(
                        r#"{{"device": "{}", "icons": "{}", "style": "{}", "items": [{}], "dock": ["phone", "safari", "messages", "music"]}}"#,
                        d.id,
                        if large { "large" } else { "regular" },
                        if ios26 { "ios26" } else { "ios18" },
                        apps.join(",")
                    );
                    let scene = Scene::from_json(&json).unwrap();
                    let out = render_svg(&scene, &Host::bare()).unwrap_or_else(|e| panic!("{at}: {e}"));
                    assert_eq!((out.width, out.height), (d.width, d.height), "{at}");
                    assert_eq!(out.svg.matches(r##"<g clip-path="url(#icon-clip)">"##).count(), 28, "{at}");
                    assert_eq!(out.warnings, Vec::<String>::new(), "{at}");
                    assert_eq!(out.svg.contains(">FaceTime<"), !large, "{at}");
                    // A 25th app does not fit anywhere.
                    let over = Scene::from_json(&json.replace("\"facetime\",", "\"facetime\",\"stocks\",")).unwrap();
                    assert!(matches!(render_svg(&over, &Host::bare()), Err(Error::Layout(_))), "{at}");
                }
            }
            // A page of widgets flows the same on every device.
            let json = format!(
                r#"{{"device": "{}", "items": [{{"widget": {{"kind": "color"}}, "size": "large"}}, {{"widget": {{"kind": "color"}}}}, {{"widget": {{"kind": "color"}}}}]}}"#,
                d.id
            );
            assert!(render_svg(&Scene::from_json(&json).unwrap(), &Host::bare()).is_ok(), "{}", d.id);
        }
    }

    fn png_size(png: &[u8]) -> (u32, u32) {
        let be = |i: usize| u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]);
        (be(16), be(20))
    }

    /// The iPhone 18 family (docs/METRICS.md): ids, names, point and pixel
    /// sizes as published, and which layout each one uses.
    #[test]
    fn iphone_18_family() {
        // The default device and its output size did not change.
        assert_eq!(devices()[0].id, "iphone-17-pro");
        assert_eq!(Scene::from_json("{}").unwrap().device, "iphone-17-pro");
        let (png, _) = render_png(&Scene::from_json("{}").unwrap(), &Host::bare()).unwrap();
        assert_eq!(png_size(&png), (1206, 2622));

        let family = [
            ("iphone-18-pro", "iPhone 18 Pro", (402.0, 874.0), (1206, 2622), Some("iphone-17-pro")),
            ("iphone-18-pro-max", "iPhone 18 Pro Max", (440.0, 956.0), (1320, 2868), Some("iphone-17-pro-max")),
            ("iphone-duo", "iPhone Duo (cover display)", (466.0, 678.0), (1398, 2034), None),
            ("iphone-duo-inner", "iPhone Duo (inner display)", (669.0, 951.0), (2007, 2853), None),
        ];
        for (id, name, points, pixels, twin) in family {
            let d = find_device(id).unwrap_or_else(|| panic!("{id} is not a device"));
            assert_eq!((d.id, d.name, d.width, d.height, d.scale), (id, name, points.0, points.1, 3.0));
            let spoken = name.replace(" (cover display)", "").replace(" (inner display)", " inner").to_uppercase();
            assert!(std::ptr::eq(find_device(&spoken).unwrap(), d), "{id}");
            let scene = |device: &str, more: &str| {
                Scene::from_json(&format!(r#"{{"device": "{device}", "items": ["photos", "notes"], "dock": ["phone"]{more}}}"#)).unwrap()
            };
            let (png, out) = render_png(&scene(id, ""), &Host::bare()).unwrap();
            assert_eq!(png_size(&png), pixels, "{id}");
            assert_eq!((out.width * out.scale, out.height * out.scale), (pixels.0 as f32, pixels.1 as f32), "{id}");

            let Some(twin) = twin else { continue };
            // Same screen as last year's model: the same layout in every
            // mode, so a bare screenshot is the same picture.
            for (large, ios26) in [(false, true), (true, true), (true, false)] {
                let (a, b) = (find_device_styled(id, large, ios26).unwrap(), find_device_styled(twin, large, ios26).unwrap());
                let mut same = a.clone();
                (same.id, same.name, same.island, same.island_estimated) = (b.id, b.name, b.island, b.island_estimated);
                assert_eq!(serde_json::to_value(&same).unwrap(), serde_json::to_value(b).unwrap(), "{id} vs {twin}");
                assert!(!a.provisional && a.corner_radii == [62.0; 4], "{id}");
                // ... and it is marked as the estimate it is.
                assert!(a.island_estimated && !b.island_estimated, "{id}");
                // Only the Dynamic Island differs: narrower (under 100 pt),
                // same height and top, still centred.
                assert!(a.island.w < 100.0 && a.island.w >= 94.0 && b.island.w > 125.0, "{id}");
                assert_eq!((a.island.y, a.island.h), (b.island.y, b.island.h), "{id}");
                assert!((a.island.cx() - a.width / 2.0).abs() < 0.01, "{id}");
            }
            assert_eq!(render_svg(&scene(id, ""), &Host::bare()).unwrap().svg, render_svg(&scene(twin, ""), &Host::bare()).unwrap().svg);
            let framed = |device: &str| render_svg(&scene(device, r#", "frame": true"#), &Host::bare()).unwrap().svg;
            assert_ne!(framed(id), framed(twin), "{id}: the frame shows the narrower island");
            assert!(framed(id).contains(r##"width="96" height="36.67" rx="18.335" fill="#000"/>"##), "{id}");
        }

        // The Duo cover display: a new 466 x 678 class with unequal corners,
        // a camera hole and a side column; its layout is an approximation.
        let duo = find_device("iphone-duo").unwrap();
        assert!(duo.provisional && duo.island_estimated && duo.has_cutout());
        assert_eq!(duo.frame_buttons(), (false, true));
        assert_eq!((duo.corner_radii, duo.corner_radius), ([8.0, 59.0, 59.0, 8.0], 59.0));
        assert_eq!(duo.island.w, duo.island.h);
        assert!(duo.side_column > 0.0 && duo.dock.h > duo.dock.w && duo.dock_icon_size < duo.icon_size);
        assert!((duo.grid_center_x() - (466.0 - duo.side_column) / 2.0).abs() < 0.01);
        let svg = |more: &str| {
            let json = format!(r#"{{"device": "iphone-duo", "items": ["photos"], "dock": ["phone", "safari"]{more}}}"#);
            render_svg(&Scene::from_json(&json).unwrap(), &Host::bare()).unwrap()
        };
        // A screenshot shows no cut-out; a frame does, and grows the canvas.
        let hole = r##"width="36.67" height="36.67" rx="18.335" fill="#000"/>"##;
        assert!(!svg("").svg.contains(hole));
        let framed = svg(r#", "frame": true"#);
        assert!(framed.svg.contains(hole) && (framed.width, framed.height) == (466.0 + 32.0, 678.0 + 32.0));
        assert!(svg(r#", "roundedCorners": true"#).svg.contains(hole));
        // Dock icons are drawn scaled down, in one column.
        assert_eq!(svg("").svg.matches(&format!("scale({})", springshot_kit::shapes::num(50.0 / 60.0))).count(), 2);
        let at = duo.dock_layout(true, 2).2;
        assert!(at[0].0 == at[1].0 && at[1].1 > at[0].1 + duo.dock_icon_size);

        // The Duo inner display, upright: an inferred 669 x 951 class drawn
        // as the page of the 440 x 956 class (iPhone 18 Pro Max) centred on
        // the wider screen, with no cut-out; an approximation as well.
        let inner = find_device("iphone-duo-inner").unwrap();
        assert!(inner.provisional && !inner.has_cutout() && !inner.island_estimated && inner.side_column == 0.0);
        assert_eq!((inner.corner_radii, inner.corner_radius), ([55.0; 4], 55.0));
        assert_eq!(inner.frame_buttons(), (false, false));
        let dx = (669.0 - 440.0) / 2.0;
        for (large, ios26) in [(false, true), (false, false), (true, true), (true, false)] {
            let (a, b) = (find_device_styled("iphone-duo-inner", large, ios26).unwrap(), find_device_styled("iphone-18-pro-max", large, ios26).unwrap());
            let at = format!("large={large} ios26={ios26}");
            assert!((a.grid_x - b.grid_x - dx).abs() < 0.01 && (a.grid_center_x() - 334.5).abs() < 0.01, "{at}");
            assert_eq!((a.grid_y, a.icon_size, a.col_pitch, a.row_pitch), (b.grid_y, b.icon_size, b.col_pitch, b.row_pitch), "{at}");
            assert_eq!((a.widget_small, a.widget_medium, a.widget_large), (b.widget_small, b.widget_medium, b.widget_large), "{at}");
            // The Dock, the Search pill and the dots: 5 pt higher (951 against 956 pt), centred.
            let ((ra, _, ia), (rb, _, ib)) = (a.dock_layout(ios26, 4), b.dock_layout(ios26, 4));
            assert!((ra.x - rb.x - dx).abs() < 0.01 && (ra.y - rb.y + 5.0).abs() < 0.01 && (ra.w, ra.h) == (rb.w, rb.h), "{at}");
            assert!(ia.iter().zip(&ib).all(|(p, q)| (p.0 - q.0 - dx).abs() < 0.01 && (p.1 - q.1 + 5.0).abs() < 0.01), "{at}");
            assert!((a.page_indicator_y - b.page_indicator_y + 5.0).abs() < 0.01 && (a.page_dots_y - b.page_dots_y + 5.0).abs() < 0.01, "{at}");
            // The status bar: at the same height, as far from the side edges.
            assert_eq!((a.status_center_y, a.status_baseline, a.status_time_x), (b.status_center_y, b.status_baseline, b.status_time_x), "{at}");
            assert!((a.width - a.status_right - (b.width - b.status_right)).abs() < 0.01, "{at}");
        }
        // No cut-out is drawn, whatever the scene asks for; a frame has no buttons.
        let svg = |more: &str| {
            let json = format!(r#"{{"device": "iphone-duo-inner", "items": ["photos"], "dock": ["phone", "safari"]{more}}}"#);
            render_svg(&Scene::from_json(&json).unwrap(), &Host::bare()).unwrap()
        };
        let framed = svg(r#", "frame": true, "dynamicIsland": true"#);
        assert_eq!((framed.width, framed.height), (669.0 + 32.0, 951.0 + 32.0));
        assert!(framed.svg == svg(r#", "frame": true"#).svg && !framed.svg.contains(r#"rx="1.6""#));
        assert!(framed.warnings.is_empty());
        assert!(render_svg(&Scene::from_json(r#"{"frame": true}"#).unwrap(), &Host::bare()).unwrap().svg.matches(r#"rx="1.6""#).count() == 4);
        // Exactly the two Duo displays are approximations; the island is an
        // estimate on the 18 Pro family, the Duo cover display and the Air.
        let flagged = |f: fn(&Device) -> bool| devices().iter().filter(|d| f(d)).map(|d| d.id).collect::<Vec<_>>();
        assert_eq!(flagged(|d| d.provisional), ["iphone-duo", "iphone-duo-inner"]);
        assert_eq!(flagged(|d| d.island_estimated), ["iphone-18-pro", "iphone-18-pro-max", "iphone-duo", "iphone-air"]);

        // Not added: rumoured models, and the open landscape pose of the Duo.
        for id in ["iphone-18", "iphone-18e", "iphone-air-2", "iphone-duo-open", "iphone-duo-landscape"] {
            assert!(find_device(id).is_none(), "{id}");
        }
        // Each id once, in every list.
        let mut ids: Vec<&str> = devices().iter().map(|d| d.id).collect();
        assert_eq!(ids.len(), 13);
        assert_eq!(ids, large_devices().iter().map(|d| d.id).collect::<Vec<_>>());
        assert_eq!(ids, large_devices_ios18().iter().map(|d| d.id).collect::<Vec<_>>());
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 13);
    }
}
