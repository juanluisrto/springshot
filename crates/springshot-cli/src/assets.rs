//! The CLI's `Assets` implementation: where `src` / `icon` strings and
//! `appicon://<id>` requests are turned into bytes.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::Engine as _;

use crate::net::{percent_decode, Http};

/// Extensions an icon may be cached with, in lookup order.
const ICON_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp"];

pub struct FsAssets {
    /// Directory relative paths are resolved against (the scene file's).
    base: PathBuf,
    /// Directories searched for `appicon://<id>`, in order.
    icon_dirs: Vec<PathBuf>,
    /// `--icons-dir`: the only place artwork for Apple's own apps is taken from.
    explicit_icons_dir: Option<PathBuf>,
    allow_net: bool,
    http: Mutex<Option<Http>>,
    /// Things the user should hear about (blocked URLs, failed downloads).
    notes: Mutex<Vec<String>>,
}

impl FsAssets {
    pub fn new(base: PathBuf, icons_dir: Option<PathBuf>, allow_net: bool) -> FsAssets {
        FsAssets {
            icon_dirs: icon_search_dirs(icons_dir.as_deref(), Some(&base)),
            explicit_icons_dir: icons_dir,
            base,
            allow_net,
            http: Mutex::new(None),
            notes: Mutex::new(Vec::new()),
        }
    }

    pub fn take_notes(&self) -> Vec<String> {
        std::mem::take(&mut *self.notes.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn note(&self, msg: String) {
        let mut notes = self.notes.lock().unwrap_or_else(|e| e.into_inner());
        if !notes.contains(&msg) {
            notes.push(msg);
        }
    }

    fn fetch(&self, url: &str) -> Option<Vec<u8>> {
        if !self.allow_net {
            self.note(format!("{url}: not fetched (pass --allow-net to allow downloads)"));
            return None;
        }
        let mut http = self.http.lock().unwrap_or_else(|e| e.into_inner());
        match http.get_or_insert_with(Http::new).get(url) {
            Ok(bytes) => Some(bytes),
            Err(e) => {
                self.note(format!("{url}: download failed: {e}"));
                None
            }
        }
    }

    fn app_icon(&self, id: &str) -> Option<Vec<u8>> {
        // An id is a file stem, never a path.
        if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
            return None;
        }
        // Apple's own apps keep the engine's drawn icon: what the App Store
        // has for them is often another design. Cached store artwork is
        // ignored for them; a file the user put in --icons-dir is not.
        let dirs: &[PathBuf] = if crate::catalog::is_apple_id(id) { self.explicit_icons_dir.as_slice() } else { &self.icon_dirs };
        for dir in dirs {
            for ext in ICON_EXTS {
                if let Ok(bytes) = std::fs::read(dir.join(format!("{id}.{ext}"))) {
                    return Some(bytes);
                }
            }
        }
        None
    }

    fn file(&self, src: &str) -> Option<Vec<u8>> {
        let src = src.strip_prefix("file://").unwrap_or(src);
        let path = expand_tilde(src);
        let path = if path.is_absolute() { path } else { self.base.join(path) };
        std::fs::read(path).ok()
    }
}

impl springshot_core::Assets for FsAssets {
    fn load(&self, src: &str) -> Option<Vec<u8>> {
        if let Some(id) = src.strip_prefix("appicon://") {
            self.app_icon(id)
        } else if src.starts_with("data:") {
            decode_data_uri(src)
        } else if src.starts_with("http://") || src.starts_with("https://") {
            self.fetch(src)
        } else {
            self.file(src)
        }
    }
}

/// `data:[<media type>][;base64],<payload>`
pub fn decode_data_uri(uri: &str) -> Option<Vec<u8>> {
    let rest = uri.strip_prefix("data:")?;
    let (meta, payload) = rest.split_once(',')?;
    if meta.split(';').any(|p| p.trim().eq_ignore_ascii_case("base64")) {
        let clean: String = payload.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        let clean = String::from_utf8(percent_decode(&clean)).ok()?;
        let clean = clean.trim_end_matches('=');
        base64::engine::general_purpose::STANDARD_NO_PAD
            .decode(clean)
            .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(clean))
            .ok()
    } else {
        Some(percent_decode(payload))
    }
}

fn expand_tilde(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(home) = home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(p)
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// The per-user cache directory: `$XDG_CACHE_HOME`, else `~/Library/Caches`
/// on macOS, else `~/.cache` (`%LOCALAPPDATA%` on Windows).
pub fn user_cache_dir() -> Option<PathBuf> {
    if let Some(x) = std::env::var_os("XDG_CACHE_HOME").filter(|x| !x.is_empty()) {
        return Some(PathBuf::from(x));
    }
    if cfg!(target_os = "macos") {
        return home_dir().map(|h| h.join("Library").join("Caches"));
    }
    if cfg!(windows) {
        if let Some(l) = std::env::var_os("LOCALAPPDATA").filter(|x| !x.is_empty()) {
            return Some(PathBuf::from(l));
        }
    }
    home_dir().map(|h| h.join(".cache"))
}

/// Where `icons fetch` stores artwork by default: `<user cache>/springshot/icons`.
pub fn user_icon_dir() -> Option<PathBuf> {
    user_cache_dir().map(|c| c.join("springshot").join("icons"))
}

/// The project-local icon cache, relative to the working directory.
pub fn local_icon_dir() -> PathBuf {
    PathBuf::from(".springshot-cache").join("icons")
}

/// Lookup order for `appicon://<id>`: `--icons-dir`, `./.springshot-cache/icons`,
/// the same next to the scene file, then the user cache.
pub fn icon_search_dirs(explicit: Option<&Path>, scene_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut push = |d: PathBuf| {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    };
    if let Some(d) = explicit {
        push(d.to_path_buf());
    }
    push(local_icon_dir());
    if let Some(s) = scene_dir {
        if !s.as_os_str().is_empty() && s != Path::new(".") {
            push(s.join(local_icon_dir()));
        }
    }
    if let Some(d) = user_icon_dir() {
        push(d);
    }
    dirs
}

#[cfg(test)]
mod tests {
    use super::*;
    use springshot_core::Assets;

    #[test]
    fn data_uris() {
        assert_eq!(decode_data_uri("data:text/plain;base64,aGVsbG8=").unwrap(), b"hello");
        assert_eq!(decode_data_uri("data:text/plain;base64,aGVsbG8").unwrap(), b"hello");
        assert_eq!(decode_data_uri("data:image/svg+xml;charset=utf-8,%3Csvg/%3E").unwrap(), b"<svg/>");
        assert_eq!(decode_data_uri("data:,a%20b").unwrap(), b"a b");
        assert!(decode_data_uri("data:nocomma").is_none());
    }

    #[test]
    fn files_resolve_against_the_scene_directory() {
        let dir = std::env::temp_dir().join(format!("springshot-assets-{}", std::process::id()));
        let icons = dir.join("icons");
        std::fs::create_dir_all(&icons).unwrap();
        std::fs::write(dir.join("a.png"), b"A").unwrap();
        std::fs::write(icons.join("whatsapp.png"), b"W").unwrap();
        std::fs::write(icons.join("mail.jpg"), b"M").unwrap();

        let assets = FsAssets::new(dir.clone(), Some(icons.clone()), false);
        assert_eq!(assets.load("a.png").unwrap(), b"A");
        assert_eq!(assets.load(dir.join("a.png").to_str().unwrap()).unwrap(), b"A");
        assert_eq!(assets.load("appicon://whatsapp").unwrap(), b"W");
        assert_eq!(assets.load("appicon://mail").unwrap(), b"M");
        assert!(assets.load("appicon://../a").is_none());
        assert!(assets.load("missing.png").is_none());
        assert!(assets.load("https://example.invalid/x.png").is_none());
        assert_eq!(assets.take_notes().len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Cached App Store artwork never replaces the drawn icon of an Apple
    /// app; a file in `--icons-dir` does.
    #[test]
    fn apple_apps_only_take_artwork_from_the_explicit_dir() {
        let dir = std::env::temp_dir().join(format!("springshot-apple-{}", std::process::id()));
        // The cache next to the scene file: one of the implicit lookup places.
        let cache = dir.join(local_icon_dir());
        let explicit = dir.join("mine");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::create_dir_all(&explicit).unwrap();
        std::fs::write(cache.join("music.png"), b"store music").unwrap();
        std::fs::write(cache.join("mail.png"), b"store mail").unwrap();
        std::fs::write(cache.join("spotify.png"), b"store spotify").unwrap();
        std::fs::write(explicit.join("mail.png"), b"my mail").unwrap();

        let cached_only = FsAssets::new(dir.clone(), None, false);
        assert!(cached_only.load("appicon://music").is_none(), "cached artwork must not replace the drawn Music icon");
        assert!(cached_only.load("appicon://mail").is_none());
        assert_eq!(cached_only.load("appicon://spotify").unwrap(), b"store spotify");

        let with_dir = FsAssets::new(dir.clone(), Some(explicit.clone()), false);
        assert_eq!(with_dir.load("appicon://mail").unwrap(), b"my mail");
        assert!(with_dir.load("appicon://music").is_none(), "only --icons-dir counts for Apple apps");
        assert_eq!(with_dir.load("appicon://spotify").unwrap(), b"store spotify");
        std::fs::remove_dir_all(&dir).ok();
    }
}
