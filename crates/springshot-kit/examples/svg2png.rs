//! svg2png <in.svg> <out.png> [scale]
use springshot_kit::{render_png, Fonts};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 { eprintln!("usage: svg2png <in.svg> <out.png> [scale]"); std::process::exit(2); }
    let svg = std::fs::read_to_string(&a[0]).expect("read svg");
    let scale: f32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    match render_png(&svg, scale, &Fonts::default()) {
        Ok(png) => std::fs::write(&a[1], png).expect("write png"),
        Err(e) => { eprintln!("error: {e}"); std::process::exit(1); }
    }
}
