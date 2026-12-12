//! Embeds every file under assets/{icons/apple,icons/brands,catalog,wallpapers}
//! into the crate as a table of `include_bytes!`. New files are picked up by
//! the next build with no code change.
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let assets = manifest.join("../../assets");
    let assets = assets.canonicalize().unwrap_or(assets);
    let groups: [(&str, &str); 4] = [
        ("apple", "icons/apple"),
        ("brands", "icons/brands"),
        ("catalog", "catalog"),
        ("wallpapers", "wallpapers"),
    ];
    let mut out = String::from("pub static FILES: &[(&str, &str, &[u8])] = &[\n");
    for (group, rel) in groups {
        let dir = assets.join(rel);
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut files: Vec<PathBuf> = match fs::read_dir(&dir) {
            Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| keep(p)).collect(),
            Err(_) => Vec::new(),
        };
        files.sort();
        for f in files {
            println!("cargo:rerun-if-changed={}", f.display());
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            let _ = writeln!(out, "    ({:?}, {:?}, include_bytes!({:?})),", group, name, f.display().to_string());
        }
    }
    out.push_str("];\n");
    let dest = Path::new(&env::var("OUT_DIR").unwrap()).join("embedded.rs");
    fs::write(dest, out).unwrap();
    println!("cargo:rerun-if-changed=build.rs");
}

fn keep(p: &Path) -> bool {
    if !p.is_file() {
        return false;
    }
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if name.starts_with('.') || name.ends_with('~') || name.ends_with(".tmp") {
        return false;
    }
    matches!(
        p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("svg") | Some("json") | Some("png") | Some("jpg") | Some("jpeg") | Some("webp")
    )
}
