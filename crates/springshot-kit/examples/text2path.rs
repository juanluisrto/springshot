//! text2path "<text>" [weight=600] [size=200] [text|display]
//! Prints an SVG whose <path> elements are the outlines of the text set in the
//! embedded UI font (baseline at y=size, x=0), for pasting glyph shapes into icons.
use springshot_kit::{flatten_text, shapes, Fonts, UI_DISPLAY, UI_TEXT};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() { eprintln!("usage: text2path \"<text>\" [weight] [size] [text|display]"); std::process::exit(2); }
    let weight = a.get(1).cloned().unwrap_or_else(|| "600".into());
    let size: f32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(200.0);
    let fam = if a.get(3).map(String::as_str) == Some("text") { UI_TEXT } else { UI_DISPLAY };
    let w = size * a[0].chars().count() as f32;
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><text x="0" y="{size}" font-family="{fam}" font-weight="{weight}" font-size="{size}">{t}</text></svg>"#, h = size * 1.4, t = shapes::esc(&a[0]));
    println!("{}", flatten_text(&svg, &Fonts::default()).expect("flatten"));
}
