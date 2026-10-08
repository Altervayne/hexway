//! Pinning to the bar and unpinning, as store operations: a pin is a new
//! `[pin.<id>]` record at the end of the order, holding its target (and the
//! program an `app:` pin falls back to); unpinning removes the record and
//! renumbers the rest, so the order stays 1 to n. Pinning never touches trust.

// -- Crate Imports --
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, IdSource, TileTarget};

/// The operations that pin `target` to the end of the bar, or `None` when a
/// pin of that target is already shown.
pub fn pin_to_bar(
    store: &SettingsStore,
    target: &TileTarget,
    target_path: Option<&str>,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Option<Vec<StoreOperation>> {
    if !matches!(target, TileTarget::App(_) | TileTarget::Path(_)) {
        return None;
    }
    let text = target.to_text();
    if store
        .pins()
        .iter()
        .any(|pin| pin.target.to_text().eq_ignore_ascii_case(&text))
    {
        return None;
    }
    let id = IdDrawer::new(source, store.start().span_names(), held_ids).draw();
    let mut lines = vec![
        format!("[pin.{id}]"),
        format!("order = {}", store.pins().len() + 1),
        format!("target = {text}"),
    ];
    if let (TileTarget::App(_), Some(path)) = (target, target_path) {
        lines.push(format!("target_path = {path}"));
    }
    Some(vec![StoreOperation::InsertRecord {
        section: format!("pin.{id}"),
        lines,
        after: None,
    }])
}

/// The operations that unpin the pin `id` and renumber the others.
pub fn unpin_from_bar(store: &SettingsStore, id: &str) -> Vec<StoreOperation> {
    let mut operations = vec![StoreOperation::RemoveRecord {
        section: format!("pin.{id}"),
    }];
    let kept = store.pins().iter().filter(|pin| pin.id != id);
    for (index, pin) in kept.enumerate() {
        operations.push(StoreOperation::SetKey {
            section: pin.record_name(),
            key: "order".to_owned(),
            value: (index + 1).to_string(),
        });
    }
    operations
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{pin_to_bar, unpin_from_bar};
    use crate::config::start::IdSource;
    use crate::config::{StoreOperation, TileTarget, store_from_text};

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    #[test]
    fn a_pin_goes_last_and_a_target_already_pinned_is_not_pinned_twice() {
        let store = store_from_text("[pin.a]\norder = 1\ntarget = app:Calc!App\n");
        let target = TileTarget::Path("C:\\Tools\\x.exe".to_owned());
        let operations = pin_to_bar(&store, &target, None, &mut Counting(0), &[]).expect("pinned");
        let (next, _) = store.with_operations(&operations).expect("applies");
        let ids: Vec<&str> = next.pins().iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0], "a");
        let again = TileTarget::App("CALC!app".to_owned());
        assert!(pin_to_bar(&store, &again, None, &mut Counting(0), &[]).is_none());
    }

    #[test]
    fn unpinning_removes_the_record_and_renumbers_the_rest() {
        let store = store_from_text(
            "[pin.a]\norder = 1\ntarget = path:C:\\a.exe\n[pin.b]\norder = 2\ntarget = path:C:\\b.exe\n\
             [pin.c]\norder = 3\ntarget = path:C:\\c.exe\n",
        );
        let operations = unpin_from_bar(&store, "a");
        let order = |section: &str, value: &str| StoreOperation::SetKey {
            section: section.to_owned(),
            key: "order".to_owned(),
            value: value.to_owned(),
        };
        assert_eq!(
            operations,
            [
                StoreOperation::RemoveRecord {
                    section: "pin.a".to_owned()
                },
                order("pin.b", "1"),
                order("pin.c", "2"),
            ]
        );
        let (next, _) = store.with_operations(&operations).expect("applies");
        let pins: Vec<&str> = next.pins().iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(pins, ["b", "c"]);
        let lines = next.line_texts();
        let order_of = |header: &str| {
            let at = lines.iter().position(|line| line == header).expect("kept");
            lines[at + 1].clone()
        };
        assert_eq!(order_of("[pin.b]"), "order = 1");
        assert_eq!(order_of("[pin.c]"), "order = 2");
        assert!(!lines.iter().any(|line| line == "[pin.a]"));
    }
}
