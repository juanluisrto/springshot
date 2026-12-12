//! SVG -> pixels, with the UI fonts embedded so output never depends on the
//! host's installed fonts. Every springshot crate rasterizes through here.
#![forbid(unsafe_code)]

use std::sync::Arc;

pub mod shapes;
pub mod widget;

pub use widget::{Appearance, Moment, WidgetCtx, WidgetFamily, WidgetProvider, WidgetSvg};

pub use resvg;
pub use resvg::tiny_skia;
pub use resvg::usvg;
pub use resvg::usvg::fontdb;

/// `font-family` for body-size UI text (labels, captions). SF Pro is used when
/// the host registers it (see [`Fonts::load_dir`]); Inter is the embedded stand-in.
pub const UI_TEXT: &str = "SF Pro Text, SF Pro, Inter";
/// `font-family` for display sizes (>= 20 pt): big numerals, titles.
pub const UI_DISPLAY: &str = "SF Pro Display, SF Pro, Inter Display, Inter";
/// `font-family` for rounded numerals (clock/timers), falls back to display.
pub const UI_ROUNDED: &str = "SF Pro Rounded, SF Pro Display, Inter Display, Inter";

/// The embedded Inter text cut (what draws text below 20 pt), in the order
/// Regular (400), Medium (500), SemiBold (600), Bold (700). Public so that
/// text can be measured with the very bytes the rasterizer draws with: take
/// the files from here instead of embedding them a second time (a second
/// `include_bytes!` is a second copy in every build without fat LTO, the
/// WebAssembly module included).
pub static INTER_TEXT: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/Inter-Regular.otf"),
    include_bytes!("../../../assets/fonts/Inter-Medium.otf"),
    include_bytes!("../../../assets/fonts/Inter-SemiBold.otf"),
    include_bytes!("../../../assets/fonts/Inter-Bold.otf"),
];

/// The embedded Inter Display cut (from 20 pt), same order as [`INTER_TEXT`].
pub static INTER_DISPLAY: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/InterDisplay-Regular.otf"),
    include_bytes!("../../../assets/fonts/InterDisplay-Medium.otf"),
    include_bytes!("../../../assets/fonts/InterDisplay-SemiBold.otf"),
    include_bytes!("../../../assets/fonts/InterDisplay-Bold.otf"),
];

/// The font set a render uses. Cheap to clone.
#[derive(Clone)]
pub struct Fonts(Arc<fontdb::Database>);

impl Default for Fonts {
    fn default() -> Self {
        Self::embedded()
    }
}

impl Fonts {
    /// Only the embedded Inter faces: deterministic everywhere.
    pub fn embedded() -> Self {
        Self(Arc::new(Self::embedded_db()))
    }

    fn embedded_db() -> fontdb::Database {
        let mut db = fontdb::Database::new();
        // Text cut first, then display: the order the faces have always been
        // loaded in (fontdb numbers them in this order).
        for bytes in INTER_TEXT.iter().chain(INTER_DISPLAY.iter()) {
            db.load_font_data(bytes.to_vec());
        }
        db.set_sans_serif_family("Inter");
        db
    }

    /// Embedded fonts plus every font file in `dirs` (e.g. a folder holding
    /// SF Pro on a Mac). Fonts found there win when a `font-family` names them.
    pub fn with_dirs<P: AsRef<std::path::Path>>(dirs: &[P]) -> Self {
        let mut db = Self::embedded_db();
        for d in dirs {
            db.load_fonts_dir(d);
        }
        Self(Arc::new(db))
    }

    /// Embedded fonts plus extra font files given as bytes (for WASM hosts).
    pub fn with_data(extra: Vec<Vec<u8>>) -> Self {
        let mut db = Self::embedded_db();
        for bytes in extra {
            db.load_font_data(bytes);
        }
        Self(Arc::new(db))
    }

    pub fn db(&self) -> Arc<fontdb::Database> {
        self.0.clone()
    }
}

#[derive(Debug)]
pub enum Error {
    Parse(String),
    Size(String),
    Encode(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Parse(m) => write!(f, "invalid SVG: {m}"),
            Error::Size(m) => write!(f, "bad output size: {m}"),
            Error::Encode(m) => write!(f, "PNG encoding failed: {m}"),
        }
    }
}
impl std::error::Error for Error {}

fn parse(svg: &str, fonts: &Fonts) -> Result<usvg::Tree, Error> {
    let mut opt = usvg::Options::default();
    opt.font_family = "Inter".to_string();
    let db = fonts.db();
    let font = usvg::FontdbResolver::new(move || db);
    let resolvers = usvg::Resolvers {
        font: &font,
        ..usvg::Resolvers::default()
    };
    usvg::Tree::from_str(svg, &opt, &resolvers).map_err(|e| Error::Parse(e.to_string()))
}

/// Rasterize `svg` at `scale` device pixels per SVG user unit.
pub fn render_pixmap(svg: &str, scale: f32, fonts: &Fonts) -> Result<tiny_skia::Pixmap, Error> {
    let tree = parse(svg, fonts)?;
    let size = tree.size();
    let w = (size.width() * scale).ceil() as u32;
    let h = (size.height() * scale).ceil() as u32;
    let mut pixmap = tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| Error::Size(format!("{w}x{h}")))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Ok(pixmap)
}

/// Rasterize `svg` to PNG bytes at `scale` device pixels per SVG user unit.
pub fn render_png(svg: &str, scale: f32, fonts: &Fonts) -> Result<Vec<u8>, Error> {
    render_pixmap(svg, scale, fonts)?
        .encode_png()
        .map_err(|e| Error::Encode(e.to_string()))
}

/// Re-serialize `svg` with every `<text>` converted to paths, so the result
/// renders identically in any SVG viewer without the fonts installed.
pub fn flatten_text(svg: &str, fonts: &Fonts) -> Result<String, Error> {
    let tree = parse(svg, fonts)?;
    Ok(tree.to_string(&usvg::WriteOptions::default()))
}
