//! Minimal bootstrap CLI. `springshot svg2png in.svg out.png [scale]`.
use springshot_kit::{render_png, Fonts};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("svg2png") if args.len() >= 3 => {
            let svg = std::fs::read_to_string(&args[1]).expect("read svg");
            let scale: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1.0);
            let png = render_png(&svg, scale, &Fonts::default()).expect("render");
            std::fs::write(&args[2], png).expect("write png");
        }
        _ => {
            eprintln!("usage: springshot svg2png <in.svg> <out.png> [scale]");
            std::process::exit(2);
        }
    }
}
