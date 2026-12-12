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

fn make(id: &'static str, name: &'static str, c: &Class) -> Device {
    // METRICS.md rule 2: left margin = gap between icons.
    let col_pitch = (c.w + c.icon) / 5.0;
    let grid_x = (c.w - 4.0 * c.icon) / 5.0;
    let island = Rect::new((c.w - 125.67) / 2.0, c.island_y, 125.67, 36.67);
    let center = island.cy();
    // iOS 26 dock: inset = padding = 17.5, concentric with the display corner.
    let dock_h = c.icon + 35.0;
    let dock = Rect::new(17.5, c.h - 17.5 - dock_h, c.w - 35.0, dock_h);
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
        icon_size: c.icon,
        columns: 4,
        rows: 6,
        grid_x,
        grid_y: c.grid_y,
        col_pitch,
        row_pitch: c.row_pitch,
        widget_small: Size { w: c.small, h: c.small },
        widget_medium: Size { w: c.medium_w, h: c.small },
        widget_large: Size { w: c.medium_w, h: c.large_h },
        widget_radius: (c.small * 0.17).round(),
        dock,
        dock_radius: c.radius - 17.5,
        page_indicator_y: dock.y - 36.6,
        label_size: 12.0,
    }
}

impl Device {
    /// Dock platter, its corner radius and the x of each of `n` dock icons,
    /// for the Liquid Glass (`ios26`) or the iOS 18 look.
    pub fn dock_layout(&self, ios26: bool, n: usize) -> (Rect, f32, Vec<f32>) {
        let n = n.clamp(1, 4);
        if ios26 {
            let pad = 17.5;
            let pitch = (self.dock.w - 2.0 * pad - self.icon_size) / 3.0;
            let first = (self.width - self.icon_size - (n as f32 - 1.0) * pitch) / 2.0;
            (self.dock, self.dock_radius, (0..n).map(|i| first + i as f32 * pitch).collect())
        } else {
            // iOS 18: inset 14.5, padding 20.5, bottom margin 13.5; icons on the grid columns.
            let h = self.icon_size + 41.0;
            let rect = Rect::new(14.5, self.height - 13.5 - h, self.width - 29.0, h);
            let first = (self.width - self.icon_size - (n as f32 - 1.0) * self.col_pitch) / 2.0;
            (rect, (h * 0.36).round(), (0..n).map(|i| first + i as f32 * self.col_pitch).collect())
        }
    }
}

/// All known devices; the first is the default.
pub fn devices() -> &'static [Device] {
    static DEVICES: OnceLock<Vec<Device>> = OnceLock::new();
    DEVICES.get_or_init(|| {
        // Classes from docs/METRICS.md. A: 393x852, B: 402x874, C: 430x932, D: 440x956, E: 420x912.
        let a = Class { w: 393.0, h: 852.0, radius: 55.0, island_y: 11.0, icon: 60.0, grid_y: 78.0, row_pitch: 98.0, small: 158.0, medium_w: 338.0, large_h: 354.0 };
        let b = Class { w: 402.0, h: 874.0, radius: 62.0, island_y: 14.0, icon: 62.0, grid_y: 92.0, row_pitch: 100.2, small: 164.0, medium_w: 349.0, large_h: 364.0 };
        let c = Class { w: 430.0, h: 932.0, radius: 55.0, island_y: 11.0, icon: 64.0, grid_y: 85.0, row_pitch: 106.0, small: 170.0, medium_w: 364.0, large_h: 382.0 };
        let d = Class { w: 440.0, h: 956.0, radius: 62.0, island_y: 14.0, icon: 64.0, grid_y: 88.0, row_pitch: 108.0, small: 172.0, medium_w: 372.0, large_h: 388.0 };
        let e = Class { w: 420.0, h: 912.0, radius: 62.0, island_y: 20.0, icon: 64.0, grid_y: 92.0, row_pitch: 104.0, small: 168.0, medium_w: 360.0, large_h: 376.0 };
        vec![
            make("iphone-17-pro", "iPhone 17 Pro", &b),
            make("iphone-17-pro-max", "iPhone 17 Pro Max", &d),
            make("iphone-air", "iPhone Air", &e),
            make("iphone-17", "iPhone 17", &b),
            make("iphone-16", "iPhone 16", &a),
            make("iphone-16-plus", "iPhone 16 Plus", &c),
            make("iphone-16-pro", "iPhone 16 Pro", &b),
            make("iphone-16-pro-max", "iPhone 16 Pro Max", &d),
            make("iphone-15-pro", "iPhone 15 Pro", &a),
        ]
    })
}

/// Case-insensitive lookup; spaces and underscores are treated as dashes.
pub fn find_device(id: &str) -> Option<&'static Device> {
    let key = id.trim().to_ascii_lowercase().replace([' ', '_'], "-");
    devices().iter().find(|d| d.id == key)
}
