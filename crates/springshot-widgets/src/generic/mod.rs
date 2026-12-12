use springshot_kit::{WidgetCtx, WidgetSvg};

/// `None` when `kind` is not one of this module's kinds.
pub fn render(kind: &str, params: &serde_json::Value, ctx: &WidgetCtx) -> Option<Result<WidgetSvg, String>> {
    let _ = (kind, params, ctx);
    None
}

pub fn kinds() -> Vec<&'static str> {
    vec![]
}
