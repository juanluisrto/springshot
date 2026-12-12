//! Status bar text that does not fit.
//!
//! The engine draws `statusBar.time` and `statusBar.network` at their natural
//! width: the time centred in the left ear, the network name to the left of
//! the battery with the signal bars to its left. A long text therefore pushes
//! the signal bars (and then itself) under the Dynamic Island, or into the
//! time. The render still succeeds; `render` reports it as a warning, with
//! the same wording for a value from a flag and one from the scene file.
//!
//! [`layout`] mirrors `status_bar()` in `springshot-core/src/render.rs`; the
//! test `layout_matches_the_engine` fails when the two drift apart.

use springshot_core::{find_device_styled, Moment, Scene, Style};

/// Clear space wanted between the signal bars (or the time) and the Dynamic Island, in points.
const ISLAND_GAP: f32 = 3.0;
/// Clear space wanted between the time and the signal bars when no island separates them.
const TEXT_GAP: f32 = 6.0;
/// Clear space wanted between the time and the left edge of the screen.
const EDGE_GAP: f32 = 4.0;

/// Where the status bar's parts end up, in points from the left edge of the screen.
#[derive(Debug)]
pub struct Layout {
    /// The time as drawn.
    pub time_text: String,
    /// Left and right edge of the time.
    pub time: (f32, f32),
    /// Left edge of the network name, when one is drawn (`wifi` is 0).
    pub network_x: Option<f32>,
    /// Left edge of the signal bars.
    pub cellular_x: f32,
    /// Left and right edge of the Dynamic Island, when it is drawn.
    pub island: Option<(f32, f32)>,
}

/// The status bar layout of `scene`; `None` when it draws no status bar (or
/// names a device the engine does not know, which is reported elsewhere).
/// Also `None` on a device that stacks the status bar in a side column (the
/// iPhone Duo cover display), see [`fit_warnings`].
pub fn layout(scene: &Scene) -> Option<Layout> {
    let sb = &scene.status_bar;
    if sb.hidden {
        return None;
    }
    let dev = find_device_styled(&scene.device, scene.icons.large(), scene.style == Style::Ios26)?;
    if dev.side_column > 0.0 {
        return None;
    }

    let time_text = sb.time.clone().unwrap_or_else(|| {
        let now = scene.now.as_deref().and_then(Moment::parse).unwrap_or_default();
        if sb.hour24 {
            format!("{:02}:{:02}", now.hour, now.minute)
        } else {
            format!("{}:{:02}", if now.hour % 12 == 0 { 12 } else { now.hour % 12 }, now.minute)
        }
    });
    let time_w = springshot_core::text::width(&time_text, 17.0, 600, -0.2);
    let time_cx = dev.status_time_x;

    // Right ear, right to left: battery, Wi-Fi or the network name, signal bars.
    let battery_x = dev.status_right - 27.8;
    let mut x = battery_x - 7.4;
    let mut network_x = None;
    if sb.wifi > 0 {
        x -= 16.7 + 7.4;
    } else if let Some(net) = sb.network.as_deref().filter(|n| !n.is_empty()) {
        x -= springshot_core::text::width(net, 15.0, 600, 0.0);
        network_x = Some(x);
        x -= 7.0;
    }
    let cellular_x = x - 20.0;

    // A screen with no visible cut-out (the iPhone Duo inner display) never draws one.
    let island = (dev.has_cutout() && scene.dynamic_island.unwrap_or(scene.frame.enabled() || scene.rounded_corners))
        .then_some((dev.island.x, dev.island.x + dev.island.w));
    Some(Layout { time_text, time: (time_cx - time_w / 2.0, time_cx + time_w / 2.0), network_x, cellular_x, island })
}

/// Status bar texts wider than the side column they are stacked in (the time
/// on one line, the signal bars and the network name on the next).
fn side_column_warnings(scene: &Scene, column: f32) -> Vec<String> {
    let sb = &scene.status_bar;
    let room = column - 2.0 * EDGE_GAP;
    let mut out = Vec::new();
    if let Some(t) = sb.time.as_deref() {
        if springshot_core::text::width(t, 17.0, 600, -0.2) > room {
            out.push(format!("status bar: the time {t:?} is too wide for the side column of {}; a clock time such as 9:41 fits", scene.device));
        }
    }
    if let Some(n) = sb.network.as_deref().filter(|n| !n.is_empty() && sb.wifi == 0) {
        if 20.0 + 7.0 + springshot_core::text::width(n, 15.0, 600, 0.0) > room {
            out.push(format!(
                "status bar: the network name {n:?} is too wide for the side column of {}. A short name such as 5G or LTE fits",
                scene.device
            ));
        }
    }
    out
}

/// One warning per status bar text that is drawn over something else.
pub fn fit_warnings(scene: &Scene) -> Vec<String> {
    let Some(l) = layout(scene) else {
        let dev = find_device_styled(&scene.device, scene.icons.large(), scene.style == Style::Ios26);
        return match dev {
            Some(dev) if dev.side_column > 0.0 && !scene.status_bar.hidden => side_column_warnings(scene, dev.side_column),
            _ => Vec::new(),
        };
    };
    let sb = &scene.status_bar;
    // The clock the engine makes from `now` always fits; only a given text can be too wide.
    let time = sb.time.as_deref().map(|_| l.time_text.as_str());
    let network = l.network_x.and(sb.network.as_deref());
    let mut out = Vec::new();

    match l.island {
        Some((island_left, island_right)) => {
            if let Some(t) = time {
                if l.time.1 > island_left - ISLAND_GAP || l.time.0 < EDGE_GAP {
                    out.push(format!(
                        "status bar: the time {t:?} is too wide for the space left of the Dynamic Island; a clock time such as 9:41 fits"
                    ));
                }
            }
            if let (Some(n), Some(nx)) = (network, l.network_x) {
                if l.cellular_x < island_right + ISLAND_GAP {
                    let hidden = if nx < island_right { "the signal bars and part of the name are" } else { "the signal bars are" };
                    out.push(format!(
                        "status bar: the network name {n:?} is too wide for the space between the Dynamic Island and the battery on {}: {hidden} drawn under the island. A short name such as 5G or LTE fits",
                        scene.device
                    ));
                }
            }
        }
        None => {
            let collide = l.time.1 > l.cellular_x - TEXT_GAP;
            match (time, network) {
                (Some(t), Some(n)) if collide => {
                    out.push(format!("status bar: the time {t:?} and the network name {n:?} do not fit side by side: they are drawn over each other"))
                }
                (None, Some(n)) if collide => {
                    out.push(format!("status bar: the network name {n:?} is too wide: the signal bars are drawn over the time"))
                }
                (Some(t), None) if collide => out.push(format!("status bar: the time {t:?} is too wide: it is drawn over the signal bars")),
                (Some(t), _) if l.time.0 < EDGE_GAP => {
                    out.push(format!("status bar: the time {t:?} is too wide: it runs off the left edge of the screen"))
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(json: &str) -> Scene {
        Scene::from_json(json).unwrap_or_else(|e| panic!("{json}: {e}"))
    }

    fn warnings(json: &str) -> Vec<String> {
        fit_warnings(&scene(json))
    }

    /// The number in `attr="..."` of the tag that ends right before byte `end` of `svg`.
    fn attr_before(svg: &str, end: usize, attr: &str) -> f32 {
        let tag = &svg[svg[..end].rfind('<').expect("a tag")..end];
        let from = tag.find(&format!(" {attr}=\"")).unwrap_or_else(|| panic!("no {attr} in {tag}")) + attr.len() + 3;
        tag[from..].split('"').next().unwrap().parse().unwrap_or_else(|e| panic!("{attr} in {tag}: {e}"))
    }

    /// The constants above are a copy of the engine's status bar layout. Draw
    /// a status bar with the engine and compare where things are.
    #[test]
    fn layout_matches_the_engine() {
        for device in ["iphone-17-pro", "iphone-16", "iphone-17-pro-max", "iphone-air", "iphone-18-pro", "iphone-18-pro-max"] {
            let s = scene(&format!(
                r#"{{"device":"{device}","frame":true,"statusBar":{{"time":"18:30","network":"Verizon","wifi":0}},"items":["phone"]}}"#
            ));
            let svg = springshot_core::render_svg(&s, &springshot_core::Host::bare()).unwrap_or_else(|e| panic!("{e}")).svg;
            let l = layout(&s).expect("a status bar");
            let near = |what: &str, got: f32, want: f32| assert!((got - want).abs() < 0.06, "{device}: {what} is at {want} in the engine, {got} here");

            // The network name: <text x=".." ...>Verizon</text>, left-anchored.
            let net_end = svg.find(">Verizon</text>").expect("the network name is drawn");
            near("the network name", l.network_x.expect("a network name"), attr_before(&svg, net_end, "x"));
            // The time: centred on its x.
            let time_end = svg.find(">18:30</text>").expect("the time is drawn");
            near("the centre of the time", (l.time.0 + l.time.1) / 2.0, attr_before(&svg, time_end, "x"));
            // The first signal bar: the first 3.5 pt wide rounded bar.
            let bar_end = svg.find(r#" width="3.5" height="4.6" rx="1.1""#).expect("signal bars are drawn");
            near("the first signal bar", l.cellular_x, attr_before(&svg, bar_end + 1, "x"));
            // The island: the black pill at the device's island position.
            let dev = springshot_core::find_device(device).unwrap();
            let (left, right) = l.island.expect("a frame draws the island");
            near("the island", left, dev.island.x);
            near("the island's right edge", right, dev.island.x + dev.island.w);
            assert!(svg.contains(&format!(r##"rx="{}" fill="#000"/>"##, springshot_kit::shapes::num(dev.island.h / 2.0))), "{device}: no island in the SVG");
        }
    }

    #[test]
    fn short_network_names_fit_beside_the_island() {
        for device in springshot_core::devices().iter().map(|d| d.id) {
            for net in ["5G", "4G", "3G", "E", "LTE", "5G+", "4G+", "5GE", "5G E"] {
                let w = warnings(&format!(r#"{{"device":"{device}","frame":true,"statusBar":{{"network":"{net}","wifi":0}}}}"#));
                assert!(w.is_empty(), "{device} {net}: {w:?}");
            }
        }
    }

    #[test]
    fn long_network_names_are_reported_when_the_island_is_drawn() {
        for how in [r#""frame":true"#, r#""frame":"silver""#, r#""roundedCorners":true"#, r#""dynamicIsland":true"#] {
            for (net, part) in [("5G UW", "the signal bars are drawn"), ("Verizon", "the signal bars are drawn"), ("T-Mobile 5G+", "part of the name")] {
                let w = warnings(&format!(r#"{{{how},"statusBar":{{"network":"{net}","wifi":0}}}}"#));
                assert_eq!(w.len(), 1, "{how} {net}: {w:?}");
                assert!(w[0].contains(&format!("{net:?}")) && w[0].contains(part) && w[0].contains("iphone-17-pro"), "{how} {net}: {}", w[0]);
            }
        }
        // No island: the whole width between the time and the battery is free,
        // on every device with the status bar on top.
        for dev in springshot_core::devices().iter().filter(|d| d.side_column == 0.0) {
            let device = dev.id;
            for how in [r#""frame":false"#, r#""frame":true,"dynamicIsland":false"#] {
                for net in ["5G UW", "Verizon", "T-Mobile 5G+"] {
                    let w = warnings(&format!(r#"{{"device":"{device}",{how},"statusBar":{{"network":"{net}","wifi":0}}}}"#));
                    assert!(w.is_empty(), "{device} {how} {net}: {w:?}");
                }
            }
            // ... and with the island, none of these fits beside the
            // 125.67 pt pill. The narrower island of the iPhone 18 Pro family
            // leaves room for the shorter ones.
            let narrow = dev.island.w < 100.0;
            for net in ["5G UC", "5G UW", "Verizon", "T-Mobile 5G+"] {
                let w = warnings(&format!(r#"{{"device":"{device}","frame":true,"statusBar":{{"network":"{net}","wifi":0}}}}"#));
                if !dev.has_cutout() {
                    // No cut-out (the iPhone Duo inner display): a frame changes nothing.
                    assert!(w.is_empty() && layout(&scene(&format!(r#"{{"device":"{device}","frame":true}}"#))).unwrap().island.is_none(), "{device} {net}: {w:?}");
                } else if !narrow || net == "T-Mobile 5G+" {
                    assert_eq!(w.len(), 1, "{device} {net}: {w:?}");
                } else if net == "5G UC" {
                    assert!(w.is_empty(), "{device} {net}: {w:?}");
                }
            }
        }
        // Not drawn (Wi-Fi shows instead), or no status bar at all: nothing to report.
        assert!(warnings(r#"{"frame":true,"statusBar":{"network":"T-Mobile 5G+","wifi":2}}"#).is_empty());
        assert!(warnings(r#"{"frame":true,"statusBar":{"network":"T-Mobile 5G+","wifi":0,"hidden":true}}"#).is_empty());
    }

    #[test]
    fn a_wide_time_is_reported() {
        // Clock times fit everywhere, with and without the island.
        for device in springshot_core::devices().iter().map(|d| d.id) {
            for time in ["9:41", "12:59", "23:59", "9:41 AM"] {
                for frame in [true, false] {
                    let w = warnings(&format!(r#"{{"device":"{device}","frame":{frame},"statusBar":{{"time":"{time}"}}}}"#));
                    assert!(w.is_empty(), "{device} {time} frame {frame}: {w:?}");
                }
            }
        }
        let w = warnings(r#"{"frame":true,"statusBar":{"time":"WWWWWWWWWWWW"}}"#);
        assert!(w.len() == 1 && w[0].contains("left of the Dynamic Island"), "{w:?}");
        let w = warnings(r#"{"statusBar":{"time":"WWWWWWWWWWWW"}}"#);
        assert!(w.len() == 1 && w[0].contains("left edge"), "{w:?}");
        let w = warnings(r#"{"statusBar":{"time":"WWWWWWWWWWWW","network":"WWWWWWWWWWWW","wifi":0}}"#);
        assert!(w.len() == 1 && w[0].contains("side by side"), "{w:?}");
        let w = warnings(r#"{"frame":true,"statusBar":{"time":"WWWWWWWWWWWW","network":"WWWWWWWWWWWW","wifi":0}}"#);
        assert_eq!(w.len(), 2, "{w:?}");
        // The clock made from `now` is never reported, whatever else is going on.
        assert!(warnings(r#"{"now":"2026-12-24T22:30","statusBar":{"hour24":true}}"#).is_empty());
    }

    /// A status bar stacked in a side column (the iPhone Duo cover display)
    /// has the column's width for each text, with or without a frame.
    #[test]
    fn side_column_texts_are_measured_against_the_column() {
        let side: Vec<&str> = springshot_core::devices().iter().filter(|d| d.side_column > 0.0).map(|d| d.id).collect();
        assert_eq!(side, ["iphone-duo"]);
        for frame in [true, false] {
            let duo = |status: &str| warnings(&format!(r#"{{"device":"iphone-duo","frame":{frame},"statusBar":{{{status}}}}}"#));
            assert!(layout(&scene(r#"{"device":"iphone-duo"}"#)).is_none());
            for ok in [r#""time":"23:59""#, r#""network":"5G","wifi":0"#, r#""network":"5G UC","wifi":0"#, r#""network":"T-Mobile 5G+""#] {
                assert!(duo(ok).is_empty(), "{ok}: {:?}", duo(ok));
            }
            let w = duo(r#""network":"T-Mobile 5G+","wifi":0"#);
            assert!(w.len() == 1 && w[0].contains("side column of iphone-duo") && w[0].contains("T-Mobile 5G+"), "{w:?}");
            let w = duo(r#""time":"WWWWWWWWWWWW","network":"Verizon","wifi":0"#);
            assert_eq!(w.len(), 2, "{w:?}");
            assert!(duo(r#""time":"WWWWWWWWWWWW","hidden":true"#).is_empty());
        }
        // The engine draws what is measured here: signal bars and the name
        // centred as one group on the column, 20 + 7 + the name wide.
        let s = scene(r#"{"device":"iphone-duo","statusBar":{"network":"LTE","wifi":0}}"#);
        let svg = springshot_core::render_svg(&s, &springshot_core::Host::bare()).unwrap().svg;
        let dev = springshot_core::find_device("iphone-duo").unwrap();
        let name_w = springshot_core::text::width("LTE", 15.0, 600, 0.0);
        let bar_end = svg.find(r#" width="3.5" height="4.6" rx="1.1""#).expect("signal bars are drawn");
        let bar_x = attr_before(&svg, bar_end + 1, "x");
        assert!((bar_x - (dev.status_time_x - (27.0 + name_w) / 2.0)).abs() < 0.06, "{bar_x}");
        let net_end = svg.find(">LTE</text>").expect("the network name is drawn");
        assert!((attr_before(&svg, net_end, "x") - (bar_x + 27.0)).abs() < 0.06);
    }
}
