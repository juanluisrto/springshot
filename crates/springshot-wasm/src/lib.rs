//! WebAssembly bindings for springshot (`wasm-bindgen`, target `web`).
//!
//! ```js
//! import init, { render_png, render_svg, info } from "./pkg/springshot_wasm.js";
//! await init();
//! const png = render_png(sceneJson, { "wallpaper.jpg": bytes });   // Uint8Array
//! const svg = render_svg(sceneJson, null, true);                    // text as paths
//! const meta = JSON.parse(info());                                  // devices, apps, ...
//! ```
//!
//! `assets` is what the scene's `src` / `icon` / wallpaper `image` strings
//! resolve against: a plain object or a `Map` of `name -> Uint8Array`
//! (`ArrayBuffer` and, for SVG sources, plain strings are accepted too), or
//! `null`. Keys of the form `appicon://<app-id>` supply real app artwork.
//! Hosts that render the same scene repeatedly can park assets inside the
//! module once with [`set_asset`] instead of passing them on every call;
//! assets passed to a call win over parked ones.
#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::HashMap;

use js_sys::{Array, ArrayBuffer, Object, Reflect, Uint8Array};
use springshot_core::{Assets, Host, Rendered, Scene};
use springshot_kit::{Fonts, WidgetProvider};
use springshot_widgets::BuiltinWidgets;
use wasm_bindgen::prelude::*;

include!(concat!(env!("OUT_DIR"), "/examples.rs"));

#[derive(Default)]
struct State {
    assets: HashMap<String, Vec<u8>>,
    extra_fonts: Vec<Vec<u8>>,
    /// Built lazily, dropped when a font is registered.
    fonts: Option<Fonts>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Assets handed to one call, layered over the ones parked in the module.
struct Layered<'a> {
    call: HashMap<String, Vec<u8>>,
    parked: &'a HashMap<String, Vec<u8>>,
}

impl Assets for Layered<'_> {
    fn load(&self, src: &str) -> Option<Vec<u8>> {
        self.call.get(src).or_else(|| self.parked.get(src)).cloned()
    }
}

fn err(msg: impl std::fmt::Display) -> JsError {
    JsError::new(&msg.to_string())
}

fn bytes_of(name: &str, value: &JsValue) -> Result<Vec<u8>, JsError> {
    if let Some(a) = value.dyn_ref::<Uint8Array>() {
        return Ok(a.to_vec());
    }
    if let Some(b) = value.dyn_ref::<ArrayBuffer>() {
        return Ok(Uint8Array::new(b).to_vec());
    }
    if let Some(s) = value.as_string() {
        return Ok(s.into_bytes());
    }
    Err(err(format!(
        "asset \"{name}\": expected a Uint8Array, an ArrayBuffer or (for SVG) a string"
    )))
}

/// Reads the `assets` argument: `null`/`undefined`, a `Map` or a plain object.
fn collect_assets(assets: &JsValue) -> Result<HashMap<String, Vec<u8>>, JsError> {
    let mut out = HashMap::new();
    if assets.is_null() || assets.is_undefined() {
        return Ok(out);
    }
    if !assets.is_object() {
        return Err(err("assets must be an object or a Map of name -> Uint8Array (or null)"));
    }
    let pairs: Array = if assets.is_instance_of::<js_sys::Map>() {
        Array::from(assets)
    } else {
        Object::entries(assets.unchecked_ref::<Object>())
    };
    for pair in pairs.iter() {
        let pair: Array = pair.unchecked_into();
        let key = pair
            .get(0)
            .as_string()
            .ok_or_else(|| err("assets: every key must be a string"))?;
        let bytes = bytes_of(&key, &pair.get(1))?;
        out.insert(key, bytes);
    }
    Ok(out)
}

fn fonts() -> Fonts {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.fonts.is_none() {
            s.fonts = Some(if s.extra_fonts.is_empty() {
                Fonts::embedded()
            } else {
                Fonts::with_data(s.extra_fonts.clone())
            });
        }
        s.fonts.clone().unwrap_or_default()
    })
}

/// Parses the scene and runs `f` with a fully wired host.
fn with_host<T, E: std::fmt::Display>(
    scene_json: &str,
    assets: &JsValue,
    f: impl FnOnce(&Scene, &Host) -> Result<T, E>,
) -> Result<T, JsError> {
    let scene = Scene::from_json(scene_json).map_err(err)?;
    let call = collect_assets(assets)?;
    let fonts = fonts();
    STATE.with(|s| {
        let s = s.borrow();
        let layered = Layered { call, parked: &s.assets };
        let widgets: [&dyn WidgetProvider; 1] = [&BuiltinWidgets];
        let host = Host { assets: &layered, widgets: &widgets, fonts };
        f(&scene, &host).map_err(err)
    })
}

/// Pixel size from a PNG's IHDR chunk.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    let be = |at: usize| Some(u32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?));
    Some((be(16)?, be(20)?))
}

fn set(obj: &Object, key: &str, value: impl Into<JsValue>) {
    // Setting a data property on a fresh plain object cannot fail.
    let _ = Reflect::set(obj, &JsValue::from_str(key), &value.into());
}

fn describe(obj: &Object, r: &Rendered) {
    set(obj, "width", r.width);
    set(obj, "height", r.height);
    set(obj, "scale", r.scale);
    let warnings = Array::new();
    for w in &r.warnings {
        warnings.push(&JsValue::from_str(w));
    }
    set(obj, "warnings", warnings);
}

/// Renders the scene to PNG bytes (`Uint8Array`). Throws an `Error` with a
/// readable message when the scene is invalid.
#[wasm_bindgen]
pub fn render_png(scene_json: &str, assets: JsValue) -> Result<Vec<u8>, JsError> {
    with_host(scene_json, &assets, |scene, host| {
        springshot_core::render_png(scene, host).map(|(png, _)| png)
    })
}

/// Renders the scene to one SVG document. With `flatten_text` every `<text>`
/// is converted to paths, so the file looks the same in any viewer without
/// the fonts installed.
#[wasm_bindgen]
pub fn render_svg(scene_json: &str, assets: JsValue, flatten_text: bool) -> Result<String, JsError> {
    let fonts = fonts();
    let rendered = with_host(scene_json, &assets, springshot_core::render_svg)?;
    if flatten_text {
        springshot_kit::flatten_text(&rendered.svg, &fonts).map_err(err)
    } else {
        Ok(rendered.svg)
    }
}

/// Like [`render_png`], but returns
/// `{ png: Uint8Array, width, height, scale, pixelWidth, pixelHeight, warnings: string[] }`
/// (`width`/`height` in points, `scale` in pixels per point).
///
/// `scale` overrides the device scale (3 on current iPhones): pass `1` for a
/// fast preview, `undefined` for the real screenshot size.
#[wasm_bindgen]
pub fn render(scene_json: &str, assets: JsValue, scale: Option<f32>) -> Result<JsValue, JsError> {
    if let Some(s) = scale {
        if !(s.is_finite() && s > 0.0 && s <= 8.0) {
            return Err(err("scale must be a number between 0 and 8"));
        }
    }
    let (png, rendered) = with_host(scene_json, &assets, |scene, host| {
        let mut rendered = springshot_core::render_svg(scene, host).map_err(|e| e.to_string())?;
        if let Some(s) = scale {
            rendered.scale = s;
        }
        let png = springshot_kit::render_png(&rendered.svg, rendered.scale, &host.fonts)
            .map_err(|e| format!("render: {e}"))?;
        Ok::<_, String>((png, rendered))
    })?;
    let obj = Object::new();
    describe(&obj, &rendered);
    if let Some((w, h)) = png_size(&png) {
        set(&obj, "pixelWidth", w);
        set(&obj, "pixelHeight", h);
    }
    set(&obj, "png", Uint8Array::from(png.as_slice()));
    Ok(obj.into())
}

/// Checks a scene without rasterizing it: returns
/// `{ width, height, scale, warnings: string[] }` or throws.
#[wasm_bindgen]
pub fn check(scene_json: &str, assets: JsValue) -> Result<JsValue, JsError> {
    let rendered = with_host(scene_json, &assets, springshot_core::render_svg)?;
    let obj = Object::new();
    describe(&obj, &rendered);
    Ok(obj.into())
}

/// Adds a font file (TTF/OTF/TTC bytes), e.g. SF Pro on hosts that are
/// licensed to use it. Registered families win when the scene's text names
/// them, which the built-in UI text does (`SF Pro Text`, `SF Pro Display`,
/// `SF Pro Rounded`) before falling back to the embedded Inter.
#[wasm_bindgen]
pub fn register_font(bytes: &[u8]) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.extra_fonts.push(bytes.to_vec());
        s.fonts = None;
    });
}

/// Removes every font added with [`register_font`].
#[wasm_bindgen]
pub fn clear_fonts() {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.extra_fonts.clear();
        s.fonts = None;
    });
}

/// Parks an asset inside the module so later calls can pass `null` assets.
#[wasm_bindgen]
pub fn set_asset(name: &str, bytes: &[u8]) {
    STATE.with(|s| {
        s.borrow_mut().assets.insert(name.to_string(), bytes.to_vec());
    });
}

/// Removes a parked asset; returns whether it existed.
#[wasm_bindgen]
pub fn remove_asset(name: &str) -> bool {
    STATE.with(|s| s.borrow_mut().assets.remove(name).is_some())
}

/// Removes every parked asset.
#[wasm_bindgen]
pub fn clear_assets() {
    STATE.with(|s| s.borrow_mut().assets.clear());
}

/// The engine's metrics are `f32`; widened to `f64` they print as
/// `92.80000305175781`. Round them back to what was meant.
fn tidy(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Number(n) if n.is_f64() => {
            let r = (n.as_f64().unwrap_or(0.0) * 1e4).round() / 1e4;
            if let Some(n) = serde_json::Number::from_f64(r) {
                *v = serde_json::Value::Number(n);
            }
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(tidy),
        serde_json::Value::Object(o) => o.values_mut().for_each(tidy),
        _ => {}
    }
}

fn info_value() -> serde_json::Value {
    let mut kinds: Vec<&str> = vec!["image", "svg", "color"];
    for k in BuiltinWidgets.kinds() {
        if !kinds.contains(&k) {
            kinds.push(k);
        }
    }
    let examples: Vec<serde_json::Value> = EXAMPLES
        .iter()
        .map(|(name, scene)| serde_json::json!({ "name": name, "scene": scene }))
        .collect();
    let mut devices = serde_json::to_value(springshot_core::devices()).unwrap_or_default();
    tidy(&mut devices);
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "devices": devices,
        "wallpapers": springshot_core::wallpapers(),
        "apps": serde_json::to_value(springshot_core::catalog()).unwrap_or_default(),
        "widgetKinds": kinds,
        "examples": examples,
    })
}

/// What this build knows, as a JSON string:
/// `{ version, devices, wallpapers, apps, widgetKinds, examples }`.
/// `examples` is `[{ name, scene }]` with `scene` as JSON text.
#[wasm_bindgen]
pub fn info() -> String {
    info_value().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_size_reads_ihdr() {
        let mut png = vec![0u8; 24];
        png[16..20].copy_from_slice(&1206u32.to_be_bytes());
        png[20..24].copy_from_slice(&2622u32.to_be_bytes());
        assert_eq!(png_size(&png), Some((1206, 2622)));
        assert_eq!(png_size(&png[..10]), None);
    }

    #[test]
    fn info_lists_what_the_engine_knows() {
        let v = info_value();
        assert!(v["devices"].as_array().is_some_and(|d| !d.is_empty()));
        assert!(v["devices"][0]["width"].as_f64().is_some_and(|w| w.fract() == 0.0 || (w * 1e4).fract() == 0.0));
        assert!(v["apps"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(v["wallpapers"].as_array().is_some_and(|w| !w.is_empty()));
        assert!(v["widgetKinds"].as_array().is_some_and(|k| k.len() > 3));
    }
}
