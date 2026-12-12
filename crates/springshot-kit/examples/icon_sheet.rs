//! icon_sheet <out.png> [--dark] <icon.svg|png>...
//! Contact sheet of app icons as they appear on a Home Screen: each icon is
//! clipped to the iOS icon mask and drawn at 120 pt and 60 pt over a wallpaper.
use springshot_kit::{render_png, shapes, Fonts, UI_TEXT};
use std::fmt::Write;

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let dark = args.iter().any(|a| a == "--dark");
    args.retain(|a| a != "--dark");
    if args.len() < 2 { eprintln!("usage: icon_sheet <out.png> [--dark] <icon>..."); std::process::exit(2); }
    let out = args.remove(0);
    let cols = 4usize.min(args.len());
    let rows = (args.len() + cols - 1) / cols;
    let (cw, ch) = (230.0f32, 170.0f32);
    let (w, h) = (cw * cols as f32 + 20.0, ch * rows as f32 + 20.0);
    let mut s = String::new();
    write!(s, r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">"#).unwrap();
    if dark {
        s.push_str(r##"<stop offset="0" stop-color="#1b2a4a"/><stop offset="1" stop-color="#0a0d18"/>"##);
    } else {
        s.push_str(r##"<stop offset="0" stop-color="#7fb4e8"/><stop offset="0.55" stop-color="#c9b6e4"/><stop offset="1" stop-color="#f3c9b0"/>"##);
    }
    s.push_str(r#"</linearGradient>"#);
    let mut body = String::new();
    for (i, path) in args.iter().enumerate() {
        let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
        let mime = if path.ends_with(".svg") { "image/svg+xml" } else if path.ends_with(".jpg") || path.ends_with(".jpeg") { "image/jpeg" } else if path.ends_with(".webp") { "image/webp" } else { "image/png" };
        let href = format!("data:{mime};base64,{}", b64(&data));
        let (cx, cy) = (10.0 + cw * (i % cols) as f32, 10.0 + ch * (i / cols) as f32);
        for (k, (size, ox, oy)) in [(120.0f32, 10.0f32, 10.0f32), (60.0, 150.0, 40.0)].iter().enumerate() {
            let (x, y) = (cx + ox, cy + oy);
            write!(s, r#"<clipPath id="c{i}_{k}"><path d="{}"/></clipPath>"#, shapes::icon_mask(x, y, *size)).unwrap();
            write!(body, r#"<image x="{x}" y="{y}" width="{size}" height="{size}" preserveAspectRatio="xMidYMid slice" clip-path="url(#c{i}_{k})" xlink:href="{href}"/>"#).unwrap();
        }
        let name = std::path::Path::new(path).file_stem().unwrap().to_string_lossy().to_string();
        write!(body, r##"<text x="{}" y="{}" text-anchor="middle" font-family="{UI_TEXT}" font-size="12" font-weight="500" fill="#fff">{}</text>"##, cx + 70.0, cy + 150.0, shapes::esc(&name)).unwrap();
    }
    write!(s, r#"</defs><rect width="{w}" height="{h}" fill="url(#bg)"/>{body}</svg>"#).unwrap();
    match render_png(&s, 2.0, &Fonts::default()) {
        Ok(png) => std::fs::write(&out, png).expect("write png"),
        Err(e) => { eprintln!("error: {e}"); std::process::exit(1); }
    }
}
