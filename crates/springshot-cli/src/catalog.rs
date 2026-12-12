//! Thin view of the engine's app catalog.

pub use springshot_core::AppInfo as App;

pub fn apps() -> &'static [App] {
    springshot_core::catalog()
}

/// By id, then alias, then name (the engine's own matching).
pub fn find(id: &str) -> Option<&'static App> {
    springshot_core::find_app(id)
}

/// True for Apple's own apps (the `assets/catalog/apple-*.json` fragments:
/// their drawn icons live under `assets/icons/apple/`). The App Store artwork
/// for these is often another design than the icon on the Home Screen, so the
/// engine's drawn icon is the one to show.
pub fn is_apple(app: &App) -> bool {
    app.icon.as_deref().is_some_and(|i| i.starts_with("apple/")) || app.bundle_id.as_deref().is_some_and(|b| b.starts_with("com.apple."))
}

/// Apple apps the engine draws itself from the scene's date and time; they
/// have no catalog entry.
const ENGINE_DRAWN: &[&str] = &["calendar", "clock"];

/// [`is_apple`] for a canonical app id; false for ids the catalog does not know.
pub fn is_apple_id(id: &str) -> bool {
    ENGINE_DRAWN.contains(&id) || apps().iter().find(|a| a.id == id).is_some_and(is_apple)
}

/// The id of the engine-drawn Apple app `name` stands for (`"Calendar"`,
/// `" clock "`), spelled as loosely as the engine accepts an app id: case,
/// spaces and underscores do not matter.
pub fn engine_drawn(name: &str) -> Option<&'static str> {
    let key = name.trim().to_lowercase().replace([' ', '_'], "-");
    ENGINE_DRAWN.iter().copied().find(|id| *id == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_apps_are_told_apart() {
        for id in ["music", "mail", "phone", "safari", "calendar", "clock", "settings"] {
            assert!(is_apple_id(id), "{id} is an Apple app");
        }
        for id in ["whatsapp", "spotify", "instagram", "google-calendar", "not-in-the-catalog"] {
            assert!(!is_apple_id(id), "{id} is not an Apple app");
        }
        assert_eq!(engine_drawn("Calendar"), Some("calendar"));
        assert_eq!(engine_drawn(" clock "), Some("clock"));
        assert_eq!(engine_drawn("mail"), None);
        assert_eq!(engine_drawn("google-calendar"), None);
    }
}
