//! `cargo run -q -p springshot-core --example render -- <scene.json> <out.png> [--svg out.svg]`
//!
//! Filesystem assets relative to the scene file, no widget providers (the
//! `springshot` CLI wires the built-in widgets in).
use springshot_core::{render_png, Assets, Host, Scene};
use std::path::PathBuf;

struct Dir(PathBuf);

impl Assets for Dir {
    fn load(&self, src: &str) -> Option<Vec<u8>> {
        if src.contains("://") {
            return None;
        }
        std::fs::read(self.0.join(src)).ok()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: render <scene.json> <out.png> [--svg out.svg]");
        std::process::exit(2);
    }
    let svg_out = args.iter().position(|a| a == "--svg").and_then(|i| args.get(i + 1));
    let scene_path = PathBuf::from(&args[0]);
    let json = std::fs::read_to_string(&scene_path).unwrap_or_else(|e| fail(&format!("{}: {e}", args[0])));
    let scene = Scene::from_json(&json).unwrap_or_else(|e| fail(&e.to_string()));
    let assets = Dir(scene_path.parent().map(|p| p.to_path_buf()).unwrap_or_default());
    let host = Host { assets: &assets, widgets: &[], fonts: Default::default() };
    let t = std::time::Instant::now();
    let (png, rendered) = render_png(&scene, &host).unwrap_or_else(|e| fail(&e.to_string()));
    for w in &rendered.warnings {
        eprintln!("warning: {w}");
    }
    std::fs::write(&args[1], png).unwrap_or_else(|e| fail(&format!("{}: {e}", args[1])));
    if let Some(p) = svg_out {
        std::fs::write(p, &rendered.svg).unwrap_or_else(|e| fail(&format!("{p}: {e}")));
    }
    eprintln!(
        "{} ({}x{} pt @{}x, {} ms)",
        args[1],
        rendered.width,
        rendered.height,
        rendered.scale,
        t.elapsed().as_millis()
    );
}

fn fail(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1);
}
