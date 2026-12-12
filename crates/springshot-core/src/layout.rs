//! Row-major flow of items into the icon grid, the way iOS packs a page.

use crate::scene::Item;
use crate::Error;
use springshot_kit::WidgetFamily;

/// Where an item landed: top-left cell and span in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub col: u32,
    pub row: u32,
    pub cols: u32,
    pub rows: u32,
}

/// Span of an item in grid cells.
pub fn span(item: &Item) -> (u32, u32) {
    if item.widget.is_none() {
        return (1, 1);
    }
    match item.size.unwrap_or(WidgetFamily::Small) {
        WidgetFamily::Small => (2, 2),
        WidgetFamily::Medium => (4, 2),
        WidgetFamily::Large => (4, 4),
    }
}

/// Places every item. Pinned items (`at`) are placed first; the rest take the
/// first free slot in row-major order (widgets only on even columns/rows, as
/// on iOS). Errors name the item that does not fit.
pub fn flow(items: &[Item], columns: u32, rows: u32) -> Result<Vec<Placement>, Error> {
    let mut used = vec![false; (columns * rows) as usize];
    let idx = |c: u32, r: u32| (r * columns + c) as usize;
    let free = |used: &[bool], c: u32, r: u32, w: u32, h: u32| -> bool {
        if c + w > columns || r + h > rows {
            return false;
        }
        (r..r + h).all(|rr| (c..c + w).all(|cc| !used[idx(cc, rr)]))
    };
    let mark = |used: &mut [bool], c: u32, r: u32, w: u32, h: u32| {
        for rr in r..r + h {
            for cc in c..c + w {
                used[idx(cc, rr)] = true;
            }
        }
    };
    let mut out: Vec<Option<Placement>> = vec![None; items.len()];
    for (i, item) in items.iter().enumerate() {
        if let Some([c, r]) = item.at {
            let (w, h) = span(item);
            if c + w > columns || r + h > rows {
                return Err(Error::Layout(format!(
                    "item {} ({}) pinned at [{c}, {r}] does not fit in the {columns}x{rows} grid",
                    i + 1,
                    item.describe()
                )));
            }
            if !free(&used, c, r, w, h) {
                return Err(Error::Layout(format!(
                    "item {} ({}) pinned at [{c}, {r}] overlaps another pinned item",
                    i + 1,
                    item.describe()
                )));
            }
            mark(&mut used, c, r, w, h);
            out[i] = Some(Placement { col: c, row: r, cols: w, rows: h });
        }
    }
    for (i, item) in items.iter().enumerate() {
        if out[i].is_some() {
            continue;
        }
        let (w, h) = span(item);
        let step = if item.widget.is_some() { 2 } else { 1 };
        let mut found = None;
        'search: for r in (0..rows).step_by(step) {
            for c in (0..columns).step_by(step) {
                if free(&used, c, r, w, h) {
                    found = Some((c, r));
                    break 'search;
                }
            }
        }
        match found {
            Some((c, r)) => {
                mark(&mut used, c, r, w, h);
                out[i] = Some(Placement { col: c, row: r, cols: w, rows: h });
            }
            None => {
                return Err(Error::Layout(format!(
                    "item {} ({}) does not fit: the {columns}x{rows} page is full",
                    i + 1,
                    item.describe()
                )))
            }
        }
    }
    Ok(out.into_iter().map(|p| p.unwrap()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;

    fn items(json: &str) -> Vec<Item> {
        Scene::from_json(&format!("{{\"items\": {json}}}")).unwrap().items
    }

    #[test]
    fn apps_flow_row_major() {
        let p = flow(&items(r#"["a","b","c","d","e"]"#), 4, 6).unwrap();
        assert_eq!((p[0].col, p[0].row), (0, 0));
        assert_eq!((p[3].col, p[3].row), (3, 0));
        assert_eq!((p[4].col, p[4].row), (0, 1));
    }

    #[test]
    fn apps_fill_beside_small_widget() {
        let p = flow(&items(r#"[{"widget":{"kind":"color"}},"a","b","c","d","e"]"#), 4, 6).unwrap();
        assert_eq!(p[0], Placement { col: 0, row: 0, cols: 2, rows: 2 });
        assert_eq!((p[1].col, p[1].row), (2, 0));
        assert_eq!((p[2].col, p[2].row), (3, 0));
        assert_eq!((p[3].col, p[3].row), (2, 1));
        assert_eq!((p[4].col, p[4].row), (3, 1));
        assert_eq!((p[5].col, p[5].row), (0, 2));
    }

    #[test]
    fn medium_moves_to_next_band() {
        let p = flow(&items(r#"["a",{"widget":{"kind":"color"},"size":"medium"},"b"]"#), 4, 6).unwrap();
        assert_eq!((p[2].col, p[2].row), (1, 0));
        assert_eq!(p[1], Placement { col: 0, row: 2, cols: 4, rows: 2 });
        // The large widget needs 4 free rows on an even row: none left.
        let err = flow(&items(r#"["a",{"widget":{"kind":"color"},"size":"medium"},{"widget":{"kind":"color"},"size":"large"}]"#), 4, 6);
        assert!(err.is_ok() == false);
    }

    #[test]
    fn pin_and_overflow() {
        let p = flow(&items(r#"[{"app":"a","at":[3,5]},"b"]"#), 4, 6).unwrap();
        assert_eq!((p[0].col, p[0].row), (3, 5));
        assert_eq!((p[1].col, p[1].row), (0, 0));
        let many: Vec<String> = (0..25).map(|i| format!("\"app{i}\"")).collect();
        let err = flow(&items(&format!("[{}]", many.join(","))), 4, 6).unwrap_err();
        assert!(err.to_string().contains("app24"), "{err}");
    }
}
