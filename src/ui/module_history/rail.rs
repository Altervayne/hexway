//! The filters the rail shows: every one but those of a module that is not
//! added, whose entries the list leaves out. "All" always shows.

// -- Crate Imports --
use super::model::HistoryFilter;
use crate::config::{Module, ModuleSet};

/// The module whose entries `filter` lists; none for "All".
fn module_of(filter: HistoryFilter) -> Option<Module> {
    match filter {
        HistoryFilter::All => None,
        HistoryFilter::Screenshots | HistoryFilter::Recordings | HistoryFilter::Text => Some(Module::Hexsnap),
        HistoryFilter::Colours | HistoryFilter::Favourites => Some(Module::Hexpick),
        HistoryFilter::Measures => Some(Module::Hexspan),
    }
}

/// The rail's rows, top to bottom, while `not_added` are not.
pub(in crate::ui) fn rail_without(not_added: ModuleSet) -> impl Iterator<Item = HistoryFilter> {
    HistoryFilter::RAIL.into_iter().filter(move |filter| module_of(*filter).is_none_or(|module| !not_added.has(module)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::rail_without;
    use crate::config::{Module, ModuleSet};
    use crate::ui::module_history::model::HistoryFilter;

    #[test]
    fn the_rail_keeps_its_order_without_the_filters_of_a_module_not_added() {
        let rail = |missing: ModuleSet| rail_without(missing).collect::<Vec<_>>();
        assert_eq!(rail(ModuleSet::NONE), HistoryFilter::RAIL);
        let colours_and_measures = [HistoryFilter::All, HistoryFilter::Colours, HistoryFilter::Favourites, HistoryFilter::Measures];
        assert_eq!(rail(ModuleSet::NONE.with(Module::Hexsnap)), colours_and_measures);
        assert!(!rail(ModuleSet::NONE.with(Module::Hexpick)).contains(&HistoryFilter::Favourites));
        assert_eq!(rail(ModuleSet::NONE.with(Module::Hexspan)), HistoryFilter::RAIL[..6]);
        assert_eq!(rail(ModuleSet::ALL), [HistoryFilter::All]);
    }
}
