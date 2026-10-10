//! "Start empty instead": one unnamed, empty page, so Start's first tiles no
//! longer show. Only while Start has no layout of its own; otherwise nothing.

// -- Crate Imports --
use super::record_id::{IdDrawer, IdSource};
use crate::config::settings::{SettingsStore, StoreOperation};

/// The operation giving Start one empty page, or `None` when Start already
/// has a layout of its own.
pub fn empty_start_page(
    store: &SettingsStore,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Option<StoreOperation> {
    if store.start().has_layout {
        return None;
    }
    let id = IdDrawer::new(source, store.start().span_names(), held_ids).draw();
    let section = format!("page.{id}");
    Some(StoreOperation::InsertRecord {
        lines: vec![format!("[{section}]"), "order = 1".to_owned()],
        section,
        after: None,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::empty_start_page;
    use crate::config::start::IdSource;
    use crate::config::{resolve_start_layout, store_from_text};

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    #[test]
    fn an_empty_page_replaces_the_first_tiles_and_a_layout_is_left_alone() {
        let store = store_from_text("");
        let seeded = resolve_start_layout(store.start(), &[]);
        assert!(!seeded.pages[0].items.is_empty(), "the first tiles show");
        let operation = empty_start_page(&store, &mut Counting(0), &[]).expect("a page");
        let (after, _) = store.with_operations(&[operation]).expect("it applies");
        let emptied = resolve_start_layout(after.start(), &[]);
        assert_eq!(emptied.pages.len(), 1);
        assert!(emptied.pages[0].items.is_empty());
        assert!(empty_start_page(&after, &mut Counting(0), &[]).is_none());
    }
}
