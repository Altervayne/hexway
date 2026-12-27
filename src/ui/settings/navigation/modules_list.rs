//! The rail's list under Modules: the pages of the modules added, in Setup's
//! order. It shows as the person last left it, and while one of its pages is
//! shown, unless they closed it on that page; a visit never changes what is
//! remembered. The chevron on Modules opens and closes it, and Right and Left
//! on the row do the same. While the page shown is not listed, Modules
//! carries the mark in its place.

// -- Crate Imports --
use crate::config::{Module, ModuleSet};
use crate::ui::settings::SettingsView;
use crate::ui::settings::modules_page::CardsView;
use crate::locale::TextKey;
use crate::ui::copy::SHOW_ITS_CARD;
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rail_items::{RailItem, rail_items};
use crate::ui::settings::target::Target;

/// What the window knows of the modules: which are added, and whether the
/// person last left their list in the rail closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModulesModel {
    pub added: ModuleSet,
    pub list_closed: bool,
    /// The install's record cannot be read, so what is added is a guess.
    pub unread: bool,
    pub(in crate::ui) view: CardsView,
}

impl ModulesModel {
    pub fn new(added: ModuleSet, list_closed: bool, unread: bool) -> ModulesModel {
        ModulesModel { added, list_closed, unread, view: CardsView::default() }
    }

    /// The module whose page `page` is, when it is not added and has none.
    pub(in crate::ui) fn missing(&self, page: Page) -> Option<Module> {
        page.module().filter(|module| !self.added.has(*module))
    }

    /// What a link to `page` says: a module not added has only its card.
    pub(in crate::ui) fn link_name(&self, page: Page) -> TextKey {
        self.missing(page).map_or(page.name(), |_| SHOW_ITS_CARD)
    }
}

impl SettingsView {
    /// The rail's list as it shows now.
    pub(in crate::ui) fn listed_pages(&self) -> Vec<RailItem> {
        rail_items(&self.rail_pages(), self.model.modules.added, self.modules_list_open())
    }

    /// Whether the modules' pages show under Modules.
    fn modules_list_open(&self) -> bool {
        let visiting = self.page.module().is_some() && !self.search_shown() && !self.list_closed_here;
        !self.model.modules.list_closed || visiting
    }

    /// The row of `items` the page shown is at: its own, its parent's while
    /// the list leaves it out.
    pub(in crate::ui) fn rail_place(&self, items: &[RailItem]) -> Page {
        let listed = self.page == Page::About || items.iter().any(|item| item.page == self.page);
        if listed { self.page } else { self.page.parent().unwrap_or(self.page) }
    }

    /// The page the rail marks, none while a search runs.
    pub(in crate::ui) fn marked_page(&self, items: &[RailItem]) -> Option<Page> {
        (!self.search_shown()).then(|| self.rail_place(items))
    }

    fn search_shown(&self) -> bool {
        !self.search.text().trim().is_empty()
    }

    /// The chevron: open the list or close it, remembered.
    pub(in crate::ui) fn toggle_modules_list(&mut self) -> SettingsOutcome {
        let close = self.modules_list_open();
        self.model.modules.list_closed = close;
        self.list_closed_here = close;
        self.rail_reveal = true;
        // The focus stays on the row that carries the mark.
        if matches!(self.focus, Some(Target::Nav(_))) {
            self.focus = Some(Target::Nav(self.rail_place(&self.listed_pages())));
        }
        SettingsOutcome::action(SettingsAction::KeepModulesList { closed: close })
    }

    /// Right or Left on the rail: on Modules, Right opens the list, then goes
    /// to its first page, and Left closes it; on one of its pages, Left goes
    /// to Modules.
    pub(in crate::ui) fn rail_side_key(&mut self, right: bool) -> SettingsOutcome {
        let items = self.listed_pages();
        let place = self.rail_place(&items);
        let on_modules = place == Page::Modules || matches!(self.focus, Some(Target::Fold(_)));
        let open = items.iter().find_map(|item| item.fold);
        match (on_modules, right, open) {
            (true, true, Some(false)) | (true, false, Some(true)) => self.toggle_modules_list(),
            (true, true, Some(true)) => {
                let first = items.iter().find(|item| item.page.module().is_some());
                first.map_or(SettingsOutcome::unchanged(), |item| self.walk_to(item.page))
            }
            (false, false, _) if place.module().is_some() => self.walk_to(Page::Modules),
            _ => SettingsOutcome::unchanged(),
        }
    }
}
