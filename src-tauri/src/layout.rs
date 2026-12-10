use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

// Placement inputs for one button; `row` and `col` are 1-based when set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub priority: Option<i64>,
    pub row: Option<u32>,
    pub col: Option<u32>,
}

// Rendered position: `row` counts only rows that contain buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub row: u32,
    pub col: u32,
}

// Returns one cell per slot, in the same order as `slots`.
pub fn place(slots: &[Slot], max_columns: u32) -> Vec<Cell> {
    let max = max_columns.max(1) as usize;
    let order = priority_order(slots);

    let mut explicit: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for &i in &order {
        if let Some(row) = slots[i].row {
            explicit.entry(row).or_default().push(i);
        }
    }

    // Unplaced buttons can fill at most one empty row each.
    let mut placeholders = order.iter().filter(|&&i| slots[i].row.is_none()).count();
    let mut grid: Vec<Vec<Option<usize>>> = Vec::new();
    for (&row, group) in explicit.iter_mut() {
        while placeholders > 0 && grid.len() + 1 < row as usize {
            grid.push(vec![None; max]);
            placeholders -= 1;
        }
        group.sort_by_key(|&i| col_of(slots[i]));
        for (k, chunk) in group.chunks(max).enumerate() {
            let cols: Vec<usize> = chunk.iter().map(|&i| col_of(slots[i]) as usize).collect();
            let fits = cols.iter().all(|&c| c <= max) && distinct(&cols);
            let compact = k > 0 || !fits;
            let mut cells = vec![None; max];
            for (n, &i) in chunk.iter().enumerate() {
                let col = if compact { n + 1 } else { cols[n] };
                cells[col - 1] = Some(i);
            }
            grid.push(cells);
        }
    }

    for &i in &order {
        if slots[i].row.is_some() {
            continue;
        }
        let wanted = slots[i]
            .col
            .map(|c| c.max(1) as usize)
            .filter(|&c| c <= max);
        let (r, c) = first_free(&grid, wanted).unwrap_or_else(|| {
            grid.push(vec![None; max]);
            (grid.len() - 1, wanted.unwrap_or(1) - 1)
        });
        grid[r][c] = Some(i);
    }

    let mut rendered = 0u32;
    let mut numbers = vec![0u32; grid.len()];
    for (r, cells) in grid.iter().enumerate() {
        if cells.iter().any(Option::is_some) {
            rendered += 1;
            numbers[r] = rendered;
        }
    }

    let mut result = vec![Cell { row: 0, col: 0 }; slots.len()];
    for (r, cells) in grid.iter().enumerate() {
        for (c, cell) in cells.iter().enumerate() {
            if let Some(i) = cell {
                result[*i] = Cell { row: numbers[r], col: c as u32 + 1 };
            }
        }
    }
    result
}

// Equal-spacing sections: priority order, chunked into rows of up to `max_columns`.
pub fn equal_rows(slots: &[Slot], max_columns: u32) -> Vec<Vec<usize>> {
    let max = max_columns.max(1) as usize;
    priority_order(slots)
        .chunks(max)
        .map(<[usize]>::to_vec)
        .collect()
}

// Listed sections (only if used), then unknown names in first-seen order, then `None` (Others) last.
pub fn section_order(listed: &[&str], configs: &[Option<&str>]) -> Vec<Option<String>> {
    let mut seen: Vec<&str> = Vec::new();
    for &name in configs.iter().flatten() {
        if !seen.contains(&name) {
            seen.push(name);
        }
    }

    let mut out: Vec<Option<String>> = Vec::new();
    for &name in listed {
        if seen.contains(&name) && !out.iter().any(|o| o.as_deref() == Some(name)) {
            out.push(Some(name.to_string()));
        }
    }
    for &name in &seen {
        if !listed.contains(&name) {
            out.push(Some(name.to_string()));
        }
    }
    if configs.iter().any(Option::is_none) {
        out.push(None);
    }
    out
}

// Dashboard item: `row` and `col` are rendered positions, 1-based.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashItem {
    pub id: String,
    pub row: u32,
    pub col: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashSection {
    // `None` is Others.
    pub name: Option<String>,
    pub equal_spacing: bool,
    pub items: Vec<DashItem>,
}

// One dashboard config. A `None` section means Others.
pub struct Entry<'a> {
    pub id: &'a str,
    pub section: Option<&'a str>,
    pub slot: Slot,
}

// `listed` is (name, equal spacing) in file order. Returns sections in display order.
pub fn dashboard(listed: &[(&str, bool)], entries: &[Entry<'_>], max_columns: u32) -> Vec<DashSection> {
    let names: Vec<&str> = listed.iter().map(|(name, _)| *name).collect();
    let sections: Vec<Option<&str>> = entries.iter().map(|e| e.section).collect();
    section_order(&names, &sections)
        .into_iter()
        .map(|name| {
            let members: Vec<usize> = (0..entries.len())
                .filter(|&i| entries[i].section == name.as_deref())
                .collect();
            let equal_spacing = listed.iter().any(|(n, equal)| *equal && Some(*n) == name.as_deref());
            let slots: Vec<Slot> = members.iter().map(|&i| entries[i].slot).collect();
            let mut items = Vec::with_capacity(members.len());
            if equal_spacing {
                for (r, row) in equal_rows(&slots, max_columns).iter().enumerate() {
                    for (c, &k) in row.iter().enumerate() {
                        items.push(DashItem {
                            id: entries[members[k]].id.to_string(),
                            row: r as u32 + 1,
                            col: c as u32 + 1,
                        });
                    }
                }
            } else {
                for (cell, &i) in place(&slots, max_columns).into_iter().zip(&members) {
                    items.push(DashItem { id: entries[i].id.to_string(), row: cell.row, col: cell.col });
                }
            }
            DashSection { name, equal_spacing, items }
        })
        .collect()
}

fn priority_order(slots: &[Slot]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..slots.len()).collect();
    order.sort_by_key(|&i| (slots[i].priority.is_none(), slots[i].priority.unwrap_or(0)));
    order
}

fn col_of(slot: Slot) -> u32 {
    slot.col.unwrap_or(1).max(1)
}

fn distinct(cols: &[usize]) -> bool {
    let set: HashSet<&usize> = cols.iter().collect();
    set.len() == cols.len()
}

// `wanted` is a 1-based column; `None` takes any free cell.
fn first_free(grid: &[Vec<Option<usize>>], wanted: Option<usize>) -> Option<(usize, usize)> {
    grid.iter().enumerate().find_map(|(r, cells)| match wanted {
        Some(c) => cells[c - 1].is_none().then_some((r, c - 1)),
        None => cells.iter().position(Option::is_none).map(|c| (r, c)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(priority: Option<i64>, row: Option<u32>, col: Option<u32>) -> Slot {
        Slot { priority, row, col }
    }

    fn cell(row: u32, col: u32) -> Cell {
        Cell { row, col }
    }

    #[test]
    fn lone_button_at_column_three_leaves_columns_empty() {
        let cells = place(&[slot(None, Some(1), Some(3))], 4);
        assert_eq!(cells, vec![cell(1, 3)]);
    }

    #[test]
    fn empty_rows_are_not_rendered() {
        let cells = place(&[slot(None, Some(1), Some(1)), slot(None, Some(3), Some(1))], 4);
        assert_eq!(cells, vec![cell(1, 1), cell(2, 1)]);
    }

    #[test]
    fn column_beyond_max_compacts_chunk() {
        let cells = place(&[slot(None, Some(1), Some(2)), slot(None, Some(1), Some(6))], 4);
        assert_eq!(cells, vec![cell(1, 1), cell(1, 2)]);
    }

    #[test]
    fn unplaced_buttons_fill_gap_rows_before_a_later_row_number() {
        let mut slots = vec![slot(None, Some(3), Some(3))];
        slots.extend((0..5).map(|_| slot(None, None, None)));
        let cells = place(&slots, 4);
        assert_eq!(
            cells,
            vec![cell(3, 3), cell(1, 1), cell(1, 2), cell(1, 3), cell(1, 4), cell(2, 1)]
        );
    }

    #[test]
    fn overflow_wraps_to_next_row_from_column_one() {
        let unplaced_row = place(&[slot(None, Some(1), None), slot(None, Some(1), None), slot(None, Some(1), None)], 2);
        assert_eq!(unplaced_row, vec![cell(1, 1), cell(1, 2), cell(2, 1)]);

        let explicit_cols = place(
            &[slot(None, Some(1), Some(1)), slot(None, Some(1), Some(2)), slot(None, Some(1), Some(2))],
            2,
        );
        assert_eq!(explicit_cols, vec![cell(1, 1), cell(1, 2), cell(2, 1)]);
    }

    #[test]
    fn unplaced_button_takes_first_free_cell() {
        let cells = place(
            &[slot(None, Some(1), Some(1)), slot(None, Some(1), Some(3)), slot(None, None, None)],
            3,
        );
        assert_eq!(cells, vec![cell(1, 1), cell(1, 3), cell(1, 2)]);
    }

    #[test]
    fn column_only_button_uses_first_row_where_column_is_free() {
        let cells = place(
            &[slot(None, Some(1), Some(1)), slot(None, Some(2), Some(1)), slot(None, None, Some(2))],
            3,
        );
        assert_eq!(cells, vec![cell(1, 1), cell(2, 1), cell(1, 2)]);

        let new_row = place(
            &[slot(None, Some(1), Some(1)), slot(None, Some(1), Some(2)), slot(None, None, Some(2))],
            3,
        );
        assert_eq!(new_row[2], cell(2, 2));
    }

    #[test]
    fn unplaced_buttons_follow_priority_with_load_order_ties() {
        let cells = place(
            &[slot(None, None, None), slot(Some(2), None, None), slot(Some(1), None, None), slot(None, None, None)],
            3,
        );
        assert_eq!(cells, vec![cell(1, 3), cell(1, 2), cell(1, 1), cell(2, 1)]);
    }

    #[test]
    fn equal_rows_ignore_position_and_wrap_at_max_columns() {
        let slots = [
            slot(Some(2), Some(1), Some(5)),
            slot(Some(1), Some(2), None),
            slot(None, None, None),
            slot(Some(0), None, Some(3)),
            slot(Some(1), None, None),
        ];
        assert_eq!(equal_rows(&slots, 2), vec![vec![3, 1], vec![4, 0], vec![2]]);
    }

    #[test]
    fn section_order_lists_then_unknown_then_others() {
        let order = section_order(
            &["Servers", "Tools", "Hidden"],
            &[Some("Misc"), Some("Tools"), None, Some("Servers"), Some("Other")],
        );
        assert_eq!(
            order,
            vec![
                Some("Servers".to_string()),
                Some("Tools".to_string()),
                Some("Misc".to_string()),
                Some("Other".to_string()),
                None,
            ]
        );
    }

    #[test]
    fn section_order_hides_empty_sections_and_omits_others_when_unused() {
        let order = section_order(&["Empty", "Servers"], &[Some("Servers")]);
        assert_eq!(order, vec![Some("Servers".to_string())]);
    }

    fn item(id: &str, row: u32, col: u32) -> DashItem {
        DashItem { id: id.into(), row, col }
    }

    #[test]
    fn dashboard_orders_sections_and_places_items() {
        let entries = [
            Entry { id: "a", section: Some("Servers"), slot: slot(None, Some(1), Some(3)) },
            Entry { id: "b", section: Some("Tools"), slot: slot(None, None, None) },
            Entry { id: "c", section: None, slot: slot(None, None, None) },
            Entry { id: "d", section: Some("Servers"), slot: slot(None, None, None) },
        ];
        let sections = dashboard(&[("Servers", false), ("Tools", true)], &entries, 4);

        let names: Vec<Option<&str>> = sections.iter().map(|s| s.name.as_deref()).collect();
        assert_eq!(names, vec![Some("Servers"), Some("Tools"), None]);
        assert_eq!(sections[0].items, vec![item("a", 1, 3), item("d", 1, 1)]);
        assert!(sections[1].equal_spacing);
        assert_eq!(sections[1].items, vec![item("b", 1, 1)]);
        assert_eq!(sections[2].items, vec![item("c", 1, 1)]);
    }
}
