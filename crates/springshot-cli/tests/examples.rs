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
        // Measured: 0 or 1 pixel (path vs glyph anti-aliasing). The id collisions this guards against moved hundreds.
        assert!(differing <= 64, "{name}: {differing} pixels differ between the flattened SVG and the PNG");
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

fn pixels(png: &Path) -> springshot_kit::tiny_skia::Pixmap {
    springshot_kit::tiny_skia::Pixmap::decode_png(&std::fs::read(png).unwrap_or_else(|e| panic!("{}: {e}", png.display()))).expect("decode PNG")
}

/// Number of pixels that differ visibly between two renders of the same size.
fn differing(a: &Path, b: &Path) -> usize {
    let (a, b) = (pixels(a), pixels(b));
    assert_eq!((a.width(), a.height()), (b.width(), b.height()));
    a.data().chunks_exact(4).zip(b.data().chunks_exact(4)).filter(|(x, y)| x.iter().zip(y.iter()).any(|(p, q)| p.abs_diff(*q) > 24)).count()
}

/// The icon, wallpaper and status bar flags of `render` reach the picture.
#[test]
fn icon_wallpaper_and_status_bar_flags() {
    let scene = repo().join("examples/home-classic.json");
    let plain = out_dir().join("flags-plain.png");
    let out = bin().arg("render").arg(&scene).arg("-o").arg(&plain).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));

    let png = out_dir().join("flags.png");
    let svg = out_dir().join("flags.svg");
    let out = bin()
        .arg("render")
        .arg(&scene)
        .args(["--icon-size", "large", "--icons", "dark", "--battery", "35", "--network", "5G", "--wallpaper-blur", "10", "-o"])
        .arg(&png)
        .arg("--svg")
        .arg(&svg)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    // The engine knows every field these flags set: nothing is reported as unknown or ignored.
    assert!(!stderr(&out).contains("warning"), "unexpected warnings:\n{}", stderr(&out));
    assert_eq!(png_size(&std::fs::read(&png).unwrap()), device_pixels("iphone-17-pro"));
    let svg_text = std::fs::read_to_string(&svg).unwrap();
    assert!(svg_text.contains(">5G<"), "--network 5G is not drawn in the status bar");
    assert!(!svg_text.contains(">FaceTime<"), "--icon-size large still draws labels");
    // Bigger dark icons on a blurred wallpaper: a large part of the screen changes.
    let changed = differing(&plain, &png);
    assert!(changed > 100_000, "only {changed} pixels changed");

    // One flag at a time changes the picture too (and only a little of it for the status bar).
    for (flags, min, max) in [
        (&["--icons", "dark"][..], 20_000, usize::MAX),
        (&["--icon-size", "large"], 20_000, usize::MAX),
        (&["--tint", "ff9500"], 20_000, usize::MAX),
        (&["--no-labels"], 1_000, 200_000),
        (&["--wallpaper-dim", "0.5"], 100_000, usize::MAX),
        (&["--battery", "15"], 50, 20_000),
        (&["--battery", "62", "--charging"], 50, 20_000),
        (&["--battery-percentage"], 50, 20_000),
        (&["--signal", "1"], 50, 20_000),
        (&["--wifi", "1"], 50, 20_000),
        (&["--network", "5G"], 50, 20_000),
        (&["--time", "18:30"], 50, 20_000),
        (&["--now", "2026-06-09T21:41", "--hour24"], 50, 60_000),
    ] {
        let one = out_dir().join("flags-one.png");
        let out = bin().arg("render").arg(&scene).args(flags).arg("-o").arg(&one).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{flags:?}: {}", stderr(&out));
        assert!(!stderr(&out).contains("warning"), "{flags:?}: {}", stderr(&out));
        let changed = differing(&plain, &one);
        assert!((min..=max).contains(&changed), "{flags:?}: {changed} pixels changed, expected {min}..={max}");
    }
}

/// `--wallpaper-blur` replaces the blur of a photo wallpaper and keeps the photo.
#[test]
fn wallpaper_blur_on_a_photo() {
    let scene = repo().join("examples/home-photo.json");
    let render = |blur: &str| {
        let png = out_dir().join(format!("photo-blur-{blur}.png"));
        let out = bin().arg("render").arg(&scene).args(["--wallpaper-blur", blur, "-o"]).arg(&png).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
        assert!(!stderr(&out).contains("wallpaper"), "the image must survive the merge: {}", stderr(&out));
        png
    };
    let (sharp, soft) = (render("0"), render("12"));
    let changed = differing(&sharp, &soft);
    assert!(changed > 100_000, "blur 12 changed only {changed} pixels of the photo");
}

/// `--wallpaper-blur` / `--wallpaper-dim` on a scene whose wallpaper is the bare-string shorthand.
#[test]
fn wallpaper_flags_on_a_string_wallpaper() {
    let scene = out_dir().join("string-wallpaper.json");
    std::fs::write(&scene, r#"{"wallpaper":"aurora","items":["phone"]}"#).unwrap();
    let plain = out_dir().join("string-wallpaper.png");
    let blurred = out_dir().join("string-wallpaper-blur.png");
    let out = bin().arg("render").arg(&scene).arg("-o").arg(&plain).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    let out = bin().arg("render").arg(&scene).args(["--wallpaper-blur", "20", "--wallpaper-dim", "0.4", "-o"]).arg(&blurred).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(!stderr(&out).contains("warning"), "the preset must survive the merge: {}", stderr(&out));
    assert!(differing(&plain, &blurred) > 100_000);
}

/// Out-of-range and malformed flag values are usage errors (exit 2) that name the flag; nothing is written.
#[test]
fn flag_ranges_are_checked() {
    let scene = repo().join("examples/home-classic.json");
    let png = out_dir().join("never-flags.png");
    for flags in [
        &["--battery", "101"][..],
        &["--battery", "-1"],
        &["--battery", "full"],
        &["--signal", "5"],
        &["--wifi", "4"],
        &["--wallpaper-blur", "-3"],
        &["--wallpaper-blur", "1000"],
        &["--wallpaper-dim", "1.5"],
        &["--icons", "sepia"],
        &["--icon-size", "huge"],
        &["--tint", "orange"],
        &["--icons", "dark", "--tint", "ff9500"],
        &["--time", ""],
        &["--network", ""],
    ] {
        let out = bin().arg("render").arg(&scene).args(flags).arg("-o").arg(&png).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{flags:?}: {}", stderr(&out));
        assert!(stderr(&out).contains(flags[flags.len() - 2]), "{flags:?}: the error should name the flag:\n{}", stderr(&out));
        assert!(!png.exists(), "{flags:?} wrote a PNG");
    }
}

/// Cached App Store artwork never replaces the drawn icon of an Apple app
/// (the store's Music icon is another design); `--icons-dir` still does, and
/// third-party apps keep using the cache.
#[test]
fn cached_artwork_does_not_replace_apple_icons() {
    let dir = out_dir().join("apple-artwork");
    let cache = dir.join("cache");
    let cached_icons = cache.join("springshot").join("icons");
    let mine = dir.join("mine");
    std::fs::create_dir_all(&cached_icons).unwrap();
    std::fs::create_dir_all(&mine).unwrap();
    // A red square stands in for downloaded artwork.
    let red = dir.join("red.png");
    let out = bin().args(["widget", "color", "--bare", "--params", r##"{"color":"#ff0000"}"##, "-o"]).arg(&red).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    for id in ["music", "calendar", "mail"] {
        std::fs::copy(&red, cached_icons.join(format!("{id}.png"))).unwrap();
    }
    std::fs::copy(&red, mine.join("music.png")).unwrap();

    let apple = dir.join("apple.json");
    std::fs::write(&apple, r#"{"items":["music","calendar","mail"],"dock":["music"]}"#).unwrap();
    let brand = dir.join("brand.json");
    std::fs::write(&brand, r#"{"items":["spotify"]}"#).unwrap();
    let render = |scene: &Path, name: &str, cache_home: &Path, icons_dir: Option<&Path>| {
        let png = dir.join(name);
        let mut c = bin();
        c.env("XDG_CACHE_HOME", cache_home).arg("render").arg(scene).arg("-o").arg(&png);
        if let Some(d) = icons_dir {
            c.arg("--icons-dir").arg(d);
        }
        let out = c.output().unwrap();
        assert!(out.status.success(), "{name}: {}", stderr(&out));
        png
    };
    let empty = dir.join("no-cache");

    let drawn = render(&apple, "apple-drawn.png", &empty, None);
    let cached = render(&apple, "apple-cached.png", &cache, None);
    assert_eq!(differing(&drawn, &cached), 0, "cached store artwork replaced an Apple app's drawn icon");
    let explicit = render(&apple, "apple-explicit.png", &cache, Some(&mine));
    assert!(differing(&drawn, &explicit) > 10_000, "--icons-dir artwork for an Apple app was ignored");

    std::fs::copy(&red, cached_icons.join("spotify.png")).unwrap();
    let brand_drawn = render(&brand, "brand-drawn.png", &empty, None);
    let brand_cached = render(&brand, "brand-cached.png", &cache, None);
    assert!(differing(&brand_drawn, &brand_cached) > 5_000, "cached artwork for a third-party app was not used");
}

/// `icons fetch` leaves Apple's own apps alone by default, without touching the network.
#[test]
fn fetch_skips_apple_apps() {
    let dir = out_dir().join("fetch-apple");
    let _ = std::fs::remove_dir_all(&dir);
    // The Apple apps of examples/home-classic.json, as one would name them
    // (twice, in one case). Calendar and Clock are drawn by the engine and
    // have no catalog entry.
    let out = bin().args(["icons", "fetch", "mail", "music", "calendar", "clock", "Calendar", "--dir"]).arg(&dir).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.code(), Some(0), "{stdout}\n{}", stderr(&out));
    assert!(!stderr(&out).contains("FAIL"), "{}", stderr(&out));
    // Mail is on the App Store and could be fetched; the others are not there at all. None is downloaded.
    assert!(stdout.lines().any(|l| l.starts_with("skip") && l.contains("mail") && l.contains("--include-apple")), "{stdout}\n{}", stderr(&out));
    for id in ["music", "calendar", "clock"] {
        let lines: Vec<&str> = stdout.lines().filter(|l| l.starts_with("skip") && l.split_whitespace().nth(1) == Some(id)).collect();
        assert_eq!(lines.len(), 1, "one skip line for {id}:\n{stdout}\n{}", stderr(&out));
        assert!(lines[0].contains("not on the App Store") && !lines[0].contains("--include-apple"), "{}", lines[0]);
    }
    assert!(!dir.exists(), "nothing to save, yet {} was created", dir.display());
    assert!(stdout.contains("0 fetched, 0 failed, 4 skipped"), "{stdout}");

    // --include-apple cannot fetch what is not on the App Store either: still a skip, not a failure.
    let out = bin().args(["icons", "fetch", "music", "clock", "--include-apple", "--dir"]).arg(&dir).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.code(), Some(0), "{stdout}\n{}", stderr(&out));
    assert!(stdout.contains("0 fetched, 0 failed, 2 skipped"), "{stdout}");

    // An id nobody knows is still a failure, with the hint.
    let out = bin().args(["icons", "fetch", "no-such-app-anywhere", "--dir"]).arg(&dir).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains("not in the catalog"), "{}", stderr(&out));
}

/// With every icon in place, `--all --skip-existing` asks the network for
/// nothing and does not count what was already there as fetched.
#[test]
fn fetch_counts_existing_icons_apart() {
    let dir = out_dir().join("fetch-have");
    std::fs::create_dir_all(&dir).unwrap();
    let out = bin().args(["list", "apps", "--json"]).output().unwrap();
    let apps: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    for app in apps.as_array().unwrap() {
        std::fs::write(dir.join(format!("{}.png", app["id"].as_str().unwrap())), b"stand-in").unwrap();
    }
    let out = bin().args(["icons", "fetch", "--all", "calendar", "--skip-existing", "--dir"]).arg(&dir).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.code(), Some(0), "{stdout}\n{}", stderr(&out));
    let have = stdout.lines().filter(|l| l.starts_with("have")).count();
    let skip = stdout.lines().filter(|l| l.starts_with("skip")).count();
    assert!(have > 10 && skip > 10, "{stdout}");
    assert!(!stdout.lines().any(|l| l.starts_with("ok")), "{stdout}");
    assert!(stdout.contains(&format!("0 fetched, {have} already there, 0 failed, {skip} skipped")), "{stdout}");
    assert!(stdout.lines().any(|l| l.starts_with("skip") && l.split_whitespace().nth(1) == Some("calendar")), "{stdout}");
}

/// Renders `scene` (JSON text) from stdin with `flags`; returns the process output.
fn render_stdin(scene: &str, flags: &[&str], png: &Path) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child =
        bin().args(["render", "-"]).args(flags).arg("-o").arg(png).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("run springshot");
    child.stdin.take().unwrap().write_all(scene.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

/// `--wallpaper-blur` changes the blur and nothing else: on a scene without a
/// wallpaper, `--wallpaper-blur 0` is the same picture, in dark appearance
/// too (where the engine dims a wallpaper object by default).
#[test]
fn wallpaper_blur_does_not_dim_the_default_wallpaper() {
    let dir = out_dir().join("blur-no-dim");
    for (name, scene, flags) in [
        ("dark", r#"{"appearance":"dark","items":["phone","mail"],"dock":["safari"]}"#, &[][..]),
        ("dark-null", r#"{"appearance":"dark","wallpaper":null,"items":["phone","mail"]}"#, &[]),
        ("dark-flag", r#"{"items":["phone","mail"]}"#, &["--appearance", "dark"]),
        ("light", r#"{"items":["phone","mail"],"dock":["safari"]}"#, &[]),
    ] {
        let plain = dir.join(format!("{name}.png"));
        let out = render_stdin(scene, flags, &plain);
        assert!(out.status.success(), "{name}: {}", stderr(&out));

        let sharp = dir.join(format!("{name}-blur0.png"));
        let out = render_stdin(scene, &[flags, &["--wallpaper-blur", "0"]].concat(), &sharp);
        assert!(out.status.success() && stderr(&out).is_empty(), "{name}: {}", stderr(&out));
        assert_eq!(std::fs::read(&plain).unwrap(), std::fs::read(&sharp).unwrap(), "{name}: --wallpaper-blur 0 changed the picture");

        // A real blur moves pixels, but leaves the wallpaper as bright as it was.
        let soft = dir.join(format!("{name}-blur20.png"));
        let out = render_stdin(scene, &[flags, &["--wallpaper-blur", "20"]].concat(), &soft);
        assert!(out.status.success() && stderr(&out).is_empty(), "{name}: {}", stderr(&out));
        let mean = |p: &Path| {
            let pm = pixels(p);
            pm.data().chunks_exact(4).map(|c| c[0] as f64 + c[1] as f64 + c[2] as f64).sum::<f64>() / (3.0 * 255.0 * (pm.width() * pm.height()) as f64)
        };
        let (a, b) = (mean(&plain), mean(&soft));
        assert!((a - b).abs() < 0.004, "{name}: mean brightness went from {a:.4} to {b:.4} with --wallpaper-blur 20");
    }
}

/// A network name or time that is drawn over the Dynamic Island (or over the
/// rest of the status bar) is reported; the render still succeeds.
#[test]
fn status_bar_text_that_does_not_fit_is_a_warning() {
    let scene = repo().join("examples/home-classic.json");
    let png = out_dir().join("statusbar-fit.png");
    let run = |flags: &[&str]| {
        let out = bin().arg("render").arg(&scene).args(flags).arg("-o").arg(&png).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{flags:?}: {}", stderr(&out));
        stderr(&out)
    };
    // What fits says nothing.
    for flags in [
        &["--network", "5G", "--frame"][..],
        &["--network", "LTE", "--frame"],
        &["--network", "5G+", "--frame=silver"],
        &["--network", "Verizon"],
        &["--network", "T-Mobile 5G+"],
        &["--network", "T-Mobile 5G+", "--wifi", "2", "--frame"],
        &["--time", "12:59", "--frame"],
        &["--time", "9:41 AM", "--network", "5G", "--frame"],
    ] {
        let err = run(flags);
        assert!(err.is_empty(), "{flags:?}: {err}");
    }
    for (flags, needle) in [
        (&["--network", "5G UW", "--frame"][..], "the signal bars are drawn under the island"),
        (&["--network", "Verizon", "--frame"], "the signal bars are drawn under the island"),
        (&["--network", "T-Mobile 5G+", "--frame"], "the signal bars and part of the name are drawn under the island"),
        (&["--time", "WWWWWWWWWWWW", "--frame"], "left of the Dynamic Island"),
        (&["--time", "WWWWWWWWWWWW", "--network", "WWWWWWWWWWWW"], "do not fit side by side"),
    ] {
        let err = run(flags);
        let lines: Vec<&str> = err.lines().collect();
        assert_eq!(lines.len(), 1, "{flags:?}: {err}");
        assert!(lines[0].starts_with("warning: status bar: ") && lines[0].contains(needle) && lines[0].contains(flags[1]), "{flags:?}: {err}");
    }
    // The same from the scene file, without any flag.
    let out = render_stdin(r#"{"frame":true,"statusBar":{"network":"Verizon","wifi":0},"items":["phone"]}"#, &[], &png);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stderr(&out).contains("warning: status bar: the network name \"Verizon\""), "{}", stderr(&out));
}

/// A scene the engine rejects is reported with the line of the user's file,
/// not a column of the CLI's one-line copy; with or without override flags.
#[test]
fn scene_errors_name_the_line_in_the_file() {
    let dir = out_dir().join("positions");
    std::fs::create_dir_all(&dir).unwrap();
    let scene = dir.join("sepia.json");
    std::fs::write(&scene, "{\n  \"items\": [\"phone\"],\n\n  \"icons\": \"sepia\",\n  \"dock\": []\n}\n").unwrap();
    let png = dir.join("never.png");
    for flags in [&[][..], &["--battery", "35", "--wallpaper-blur", "4"]] {
        let out = bin().arg("render").arg(&scene).args(flags).arg("-o").arg(&png).output().unwrap();
        assert_eq!(out.status.code(), Some(3), "{flags:?}: {}", stderr(&out));
        assert!(stderr(&out).contains("sepia") && stderr(&out).contains(" at line 4 column "), "{flags:?}: {}", stderr(&out));
    }
    // A flag that has to merge into the bad value says what is wrong with it (no position: the CLI found it).
    let out = bin().arg("render").arg(&scene).args(["--icons", "dark"]).arg("-o").arg(&png).output().unwrap();
    assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
    assert!(stderr(&out).contains("\"icons\": \"sepia\" is not a value the scene format knows"), "{}", stderr(&out));
    assert!(!png.exists());

    // A field of the wrong type, met by a flag: both accepted forms are named.
    let out = render_stdin(r#"{"icons":7}"#, &["--icons", "dark"], &png);
    assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
    assert!(stderr(&out).contains("\"icons\" must be an object or a string, found a number"), "{}", stderr(&out));
    assert!(!png.exists());
}

/// What Windows PowerShell 5 writes is read: `echo '{...}' > scene.json` is
/// UTF-16 with a byte order mark and a CRLF, `Out-File -Encoding utf8` is
/// UTF-8 with a mark. Same picture as the plain file, for a scene and for
/// widget parameters, from a file and from stdin; an error still names the
/// line of the file.
#[test]
fn reads_scenes_saved_by_windows_powershell() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = out_dir().join("encodings");
    std::fs::create_dir_all(&dir).unwrap();
    let utf16le = |text: &str| [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect::<Vec<u8>>();
    let utf8_bom = |text: &str| [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat();

    let scene = "{\"items\":[\"phone\",{\"app\":\"mail\",\"label\":\"Caf\u{e9}\"}],\"dock\":[\"safari\"]}\r\n";
    let plain = dir.join("plain.png");
    let out = render_stdin(scene, &[], &plain);
    assert!(out.status.success() && stderr(&out).is_empty(), "{}", stderr(&out));
    let want = std::fs::read(&plain).unwrap();
    for (name, bytes) in [("utf16le", utf16le(scene)), ("utf8-bom", utf8_bom(scene))] {
        let file = dir.join(format!("{name}.json"));
        std::fs::write(&file, &bytes).unwrap();
        let png = dir.join(format!("{name}.png"));
        let out = bin().arg("render").arg(&file).arg("-o").arg(&png).output().unwrap();
        assert!(out.status.success() && stderr(&out).is_empty(), "{name}: {}", stderr(&out));
        assert!(std::fs::read(&png).unwrap() == want, "{name}: the picture differs from the plain UTF-8 scene");

        let piped = dir.join(format!("{name}-stdin.png"));
        let mut child = bin().args(["render", "-", "-o"]).arg(&piped).stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(&bytes).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success() && stderr(&out).is_empty(), "{name} on stdin: {}", stderr(&out));
        assert!(std::fs::read(&piped).unwrap() == want, "{name} on stdin: the picture differs");
    }

    // An error is still an invalid scene (exit 3) at the line an editor shows.
    let bad = dir.join("bad.json");
    std::fs::write(&bad, utf16le("{\r\n  \"items\": [\"phone\",]\r\n}\r\n")).unwrap();
    let out = bin().arg("render").arg(&bad).arg("-o").arg(dir.join("never.png")).output().unwrap();
    assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
    assert!(stderr(&out).contains("invalid JSON") && stderr(&out).contains(" at line 2 column "), "{}", stderr(&out));

    // Bytes that are no text at all: an input error (exit 5) that names the file.
    let junk = dir.join("junk.json");
    std::fs::write(&junk, [b'{', 0xE9, b'}']).unwrap();
    let out = bin().arg("render").arg(&junk).arg("-o").arg(dir.join("never.png")).output().unwrap();
    assert_eq!(out.status.code(), Some(5), "{}", stderr(&out));
    assert!(stderr(&out).contains("junk.json") && stderr(&out).contains("UTF-8"), "{}", stderr(&out));
    assert!(!dir.join("never.png").exists());

    // Widget parameters go through the same reader.
    let params = "{\"value\":\"8,412\",\"label\":\"Steps\"}";
    let a = dir.join("stat.png");
    let b = dir.join("stat-utf16.png");
    let file = dir.join("stat-utf16.json");
    std::fs::write(&file, utf16le(params)).unwrap();
    let out = bin().args(["widget", "stat", "--params", params, "-o"]).arg(&a).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    let out = bin().args(["widget", "stat", "--params"]).arg(&file).arg("-o").arg(&b).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(std::fs::read(&a).unwrap() == std::fs::read(&b).unwrap(), "the widget differs for UTF-16 parameters");
}

/// `--device <id>` for every listed device, old and new: a full page in both
/// icon sizes and both styles, at the pixel size of the screen. The iPhone 18
/// family sizes are the published ones (docs/METRICS.md).
#[test]
fn renders_a_full_page_on_every_device() {
    let out = bin().args(["list", "devices", "--json"]).output().expect("run springshot");
    assert!(out.status.success(), "{}", stderr(&out));
    let devices: serde_json::Value = serde_json::from_slice(&out.stdout).expect("devices JSON");
    let ids: Vec<&str> = devices.as_array().expect("array").iter().map(|d| d["id"].as_str().unwrap()).collect();
    let family = [("iphone-18-pro", (1206, 2622)), ("iphone-18-pro-max", (1320, 2868)), ("iphone-duo", (1398, 2034)), ("iphone-duo-inner", (2007, 2853))];
    for (id, pixels) in family {
        assert!(ids.contains(&id), "{id} is not listed: {ids:?}");
        assert_eq!(device_pixels(id), pixels, "{id}");
    }
    assert_eq!(ids[0], "iphone-17-pro", "the default device comes first");

    // 24 apps and a full Dock.
    let apps = [
        "facetime", "calendar", "photos", "camera", "mail", "notes", "reminders", "clock", "news", "tv", "podcasts", "app-store",
        "maps", "health", "wallet", "settings", "weather", "files", "books", "music", "safari", "messages", "phone", "fitness",
    ];
    let scene = out_dir().join("full-page.json");
    std::fs::write(&scene, serde_json::json!({ "items": apps, "dock": ["phone", "safari", "messages", "music"] }).to_string()).unwrap();
    for id in ids {
        let expect = devices.as_array().unwrap().iter().find(|d| d["id"] == id).unwrap();
        let pixels = ((expect["width"].as_f64().unwrap() * 3.0) as u32, (expect["height"].as_f64().unwrap() * 3.0) as u32);
        for (mode, flags) in [
            ("regular", vec![]),
            ("large", vec!["--icon-size", "large"]),
            ("ios18", vec!["--style", "ios18"]),
            ("ios18-large", vec!["--style", "ios18", "--icon-size", "large"]),
        ] {
            let png = out_dir().join(format!("full-{id}-{mode}.png"));
            let out = bin().arg("render").arg(&scene).args(["--device", id]).args(&flags).arg("-o").arg(&png).output().expect("run springshot");
            assert!(out.status.success(), "{id} {mode}: exit {:?}\n{}", out.status.code(), stderr(&out));
            assert!(!stderr(&out).contains("warning"), "{id} {mode}: {}", stderr(&out));
            assert_eq!(png_size(&std::fs::read(&png).unwrap()), pixels, "{id} {mode}");
        }
    }
    // A 25th app is an invalid scene on every device.
    let mut over: Vec<&str> = apps.to_vec();
    over.push("stocks");
    std::fs::write(&scene, serde_json::json!({ "items": over }).to_string()).unwrap();
    for id in ["iphone-18-pro", "iphone-duo", "iphone-duo-inner"] {
        let out = bin().arg("render").arg(&scene).args(["--device", id, "-o"]).arg(out_dir().join("over.png")).output().expect("run springshot");
        assert!(!out.status.success() && stderr(&out).contains("does not fit"), "{id}: {}", stderr(&out));
    }
}
