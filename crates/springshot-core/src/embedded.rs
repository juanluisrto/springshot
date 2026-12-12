//! Compile-time embedded assets (icons, catalog fragments, wallpapers) and
//! the merged app catalog.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

/// Bytes of an embedded file, e.g. `file("brands", "whatsapp.svg")`.
pub fn file(group: &str, name: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|(g, n, _)| *g == group && *n == name).map(|(_, _, b)| *b)
}

/// One catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub id: String,
    /// Home Screen label.
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_store_id: Option<u64>,
    /// Path under `assets/icons/`, e.g. `brands/whatsapp.svg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

struct Catalog {
    apps: Vec<AppInfo>,
    warnings: Vec<String>,
}

fn load() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut apps: Vec<AppInfo> = Vec::new();
        let mut warnings = Vec::new();
        for (group, name, bytes) in FILES.iter() {
            if *group != "catalog" || !name.ends_with(".json") {
                continue;
            }
            let entries: Vec<serde_json::Value> = match serde_json::from_slice(bytes) {
                Ok(v) => v,
                Err(e) => {
                    warnings.push(format!("catalog {name}: skipped ({e})"));
                    continue;
                }
            };
            for (i, entry) in entries.into_iter().enumerate() {
                match serde_json::from_value::<AppInfo>(entry) {
                    Ok(mut app) => {
                        app.id = normalize(&app.id);
                        if app.id.is_empty() {
                            warnings.push(format!("catalog {name}: entry {i} has an empty id"));
                        } else if !apps.iter().any(|a| a.id == app.id) {
                            apps.push(app);
                        }
                    }
                    Err(e) => warnings.push(format!("catalog {name}: entry {i} skipped ({e})")),
                }
            }
        }
        // Icons that exist without a catalog entry still get one.
        for (group, name, _) in FILES.iter() {
            if (*group == "apple" || *group == "brands") && name.ends_with(".svg") && !name.ends_with(".dark.svg") {
                let id = name.trim_end_matches(".svg").to_string();
                if !apps.iter().any(|a| a.id == id) {
                    apps.push(AppInfo {
                        name: title_case(&id),
                        id,
                        aliases: Vec::new(),
                        bundle_id: None,
                        app_store_id: None,
                        icon: Some(format!("{group}/{name}")),
                    });
                }
            }
        }
        apps.sort_by(|a, b| a.id.cmp(&b.id));
        Catalog { apps, warnings }
    })
}

/// The merged app catalog (every `assets/catalog/*.json` fragment), sorted by id.
pub fn catalog() -> &'static [AppInfo] {
    &load().apps
}

pub(crate) fn catalog_warnings() -> &'static [String] {
    &load().warnings
}

pub(crate) fn normalize(s: &str) -> String {
    s.trim().to_lowercase().replace([' ', '_'], "-")
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Looks an app up by id, then alias, then name (all case-insensitive).
pub fn find_app(id_or_alias: &str) -> Option<&'static AppInfo> {
    let key = normalize(id_or_alias);
    let apps = catalog();
    if let Some(a) = apps.iter().find(|a| a.id == key) {
        return Some(a);
    }
    if let Some(a) = apps.iter().find(|a| a.aliases.iter().any(|al| normalize(al) == key)) {
        return Some(a);
    }
    let sq = squash(id_or_alias);
    if sq.is_empty() {
        return None;
    }
    apps.iter()
        .find(|a| squash(&a.name) == sq || squash(&a.id) == sq || a.aliases.iter().any(|al| squash(al) == sq))
}

/// The embedded drawn icon for an app id (catalog `icon` path first, then
/// `apple/<id>.svg`, then `brands/<id>.svg`).
pub fn embedded_icon(id: &str) -> Option<&'static [u8]> {
    let key = normalize(id);
    let info = find_app(id);
    if let Some(path) = info.and_then(|a| a.icon.as_deref()) {
        if let Some((group, name)) = path.split_once('/') {
            if let Some(b) = file(group, name) {
                return Some(b);
            }
        }
    }
    let id = info.map(|a| a.id.as_str()).unwrap_or(&key);
    let name = format!("{id}.svg");
    file("apple", &name).or_else(|| file("brands", &name))
}

/// The embedded Dark variant of an app's icon (`<id>.dark.svg` next to the
/// light file), if the set has one.
pub fn embedded_icon_dark(id: &str) -> Option<&'static [u8]> {
    let key = normalize(id);
    let info = find_app(id);
    if let Some(path) = info.and_then(|a| a.icon.as_deref()) {
        if let Some((group, name)) = path.split_once('/') {
            if let Some((stem, ext)) = name.rsplit_once('.') {
                if let Some(b) = file(group, &format!("{stem}.dark.{ext}")) {
                    return Some(b);
                }
            }
        }
    }
    let id = info.map(|a| a.id.as_str()).unwrap_or(&key);
    let name = format!("{id}.dark.svg");
    file("apple", &name).or_else(|| file("brands", &name))
}

pub(crate) fn title_case(id: &str) -> String {
    id.split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
