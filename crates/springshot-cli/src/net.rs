//! The one place the CLI talks HTTP: `icons fetch` and `--allow-net` assets.
//!
//! ureq + rustls (ring). The proxy comes from the usual environment
//! variables (`ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY`, lower-case too, with
//! `NO_PROXY` honoured). Trust is the bundled Mozilla roots plus every
//! certificate in `SSL_CERT_FILE`, so the same binary works on a plain
//! machine and behind a TLS-inspecting proxy that has its own CA.
//!
//! All of it sits behind the default-on `net` cargo feature. Without it
//! (`cargo build -p springshot-cli --no-default-features`) the binary has no
//! HTTP or TLS code and every request fails with a message that says so.

use std::time::Duration;

#[cfg(feature = "net")]
use ureq::tls::{parse_pem, Certificate, PemItem, RootCerts, TlsConfig};

/// Largest body we are willing to hold in memory (icons are ~1 MB).
#[cfg(feature = "net")]
const MAX_BODY: u64 = 64 * 1024 * 1024;

#[cfg(feature = "net")]
pub struct Http {
    agent: ureq::Agent,
}

/// The build without the `net` feature: nothing to hold.
#[cfg(not(feature = "net"))]
pub struct Http;

#[cfg(not(feature = "net"))]
impl Http {
    pub fn new() -> Http {
        Http
    }

    pub fn get(&self, _url: &str) -> Result<Vec<u8>, HttpError> {
        Err(HttpError { status: None, message: "this springshot was built without network support (the `net` cargo feature)".to_string() })
    }
}

#[cfg(feature = "net")]
impl Http {
    pub fn new() -> Http {
        // One copy of the Mozilla roots (as DER, so SSL_CERT_FILE can add to
        // them), and ring named explicitly: ureq's own default provider is
        // aws-lc-rs, which makes the binary 0.8 MB larger and needs cmake or
        // NASM on some targets. rustls marks the ring provider deprecated
        // only because it has no post-quantum key exchange, which fetching
        // public App Store artwork does not need.
        let mut roots: Vec<Certificate<'static>> = webpki_root_certs::TLS_SERVER_ROOT_CERTS
            .iter()
            .map(|c| Certificate::from_der(c.as_ref()).to_owned())
            .collect();
        roots.extend(extra_roots());
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let tls = TlsConfig::builder()
            .unversioned_rustls_crypto_provider(std::sync::Arc::new(provider))
            .root_certs(RootCerts::new_with_certs(&roots));
        let config = ureq::Agent::config_builder()
            .tls_config(tls.build())
            .proxy(ureq::Proxy::try_from_env())
            .timeout_global(Some(Duration::from_secs(90)))
            .user_agent(concat!("springshot/", env!("CARGO_PKG_VERSION")))
            .build();
        Http { agent: config.into() }
    }

    /// GET `url` and return the body. Any non-2xx status is an error.
    pub fn get(&self, url: &str) -> Result<Vec<u8>, HttpError> {
        let mut res = self.agent.get(url).call().map_err(|e| explain(url, &e))?;
        res.body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_vec()
            .map_err(|e| explain(url, &e))
    }
}

impl Http {
    /// Like [`Http::get`], but waits and retries when the server says it is
    /// busy (429 / 503), which the iTunes API does under bursts.
    pub fn get_patiently(&self, url: &str) -> Result<Vec<u8>, HttpError> {
        let mut waits = [3u64, 10].into_iter();
        loop {
            match self.get(url) {
                Err(e) if matches!(e.status, Some(429 | 503)) => match waits.next() {
                    Some(secs) => std::thread::sleep(Duration::from_secs(secs)),
                    None => return Err(e),
                },
                other => return other,
            }
        }
    }
}

#[derive(Debug)]
pub struct HttpError {
    /// The HTTP status, when the server answered with one.
    pub status: Option<u16>,
    pub message: String,
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

#[cfg(feature = "net")]
fn explain(url: &str, e: &ureq::Error) -> HttpError {
    let host = url.split("://").nth(1).unwrap_or(url).split(['/', '?']).next().unwrap_or(url);
    match e {
        ureq::Error::StatusCode(code) => HttpError { status: Some(*code), message: format!("HTTP {code} from {host}") },
        other => HttpError { status: None, message: format!("{host}: {other}") },
    }
}

/// Certificates from `SSL_CERT_FILE` (a PEM bundle). Unreadable or empty
/// files are ignored: the Mozilla roots still apply.
#[cfg(feature = "net")]
fn extra_roots() -> Vec<Certificate<'static>> {
    let Some(path) = std::env::var_os("SSL_CERT_FILE").filter(|p| !p.is_empty()) else {
        return Vec::new();
    };
    let Ok(pem) = std::fs::read(&path) else {
        return Vec::new();
    };
    parse_pem(&pem)
        .filter_map(|item| match item {
            Ok(PemItem::Certificate(c)) => Some(c),
            _ => None,
        })
        .collect()
}

/// Percent-encodes a query-string value.
pub fn encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Decodes `%XX` escapes (invalid escapes are kept as they are).
pub fn percent_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_encoding() {
        assert_eq!(encode_query("Google Maps & co"), "Google%20Maps%20%26%20co");
        assert_eq!(encode_query("net.whatsapp.WhatsApp"), "net.whatsapp.WhatsApp");
    }

    #[test]
    fn percent_decoding() {
        assert_eq!(percent_decode("a%20b%3c"), b"a b<");
        assert_eq!(percent_decode("100%"), b"100%");
        assert_eq!(percent_decode("%zz%4"), b"%zz%4");
    }
}
