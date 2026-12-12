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
    /// Display corner radius (continuous). The largest one when the corners
    /// differ, see `corner_radii`.
    pub corner_radius: f32,
    /// Display corner radii clockwise from the top-left: top-left, top-right,
    /// bottom-right, bottom-left. All equal except on the iPhone Duo cover
    /// display, whose hinge-side (left) corners are nearly square.
    pub corner_radii: [f32; 4],
    /// The hardware cut-out: the Dynamic Island pill, or a round camera hole
    /// (`w == h`). Only drawn with a frame, rounded corners or `dynamicIsland`.
    /// A width of 0 means the screen has no visible cut-out (the camera of
    /// the iPhone Duo inner display is under the panel), see
    /// [`Device::has_cutout`].
    pub island: Rect,
    /// True when the size or the place of `island` is an estimate, not a
    /// measurement: the narrower Dynamic Island of the iPhone 18 Pro family,
    /// the camera hole of the iPhone Duo cover display, the island of the
    /// iPhone Air (docs/METRICS.md, sections 1 and 9).
    pub island_estimated: bool,
    /// Vertical centre of the status bar glyphs.
    pub status_center_y: f32,
    /// Baseline of the status bar time.
    pub status_baseline: f32,
    /// Centre x of the status bar time.
    pub status_time_x: f32,
    /// Right edge of the battery glyph (top status bar only).
    pub status_right: f32,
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
    /// Size of the icons in the dock: `icon_size`, except in a side dock.
    pub dock_icon_size: f32,
    /// Width of the control column on the right edge of the screen (iPhone
    /// Duo cover display: camera, status bar and a vertical Dock in it, the
    /// icon grid to its left). 0 on every other device: status bar on top,
    /// Dock at the bottom.
    pub side_column: f32,
    /// Centre y of the Search pill.
    pub page_indicator_y: f32,
    /// Centre y of the page dots.
    pub page_dots_y: f32,
    pub label_size: f32,
    /// True for the Large icons layout (no labels), see [`large_devices`].
    pub large_icons: bool,
    /// Padding between the dock platter and its icons (Liquid Glass / large).
    pub dock_padding: f32,
    /// True when the whole layout is an approximation: the screen size is
    /// published (or, for the iPhone Duo inner display, inferred from a
    /// published screenshot size), the Home Screen geometry is not
    /// (docs/METRICS.md, "iPhone 18 family").
    pub provisional: bool,
}

/// Dynamic Island up to the iPhone 17 family: a 125.67 x 36.67 pt pill.
const ISLAND_W: f32 = 125.67;
const ISLAND_H: f32 = 36.67;
/// Dynamic Island of iPhone 18 Pro / 18 Pro Max. ESTIMATE: Apple only says
/// "smaller"; reports put it under 100 pt wide (94 to 99 pt), same height.
const ISLAND_W_18_PRO: f32 = 96.0;

#[derive(Clone, Copy)]
struct Class {
    w: f32,
    h: f32,
    radius: f32,
    island_y: f32,
    island_w: f32,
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
    let island = Rect::new((c.w - c.island_w) / 2.0, c.island_y, c.island_w, ISLAND_H);
    let center = island.cy();
    // The time and the glyphs keep the places measured beside the 125.67 pt
    // island on every class: nothing says a narrower island moves them.
    let ear = (c.w - ISLAND_W) / 2.0;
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
        corner_radii: [c.radius; 4],
        island,
        island_estimated: false,
        status_center_y: center,
        status_baseline: center + 5.8,
        status_time_x: ear * 0.525,
        status_right: c.w - ear * 0.525 + 37.0,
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
        dock_icon_size: icon,
        side_column: 0.0,
        page_indicator_y: dock.y - 36.6,
        page_dots_y: dock.y - 46.0,
        label_size: 12.0,
        large_icons: large,
        dock_padding: pad,
        provisional: false,
    }
}

/// iPhone Duo, cover (outer) display, closed. Published: 1398 x 2034 px at
/// 460 ppi (466 x 678 pt @3x), the camera in a corner, the status bar and the
/// Dock on the side. Everything else here is an ESTIMATE (docs/METRICS.md,
/// "iPhone 18 family"): the icon grid sits in the part of the screen left of
/// an 84 pt control column and follows the rules of the other classes for a
/// 382 pt wide page; the column holds the camera, a stacked status bar and a
/// vertical Dock.
fn make_duo_cover(layout: Layout) -> Device {
    const W: f32 = 466.0;
    const H: f32 = 678.0;
    /// Corner radii (BezelKit): hinge side 8, outer side 59.
    const RADII: [f32; 4] = [8.0, 59.0, 59.0, 8.0];
    const COLUMN: f32 = 84.0;
    /// Regular grid for a 382 pt page, between the 375 and 393 pt classes:
    /// icon 60, row pitch 96, first row 44 pt from the top (no status bar
    /// above the grid).
    const ICON: f32 = 60.0;
    const GRID_Y: f32 = 44.0;
    const ROW_PITCH: f32 = 96.0;
    let page = W - COLUMN;
    let large = layout != Layout::Regular;
    let (icon, grid_x, grid_y, col_pitch, row_pitch, small, medium, large_w);
    match layout {
        Layout::Regular => {
            icon = ICON;
            grid_x = (page - 4.0 * icon) / 5.0;
            col_pitch = icon + grid_x;
            grid_y = GRID_Y;
            row_pitch = ROW_PITCH;
            // Interpolated between Apple's 375 pt (155 / 329) and 393 pt (158 / 338) rows.
            small = Size { w: 156.0, h: row_pitch + icon };
            medium = Size { w: 332.0, h: row_pitch + icon };
            large_w = Size { w: 332.0, h: 3.0 * row_pitch + icon };
        }
        Layout::Large | Layout::LargeIos18 => {
            // The Large rules of `make`, applied to the page width.
            if layout == Layout::Large {
                icon = page * LARGE_ICON_PER_WIDTH;
                let gap = (page - 4.0 * icon) / (3.0 + 2.0 * LARGE_MARGIN_PER_GAP);
                grid_x = gap * LARGE_MARGIN_PER_GAP;
                col_pitch = icon + gap;
                grid_y = GRID_Y + 6.0;
            } else {
                icon = ICON * LARGE_ICON_IOS18;
                grid_x = (page - 4.0 * icon) / 5.0;
                col_pitch = icon + grid_x;
                grid_y = GRID_Y - 3.0;
            }
            row_pitch = col_pitch;
            let block = col_pitch + icon;
            let wide = 3.0 * col_pitch + icon;
            small = Size { w: block, h: block };
            medium = Size { w: wide, h: block };
            large_w = Size { w: wide, h: 3.0 * row_pitch + icon };
        }
    }
    // Control column, centred 42 pt from the right edge. Camera: a round hole
    // the height of the Dynamic Island pill, as far from the top as from the
    // side. Below it the time, then the signal and Wi-Fi glyphs, then the
    // battery (20 pt lower, see render).
    let column_cx = W - COLUMN / 2.0;
    let island = Rect::new(column_cx - ISLAND_H / 2.0, COLUMN / 2.0 - ISLAND_H / 2.0, ISLAND_H, ISLAND_H);
    // Side Dock: a 68 pt wide capsule 8 pt from the screen edge and from the
    // page, four 50 pt icons 12 pt apart with 9 pt padding. Its lower cap is
    // level with the centre of the display corner (59 pt from the bottom).
    // The same in Large icons mode.
    let (dock_icon, pad, gap, inset) = (50.0, 9.0, 12.0, 8.0);
    let dock_w = dock_icon + 2.0 * pad;
    let dock_h = 4.0 * dock_icon + 3.0 * gap + 2.0 * pad;
    let dock = Rect::new(W - inset - dock_w, H - (RADII[2] - dock_w / 2.0) - dock_h, dock_w, dock_h);
    // Search pill 31 pt above the bottom edge, centred under the grid; the
    // page dots 9.4 pt higher, as on the other devices.
    let pill_y = H - 31.0;
    Device {
        id: "iphone-duo",
        name: "iPhone Duo (cover display)",
        width: W,
        height: H,
        scale: 3.0,
        corner_radius: RADII[1],
        corner_radii: RADII,
        island,
        island_estimated: true,
        status_center_y: 104.0,
        status_baseline: 86.0,
        status_time_x: column_cx,
        status_right: column_cx + 13.9,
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
        dock_radius: dock_w / 2.0,
        dock_icon_size: dock_icon,
        side_column: COLUMN,
        page_indicator_y: pill_y,
        page_dots_y: pill_y - 9.4,
        label_size: 12.0,
        large_icons: large,
        dock_padding: pad,
        provisional: true,
    }
}

/// iPhone Duo, inner (folding) display, open and held upright. Published:
/// a 1878 x 2670 px panel at 430 ppi with the camera under it, and an App
/// Store screenshot size of 2007 x 2853 px. The point size, 669 x 951 @3x, is
/// INFERRED from that screenshot size; everything else here is an ESTIMATE
/// (docs/METRICS.md, "iPhone 18 family"). The screen is 5 pt shorter than the
/// 440 x 956 class and 229 pt wider, so one Home Screen page is drawn as the
/// page of that class (`page`: grid, widgets, Dock, Search pill, in every
/// mode) centred on the wider screen, with the two halves of its status bar
/// moved out to the corners and no cut-out. The open landscape pose (two
/// pages side by side with Today View) is not drawn: a scene is one page.
fn make_duo_inner(page: &Class, layout: Layout) -> Device {
    const W: f32 = 669.0;
    const H: f32 = 951.0;
    /// Display corner radius (BezelKit), all four corners.
    const RADIUS: f32 = 55.0;
    let mut d = make("iphone-duo-inner", "iPhone Duo (inner display)", &Class { h: H, ..*page }, layout);
    // Status bar: as far from the side edges as on the page's own class.
    let (time_x, right_margin) = (d.status_time_x, page.w - d.status_right);
    let dx = (W - page.w) / 2.0;
    d.width = W;
    d.grid_x += dx;
    d.dock.x += dx;
    d.corner_radius = RADIUS;
    d.corner_radii = [RADIUS; 4];
    d.island = Rect::new(W / 2.0, 0.0, 0.0, 0.0);
    d.status_time_x = time_x;
    d.status_right = W - right_margin;
    d.provisional = true;
    d
}

impl Device {
    /// False for a screen with no visible cut-out (`island` has no width).
    pub fn has_cutout(&self) -> bool {
        self.island.w > 0.0
    }

    /// Which buttons the generic frame draws: (action and volume buttons on
    /// the left edge, side button on the right edge). The iPhone Duo cover
    /// display has its hinge on the left; where the buttons of the unfolded
    /// Duo are in the pose of its inner display is not known, so none.
    pub fn frame_buttons(&self) -> (bool, bool) {
        (self.side_column == 0.0 && self.has_cutout(), self.has_cutout())
    }

    /// Dock platter, its corner radius and the top-left corner of each of `n`
    /// dock icons (each `dock_icon_size` wide), for the Liquid Glass (`ios26`)
    /// or the iOS 18 look.
    pub fn dock_layout(&self, ios26: bool, n: usize) -> (Rect, f32, Vec<(f32, f32)>) {
        let n = n.clamp(1, 4);
        if self.side_column > 0.0 {
            // Side Dock: one column of icons, centred in the platter. The
            // iOS 18 look only changes the material and the corner radius.
            let s = self.dock_icon_size;
            let pitch = (self.dock.h - 2.0 * self.dock_padding - s) / 3.0;
            let first = self.dock.cy() - (s + (n as f32 - 1.0) * pitch) / 2.0;
            let x = self.dock.cx() - s / 2.0;
            let radius = if ios26 { self.dock_radius } else { (self.dock.w * 0.36).round() };
            return (self.dock, radius, (0..n).map(|i| (x, first + i as f32 * pitch)).collect());
        }
        let row = |rect: Rect, pitch: f32| -> Vec<(f32, f32)> {
            let first = (self.width - self.icon_size - (n as f32 - 1.0) * pitch) / 2.0;
            let y = rect.y + (rect.h - self.icon_size) / 2.0;
            (0..n).map(|i| (first + i as f32 * pitch, y)).collect()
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
                (self.dock, self.dock_radius, row(self.dock, self.icon_size + gap))
            } else {
                // iOS 18: the dock icons sit on the grid columns.
                (self.dock, self.dock_radius, row(self.dock, self.col_pitch))
            }
        } else if ios26 {
            // Uniform padding; the icons are spread evenly inside it.
            let pad = self.dock_padding;
            let pitch = (self.dock.w - 2.0 * pad - self.icon_size) / 3.0;
            (self.dock, self.dock_radius, row(self.dock, pitch))
        } else {
            // iOS 18: inset 14.5 (3 pt wider than the Liquid Glass platter on
            // each side), padding 20.5, bottom margin 13.5; icons on the grid columns.
            let h = self.icon_size + 41.0;
            let rect = Rect::new(self.dock.x - 3.0, self.height - 13.5 - h, self.dock.w + 6.0, h);
            (rect, (h * 0.36).round(), row(rect, self.col_pitch))
        }
    }

    /// Centre x of the icon grid: the middle of the screen, or of the page
    /// left of the side column.
    pub fn grid_center_x(&self) -> f32 {
        (self.width - self.side_column) / 2.0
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
    // (F, 466x678, is the iPhone Duo cover display: `make_duo_cover`; G, 669x951,
    // its inner display: `make_duo_inner`.)
    let a = Class { w: 393.0, h: 852.0, radius: 55.0, island_y: 11.0, island_w: ISLAND_W, icon: 60.0, grid_y: 78.0, row_pitch: 98.0, small: 158.0, medium_w: 338.0, large_h: 354.0 };
    let b = Class { w: 402.0, h: 874.0, radius: 62.0, island_y: 14.0, island_w: ISLAND_W, icon: 62.0, grid_y: 92.0, row_pitch: 100.2, small: 164.0, medium_w: 349.0, large_h: 364.0 };
    let c = Class { w: 430.0, h: 932.0, radius: 55.0, island_y: 11.0, island_w: ISLAND_W, icon: 64.0, grid_y: 85.0, row_pitch: 106.0, small: 170.0, medium_w: 364.0, large_h: 382.0 };
    let d = Class { w: 440.0, h: 956.0, radius: 62.0, island_y: 14.0, island_w: ISLAND_W, icon: 64.0, grid_y: 88.0, row_pitch: 108.0, small: 172.0, medium_w: 372.0, large_h: 388.0 };
    let e = Class { w: 420.0, h: 912.0, radius: 62.0, island_y: 20.0, island_w: ISLAND_W, icon: 64.0, grid_y: 92.0, row_pitch: 104.0, small: 168.0, medium_w: 360.0, large_h: 376.0 };
    // iPhone 18 Pro / Pro Max: the screens of classes B and D (same pixels,
    // same grid) with the narrower Dynamic Island.
    let b18 = Class { island_w: ISLAND_W_18_PRO, ..b };
    let d18 = Class { island_w: ISLAND_W_18_PRO, ..d };
    // An island whose size or place is an estimate (METRICS.md sections 1 and 9).
    let estimated = |mut d: Device| {
        d.island_estimated = true;
        d
    };
    vec![
        make("iphone-17-pro", "iPhone 17 Pro", &b, large),
        estimated(make("iphone-18-pro", "iPhone 18 Pro", &b18, large)),
        estimated(make("iphone-18-pro-max", "iPhone 18 Pro Max", &d18, large)),
        make_duo_cover(large),
        make_duo_inner(&d, large),
        make("iphone-17-pro-max", "iPhone 17 Pro Max", &d, large),
        estimated(make("iphone-air", "iPhone Air", &e, large)),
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
