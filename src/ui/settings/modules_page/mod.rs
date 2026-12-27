//! The Modules page's cards: one per module, in Setup's order whatever is
//! added, each with a picture of what it does, its logo and name, what it is
//! for, and whether it is added. An added module's card leads to its settings;
//! another's opens how to add it, in the card. A search result, a shortcut or
//! a line about a module not added leads to its card, in view and ringed.

// Submodules.
mod card_draw;
#[cfg(test)]
mod card_tests;
mod input;
mod layout;
mod pictures;

pub(in crate::ui) use layout::{ModulesBlock, lay_out_cards};
pub(super) use card_draw::draw_missing_mark;
pub(super) use pictures::draw_module_picture;

// -- Crate Imports --
use crate::config::Module;

/// Every module, in the cards' order.
pub(super) const MODULES: [Module; 4] = [Module::Hexpick, Module::Hexsnap, Module::Hexspan, Module::Hexboard];

/// What the window holds of the cards, until the page changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct CardsView {
    /// The module whose card says how to add it.
    pub(super) open: Option<Module>,
    /// The module whose card something led to.
    pub(super) pointed: Option<Module>,
    /// The card to scroll into view at the next layout.
    pub(super) reveal: Option<Module>,
}
