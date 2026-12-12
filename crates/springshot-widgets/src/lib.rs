//! Built-in widgets for springshot.
//!
//! * [`system`]: look-alikes of the stock iOS widgets (calendar, weather, ...).
//! * [`generic`]: brand-neutral building blocks (stat/tracker, list, text, ...)
//!   for mocking up third-party or not-yet-built widgets from plain data.
#![forbid(unsafe_code)]

pub mod generic;
pub mod system;

use springshot_kit::{WidgetCtx, WidgetProvider, WidgetSvg};

/// Every widget kind this crate draws.
pub struct BuiltinWidgets;

impl WidgetProvider for BuiltinWidgets {
    fn render(&self, kind: &str, params: &serde_json::Value, ctx: &WidgetCtx) -> Option<Result<WidgetSvg, String>> {
        system::render(kind, params, ctx).or_else(|| generic::render(kind, params, ctx))
    }

    fn kinds(&self) -> Vec<&'static str> {
        let mut k = system::kinds();
        k.extend(generic::kinds());
        k
    }
}
