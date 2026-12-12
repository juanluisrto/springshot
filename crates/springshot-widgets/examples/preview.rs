//! preview <kind> <small|medium|large> <light|dark> <params.json|-> <out.png> [width height]
//! Renders one widget, clipped to its shape, on a neutral backdrop at 3x.
use springshot_kit::{render_png, widget, Appearance, Fonts, Moment, WidgetCtx, WidgetFamily, WidgetProvider};
use springshot_widgets::BuiltinWidgets;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 5 {
        eprintln!("usage: preview <kind> <small|medium|large> <light|dark> <params.json|-> <out.png> [width height]\nkinds: {:?}", BuiltinWidgets.kinds());
        std::process::exit(2);
    }
    let (family, w, h) = match a[1].as_str() {
        "small" => (WidgetFamily::Small, 158.0, 158.0),
        "medium" => (WidgetFamily::Medium, 338.0, 158.0),
        _ => (WidgetFamily::Large, 338.0, 354.0),
    };
    let w = a.get(5).and_then(|s| s.parse().ok()).unwrap_or(w);
    let h = a.get(6).and_then(|s| s.parse().ok()).unwrap_or(h);
    let appearance = if a[2] == "dark" { Appearance::Dark } else { Appearance::Light };
    let params: serde_json::Value = if a[3] == "-" {
        serde_json::json!({})
    } else {
        serde_json::from_str(&std::fs::read_to_string(&a[3]).expect("read params")).expect("params json")
    };
    let ctx = WidgetCtx { width: w, height: h, family, appearance, now: Moment::default(), id_prefix: "w0".into(), corner_radius: 24.0 };
    let svg = match BuiltinWidgets.render(&a[0], &params, &ctx) {
        Some(Ok(s)) => s,
        Some(Err(e)) => { eprintln!("error: {e}"); std::process::exit(1) }
        None => { eprintln!("unknown kind {:?}; kinds: {:?}", a[0], BuiltinWidgets.kinds()); std::process::exit(1) }
    };
    let inner = widget::standalone(&svg, &ctx);
    let pad = 24.0;
    let (bw, bh) = (w + pad * 2.0, h + pad * 2.0);
    let bg = if appearance == Appearance::Dark { ("#26324f", "#0b0e1a") } else { ("#8fbcea", "#e9c4b6") };
    // Nest the widget document so its ids stay isolated, like the engine does.
    let nested = inner.replacen("<svg ", &format!(r#"<svg x="{pad}" y="{pad}" "#), 1);
    let doc = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{bw}" height="{bh}" viewBox="0 0 {bw} {bh}"><defs><linearGradient id="pv-bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs><rect width="{bw}" height="{bh}" fill="url(#pv-bg)"/>{nested}</svg>"##,
        bg.0, bg.1
    );
    match render_png(&doc, 3.0, &Fonts::default()) {
        Ok(png) => std::fs::write(&a[4], png).expect("write png"),
        Err(e) => { eprintln!("error: {e}"); std::process::exit(1) }
    }
}
