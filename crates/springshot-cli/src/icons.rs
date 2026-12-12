//! `springshot icons fetch`: download real App Store artwork into the icon
//! cache, where the renderer picks it up as `appicon://<id>`.

use std::path::{Path, PathBuf};

use crate::assets::user_icon_dir;
use crate::catalog::{self, App};
use crate::net::{encode_query, Http};
use crate::{Failure, FetchArgs};

/// A progress line on stdout, written at once. A reader that went away
/// (`| head`) must not stop the downloads, so write errors are ignored.
macro_rules! say {
    ($($arg:tt)*) => {{
        let _ = crate::render::write_stdout(format!("{}\n", format_args!($($arg)*)).as_bytes());
    }};
}

/// How to find one app in the iTunes API.
enum Query {
    Bundle(String),
    StoreId(u64),
    Search(String),
}

struct Target {
    /// File stem in the cache: `<id>.png`.
    id: String,
    queries: Vec<Query>,
}

/// What the API told us about the app.
struct Found {
    name: String,
    bundle_id: String,
    artwork: String,
}

pub fn fetch(args: &FetchArgs) -> Result<(), Failure> {
    if !(16..=2048).contains(&args.size) {
        return Err(Failure::usage(format!("--size {} is out of range (16-2048)", args.size)));
    }
    let country = args.country.trim().to_ascii_lowercase();
    if country.len() != 2 || !country.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(Failure::usage(format!("--country {:?}: expected a two-letter storefront code such as us, gb, es", args.country)));
    }

    let apps = catalog::apps();
    let mut targets: Vec<Target> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    let mut skipped = 0usize;

    let custom = [&args.search, &args.bundle_id].iter().filter(|o| o.is_some()).count() + usize::from(args.app_store_id.is_some());
    if custom > 1 {
        return Err(Failure::usage("use only one of --search, --bundle-id, --app-store-id per run"));
    }
    if custom == 1 {
        let id = args.as_id.clone().ok_or_else(|| Failure::usage("--search / --bundle-id / --app-store-id need --as <id>"))?;
        if !valid_id(&id) {
            return Err(Failure::usage(format!("--as {id:?}: an id is lowercase letters, digits and dashes (e.g. my-app)")));
        }
        let query = if let Some(term) = &args.search {
            Query::Search(term.clone())
        } else if let Some(b) = &args.bundle_id {
            Query::Bundle(b.clone())
        } else {
            Query::StoreId(args.app_store_id.unwrap_or_default())
        };
        targets.push(Target { id, queries: vec![query] });
    } else if args.as_id.is_some() {
        return Err(Failure::usage("--as needs --search, --bundle-id or --app-store-id"));
    }

    if args.all {
        for app in apps {
            match queries_for(app) {
                q if q.is_empty() => {
                    skipped += 1;
                    say!("skip  {:<18} not on the App Store (drawn icon is used)", app.id);
                }
                q => targets.push(Target { id: app.id.clone(), queries: q }),
            }
        }
    }
    for wanted in &args.apps {
        let Some(app) = catalog::find(wanted) else {
            eprintln!("FAIL  {wanted:<18} not in the catalog (try: springshot icons fetch --search \"<name>\" --as {wanted})");
            failed.push(wanted.clone());
            continue;
        };
        if targets.iter().any(|t| t.id == app.id) {
            continue;
        }
        let q = queries_for(app);
        if q.is_empty() {
            eprintln!("FAIL  {:<18} is not on the App Store (no bundleId/appStoreId in the catalog); the drawn icon is used", app.id);
            failed.push(app.id.clone());
            continue;
        }
        targets.push(Target { id: app.id.clone(), queries: q });
    }

    if targets.is_empty() && failed.is_empty() && skipped == 0 {
        return Err(Failure::usage(
            "nothing to fetch: name app ids, or use --all, --search \"<name>\" --as <id>, --bundle-id <id> --as <id>",
        ));
    }

    let dir = match &args.dir {
        Some(d) => d.clone(),
        None => user_icon_dir().ok_or_else(|| Failure::io("cannot find a cache directory (set HOME or XDG_CACHE_HOME, or pass --dir)"))?,
    };
    if !targets.is_empty() {
        std::fs::create_dir_all(&dir).map_err(|e| Failure::io(format!("{}: {e}", dir.display())))?;
    }

    let http = Http::new();
    let mut done = 0usize;
    for (i, t) in targets.iter().enumerate() {
        let out = dir.join(format!("{}.png", t.id));
        if args.skip_existing && out.is_file() {
            say!("have  {:<18} {}", t.id, out.display());
            done += 1;
            continue;
        }
        if i > 0 {
            // The iTunes API throttles bursts; be a polite sequential client.
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        match fetch_one(&http, t, &country, args.size, &out) {
            Ok((found, px)) => {
                done += 1;
                say!("ok    {:<18} {} ({})  {px}x{px}  -> {}", t.id, found.name, found.bundle_id, out.display());
            }
            Err(e) => {
                eprintln!("FAIL  {:<18} {e}", t.id);
                failed.push(t.id.clone());
            }
        }
    }

    let total = done + failed.len();
    if total > 1 || skipped > 0 {
        say!("{done} fetched, {} failed, {skipped} skipped; icon cache: {}", failed.len(), dir.display());
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(Failure { code: 1, message: format!("could not fetch: {}", failed.join(", ")) })
    }
}

fn queries_for(app: &App) -> Vec<Query> {
    let mut q = Vec::new();
    if let Some(b) = &app.bundle_id {
        q.push(Query::Bundle(b.clone()));
    }
    if let Some(n) = app.app_store_id {
        q.push(Query::StoreId(n));
    }
    q
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_' || b == b'.')
        && !id.starts_with('.')
}

fn fetch_one(http: &Http, t: &Target, country: &str, size: u32, out: &Path) -> Result<(Found, u32), String> {
    let mut last = String::from("no lookup key");
    let mut found = None;
    for q in &t.queries {
        match lookup(http, q, country) {
            Ok(f) => {
                found = Some(f);
                break;
            }
            Err(e) => last = e,
        }
    }
    let found = found.ok_or(last)?;
    let url = artwork_url(&found.artwork, size);
    let bytes = http.get(&url).map_err(|e| format!("artwork download failed: {e}"))?;
    let px = png_size(&bytes).ok_or_else(|| format!("artwork from {url} is not a PNG ({} bytes)", bytes.len()))?;
    write_atomically(out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok((found, px.0))
}

fn lookup(http: &Http, q: &Query, country: &str) -> Result<Found, String> {
    let (url, what) = match q {
        Query::Bundle(b) => (
            format!("https://itunes.apple.com/lookup?bundleId={}&country={country}", encode_query(b)),
            format!("bundle id {b}"),
        ),
        Query::StoreId(n) => (format!("https://itunes.apple.com/lookup?id={n}&country={country}"), format!("App Store id {n}")),
        Query::Search(term) => (
            format!("https://itunes.apple.com/search?term={}&entity=software&limit=1&country={country}", encode_query(term)),
            format!("search {term:?}"),
        ),
    };
    let body = http.get_patiently(&url).map_err(|e| format!("lookup failed: {e}"))?;
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|e| format!("lookup returned bad JSON: {e}"))?;
    let results = json.get("results").and_then(|r| r.as_array()).map(Vec::as_slice).unwrap_or(&[]);
    // A lookup by id can return non-app records (artists, bundles); want the one with artwork.
    let hit = results
        .iter()
        .find(|r| r.get("artworkUrl512").is_some() || r.get("artworkUrl100").is_some())
        .ok_or_else(|| format!("no App Store result for {what} in storefront {country:?}"))?;
    let s = |k: &str| hit.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let artwork = [s("artworkUrl512"), s("artworkUrl100"), s("artworkUrl60")]
        .into_iter()
        .find(|u| !u.is_empty())
        .unwrap_or_default();
    Ok(Found { name: s("trackName"), bundle_id: s("bundleId"), artwork })
}

/// Rewrites the size segment at the end of an App Store artwork URL
/// (`.../512x512bb.jpg`) to `<size>x<size>bb.png`.
pub fn artwork_url(url: &str, size: u32) -> String {
    let (head, _query) = url.split_once('?').unwrap_or((url, ""));
    match head.rsplit_once('/') {
        Some((base, last)) if looks_like_size_segment(last) => format!("{base}/{size}x{size}bb.png"),
        // Not the usual shape: ask for the size anyway, the CDN accepts it after the source name.
        _ => format!("{}/{size}x{size}bb.png", head.trim_end_matches('/')),
    }
}

/// `512x512bb.jpg`, `100x100bb.png`, `1024x0w.webp`, `512x512bb-75.jpg` ...
fn looks_like_size_segment(seg: &str) -> bool {
    let Some((w, rest)) = seg.split_once('x') else { return false };
    !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()) && rest.starts_with(|c: char| c.is_ascii_digit()) && rest.contains('.')
}

/// Width and height from a PNG header, `None` when the bytes are not a PNG.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let be = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    Some((be(16), be(20)))
}

fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp: PathBuf = path.to_path_buf();
    tmp.set_extension(format!("png.part{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_urls() {
        let u = "https://is1-ssl.mzstatic.com/image/thumb/Purple221/v4/aa/bb/cc/AppIcon-0-0-1x_U007emarketing-0-8-0-85-220.png/512x512bb.jpg";
        assert_eq!(
            artwork_url(u, 1024),
            "https://is1-ssl.mzstatic.com/image/thumb/Purple221/v4/aa/bb/cc/AppIcon-0-0-1x_U007emarketing-0-8-0-85-220.png/1024x1024bb.png"
        );
        assert!(artwork_url("https://x/y/AppIcon.png/100x100bb.png", 256).ends_with("/AppIcon.png/256x256bb.png"));
        assert!(artwork_url("https://x/y/AppIcon.png", 256).ends_with("/AppIcon.png/256x256bb.png"));
    }

    #[test]
    fn png_header() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&1024u32.to_be_bytes());
        png.extend_from_slice(&512u32.to_be_bytes());
        assert_eq!(png_size(&png), Some((1024, 512)));
        assert_eq!(png_size(b"\xff\xd8\xff\xe0 not a png, a jpeg header....."), None);
    }
}
