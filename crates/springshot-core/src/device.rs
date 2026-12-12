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
    small: f32,
    medium_w: f32,
    large_h: f32,
}

fn make(id: &'static str, name: &'static str, c: &Class) -> Device {
    // Derivations from METRICS.md section 2.
    let col_pitch = (c.small + (c.medium_w - 2.0 * c.small)) / 2.0;
    let row_pitch = (c.large_h - c.small) / 2.0;
    let grid_x = (c.w - c.icon - 3.0 * col_pitch) / 2.0;
    let island = Rect::new((c.w - 125.67) / 2.0, c.island_y, 125.67, 36.67);
    let center = island.cy();
    let dock_h = (c.icon * 1.6).round();
    let dock = Rect::new(12.0, c.h - 12.0 - dock_h, c.w - 24.0, dock_h);
    Device {
        id,
        name,
        width: c.w,
        height: c.h,
        scale: 3.0,
        corner_radius: c.radius,
        island,
        status_center_y: center,
        status_baseline: center + 6.0,
        icon_size: c.icon,
        columns: 4,
        rows: 6,
        grid_x,
        grid_y: c.grid_y,
        col_pitch,
        row_pitch,
        widget_small: Size { w: c.small, h: c.small },
        widget_medium: Size { w: c.medium_w, h: c.small },
        widget_large: Size { w: c.medium_w, h: c.large_h },
        widget_radius: (c.small * 0.152).round(),
        dock,
        dock_radius: (c.icon * 0.64).round(),
        page_indicator_y: dock.y - 23.0,
        label_size: if c.icon >= 64.0 { 12.5 } else { 12.0 },
    }
}

/// All known devices; the first is the default.
pub fn devices() -> &'static [Device] {
    static DEVICES: OnceLock<Vec<Device>> = OnceLock::new();
    DEVICES.get_or_init(|| {
        // A: 393x852, B: 402x874, C: 430x932, D: 440x956, E: 420x912.
        let a = Class { w: 393.0, h: 852.0, radius: 55.0, island_y: 11.0, icon: 60.0, grid_y: 78.0, small: 158.0, medium_w: 338.0, large_h: 354.0 };
        let b = Class { w: 402.0, h: 874.0, radius: 62.0, island_y: 14.0, icon: 60.0, grid_y: 83.0, small: 162.0, medium_w: 344.0, large_h: 366.0 };
        let c = Class { w: 430.0, h: 932.0, radius: 55.0, island_y: 11.0, icon: 64.0, grid_y: 81.0, small: 170.0, medium_w: 364.0, large_h: 382.0 };
        let d = Class { w: 440.0, h: 956.0, radius: 62.0, island_y: 14.0, icon: 64.0, grid_y: 86.0, small: 172.0, medium_w: 372.0, large_h: 388.0 };
        let e = Class { w: 420.0, h: 912.0, radius: 62.0, island_y: 20.0, icon: 62.0, grid_y: 90.0, small: 166.0, medium_w: 355.0, large_h: 374.0 };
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
