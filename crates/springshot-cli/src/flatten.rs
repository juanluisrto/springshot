//! `--flatten-text`: re-serialize the scene SVG with every `<text>` as paths.
//!
//! `springshot_kit::flatten_text` parses and writes the document with usvg's
//! defaults. usvg's writer inlines every nested SVG `<image>` (app icons,
//! wallpaper, widget art) and hoists its gradients, filters and clips into the
//! root `<defs>`; generated ids are numbered per tree (`filter1`,
//! `linearGradient1`, ...), so the hoisted ids collide with the root's and
//! with each other, and the flattened file paints with the wrong gradient or
//! filter. Here every nested SVG image gets its own id namespace first.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use springshot_kit::{usvg, Fonts};

pub fn flatten_text(svg: &str, fonts: &Fonts) -> Result<String, String> {
    let mut opt = usvg::Options::default();
    opt.font_family = "Inter".to_string();
    let db = fonts.db();
    let font = usvg::FontdbResolver::new(move || db);

    let counter = AtomicUsize::new(0);
    let default_data = usvg::ImageHrefResolver::default_data_resolver();
    let image_href = usvg::ImageHrefResolver {
        resolve_data: Box::new(move |mime: &str, data: Arc<Vec<u8>>, opts: &usvg::Options, res: &usvg::Resolvers| {
            if !is_svg(mime, &data) {
                return default_data(mime, data, opts, res);
            }
            // Nested images inside this one come through here too (same resolvers).
            let n = counter.fetch_add(1, Ordering::Relaxed);
            let tree = usvg::Tree::from_data(&data, opts, res).ok()?;
            let renamed = tree.to_string(&usvg::WriteOptions { id_prefix: Some(format!("n{n}-")), ..Default::default() });
            usvg::Tree::from_data(renamed.as_bytes(), opts, res).ok().map(usvg::ImageKind::SVG)
        }),
        resolve_string: usvg::ImageHrefResolver::default_string_resolver(),
    };
    let resolvers = usvg::Resolvers { font: &font, image_href };
    let tree = usvg::Tree::from_str(svg, &opt, &resolvers).map_err(|e| e.to_string())?;
    Ok(tree.to_string(&usvg::WriteOptions::default()))
}

fn is_svg(mime: &str, data: &[u8]) -> bool {
    match mime {
        "image/svg+xml" => true,
        "image/png" | "image/jpeg" | "image/jpg" | "image/webp" | "image/gif" => false,
        _ => data[..data.len().min(4096)].windows(4).any(|w| w == b"<svg"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two nested SVG images that both define `id="g"`, next to a root that does too.
    #[test]
    fn nested_svg_ids_do_not_collide() {
        use base64::Engine as _;
        let nested = |c: &str| {
            let s = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><linearGradient id="g"><stop offset="0" stop-color="{c}"/><stop offset="1" stop-color="#000"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##
            );
            format!("data:image/svg+xml;base64,{}", base64::engine::general_purpose::STANDARD.encode(s))
        };
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="40" height="20"><defs><linearGradient id="g"><stop offset="0" stop-color="#0f0"/><stop offset="1" stop-color="#fff"/></linearGradient></defs><rect width="40" height="20" fill="url(#g)"/><image width="10" height="10" xlink:href="{}"/><image x="20" width="10" height="10" xlink:href="{}"/><text x="2" y="18" font-size="6">Hi</text></svg>"##,
            nested("#f00"),
            nested("#00f")
        );
        let flat = flatten_text(&svg, &Fonts::embedded()).unwrap();
        assert!(!flat.contains("<text"), "text left in {flat}");
        let mut ids: Vec<&str> = flat.split(" id=\"").skip(1).filter_map(|s| s.split('"').next()).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "duplicate ids in {flat}");
        assert!(total >= 3, "expected three gradients in {flat}");
    }
}
