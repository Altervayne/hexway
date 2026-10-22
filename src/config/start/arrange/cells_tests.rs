//! Freeform pages against real `settings.ini` text: a page from before cells
//! existed reads in its flow and is written whole by its first edit, an
//! untouched page never is, a hand edit's clashing cells show at the nearest
//! free place and are reported once, and a tile pushed aside by a drop or a
//! growing tile lands where the resolver says.
#[cfg(test)]
mod tests {
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::settings::{SettingsStore, StoreOperation};
    use crate::config::start::{
        ArrangeRefusal, IdSource, ItemAddress, LayoutEdit, StartLayout, StartProblem, arrange,
        resolve_start_layout,
    };

    struct Counter(u64);

    impl IdSource for Counter {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn store(text: &str, diagnostics: &mut Vec<Diagnostic>) -> SettingsStore {
        SettingsStore::from_bytes(Some(text.as_bytes()), diagnostics).expect("decodes")
    }

    fn tile(id: &str, page: &str, order: usize, extra: &str) -> String {
        format!(
            "[tile.{id}]\nparent = page.{page}\norder = {order}\nsize = medium\ntarget = app:{id}!App\nlabel = {id}\n{extra}"
        )
    }

    fn cells(layout: &StartLayout, page: usize) -> Vec<(u32, u32)> {
        layout.pages[page]
            .cells
            .iter()
            .map(|cell| (cell.column, cell.row))
            .collect()
    }

    fn address(layout: &StartLayout, page: usize, index: usize) -> ItemAddress {
        ItemAddress {
            page,
            index,
            tab: None,
            folder_index: None,
            record: layout.pages[page].items[index].record().map(str::to_owned),
        }
    }

    fn names(operations: &[StoreOperation], record: &str) -> Vec<String> {
        operations
            .iter()
            .filter_map(|operation| match operation {
                StoreOperation::SetKey { section, key, .. } if section == record => {
                    Some(key.clone())
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_flowing_page_is_written_whole_by_its_first_edit_and_an_untouched_page_never_is() {
        let mut text = String::from("[page.p1]\norder = 1\n[page.p2]\norder = 2\n");
        for (index, id) in ["a", "b", "c", "d"].iter().enumerate() {
            text.push_str(&tile(id, "p1", index + 1, ""));
        }
        text.push_str(&tile("e", "p2", 1, ""));
        let mut diagnostics = Vec::new();
        let start = store(&text, &mut diagnostics);
        let before = resolve_start_layout(start.start(), &[]);
        assert_eq!(
            cells(&before, 0),
            [(0, 0), (2, 0), (4, 0), (6, 0)],
            "the flow"
        );
        let edit = LayoutEdit::Place {
            item: address(&before, 0, 3),
            page: 0,
            cell: Some((6, 4)),
        };
        let arrangement =
            arrange(start.start(), &[], &edit, &mut Counter(0), &[], &|_| None).expect("placed");
        for record in ["tile.a", "tile.b", "tile.c", "tile.d"] {
            let keys = names(&arrangement.operations, record);
            assert!(
                keys.contains(&"col".to_owned()) && keys.contains(&"row".to_owned()),
                "{record}"
            );
        }
        assert!(
            names(&arrangement.operations, "tile.e").is_empty(),
            "page 2 untouched"
        );
        let (after, _) = start
            .with_operations(&arrangement.operations)
            .expect("applies");
        let shown = resolve_start_layout(after.start(), &[]);
        assert_eq!(
            cells(&shown, 0),
            [(0, 0), (2, 0), (4, 0), (6, 4)],
            "the gap stays"
        );
        assert_eq!(cells(&shown, 1), cells(&before, 1));
    }

    #[test]
    fn a_hand_edit_that_clashes_shows_at_the_nearest_free_place_and_is_reported_once() {
        let text = format!(
            "[page.p1]\norder = 1\n{}{}{}{}",
            tile("a", "p1", 1, "col = 4\nrow = 2\n"),
            tile("b", "p1", 2, "col = 5\nrow = 2\n"),
            tile("c", "p1", 3, "col = 30\nrow = 1\n"),
            tile("d", "p1", 4, "col = 2\n"),
        );
        let mut diagnostics = Vec::new();
        let start = store(&text, &mut diagnostics);
        let moved: Vec<(String, bool)> = diagnostics
            .iter()
            .filter_map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::StartRecord {
                    record,
                    problem: StartProblem::CellMoved { taken },
                } => Some((record.clone(), *taken)),
                _ => None,
            })
            .collect();
        assert_eq!(
            moved,
            [("tile.b".to_owned(), true), ("tile.c".to_owned(), false)]
        );
        let half = diagnostics.iter().any(|diagnostic| {
            matches!(
                &diagnostic.kind,
                DiagnosticKind::StartRecord {
                    problem: StartProblem::HalfCell,
                    ..
                }
            )
        });
        assert!(half, "a col without a row is reported");
        let shown = resolve_start_layout(start.start(), &[]);
        assert_eq!(cells(&shown, 0), [(4, 2), (6, 2), (10, 1), (0, 0)]);
        assert_eq!(
            start.line_texts().join("\n").matches("col = 5").count(),
            1,
            "kept as written"
        );
    }

    #[test]
    fn a_drop_on_a_tile_pushes_it_and_a_page_with_no_room_refuses() {
        let mut text = String::from("[page.p1]\norder = 1\n");
        for index in 0..24 {
            text.push_str(&tile(&format!("t{index}"), "p1", index + 1, ""));
        }
        let start = store(&text, &mut Vec::new());
        let before = resolve_start_layout(start.start(), &[]);
        let refused = LayoutEdit::Place {
            item: address(&before, 0, 0),
            page: 0,
            cell: Some((1, 0)),
        };
        assert_eq!(
            arrange(start.start(), &[], &refused, &mut Counter(0), &[], &|_| {
                None
            }),
            Err(ArrangeRefusal::NoRoom)
        );
        let swap = LayoutEdit::Place {
            item: address(&before, 0, 0),
            page: 0,
            cell: Some((2, 0)),
        };
        let arrangement =
            arrange(start.start(), &[], &swap, &mut Counter(0), &[], &|_| None).expect("room");
        let (after, _) = start
            .with_operations(&arrangement.operations)
            .expect("applies");
        let shown = resolve_start_layout(after.start(), &[]);
        let labels: Vec<String> = shown.pages[0]
            .items
            .iter()
            .take(2)
            .filter_map(|item| item.record().map(str::to_owned))
            .collect();
        assert_eq!(
            labels,
            ["tile.t1", "tile.t0"],
            "the pushed tile took the freed cell"
        );
        assert_eq!(cells(&shown, 0)[..2], [(0, 0), (2, 0)]);
    }
}
