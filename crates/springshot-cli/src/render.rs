//! `springshot render`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use springshot_core::{Host, Scene};
use springshot_kit::{Fonts, Moment, WidgetProvider};
use springshot_widgets::BuiltinWidgets;

use crate::assets::{home_dir, FsAssets};
use crate::{Failure, RenderArgs};

pub fn run(args: &RenderArgs) -> Result<(), Failure> {
    if args.output.is_none() && args.svg.is_none() {
        return Err(Failure::usage("nothing to write: pass -o <out.png> and/or --svg <out.svg>"));
    }

    // 1. Read.
    let (text, base) = read_scene(&args.scene)?;

    // 2. Patch the JSON with the command-line overrides, then parse.
    let mut json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| Failure::scene(format!("{}: invalid JSON: {e}", scene_name(&args.scene))))?;
    crate::overrides::apply_overrides(&mut json, args)?;
    let scene = Scene::from_json(&json.to_string()).map_err(|e| Failure::scene(format!("{}: {}", scene_name(&args.scene), scene_error(&e, &text))))?;

    // 3. Render.
    let fonts = load_fonts(&args.font_dir)?;
    let assets = FsAssets::new(base, args.icons_dir.clone(), args.allow_net);
    let builtin = BuiltinWidgets;
    let providers: [&dyn WidgetProvider; 1] = [&builtin];
    let host = Host { assets: &assets, widgets: &providers, fonts: fonts.clone() };

    let (png, rendered) = if args.output.is_some() {
        let (png, r) = springshot_core::render_png(&scene, &host).map_err(engine_failure)?;
        (Some(png), r)
    } else {
        (None, springshot_core::render_svg(&scene, &host).map_err(engine_failure)?)
    };

    for w in rendered.warnings.iter().chain(crate::statusbar::fit_warnings(&scene).iter()).chain(assets.take_notes().iter()) {
        eprintln!("warning: {w}");
    }

    // 4. Write.
    if let Some(path) = &args.svg {
        let svg = if args.flatten_text {
            crate::flatten::flatten_text(&rendered.svg, &fonts).map_err(|e| Failure::render(format!("--flatten-text: {e}")))?
        } else {
            rendered.svg.clone()
        };
        write_out(path, svg.as_bytes())?;
    }
    if let (Some(path), Some(png)) = (&args.output, png) {
        write_out(path, &png)?;
    }
    Ok(())
}

/// A scene the engine rejects is exit 3; anything that goes wrong while
/// laying out or drawing a valid one is exit 4.
fn engine_failure(e: springshot_core::Error) -> Failure {
    match e {
        springshot_core::Error::Json(_) | springshot_core::Error::UnknownDevice(_) => Failure::scene(e.to_string()),
        _ => Failure::render(e.to_string()),
    }
}

/// The message for a scene the engine does not accept. The engine parsed the
/// CLI's patched, re-serialised copy of the scene, so the `line N column M`
/// it reports is a place in that one-line copy. When the scene as written
/// fails the same way, its error is used: the position is then a place in
/// the user's file. Otherwise (the flags changed what is wrong) the position
/// is dropped rather than shown wrong.
fn scene_error(patched: &springshot_core::Error, text: &str) -> String {
    let patched = patched.to_string();
    let what = without_position(&patched);
    match Scene::from_json(text) {
        Err(original) if without_position(&original.to_string()) == what => original.to_string(),
        _ => what.to_string(),
    }
}

/// `message` without serde_json's trailing ` at line N column M`.
fn without_position(message: &str) -> &str {
    match message.rfind(" at line ") {
        Some(i) if message[i + 9..].split(' ').all(|w| w == "column" || (!w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()))) => &message[..i],
        _ => message,
    }
}

fn scene_name(arg: &str) -> &str {
    if arg == "-" {
        "<stdin>"
    } else {
        arg
    }
}

/// The scene text and the directory its relative paths resolve against.
fn read_scene(arg: &str) -> Result<(String, PathBuf), Failure> {
    if arg == "-" {
        return Ok((read_stdin_text()?, PathBuf::from(".")));
    }
    let path = Path::new(arg);
    let text = read_text_file(arg)?;
    let base = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    Ok((text, base))
}

/// A JSON file as text. See [`decode_text`] for the encodings it takes.
pub fn read_text_file(file: &str) -> Result<String, Failure> {
    let bytes = std::fs::read(file).map_err(|e| Failure::io(format!("{file}: {e}")))?;
    decode_text(bytes).map_err(|e| Failure::io(format!("{file}: {e}")))
}

/// Standard input as text, like [`read_text_file`].
pub fn read_stdin_text() -> Result<String, Failure> {
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes).map_err(|e| Failure::io(format!("<stdin>: {e}")))?;
    decode_text(bytes).map_err(|e| Failure::io(format!("<stdin>: {e}")))
}

/// UTF-8 with or without a byte order mark, or UTF-16 with one.
///
/// Windows PowerShell 5 writes UTF-16 with a mark for `echo '{...}' > scene.json`
/// and UTF-8 with a mark for `Out-File -Encoding utf8`; a JSON parser takes
/// neither as it is. The mark is dropped, so the line and column of a JSON
/// error are the ones an editor shows.
pub fn decode_text(bytes: Vec<u8>) -> Result<String, String> {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        if rest.len() % 2 != 0 {
            return Err("UTF-16 text with an odd number of bytes".to_string());
        }
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| unit([c[0], c[1]])).collect();
        String::from_utf16(&units).map_err(|_| "not valid UTF-16 text".to_string())
    };
    match bytes.as_slice() {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).map_err(|_| "not valid UTF-8 text".to_string()),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => String::from_utf8(bytes).map_err(|_| "not valid UTF-8 text (save the file as UTF-8)".to_string()),
    }
}

/// `-` is stdout; parent directories are created.
pub fn write_out(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    if path == Path::new("-") {
        return write_stdout(bytes);
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| Failure::io(format!("{}: {e}", dir.display())))?;
    }
    std::fs::write(path, bytes).map_err(|e| Failure::io(format!("{}: {e}", path.display())))
}

/// Writes to stdout. A reader that went away (`springshot list apps | head -2`)
/// is not an error: the output it wanted was delivered.
pub fn write_stdout(bytes: &[u8]) -> Result<(), Failure> {
    let mut out = std::io::stdout().lock();
    match out.write_all(bytes).and_then(|_| out.flush()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(Failure::io(format!("<stdout>: {e}"))),
        _ => Ok(()),
    }
}

pub fn check_device(id: &str) -> Result<&'static springshot_core::Device, Failure> {
    springshot_core::find_device(id).ok_or_else(|| {
        let ids: Vec<&str> = springshot_core::devices().iter().map(|d| d.id).collect();
        Failure::usage(format!("unknown device {id:?}; known devices: {}", ids.join(", ")))
    })
}

pub fn check_now(now: &str) -> Result<Moment, Failure> {
    Moment::parse(now).ok_or_else(|| Failure::usage(format!("--now {now:?}: expected YYYY-MM-DDTHH:MM[:SS], e.g. 2026-06-09T09:41")))
}

/// Embedded Inter, plus every `--font-dir`, `SPRINGSHOT_FONT_DIR` (a path
/// list) and, on macOS, the font folders when they hold Apple's SF Pro.
pub fn load_fonts(font_dirs: &[PathBuf]) -> Result<Fonts, Failure> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for d in font_dirs {
        if !d.is_dir() {
            return Err(Failure::io(format!("--font-dir {}: not a directory", d.display())));
        }
        dirs.push(d.clone());
    }
    if let Some(v) = std::env::var_os("SPRINGSHOT_FONT_DIR") {
        for d in std::env::split_paths(&v).filter(|d| !d.as_os_str().is_empty()) {
            if d.is_dir() {
                dirs.push(d);
            } else {
                eprintln!("warning: SPRINGSHOT_FONT_DIR: {} is not a directory", d.display());
            }
        }
    }
    if cfg!(target_os = "macos") {
        let mut candidates = vec![PathBuf::from("/Library/Fonts")];
        if let Some(h) = home_dir() {
            candidates.push(h.join("Library").join("Fonts"));
        }
        for d in candidates {
            if !dirs.contains(&d) && holds_sf_pro(&d) {
                dirs.push(d);
            }
        }
    }
    Ok(if dirs.is_empty() { Fonts::embedded() } else { Fonts::with_dirs(&dirs) })
}

/// True when `dir` has an `SF-Pro*.otf` / `.ttf` file (Apple's font download installs these).
fn holds_sf_pro(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    entries.flatten().any(|e| {
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        name.starts_with("sf-pro") && (name.ends_with(".otf") || name.ends_with(".ttf"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_are_stripped_only_from_the_end() {
        assert_eq!(without_position("invalid scene: unknown icons mode \"sepia\" at line 1 column 41"), "invalid scene: unknown icons mode \"sepia\"");
        assert_eq!(without_position("invalid scene: nothing to strip"), "invalid scene: nothing to strip");
        assert_eq!(without_position("label \" at line 3\" is odd at line 12 column 7"), "label \" at line 3\" is odd");
        assert_eq!(without_position("stopped at line dancing"), "stopped at line dancing");
    }

    #[test]
    fn scene_errors_point_into_the_users_text() {
        let text = "{\n \"items\": [\"phone\"],\n\n \"icons\": \"sepia\",\n \"dock\": []\n}\n";
        let value: serde_json::Value = serde_json::from_str(text).unwrap();
        let err = Scene::from_json(&value.to_string()).unwrap_err();
        assert!(err.to_string().contains("at line 1 column"), "{err}");
        let message = scene_error(&err, text);
        assert!(message.contains("sepia") && message.contains(" at line 4 column "), "{message}");

        // An error that is not in the text as written (a flag caused it, or
        // hid another one) has no place in the user's file.
        let message = scene_error(&err, "{\n \"items\": [\"phone\"]\n}\n");
        assert!(message.contains("sepia") && !message.contains(" at line "), "{message}");
        let message = scene_error(&err, "{\n \"appearance\": \"sepia\"\n}\n");
        assert!(message.contains("icons mode") && !message.contains(" at line "), "{message}");
    }

    #[test]
    fn text_is_decoded_with_or_without_a_byte_order_mark() {
        let text = "{\"label\":\"Caf\u{e9} \u{1F600}\"}";
        let utf16 = |unit: fn(u16) -> [u8; 2], mark: [u8; 2]| mark.into_iter().chain(text.encode_utf16().flat_map(unit)).collect::<Vec<u8>>();
        assert_eq!(decode_text(text.as_bytes().to_vec()).unwrap(), text);
        assert_eq!(decode_text([&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat()).unwrap(), text);
        assert_eq!(decode_text(utf16(u16::to_le_bytes, [0xFF, 0xFE])).unwrap(), text);
        assert_eq!(decode_text(utf16(u16::to_be_bytes, [0xFE, 0xFF])).unwrap(), text);
        assert_eq!(decode_text(Vec::new()).unwrap(), "");

        assert!(decode_text(vec![b'{', 0xE9, b'}']).unwrap_err().contains("UTF-8"));
        assert!(decode_text(vec![0xFF, 0xFE, b'{']).unwrap_err().contains("odd number"));
        assert!(decode_text(vec![0xFF, 0xFE, 0x00, 0xD8]).unwrap_err().contains("UTF-16"));
    }
}
