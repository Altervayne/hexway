//! Where the cards sit: the line that opens the page, before it the one that
//! says the install's record cannot be read, then as many cards across as fit.
//! The cards of a line share one height, their feet on one line but for the
//! card that says how to add its module, whose words go under its foot.

// -- Crate Imports --
use super::MODULES;
use crate::config::Module;
use crate::locale::TextKey;
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::settings::copy;
use crate::ui::settings::layout::{Block, ContentLayout, LayoutInput, rect};

/// The narrowest a card may be, and the gap round it.
const CARD_LEAST: f32 = 280.0;
const GAP: f32 = 12.0;
/// The room between a card's sides and its words, and its picture.
pub(super) const PADDING: f32 = 13.0;
pub(super) const PICTURE_PADDING: f32 = 9.0;
pub(super) const PICTURE: f32 = 112.0;
/// The logo and the name, under the picture.
pub(super) const HEAD_TOP: f32 = PICTURE_PADDING + PICTURE + 10.0;
pub(super) const HEAD: f32 = 24.0;
pub(super) const WHAT_TOP: f32 = HEAD_TOP + HEAD + 6.0;
const FOOT_GAP: f32 = 10.0;
const FOOT: f32 = 32.0;
/// From the foot to the words under it, the rule halfway.
pub(super) const HOW_GAP: f32 = 21.0;
pub(super) const LINE: f32 = 16.0;
/// Where a line's words begin past its mark.
pub(super) const MARK_ROOM: f32 = 22.0;

/// One module's card.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct ModuleCard {
    pub(in crate::ui) module: Module,
    pub(in crate::ui) bounds: LogicalRect,
    pub(super) what: Vec<String>,
    /// How to add it, while the card says so.
    pub(super) how: Vec<String>,
    pub(super) added: bool,
    pub(super) pointed: bool,
}

impl ModuleCard {
    /// Its foot: the state and the button.
    pub(super) fn foot(&self) -> LogicalRect {
        let bottom = self.bounds.bottom - PADDING - under_foot(&self.how);
        let (left, right) = (self.bounds.left + PADDING, self.bounds.right - PADDING);
        rect(left, bottom - FOOT, right, bottom)
    }
}

/// A piece of the page that is not a row.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) enum ModulesBlock {
    /// A line across the page, after a mark when it says something is wrong.
    Line { bounds: LogicalRect, lines: Vec<String>, marked: bool },
    Card(ModuleCard),
}

impl ModulesBlock {
    pub(in crate::ui) fn bounds(&self) -> LogicalRect {
        match self {
            ModulesBlock::Line { bounds, .. } => *bounds,
            ModulesBlock::Card(card) => card.bounds,
        }
    }
}

fn under_foot(how: &[String]) -> f32 {
    if how.is_empty() { 0.0 } else { HOW_GAP + how.len() as f32 * LINE }
}

/// What a module is for, in a line. Setup's page says the first three too.
const fn what_of(module: Module) -> TextKey {
    match module {
        Module::Hexpick => copy::WHAT_HEXPICK,
        Module::Hexsnap => copy::WHAT_HEXSNAP,
        Module::Hexspan => copy::WHAT_HEXSPAN,
        Module::Hexboard => copy::WHAT_HEXBOARD,
    }
}

/// The page's lines and cards from `top` down. Returns their bottom.
pub(in crate::ui) fn lay_out_cards(layout: &mut ContentLayout, input: &LayoutInput<'_>, top: f32) -> f32 {
    let modules = &input.model.modules;
    let mut y = top;
    if modules.unread {
        y = lay_out_line(layout, input, (copy::MODULES_UNREAD, true), y);
    }
    y = lay_out_line(layout, input, (copy::MODULES_LEAD, false), y);
    let across = (((input.column_width + GAP) / (CARD_LEAST + GAP)).floor() as usize).clamp(1, MODULES.len());
    let width = (input.column_width - GAP * (across - 1) as f32) / across as f32;
    let words = |text: &str| wrap(&|text: &str| (input.measure)(text, TextStyle::Caption), text, width - PADDING * 2.0);
    for line in MODULES.chunks(across) {
        let mut cards: Vec<ModuleCard> = Vec::new();
        for (index, &module) in line.iter().enumerate() {
            let added = modules.added.has(module);
            let open = !added && modules.view.open == Some(module);
            let left = input.column_left + index as f32 * (width + GAP);
            cards.push(ModuleCard {
                module,
                bounds: rect(left, y, left + width, y),
                what: words(input.catalog.text(what_of(module))),
                how: if open { words(&input.catalog.fill(copy::MODULE_STEPS, [module.name()])) } else { Vec::new() },
                added,
                pointed: modules.view.pointed == Some(module),
            });
        }
        let height = |card: &ModuleCard| {
            WHAT_TOP + card.what.len() as f32 * LINE + FOOT_GAP + FOOT + under_foot(&card.how) + PADDING
        };
        let tallest = cards.iter().map(height).fold(0.0, f32::max);
        for mut card in cards {
            card.bounds.bottom = y + tallest;
            layout.blocks.push(Block::Modules(ModulesBlock::Card(card)));
        }
        y += tallest + GAP;
    }
    y - GAP
}

/// A line of the page at `top`. Returns where what follows it begins.
fn lay_out_line(layout: &mut ContentLayout, input: &LayoutInput<'_>, (words, marked): (TextKey, bool), top: f32) -> f32 {
    let room = input.column_width - if marked { MARK_ROOM } else { 0.0 };
    let lines = wrap(&|text: &str| (input.measure)(text, TextStyle::Caption), input.catalog.text(words), room);
    let bounds = rect(input.column_left, top, input.column_left + input.column_width, top + lines.len() as f32 * LINE);
    layout.blocks.push(Block::Modules(ModulesBlock::Line { bounds, lines, marked }));
    bounds.bottom + GAP
}
