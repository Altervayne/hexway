//! New record ids: eight lower-case hex characters drawn from an injected
//! source, so tests are deterministic. A drawn id is drawn again while it
//! equals the id of any record the file holds (of any class and any health,
//! so a faulty record fixed later never collides with a newer one), any id the
//! undo history still holds (so undoing a removal can always restore its id),
//! or one already drawn for the same step.

// -- Std Imports --
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

// #############
// # Id source #
// #############

/// Where raw id values come from.
pub trait IdSource {
    fn next_value(&mut self) -> u64;
}

/// The running app's source: std's per-process random hasher over a counter.
pub struct SystemIdSource {
    state: RandomState,
    counter: u64,
}

impl SystemIdSource {
    pub fn new() -> SystemIdSource {
        SystemIdSource {
            state: RandomState::new(),
            counter: 0,
        }
    }
}

impl Default for SystemIdSource {
    fn default() -> SystemIdSource {
        SystemIdSource::new()
    }
}

impl IdSource for SystemIdSource {
    fn next_value(&mut self) -> u64 {
        self.counter += 1;
        self.state.hash_one(self.counter)
    }
}

// ##########
// # Drawer #
// ##########

/// Draws the ids of one step, never one that is taken.
pub(in crate::config) struct IdDrawer<'a> {
    source: &'a mut dyn IdSource,
    /// Ids that may not be drawn, lower case.
    taken: Vec<String>,
}

impl<'a> IdDrawer<'a> {
    /// A drawer that avoids the id part of every name in `record_names` and
    /// every id in `held_ids`.
    pub(in crate::config) fn new(
        source: &'a mut dyn IdSource,
        record_names: &[String],
        held_ids: &[String],
    ) -> IdDrawer<'a> {
        let mut taken: Vec<String> = record_names
            .iter()
            .filter_map(|name| id_part(name))
            .collect();
        taken.extend(held_ids.iter().map(|id| id.to_ascii_lowercase()));
        IdDrawer { source, taken }
    }

    /// A fresh id, remembered as taken.
    pub(in crate::config) fn draw(&mut self) -> String {
        loop {
            let id = format!("{:08x}", self.source.next_value() as u32);
            if !self.taken.contains(&id) {
                self.taken.push(id.clone());
                return id;
            }
        }
    }
}

/// The ids a record name carries: the text after the class, and for a step
/// both of its ids.
pub(in crate::config) fn id_part(name: &str) -> Option<String> {
    let (_, rest) = name.split_once('.')?;
    let id = rest.rsplit('.').next().unwrap_or(rest);
    (!id.is_empty()).then(|| id.to_ascii_lowercase())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IdDrawer, IdSource, id_part};

    /// Hands out the values it was given, in order, then counts up.
    struct Scripted(Vec<u64>, u64);

    impl IdSource for Scripted {
        fn next_value(&mut self) -> u64 {
            if self.0.is_empty() {
                self.1 += 1;
                return self.1;
            }
            self.0.remove(0)
        }
    }

    #[test]
    fn a_drawn_id_is_never_a_record_of_any_health_a_held_id_or_drawn_before() {
        let mut source = Scripted(vec![0xAAAA_AAAA, 0xBBBB_BBBB, 0xCCCC_CCCC, 0xCCCC_CCCC], 0);
        let records = ["tile.aaaaaaaa".to_owned(), "routine_step.x.y".to_owned()];
        let held = ["BBBBBBBB".to_owned()];
        let mut drawer = IdDrawer::new(&mut source, &records, &held);
        assert_eq!(drawer.draw(), "cccccccc");
        // The same value again was drawn this step: the next one comes.
        assert_eq!(drawer.draw(), "00000001");
    }

    #[test]
    fn the_id_part_of_a_step_is_its_own_id() {
        assert_eq!(id_part("page.ABC").as_deref(), Some("abc"));
        assert_eq!(id_part("routine_step.r1.s2").as_deref(), Some("s2"));
        assert_eq!(id_part("look"), None);
    }
}
