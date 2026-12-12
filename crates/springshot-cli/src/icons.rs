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
    /// The storefront that knew the app.
    country: String,
}

/// Storefronts tried, in this order, after the one asked for: not every app
/// is in every country's App Store (Wallapop and Binance are not in "us").
const FALLBACK_STOREFRONTS: &[&str] = &["us", "es", "gb", "de", "fr"];

/// `first`, then the fallbacks it is not one of.
fn storefronts(first: &str) -> Vec<&str> {
    let mut all = vec![first];
    all.extend(FALLBACK_STOREFRONTS.iter().copied().filter(|c| *c != first));
    all
}

enum LookupError {
    /// The storefront answered and does not have the app: worth asking another one.
    NoResult(String),
    /// The API rejected the request for a storefront that is not one of the
    /// known ones: `--country` is not a storefront code.
    BadStorefront,
    /// Network trouble, a bad answer: asking elsewhere would not help.
    Other(String),
}

/// Why one app could not be fetched.
#[derive(Debug, PartialEq)]
enum FetchError {
    /// This app failed; the next one may work.
    App(String),
    /// `--country` is not an App Store storefront: every app would fail the same way.
    Storefront(String),
}

const APPLE_NOTE: &str = "Apple app: the drawn icon is used (--include-apple fetches it; render then takes it only from --icons-dir)";
const APPLE_NOT_ON_STORE_NOTE: &str = "Apple app, not on the App Store: the drawn icon is used";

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
        if catalog::is_apple_id(&id) {
            eprintln!("note: {id} is an Apple app: render keeps its drawn icon unless the artwork is in --icons-dir");
        }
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
                _ if catalog::is_apple(app) && !args.include_apple => {
                    skipped += 1;
                    say!("skip  {:<18} {APPLE_NOTE}", app.id);
                }
                q => targets.push(Target { id: app.id.clone(), queries: q }),
            }
        }
    }
    // Apple apps already reported as skipped, so that naming one twice is one line.
    let mut noted: Vec<&str> = Vec::new();
    for wanted in &args.apps {
        let Some(app) = catalog::find(wanted) else {
            if let Some(id) = catalog::engine_drawn(wanted) {
                // Calendar and Clock: Apple apps the engine draws from the scene's
                // date and time. They have no catalog entry and nothing to fetch.
                if !noted.contains(&id) {
                    noted.push(id);
                    skipped += 1;
                    say!("skip  {id:<18} {APPLE_NOT_ON_STORE_NOTE}");
                }
                continue;
            }
            eprintln!("FAIL  {wanted:<18} not in the catalog (try: springshot icons fetch --search \"<name>\" --as {wanted})");
            failed.push(wanted.clone());
            continue;
        };
        if targets.iter().any(|t| t.id == app.id) {
            continue;
        }
        let q = queries_for(app);
        // An Apple app is left alone unless --include-apple asks for it, and
        // one that is not on the App Store cannot be fetched either way:
        // its drawn icon is the icon. Neither is a failure.
        if catalog::is_apple(app) && (q.is_empty() || !args.include_apple) {
            // With --all the line was printed above.
            if !args.all && !noted.contains(&app.id.as_str()) {
                noted.push(app.id.as_str());
                skipped += 1;
                if q.is_empty() {
                    say!("skip  {:<18} {APPLE_NOT_ON_STORE_NOTE}", app.id);
                } else {
                    say!("skip  {:<18} {APPLE_NOTE}", app.id);
                }
            }
            continue;
        }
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
    let (mut done, mut have, mut asked) = (0usize, 0usize, 0usize);
    for t in &targets {
        let out = dir.join(format!("{}.png", t.id));
        if args.skip_existing && out.is_file() {
            say!("have  {:<18} {}", t.id, out.display());
            have += 1;
            continue;
        }
        if asked > 0 {
            // The iTunes API throttles bursts; be a polite sequential client.
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        asked += 1;
        match fetch_one(&http, t, &country, args.size, &out) {
            Ok((found, px)) => {
                done += 1;
                let from = if found.country == country { String::new() } else { format!("  [storefront {}]", found.country) };
                say!("ok    {:<18} {} ({})  {px}x{px}{from}  -> {}", t.id, found.name, found.bundle_id, out.display());
            }
            Err(FetchError::App(e)) => {
                eprintln!("FAIL  {:<18} {e}", t.id);
                failed.push(t.id.clone());
            }
            // Every app would fail the same way: stop at the first request.
            Err(FetchError::Storefront(c)) => return Err(Failure::usage(bad_storefront(&c))),
        }
    }

    if targets.iter().any(|t| catalog::is_apple_id(&t.id)) && args.as_id.is_none() {
        eprintln!("note: render keeps the drawn icons of Apple apps unless their artwork is in --icons-dir (--icons-dir {})", dir.display());
    }
    let total = done + have + failed.len();
    if total > 1 || skipped > 0 {
        // Icons that --skip-existing found in place were not fetched: they are counted apart.
        let had = if args.skip_existing { format!("{have} already there, ") } else { String::new() };
        say!("{done} fetched, {had}{} failed, {skipped} skipped; icon cache: {}", failed.len(), dir.display());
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

/// The usage error for a `--country` the App Store does not know.
fn bad_storefront(country: &str) -> String {
    let hint = match country {
        "uk" => " (did you mean gb?)",
        _ => "",
    };
    format!("--country {country:?} is not an App Store storefront{hint}; use a two-letter code such as us, gb, es, de, fr, jp. Nothing was fetched")
}

fn fetch_one(http: &Http, t: &Target, country: &str, size: u32, out: &Path) -> Result<(Found, u32), FetchError> {
    let found = find_in_storefronts(&storefronts(country), &t.queries, |q, c| lookup(http, q, c))?;
    let url = artwork_url(&found.artwork, size);
    let bytes = http.get(&url).map_err(|e| FetchError::App(format!("artwork download failed: {e}")))?;
    let px = png_size(&bytes).ok_or_else(|| FetchError::App(format!("artwork from {url} is not a PNG ({} bytes)", bytes.len())))?;
    write_atomically(out, &bytes).map_err(|e| FetchError::App(format!("{}: {e}", out.display())))?;
    Ok((found, px.0))
}

/// Asks each storefront in turn, with every lookup key the app has, and
/// returns the first hit. The next storefront is only asked when this one
/// answered "no such app" to every key: a network failure ends the search,
/// and so does a storefront the API does not know.
fn find_in_storefronts(
    countries: &[&str],
    queries: &[Query],
    mut lookup: impl FnMut(&Query, &str) -> Result<Found, LookupError>,
) -> Result<Found, FetchError> {
    let mut asked = 0usize;
    let mut what = String::from("no lookup key");
    for (i, country) in countries.iter().enumerate() {
        let mut trouble = None;
        for q in queries {
            if asked > 0 {
                // The iTunes API throttles bursts; be a polite sequential client.
                std::thread::sleep(std::time::Duration::from_millis(LOOKUP_PAUSE_MS));
            }
            asked += 1;
            match lookup(q, country) {
                Ok(found) => return Ok(found),
                Err(LookupError::NoResult(w)) => what = w,
                Err(LookupError::BadStorefront) => return Err(FetchError::Storefront(country.to_string())),
                Err(LookupError::Other(e)) => trouble = Some(e),
            }
        }
        if let Some(e) = trouble {
            return Err(FetchError::App(e));
        }
        if queries.is_empty() {
            break;
        }
        if i + 1 == countries.len() {
            return Err(FetchError::App(format!("no App Store result for {what} in storefronts {}", countries.join(", "))));
        }
    }
    Err(FetchError::App(what))
}

/// Pause between two lookups for one app.
const LOOKUP_PAUSE_MS: u64 = if cfg!(test) { 0 } else { 120 };

fn lookup(http: &Http, q: &Query, country: &str) -> Result<Found, LookupError> {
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
    let body = http.get_patiently(&url).map_err(|e| lookup_error(e.status, country, format!("lookup failed: {e}")))?;
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|e| LookupError::Other(format!("lookup returned bad JSON: {e}")))?;
    found_in(&json, country).ok_or(LookupError::NoResult(what))
}

/// A failed lookup request. The iTunes API answers HTTP 400 to a country it
/// has no storefront for (`uk`, `zz`); from a storefront that is known to
/// exist, a 400 is some other trouble.
fn lookup_error(status: Option<u16>, country: &str, message: String) -> LookupError {
    if status == Some(400) && !FALLBACK_STOREFRONTS.contains(&country) {
        LookupError::BadStorefront
    } else {
        LookupError::Other(message)
    }
}

/// The app in an iTunes lookup/search answer, if it has one.
fn found_in(json: &serde_json::Value, country: &str) -> Option<Found> {
    let results = json.get("results").and_then(|r| r.as_array()).map(Vec::as_slice).unwrap_or(&[]);
    // A lookup by id can return non-app records (artists, bundles); want the one with artwork.
    let hit = results.iter().find(|r| r.get("artworkUrl512").is_some() || r.get("artworkUrl100").is_some())?;
    let s = |k: &str| hit.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let artwork = [s("artworkUrl512"), s("artworkUrl100"), s("artworkUrl60")].into_iter().find(|u| !u.is_empty())?;
    Some(Found { name: s("trackName"), bundle_id: s("bundleId"), artwork, country: country.to_string() })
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
    fn storefront_order() {
        assert_eq!(storefronts("us"), ["us", "es", "gb", "de", "fr"]);
        assert_eq!(storefronts("es"), ["es", "us", "gb", "de", "fr"]);
        assert_eq!(storefronts("jp"), ["jp", "us", "es", "gb", "de", "fr"]);
    }

    fn hit(country: &str) -> Result<Found, LookupError> {
        let json = serde_json::json!({ "resultCount": 1, "results": [
            { "wrapperType": "artist", "artistName": "Somebody" },
            { "trackName": "Wallapop", "bundleId": "com.secondhanding.WallaPop", "artworkUrl512": "https://x/y/AppIcon.png/512x512bb.jpg" }
        ] });
        found_in(&json, country).ok_or(LookupError::NoResult("?".into()))
    }

    fn miss(q: &Query) -> Result<Found, LookupError> {
        let empty = serde_json::json!({ "resultCount": 0, "results": [] });
        assert!(found_in(&empty, "us").is_none());
        Err(LookupError::NoResult(match q {
            Query::Bundle(b) => format!("bundle id {b}"),
            Query::StoreId(n) => format!("App Store id {n}"),
            Query::Search(t) => format!("search {t:?}"),
        }))
    }

    #[test]
    fn a_missing_app_is_looked_up_in_other_storefronts() {
        let queries = [Query::Bundle("com.secondhanding.WallaPop".into()), Query::StoreId(692753615)];
        let mut asked: Vec<String> = Vec::new();
        let found = find_in_storefronts(&storefronts("us"), &queries, |q, c| {
            asked.push(format!("{c}:{}", if matches!(q, Query::Bundle(_)) { "bundle" } else { "id" }));
            if c == "es" { hit(c) } else { miss(q) }
        })
        .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(found.country, "es");
        assert_eq!(found.name, "Wallapop");
        // Both keys in the storefront asked for, then the first fallback answers.
        assert_eq!(asked, ["us:bundle", "us:id", "es:bundle"]);

        // The usual case costs one request.
        let mut n = 0;
        let found = find_in_storefronts(&storefronts("us"), &queries, |_, c| {
            n += 1;
            hit(c)
        });
        assert_eq!((found.map(|f| f.country).ok().as_deref(), n), (Some("us"), 1));
    }

    #[test]
    fn nowhere_and_network_trouble() {
        let queries = [Query::StoreId(1)];
        let mut n = 0;
        let err = find_in_storefronts(&storefronts("us"), &queries, |q, _| {
            n += 1;
            miss(q)
        })
        .err()
        .unwrap();
        assert_eq!(n, 5);
        assert_eq!(err, FetchError::App("no App Store result for App Store id 1 in storefronts us, es, gb, de, fr".into()));

        // A failed request is not "the app is not there": no tour of the storefronts.
        let mut n = 0;
        let err = find_in_storefronts(&storefronts("us"), &queries, |_, _| {
            n += 1;
            Err(LookupError::Other("lookup failed: itunes.apple.com: timeout".into()))
        })
        .err()
        .unwrap();
        assert_eq!((n, err), (1, FetchError::App("lookup failed: itunes.apple.com: timeout".into())));
    }

    /// HTTP 400 for a country that is not a known storefront ends the whole
    /// run: no other storefront is asked, and the message names the flag.
    #[test]
    fn a_country_without_a_storefront_stops_the_run() {
        let queries = [Query::Bundle("net.whatsapp.WhatsApp".into()), Query::StoreId(310633997)];
        let mut n = 0;
        let err = find_in_storefronts(&storefronts("uk"), &queries, |_, c| {
            n += 1;
            Err(lookup_error(Some(400), c, "lookup failed: HTTP 400 from itunes.apple.com".into()))
        })
        .err()
        .unwrap();
        assert_eq!((n, &err), (1, &FetchError::Storefront("uk".into())));
        assert!(bad_storefront("uk").contains("did you mean gb?"), "{}", bad_storefront("uk"));
        assert!(bad_storefront("zz").contains("--country \"zz\"") && !bad_storefront("zz").contains("did you mean"));

        // A 400 from a storefront that exists is not about the country, and neither is any other status.
        assert!(matches!(lookup_error(Some(400), "us", "x".into()), LookupError::Other(_)));
        assert!(matches!(lookup_error(Some(404), "uk", "x".into()), LookupError::Other(_)));
        assert!(matches!(lookup_error(None, "uk", "x".into()), LookupError::Other(_)));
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
