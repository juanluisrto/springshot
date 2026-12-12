//! Device metrics, in points. Numbers follow `docs/METRICS.md` where it has
//! them (documented widget sizes, derived pitches) and estimates elsewhere.

use serde::Serialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Size {
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: &'static str,
    pub name: &'static str,
    /// Screen size in points.
    pub width: f32,
    pub height: f32,
    /// Pixels per point.
    pub scale: f32,
    /// Display corner radius (continuous).
    pub corner_radius: f32,
    pub island: Rect,
    /// Vertical centre of the status bar content.
    pub status_center_y: f32,
    /// Baseline of the status bar time.
    pub status_baseline: f32,
    pub icon_size: f32,
    pub columns: u32,
    pub rows: u32,
    /// Left/top edge of the first icon.
    pub grid_x: f32,
    pub grid_y: f32,
    pub col_pitch: f32,
    pub row_pitch: f32,
    pub widget_small: Size,
    pub widget_medium: Size,
    pub widget_large: Size,
    pub widget_radius: f32,
    pub dock: Rect,
    pub dock_radius: f32,
    /// Centre of the Search pill / page dots.
    pub page_indicator_y: f32,
    pub label_size: f32,
    /// True for the Large icons layout (no labels), see [`large_devices`].
    pub large_icons: bool,
    /// Padding between the dock platter and its icons (Liquid Glass / large).
    pub dock_padding: f32,
}

struct Class {
    w: f32,
    h: f32,
    radius: f32,
    island_y: f32,
    icon: f32,
    grid_y: f32,
    row_pitch: f32,
    small: f32,
    medium_w: f32,
    large_h: f32,
}

/// Large icons mode on iOS 26 (METRICS.md "Large icons mode", measured on
/// 440x956): icon 81.6 pt, gap between icons 22, side margin 24. Other widths
/// scale the measured layout, so the dock never gets crammed.
const LARGE_ICON_PER_WIDTH: f32 = 81.6 / 440.0;
const LARGE_MARGIN_PER_GAP: f32 = 24.0 / 22.0;
/// Large icons mode on iOS 18 (measured on 430x932 in refs/01): icon 76 pt =
/// 1.1875 x the regular icon, side margin = gap as in the regular grid.
const LARGE_ICON_IOS18: f32 = 1.1875;

#[derive(Clone, Copy, PartialEq)]
enum Layout {
    Regular,
    /// Large icons, Liquid Glass geometry.
    Large,
    /// Large icons, iOS 18 geometry.
    LargeIos18,
}

fn make(id: &'static str, name: &'static str, c: &Class, layout: Layout) -> Device {
    let island = Rect::new((c.w - 125.67) / 2.0, c.island_y, 125.67, 36.67);
    let center = island.cy();
    let large = layout != Layout::Regular;
    let (icon, grid_x, grid_y, col_pitch, row_pitch, small, medium, large_w, inset, bottom, pad);
    if large {
        // Rows use the column pitch; widgets are exact blocks of cells
        // (small = pitch + icon, square).
        if layout == Layout::Large {
            // Four icons, three gaps and two margins fill the width in the
            // measured proportions. The first row starts ~6 pt lower than in
            // the regular grid (measured 94 vs 88).
            icon = c.w * LARGE_ICON_PER_WIDTH;
            let gap = (c.w - 4.0 * icon) / (3.0 + 2.0 * LARGE_MARGIN_PER_GAP);
            grid_x = gap * LARGE_MARGIN_PER_GAP;
            col_pitch = icon + gap;
            grid_y = c.grid_y + 6.0;
            // Measured dock: 411 x 117 at x 14.3, bottom margin 13.6 on 440x956.
            inset = 14.3;
            bottom = 13.6;
            pad = 17.75;
        } else {
            // Margin = gap; the first row starts ~3 pt higher (82.3 vs 85).
            icon = c.icon * LARGE_ICON_IOS18;
            grid_x = (c.w - 4.0 * icon) / 5.0;
            col_pitch = icon + grid_x;
            grid_y = c.grid_y - 3.0;
            // Measured platter: 110.3 high, inset 14.4, bottom margin 13 on 430x932.
            inset = 14.4;
            bottom = 13.0;
            pad = 17.15;
        }
        row_pitch = col_pitch;
        let block = col_pitch + icon;
        let wide = 3.0 * col_pitch + icon;
        small = Size { w: block, h: block };
        medium = Size { w: wide, h: block };
        large_w = Size { w: wide, h: 3.0 * row_pitch + icon };
    } else {
        // METRICS.md rule 2: left margin = gap between icons.
        icon = c.icon;
        col_pitch = (c.w + c.icon) / 5.0;
        grid_x = (c.w - 4.0 * c.icon) / 5.0;
        grid_y = c.grid_y;
        row_pitch = c.row_pitch;
        small = Size { w: c.small, h: c.small };
        medium = Size { w: c.medium_w, h: c.small };
        large_w = Size { w: c.medium_w, h: c.large_h };
        // iOS 26 dock: inset = padding = 17.5, concentric with the display corner.
        inset = 17.5;
        bottom = 17.5;
        pad = 17.5;
    }
    let dock_h = icon + 2.0 * pad;
    let dock = Rect::new(inset, c.h - bottom - dock_h, c.w - 2.0 * inset, dock_h);
    Device {
        id,
        name,
        width: c.w,
        height: c.h,
        scale: 3.0,
        corner_radius: c.radius,
        island,
        status_center_y: center,
        status_baseline: center + 5.8,
        icon_size: icon,
        columns: 4,
        rows: 6,
        grid_x,
        grid_y,
        col_pitch,
        row_pitch,
        widget_small: small,
        widget_medium: medium,
        widget_large: large_w,
        widget_radius: (small.w * 0.17).round(),
        dock,
        dock_radius: if layout == Layout::LargeIos18 { (dock_h * 0.36).round() } else { c.radius - inset },
        page_indicator_y: dock.y - 36.6,
        label_size: 12.0,
        large_icons: large,
        dock_padding: pad,
    }
}

impl Device {
    /// Dock platter, its corner radius and the x of each of `n` dock icons,
    /// for the Liquid Glass (`ios26`) or the iOS 18 look.
    pub fn dock_layout(&self, ios26: bool, n: usize) -> (Rect, f32, Vec<f32>) {
        let n = n.clamp(1, 4);
        let centred = |pitch: f32| -> Vec<f32> {
            let first = (self.width - self.icon_size - (n as f32 - 1.0) * pitch) / 2.0;
            (0..n).map(|i| first + i as f32 * pitch).collect()
        };
        if self.large_icons {
            // Each style has its own Large layout; use the matching one even
            // when asked on the other.
            let d = self.large_for(ios26);
            if !std::ptr::eq(d, self) {
                return d.dock_layout(ios26, n);
            }
            if ios26 {
                // Four icons spread evenly: side padding = gap (17 pt on 440).
                let gap = (self.dock.w - 4.0 * self.icon_size) / 5.0;
                (self.dock, self.dock_radius, centred(self.icon_size + gap))
            } else {
                // iOS 18: the dock icons sit on the grid columns.
                (self.dock, self.dock_radius, centred(self.col_pitch))
            }
        } else if ios26 {
            // Uniform padding; the icons are spread evenly inside it.
            let pad = self.dock_padding;
            let pitch = (self.dock.w - 2.0 * pad - self.icon_size) / 3.0;
            (self.dock, self.dock_radius, centred(pitch))
        } else {
            // iOS 18: inset 14.5, padding 20.5, bottom margin 13.5; icons on the grid columns.
            let h = self.icon_size + 41.0;
            let rect = Rect::new(14.5, self.height - 13.5 - h, self.width - 29.0, h);
            (rect, (h * 0.36).round(), centred(self.col_pitch))
        }
    }

    /// The same device laid out for Large icons mode (`icons.size: "large"`)
    /// in the Liquid Glass style. See [`Device::large_for`] for iOS 18.
    pub fn large(&self) -> &'static Device {
        self.large_for(true)
    }

    /// The Large icons layout of this device for the Liquid Glass (`ios26`)
    /// or the iOS 18 style; the two differ in icon size, margins and dock.
    pub fn large_for(&self, ios26: bool) -> &'static Device {
        let list = if ios26 { large_devices() } else { large_devices_ios18() };
        list.iter().find(|d| d.id == self.id).expect("every device has a large layout")
    }

    /// The regular-size layout of this device.
    pub fn regular(&self) -> &'static Device {
        devices().iter().find(|d| d.id == self.id).expect("every device has a regular layout")
    }
}

fn build(large: Layout) -> Vec<Device> {
    // Classes from docs/METRICS.md. A: 393x852, B: 402x874, C: 430x932, D: 440x956, E: 420x912.
    let a = Class { w: 393.0, h: 852.0, radius: 55.0, island_y: 11.0, icon: 60.0, grid_y: 78.0, row_pitch: 98.0, small: 158.0, medium_w: 338.0, large_h: 354.0 };
    let b = Class { w: 402.0, h: 874.0, radius: 62.0, island_y: 14.0, icon: 62.0, grid_y: 92.0, row_pitch: 100.2, small: 164.0, medium_w: 349.0, large_h: 364.0 };
    let c = Class { w: 430.0, h: 932.0, radius: 55.0, island_y: 11.0, icon: 64.0, grid_y: 85.0, row_pitch: 106.0, small: 170.0, medium_w: 364.0, large_h: 382.0 };
    let d = Class { w: 440.0, h: 956.0, radius: 62.0, island_y: 14.0, icon: 64.0, grid_y: 88.0, row_pitch: 108.0, small: 172.0, medium_w: 372.0, large_h: 388.0 };
    let e = Class { w: 420.0, h: 912.0, radius: 62.0, island_y: 20.0, icon: 64.0, grid_y: 92.0, row_pitch: 104.0, small: 168.0, medium_w: 360.0, large_h: 376.0 };
    vec![
        make("iphone-17-pro", "iPhone 17 Pro", &b, large),
        make("iphone-17-pro-max", "iPhone 17 Pro Max", &d, large),
        make("iphone-air", "iPhone Air", &e, large),
        make("iphone-17", "iPhone 17", &b, large),
        make("iphone-16", "iPhone 16", &a, large),
        make("iphone-16-plus", "iPhone 16 Plus", &c, large),
        make("iphone-16-pro", "iPhone 16 Pro", &b, large),
        make("iphone-16-pro-max", "iPhone 16 Pro Max", &d, large),
        make("iphone-15-pro", "iPhone 15 Pro", &a, large),
    ]
}

/// All known devices (regular icon size); the first is the default.
pub fn devices() -> &'static [Device] {
    static DEVICES: OnceLock<Vec<Device>> = OnceLock::new();
    DEVICES.get_or_init(|| build(Layout::Regular))
}

/// The same devices laid out for Large icons mode in the Liquid Glass style:
/// bigger icons on a tighter grid, widgets as exact blocks of cells, a taller
/// dock. Same order and ids as [`devices`].
pub fn large_devices() -> &'static [Device] {
    static DEVICES: OnceLock<Vec<Device>> = OnceLock::new();
    DEVICES.get_or_init(|| build(Layout::Large))
}

/// Large icons mode as iOS 18 lays it out (smaller icons than iOS 26, margin
/// = gap, dock icons on the grid columns). Same order and ids as [`devices`].
pub fn large_devices_ios18() -> &'static [Device] {
    static DEVICES: OnceLock<Vec<Device>> = OnceLock::new();
    DEVICES.get_or_init(|| build(Layout::LargeIos18))
}

/// Case-insensitive lookup; spaces and underscores are treated as dashes.
pub fn find_device(id: &str) -> Option<&'static Device> {
    let key = id.trim().to_ascii_lowercase().replace([' ', '_'], "-");
    devices().iter().find(|d| d.id == key)
}

/// [`find_device`] for the regular (`large = false`) or the Large icons
/// layout (Liquid Glass geometry; see [`find_device_styled`]).
pub fn find_device_for(id: &str, large: bool) -> Option<&'static Device> {
    find_device_styled(id, large, true)
}

/// The layout a scene is drawn with: regular, or Large icons in the Liquid
/// Glass (`ios26 = true`) or iOS 18 geometry. The style only matters for Large.
pub fn find_device_styled(id: &str, large: bool, ios26: bool) -> Option<&'static Device> {
    let dev = find_device(id)?;
    Some(if large { dev.large_for(ios26) } else { dev })
}
