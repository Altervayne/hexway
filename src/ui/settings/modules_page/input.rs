//! What the cards answer, and the way to one from elsewhere.

// -- Crate Imports --
use super::{CardsView, ModulesBlock};
use crate::config::Module;
use crate::ui::settings::SettingsView;
use crate::ui::settings::layout::Block;
use crate::ui::settings::outcome::SettingsOutcome;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rail_items::reveal;
use crate::ui::settings::target::Target;

impl SettingsView {
    /// A card's button: the settings of a module added, else how to add it,
    /// opened in the card or closed.
    pub(in crate::ui::settings) fn module_button(&mut self, module: Module) -> SettingsOutcome {
        if self.model.modules.added.has(module) {
            let page = Page::of_module(module);
            return page.and_then(|page| self.navigation_activate(Target::Nav(page))).unwrap_or(SettingsOutcome::unchanged());
        }
        let view = &mut self.model.modules.view;
        let opens = view.open != Some(module);
        view.open = opens.then_some(module);
        view.reveal = opens.then_some(module);
        SettingsOutcome::redraw(true)
    }

    /// Go to `module`'s card, in view and ringed, the focus on its button.
    pub fn show_module_card(&mut self, module: Module) -> SettingsOutcome {
        let released = self.navigate(Page::Modules, Some(Target::ModuleButton(module)));
        self.model.modules.view = CardsView { open: None, pointed: Some(module), reveal: Some(module) };
        released.unwrap_or(SettingsOutcome::redraw(true))
    }

    /// Scroll no further than the card asked for needs to show whole, once
    /// laid out, so its button stays near the pointer.
    pub(in crate::ui::settings) fn reveal_module_card(&mut self) {
        let Some(module) = self.model.modules.view.reveal.take() else {
            return;
        };
        let card = self.layout.blocks.iter().find_map(|block| match block {
            Block::Modules(ModulesBlock::Card(card)) if card.module == module => Some(card.bounds),
            _ => None,
        });
        if let Some(bounds) = card {
            self.scroll = reveal(self.scroll, bounds, (0.0, self.regions().viewport.height()));
        }
    }
}
