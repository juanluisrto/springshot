//! Music: recently played / now playing with gradient album-art tiles.

use super::util::*;
use serde_json::Value;
use springshot_kit::{WidgetCtx, WidgetFamily, WidgetSvg};

struct Track {
    title: String,
    artist: String,
    colors: (String, String),
}

const ART: [(&str, &str); 9] = [
    ("#FF7A59", "#B5179E"),
    ("#4CC9F0", "#3A0CA3"),
    ("#FFD166", "#EF476F"),
    ("#06D6A0", "#118AB2"),
    ("#F72585", "#7209B7"),
    ("#90E0EF", "#0077B6"),
    ("#FFBE0B", "#FB5607"),
    ("#B8F2E6", "#5E60CE"),
    ("#C1F0C8", "#2A9D8F"),
];

const DEFAULT_TRACKS: [(&str, &str); 9] = [
    ("Golden Hour", "The Daydreams"),
    ("Night Drive", "Neon Harbor"),
    ("Paper Planes", "Lola & the Kites"),
    ("Slow Tide", "Marlowe"),
    ("Afterglow", "Sunset Club"),
    ("Blue Hours", "Ari Lune"),
    ("Daily Mix", "Apple Music"),
    ("Chill Mix", "Apple Music"),
    ("Lo-Fi Sundays", "Paper Cranes"),
];

fn track(v: &Value, i: usize, dark: bool) -> Track {
    let (dt, da) = DEFAULT_TRACKS[i % DEFAULT_TRACKS.len()];
    let (c0, c1) = ART[i % ART.len()];
    let cols = p_arr(v, "colors");
    let pickc = |k: usize, d: &str| color(cols.get(k).and_then(|c| c.as_str()).or(if k == 0 { p_str(v, "color") } else { None }), d, dark);
    Track {
        title: p_str(v, "title").unwrap_or(dt).to_string(),
        artist: p_str(v, "artist").or(p_str(v, "subtitle")).unwrap_or(da).to_string(),
        colors: (pickc(0, c0), pickc(1, c1)),
    }
}

/// Two beamed eighth notes centred on (cx, cy), `s` = half size.
fn note(cx: f32, cy: f32, s: f32, fill: &str, opacity: f32) -> String {
    let x = |v: f32| n(cx + v * s);
    let y = |v: f32| n(cy + v * s);
    format!(
        r#"<g fill="{fill}" opacity="{}"><ellipse cx="{}" cy="{}" rx="{rx}" ry="{ry}" transform="rotate(-18 {} {})"/><ellipse cx="{}" cy="{}" rx="{rx}" ry="{ry}" transform="rotate(-18 {} {})"/><path d="M{} {}L{} {}L{} {}L{} {}L{} {}L{} {}L{} {}L{} {}Z"/></g>"#,
        n(opacity),
        x(-0.50), y(0.66), x(-0.50), y(0.66),
        x(0.42), y(0.46), x(0.42), y(0.46),
        x(-0.26), y(0.66), x(-0.26), y(-0.66), x(0.70), y(-0.92), x(0.70), y(0.46),
        x(0.56), y(0.46), x(0.56), y(-0.42), x(-0.12), y(-0.24), x(-0.12), y(0.66),
        rx = n(0.27 * s),
        ry = n(0.21 * s),
    )
}

fn tile(b: &mut String, defs: &mut String, id: &str, t: &Track, x: f32, y: f32, size: f32) {
    defs.push_str(&format!(
        r#"<linearGradient id="{id}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient>"#,
        t.colors.0, t.colors.1
    ));
    let rx = (size * 0.12).clamp(4.0, 10.0);
    b.push_str(&format!(
        r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="url(#{id})"/><circle cx="{}" cy="{}" r="{}" fill="#FFFFFF" opacity="0.16"/><circle cx="{}" cy="{}" r="{}" fill="#000000" opacity="0.10"/>"##,
        n(x),
        n(y),
        n(size),
        n(size),
        n(rx),
        n(x + size * 0.30),
        n(y + size * 0.32),
        n(size * 0.20),
        n(x + size * 0.68),
        n(y + size * 0.66),
        n(size * 0.24),
    ));
    b.push_str(&format!(
        r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="#000000" stroke-opacity="0.08" stroke-width="0.5"/>"##,
        n(x + 0.25),
        n(y + 0.25),
        n(size - 0.5),
        n(size - 0.5),
        n(rx)
    ));
}

pub fn render(params: &Value, ctx: &WidgetCtx) -> WidgetSvg {
    let (w, h) = (ctx.width, ctx.height);
    let m = 16.0;
    let dark = is_dark(ctx);
    let accent = pick(ctx, "#FA233B", "#FA2D48");
    let playing = p_bool(params, "playing").unwrap_or(false) || matches!(p_str(params, "mode"), Some("nowPlaying") | Some("now-playing"));
    let caption = if playing { "NOW PLAYING" } else { "RECENTLY PLAYED" };
    let main = track(params, 0, dark);
    let mut others: Vec<Track> = p_arr(params, "recent").iter().enumerate().map(|(i, v)| track(v, i + 1, dark)).collect();
    let mut i = others.len();
    while others.len() < 8 {
        others.push(track(&Value::Null, i + 1, dark));
        i += 1;
    }
    let mut defs = String::new();
    let mut b = bg(ctx, card(ctx));
    let id = |k: usize| format!("{}-mus-{}", ctx.id_prefix, k);
    match ctx.family {
        WidgetFamily::Small => {
            let size = (h - 2.0 * m - 46.0).min(w * 0.5);
            tile(&mut b, &mut defs, &id(0), &main, m, m, size);
            b.push_str(&note(w - m - 9.0, m + 10.0, 9.5, accent, 1.0));
            b.push_str(&text(m, h - 50.0, 10.0, 600, accent, caption, r#"letter-spacing="0.2""#));
            b.push_str(&text(m, h - 33.0, 14.0, 600, label(ctx), &fit(&main.title, 14.0, 600, w - 2.0 * m), ""));
            b.push_str(&text(m, h - 16.0, 13.0, 400, secondary(ctx), &fit(&main.artist, 13.0, 400, w - 2.0 * m), ""));
        }
        WidgetFamily::Medium => {
            let size = h - 2.0 * m;
            tile(&mut b, &mut defs, &id(0), &main, m, m, size);
            let x = m + size + 14.0;
            let tw = w - m - x;
            b.push_str(&note(w - m - 9.0, m + 9.0, 9.5, accent, 1.0));
            b.push_str(&text(x, m + 12.0, 10.5, 600, accent, caption, r#"letter-spacing="0.2""#));
            b.push_str(&text(x, m + 33.0, 16.0, 600, label(ctx), &fit(&main.title, 16.0, 600, tw), ""));
            b.push_str(&text(x, m + 51.0, 14.0, 400, secondary(ctx), &fit(&main.artist, 14.0, 400, tw), ""));
            let gap = 8.0;
            let ts = ((tw - 3.0 * gap) / 4.0).min(size - 62.0);
            for k in 0..4 {
                tile(&mut b, &mut defs, &id(k + 1), &others[k], x + k as f32 * (ts + gap), h - m - ts, ts);
            }
        }
        WidgetFamily::Large => {
            let size = (h * 0.34).min(126.0);
            tile(&mut b, &mut defs, &id(0), &main, m, m, size);
            let x = m + size + 14.0;
            let tw = w - m - x;
            b.push_str(&note(w - m - 9.0, m + 9.0, 9.5, accent, 1.0));
            b.push_str(&text(x, m + 12.0, 10.5, 600, accent, caption, r#"letter-spacing="0.2""#));
            let ty = m + 40.0;
            b.push_str(&text(x, ty, 17.0, 600, label(ctx), &fit(&main.title, 17.0, 600, tw), ""));
            b.push_str(&text(x, ty + 19.0, 15.0, 400, secondary(ctx), &fit(&main.artist, 15.0, 400, tw), ""));
            let gap = 10.0;
            let ts = (w - 2.0 * m - 3.0 * gap) / 4.0;
            let y0 = m + size + 14.0;
            let row_h = ((h - y0 - 8.0) / 2.0).min(ts + 32.0);
            let ts = ts.min(row_h - 36.0);
            let step = (w - 2.0 * m - ts) / 3.0;
            for k in 0..8 {
                let (tx, ty) = (m + (k % 4) as f32 * step, y0 + (k / 4) as f32 * row_h);
                tile(&mut b, &mut defs, &id(k + 1), &others[k], tx, ty, ts);
                b.push_str(&text(tx, ty + ts + 13.0, 11.0, 500, label(ctx), &fit(&others[k].title, 11.0, 500, ts - 3.0), ""));
                b.push_str(&text(tx, ty + ts + 25.5, 10.5, 400, secondary(ctx), &fit(&others[k].artist, 10.5, 400, ts - 3.0), ""));
            }
        }
    }
    WidgetSvg { defs, body: b }
}
