//! Thin view of the engine's app catalog.

pub use springshot_core::AppInfo as App;

pub fn apps() -> &'static [App] {
    springshot_core::catalog()
}

/// By id, then alias, then name (the engine's own matching).
pub fn find(id: &str) -> Option<&'static App> {
    springshot_core::find_app(id)
}
