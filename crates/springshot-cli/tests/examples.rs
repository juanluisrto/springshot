//! End-to-end: the `springshot` binary renders every `examples/*.json` to a
//! PNG of the device's pixel size, and behaves as documented on bad input.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_springshot"));
    // Renders must not depend on what this machine happens to have cached.
    c.env("XDG_CACHE_HOME", out_dir().join("empty-cache"));
    c.env_remove("SPRINGSHOT_FONT_DIR");
    c
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("repo root")
}

fn out_dir() -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-examples");
    std::fs::create_dir_all(&d).expect("create output dir");
    d
}

/// (width, height) from a PNG header.
fn png_size(bytes: &[u8]) -> (u32, u32) {
    assert!(bytes.len() > 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "not a PNG ({} bytes)", bytes.len());
    let be = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    (be(16), be(20))
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// One device from `list devices --json`.
fn device(id: &str) -> serde_json::Value {
    let out = bin().args(["list", "devices", "--json"]).output().expect("run springshot");
    assert!(out.status.success(), "{}", stderr(&out));
    let devices: serde_json::Value = serde_json::from_slice(&out.stdout).expect("devices JSON");
    devices.as_array().expect("array").iter().find(|d| d["id"] == id).unwrap_or_else(|| panic!("device {id} not listed")).clone()
}

fn device_scale(id: &str) -> f32 {
    device(id)["scale"].as_f64().unwrap() as f32
}

/// The pixel size the CLI says a device has.
fn device_pixels(id: &str) -> (u32, u32) {
    let d = device(id);
    let scale = d["scale"].as_f64().unwrap();
    ((d["width"].as_f64().unwrap() * scale).ceil() as u32, (d["height"].as_f64().unwrap() * scale).ceil() as u32)
}

#[test]
fn renders_every_example() {
    for scene in example_scenes() {
        let name = scene.file_stem().unwrap().to_string_lossy().into_owned();
        let png = out_dir().join(format!("{name}.png"));
        let svg = out_dir().join(format!("{name}.svg"));
        let out = bin().arg("render").arg(&scene).arg("-o").arg(&png).arg("--svg").arg(&svg).output().expect("run springshot");
        assert!(out.status.success(), "{name}: exit {:?}\n{}", out.status.code(), stderr(&out));

        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&scene).unwrap()).unwrap();
        let framed = !matches!(json.get("frame"), None | Some(serde_json::Value::Bool(false)));
        let device = json.get("device").and_then(|d| d.as_str()).unwrap_or("iphone-17-pro");
        let (w, h) = png_size(&std::fs::read(&png).unwrap());
        let (dw, dh) = device_pixels(device);
        if framed {
            // The frame adds a bezel around the screen.
            assert!(w > dw && h > dh, "{name}: framed render is {w}x{h}, screen is {dw}x{dh}");
        } else {
            assert_eq!((w, h), (dw, dh), "{name}: wrong pixel size for {device}");
        }
        let svg_text = std::fs::read_to_string(&svg).unwrap();
        assert!(svg_text.trim_start().starts_with("<svg") || svg_text.trim_start().starts_with("<?xml"), "{name}: --svg is not SVG");
    }
}

#[test]
fn overrides_patch_the_scene() {
    let png = out_dir().join("override.png");
    let mut child = bin()
        .args(["render", "-", "--device", "iphone-17-pro-max", "--appearance", "dark", "--style", "ios18", "--now", "2026-12-24T18:30", "-o"])
        .arg(&png)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("run springshot");
    {
        use std::io::Write;
        child.stdin.take().unwrap().write_all(br##"{"device":"iphone-16","items":["phone","safari"],"dock":["messages"],"wallpaper":"#204060"}"##).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(png_size(&std::fs::read(&png).unwrap()), device_pixels("iphone-17-pro-max"));
}

fn example_scenes() -> Vec<PathBuf> {
    let examples = repo().join("examples");
    let mut scenes: Vec<PathBuf> = std::fs::read_dir(&examples)
        .expect("examples/ directory")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    scenes.sort();
    assert!(!scenes.is_empty(), "no scenes in {}", examples.display());
    scenes
}

/// `--flatten-text` must draw the same picture as the PNG: no `<text>` left,
/// no id defined twice (usvg hoists the defs of nested SVG images into the
/// root, where they used to collide), and the same pixels when rasterized.
#[test]
fn flattened_svg_matches_the_png() {
    let fonts = springshot_kit::Fonts::embedded();
    for scene in example_scenes() {
        let name = scene.file_stem().unwrap().to_string_lossy().into_owned();
        let png = out_dir().join(format!("{name}-ref.png"));
        let svg = out_dir().join(format!("{name}-flat.svg"));
        let out = bin().arg("render").arg(&scene).arg("-o").arg(&png).arg("--svg").arg(&svg).arg("--flatten-text").output().unwrap();
        assert!(out.status.success(), "{name}: {}", stderr(&out));

        let flat = std::fs::read_to_string(&svg).unwrap();
        assert!(flat.contains("<path"), "{name}: no paths in flattened SVG");
        assert!(!flat.contains("<text"), "{name}: flattened SVG still has <text>");
        let mut ids: Vec<&str> = flat.split(" id=\"").skip(1).filter_map(|s| s.split('"').next()).collect();
        ids.sort_unstable();
        let dup: Vec<&str> = ids.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0]).collect();
        assert!(dup.is_empty(), "{name}: ids defined more than once in the flattened SVG: {dup:?}");

        let want = springshot_kit::tiny_skia::Pixmap::decode_png(&std::fs::read(&png).unwrap()).expect("decode PNG");
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&scene).unwrap()).unwrap();
        let device = json.get("device").and_then(|d| d.as_str()).unwrap_or("iphone-17-pro");
        let scale = device_scale(device);
        // No fonts are needed to draw a flattened SVG; passing them proves nothing is looked up by accident.
        let got = springshot_kit::render_pixmap(&flat, scale, &fonts).expect("rasterize flattened SVG");
        assert_eq!((got.width(), got.height()), (want.width(), want.height()), "{name}: flattened SVG has another size");
        let differing = got
            .data()
            .chunks_exact(4)
            .zip(want.data().chunks_exact(4))
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 24))
            .count();
        let total = (got.width() * got.height()) as usize;
        assert!(differing * 5000 < total, "{name}: {differing} of {total} pixels differ between the flattened SVG and the PNG");
    }
}

#[test]
fn exit_codes() {
    let dir = out_dir();
    let png = dir.join("never.png");

    // 2: usage.
    let out = bin().args(["render"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    let ok_scene = dir.join("ok.json");
    std::fs::write(&ok_scene, "{}").unwrap();
    let out = bin().arg("render").arg(&ok_scene).args(["--device", "nokia-3310", "-o"]).arg(&png).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(stderr(&out).contains("iphone-17-pro"), "unknown device should list the known ones");

    // 3: invalid scene.
    let bad = dir.join("bad.json");
    std::fs::write(&bad, "{ not json").unwrap();
    let out = bin().arg("render").arg(&bad).arg("-o").arg(&png).output().unwrap();
    assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
    std::fs::write(&bad, r#"{"appearance":"sepia"}"#).unwrap();
    let out = bin().arg("render").arg(&bad).arg("-o").arg(&png).output().unwrap();
    assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));

    // 5: I/O.
    let out = bin().arg("render").arg(dir.join("does-not-exist.json")).arg("-o").arg(&png).output().unwrap();
    assert_eq!(out.status.code(), Some(5), "{}", stderr(&out));
    assert!(!png.exists());
}

#[test]
fn lists_are_valid_json() {
    for what in ["apps", "devices", "wallpapers", "widgets"] {
        let out = bin().args(["list", what, "--json"]).output().unwrap();
        assert!(out.status.success(), "list {what}: {}", stderr(&out));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("list {what} --json: {e}"));
        assert!(v.as_array().is_some_and(|a| !a.is_empty()), "list {what} --json is empty");
        let out = bin().args(["list", what]).output().unwrap();
        assert!(out.status.success() && !out.stdout.is_empty(), "list {what}");
    }
}

#[test]
fn widget_command_renders_each_size() {
    let out = bin().args(["list", "widgets", "--json"]).output().unwrap();
    let kinds: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let kind = kinds.as_array().unwrap().iter().find(|k| k["source"] == "builtin").map(|k| k["kind"].as_str().unwrap().to_string());
    let Some(kind) = kind else { return };
    let mut widths = Vec::new();
    for size in ["small", "medium", "large"] {
        let png = out_dir().join(format!("widget-{size}.png"));
        let out = bin().args(["widget", &kind, "--size", size, "--appearance", "dark", "-o"]).arg(&png).output().unwrap();
        assert!(out.status.success(), "widget {kind} {size}: {}", stderr(&out));
        let (w, h) = png_size(&std::fs::read(&png).unwrap());
        assert!(w > 300 && h > 300, "widget {size} is {w}x{h}");
        widths.push((w, h));
    }
    assert!(widths[1].0 > widths[0].0 && widths[2].1 > widths[1].1, "sizes do not grow: {widths:?}");

    let out = bin().args(["widget", "no-such-widget", "-o"]).arg(out_dir().join("w.png")).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
}

/// A reader that closes early (`springshot list apps | head -2`) is not a failure.
#[test]
fn closed_stdout_is_not_a_panic() {
    use std::process::Stdio;
    let cases: [&[&str]; 4] = [&["list", "apps"], &["list", "apps", "--json"], &["icons", "dirs"], &["widget", "color", "--svg", "-"]];
    for args in cases {
        let mut child = bin().args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("run springshot");
        drop(child.stdout.take()); // the reader is gone before anything is written
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", stderr(&out));
        assert!(!stderr(&out).contains("panicked"), "{args:?}: {}", stderr(&out));
    }
}

/// `widget image` reads `fit` and `background` as a scene does (docs/SCENE.md).
#[test]
fn image_widget_honours_fit_and_background() {
    let art = out_dir().join("wide.svg");
    std::fs::write(&art, r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="100"><rect width="400" height="100" fill="#0000ff"/></svg>"##).unwrap();
    let render = |extra: &str| {
        let png = out_dir().join("fit.png");
        let params = format!(r##"{{"src":{:?}{extra}}}"##, art.to_string_lossy());
        let out = bin().args(["widget", "image", "--size", "small", "--bare", "--params", &params, "-o"]).arg(&png).output().unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        let pm = springshot_kit::tiny_skia::Pixmap::decode_png(&std::fs::read(&png).unwrap()).unwrap();
        // A pixel at the horizontal centre, a tenth of the way down: inside the
        // widget, above a letterboxed 4:1 image.
        let p = pm.pixel(pm.width() / 2, pm.height() / 10).unwrap();
        (p.red(), p.green(), p.blue())
    };
    assert_eq!(render(""), (0, 0, 255), "cover fills the widget");
    assert_eq!(render(r##","fit":"stretch""##), (0, 0, 255), "stretch fills the widget");
    assert_eq!(render(r##","fit":"contain","background":"#ff0000""##), (255, 0, 0), "contain letterboxes on the background");
}
