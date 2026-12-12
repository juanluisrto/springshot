//! The scene model: what a host hands to the engine. See `docs/SCENE.md`.

use serde::{Deserialize, Serialize};
use springshot_kit::{Appearance, WidgetFamily};

use crate::Error;

fn default_device() -> String {
    "iphone-17-pro".to_string()
}
fn default_appearance() -> Appearance {
    Appearance::Light
}
fn one() -> u32 {
    1
}
fn yes() -> bool {
    true
}
fn is_false(b: &bool) -> bool {
    !*b
}

/// A whole Home Screen page.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    /// Device id, see [`crate::devices`]. Default `iphone-17-pro`.
    #[serde(default = "default_device")]
    pub device: String,
    #[serde(default = "default_appearance")]
    pub appearance: Appearance,
    #[serde(default)]
    pub style: Style,
    /// `YYYY-MM-DDTHH:MM[:SS]`; default 2026-06-09T09:41:00.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<String>,
    #[serde(default)]
    pub status_bar: StatusBar,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<Wallpaper>,
    /// Number of Home Screen pages (only affects the page dots).
    #[serde(default = "one")]
    pub pages: u32,
    #[serde(default)]
    pub current_page: u32,
    #[serde(default)]
    pub page_indicator: PageIndicator,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub dock: Vec<Item>,
    /// `false`, `true` or a frame colour name / hex colour.
    #[serde(default)]
    pub frame: Frame,
    #[serde(default, skip_serializing_if = "is_false")]
    pub rounded_corners: bool,
    /// Colour of app/widget labels.
    #[serde(default)]
    pub label_color: Foreground,
    /// Draw app/widget labels.
    #[serde(default = "yes")]
    pub labels: bool,
    /// Draw the Dynamic Island. Default: only with a frame or rounded corners
    /// (a real screenshot does not show the hardware cut-out).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic_island: Option<bool>,
    /// Home Screen icon mode: size (regular with labels / large without) and
    /// appearance (light / dark / auto / tinted).
    #[serde(default, skip_serializing_if = "Icons::is_default")]
    pub icons: Icons,
}

impl Default for Scene {
    fn default() -> Self {
        Scene {
            device: default_device(),
            appearance: Appearance::Light,
            style: Style::default(),
            now: None,
            status_bar: StatusBar::default(),
            wallpaper: None,
            pages: 1,
            current_page: 0,
            page_indicator: PageIndicator::default(),
            items: Vec::new(),
            dock: Vec::new(),
            frame: Frame::default(),
            rounded_corners: false,
            label_color: Foreground::Auto,
            labels: true,
            dynamic_island: None,
            icons: Icons::default(),
        }
    }
}

impl Scene {
    pub fn from_json(json: &str) -> Result<Scene, Error> {
        serde_json::from_str(json).map_err(|e| Error::Json(e.to_string()))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// Liquid Glass (default).
    #[default]
    Ios26,
    /// Flat icons, frosted dock.
    Ios18,
}

/// Home Screen icon size (the iOS 18+ "Small" / "Large" switch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconSize {
    /// Normal icons with labels (default).
    #[default]
    #[serde(alias = "small", alias = "normal")]
    Regular,
    /// Bigger icons on a tighter grid, no labels.
    Large,
}

/// Which variant of each app icon is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconAppearance {
    /// The normal (light) icons (default).
    #[default]
    #[serde(alias = "default")]
    Light,
    /// Dark variants where the embedded set has one.
    Dark,
    /// Follows the scene `appearance`.
    #[serde(alias = "automatic")]
    Auto,
    /// Monochrome glyphs in `tint` on a near-black tile.
    Tinted,
}

/// Default `icons.tint`.
pub const DEFAULT_TINT: &str = "#4f8cff";

/// `{"size": .., "appearance": .., "tint": "#rrggbb"}`. A bare string is
/// shorthand: `"large"` / `"regular"` set the size, `"light"` / `"dark"` /
/// `"auto"` / `"tinted"` the appearance, `"#rrggbb"` is tinted with that colour.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "IconsRepr")]
pub struct Icons {
    pub size: IconSize,
    pub appearance: IconAppearance,
    /// Tint colour for `"tinted"`; default [`DEFAULT_TINT`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
}

impl Icons {
    pub fn is_default(&self) -> bool {
        *self == Icons::default()
    }

    pub fn large(&self) -> bool {
        self.size == IconSize::Large
    }
}

impl IconAppearance {
    /// Resolves `Auto` against the system appearance; never returns `Auto`.
    pub fn resolved(self, system: Appearance) -> IconAppearance {
        match self {
            IconAppearance::Auto => match system {
                Appearance::Dark => IconAppearance::Dark,
                Appearance::Light => IconAppearance::Light,
            },
            other => other,
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum IconsRepr {
    Name(String),
    Full(IconsFull),
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct IconsFull {
    size: IconSize,
    appearance: IconAppearance,
    tint: Option<String>,
}

impl TryFrom<IconsRepr> for Icons {
    type Error = String;

    fn try_from(r: IconsRepr) -> Result<Self, String> {
        match r {
            IconsRepr::Full(f) => Ok(Icons { size: f.size, appearance: f.appearance, tint: f.tint }),
            IconsRepr::Name(s) => {
                let key = s.trim().to_ascii_lowercase();
                let mut icons = Icons::default();
                match key.as_str() {
                    "large" => icons.size = IconSize::Large,
                    "regular" | "small" | "normal" => {}
                    "light" | "default" => {}
                    "dark" => icons.appearance = IconAppearance::Dark,
                    "auto" | "automatic" => icons.appearance = IconAppearance::Auto,
                    "tinted" => icons.appearance = IconAppearance::Tinted,
                    k if k.starts_with('#') => {
                        icons.appearance = IconAppearance::Tinted;
                        icons.tint = Some(key.clone());
                    }
                    _ => {
                        return Err(format!(
                            "unknown icons mode \"{s}\" (expected regular, large, light, dark, auto, tinted or an object)"
                        ))
                    }
                }
                Ok(icons)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Foreground {
    /// White on dark/medium wallpapers, near-black on very light ones.
    #[default]
    Auto,
    /// White.
    Light,
    /// Near-black.
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageIndicator {
    /// The glass "Search" pill (default).
    #[default]
    Search,
    /// Page dots (`pages` / `currentPage`).
    Dots,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StatusBar {
    /// Explicit time text; default is formatted from `now`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    /// 24-hour clock (`"13:05"`) instead of 12-hour (`"1:05"`, no AM/PM).
    pub hour24: bool,
    /// Cellular bars, 0-4.
    pub signal: u8,
    /// Wi-Fi arcs, 0-3. 0 hides the Wi-Fi glyph.
    pub wifi: u8,
    /// Battery level 0.0-1.0.
    pub battery: f32,
    pub charging: bool,
    /// Draw the percentage inside the battery.
    pub show_percentage: bool,
    /// Text shown in place of Wi-Fi when `wifi` is 0, e.g. `"5G"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<String>,
    /// Accepted for compatibility; not drawn on Dynamic Island phones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carrier: Option<String>,
    pub color: Foreground,
    /// Hide the whole status bar.
    pub hidden: bool,
}

impl Default for StatusBar {
    fn default() -> Self {
        StatusBar {
            time: None,
            hour24: false,
            signal: 4,
            wifi: 3,
            battery: 1.0,
            charging: false,
            show_percentage: false,
            network: None,
            carrier: None,
            color: Foreground::Auto,
            hidden: false,
        }
    }
}

/// `{"preset": id}` | `{"image": src}` | `{"color": "#hex"}` |
/// `{"gradient": {...}}`. A bare string is a preset id or a `#hex` colour.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "WallpaperRepr")]
pub struct Wallpaper {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gradient: Option<Gradient>,
    /// 0.0-1.0 black overlay. Default 0 (0.12 for presets/images in dark appearance).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dim: Option<f32>,
    /// Gaussian blur of the wallpaper itself, in points (the iOS "Blur" wallpaper option).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur: Option<f32>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum WallpaperRepr {
    Name(String),
    Full(WallpaperFull),
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct WallpaperFull {
    preset: Option<String>,
    image: Option<String>,
    color: Option<String>,
    gradient: Option<Gradient>,
    dim: Option<f32>,
    blur: Option<f32>,
}

impl From<WallpaperRepr> for Wallpaper {
    fn from(r: WallpaperRepr) -> Self {
        match r {
            WallpaperRepr::Name(s) => {
                if s.starts_with('#') {
                    Wallpaper { color: Some(s), ..Default::default() }
                } else {
                    Wallpaper { preset: Some(s), ..Default::default() }
                }
            }
            WallpaperRepr::Full(f) => Wallpaper {
                preset: f.preset,
                image: f.image,
                color: f.color,
                gradient: f.gradient,
                dim: f.dim,
                blur: f.blur,
            },
        }
    }
}

fn default_angle() -> f32 {
    180.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gradient {
    /// Colours (`"#hex"`) or `{"color": "#hex", "offset": 0.0-1.0}`.
    pub stops: Vec<GradientStop>,
    /// CSS-style angle in degrees: 180 = top to bottom (default), 90 = left to right.
    #[serde(default = "default_angle")]
    pub angle: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GradientStop {
    Color(String),
    Stop {
        color: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        offset: Option<f32>,
    },
}

/// `false` (default), `true` (black bezel) or a colour (`"black"`, `"silver"`,
/// `"natural"`, `"gold"`, `"blue"`, `"white"`, `"#hex"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Frame {
    On(bool),
    Color(String),
}

impl Default for Frame {
    fn default() -> Self {
        Frame::On(false)
    }
}

impl Frame {
    pub fn enabled(&self) -> bool {
        !matches!(self, Frame::On(false))
    }
}

/// One grid or dock entry: an app (`{"app": id}`, or just `"id"`) or a widget
/// (`{"widget": {"kind": ..}, "size": ..}`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "ItemRepr")]
pub struct Item {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widget: Option<WidgetSpec>,
    /// Widget size; default small.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<WidgetFamily>,
    /// Label under the icon/widget. Default: the catalog name. `""` hides it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Icon image source (PNG/JPEG/WebP/SVG), resolved by the host.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Notification badge: a number or a string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badge: Option<Badge>,
    /// Pin to `[column, row]` (0-based) instead of flowing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[u32; 2]>,
    /// Overrides `icons.appearance` for this app.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_appearance: Option<IconAppearance>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ItemRepr {
    Id(String),
    Full(ItemFull),
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ItemFull {
    app: Option<String>,
    widget: Option<WidgetSpec>,
    size: Option<WidgetFamily>,
    label: Option<String>,
    icon: Option<String>,
    badge: Option<Badge>,
    at: Option<[u32; 2]>,
    icon_appearance: Option<IconAppearance>,
}

impl From<ItemRepr> for Item {
    fn from(r: ItemRepr) -> Self {
        match r {
            ItemRepr::Id(id) => Item { app: Some(id), ..Default::default() },
            ItemRepr::Full(f) => Item {
                app: f.app,
                widget: f.widget,
                size: f.size,
                label: f.label,
                icon: f.icon,
                badge: f.badge,
                at: f.at,
                icon_appearance: f.icon_appearance,
            },
        }
    }
}

impl Item {
    pub fn app(id: &str) -> Item {
        Item { app: Some(id.to_string()), ..Default::default() }
    }

    /// Short description for error messages.
    pub fn describe(&self) -> String {
        if let Some(w) = &self.widget {
            format!("widget \"{}\"", w.kind)
        } else if let Some(a) = &self.app {
            format!("app \"{a}\"")
        } else {
            "item".to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Badge {
    Count(u64),
    Text(String),
}

impl Badge {
    pub fn text(&self) -> String {
        match self {
            Badge::Count(n) => n.to_string(),
            Badge::Text(s) => s.clone(),
        }
    }
}

/// `{"kind": "...", ...params}`. Everything except `kind` is handed to the
/// widget provider as its `params` object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetSpec {
    pub kind: String,
    #[serde(flatten)]
    pub params: serde_json::Map<String, serde_json::Value>,
}
