//! What the Quick ring page holds: a line per slot of the ring as it opens,
//! each with what it shows and opens; what an item can be made of; and the
//! page's own place in it all, kept from one model to the next: the second
//! ring being filled, and the sheet that adds an item.

// -- Crate Imports --
use crate::config::{INNER_SLOTS, RING_SLOTS, RingEdit, RingSpot, RingTarget, SNAP_BUILTINS, TileTarget};
use crate::locale::TextKey;
use crate::ui::RingFace;
use crate::ui::settings::copy;

/// What an item opens, as the page words it and the sheet narrows by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingKind {
    App,
    File,
    Website,
    Command,
    Routine,
    Launcher,
    Hive,
    ScreenTool,
    Action,
    Second,
    /// A kind this build does not know.
    Unknown,
}

/// The kinds the sheet's filter shows, in its order after All.
const FILTER_KINDS: [RingKind; 6] = [
    RingKind::Command,
    RingKind::Routine,
    RingKind::Hive,
    RingKind::ScreenTool,
    RingKind::App,
    RingKind::Action,
];

impl RingKind {
    /// The kind of what `target` opens; no target is one not known.
    pub(crate) fn of(target: Option<&RingTarget>) -> RingKind {
        let tile = match target {
            None => return RingKind::Unknown,
            Some(RingTarget::Hive(_)) => return RingKind::Hive,
            Some(RingTarget::Tile(tile)) => tile,
        };
        match tile {
            TileTarget::App(_) => RingKind::App,
            TileTarget::Path(_) => RingKind::File,
            TileTarget::Url(_) => RingKind::Website,
            TileTarget::Command(_) => RingKind::Command,
            TileTarget::Routine(_) => RingKind::Routine,
            TileTarget::Launcher(_) => RingKind::Launcher,
            TileTarget::Builtin(token) if is_module_action(token) => RingKind::ScreenTool,
            TileTarget::Builtin(_) => RingKind::Action,
        }
    }

    /// Its name, which an item of a kind not known has none of.
    pub(super) fn word(self) -> Option<TextKey> {
        Some(match self {
            RingKind::App => copy::RING_KIND_APP,
            RingKind::File => copy::RING_KIND_FILE,
            RingKind::Website => copy::RING_KIND_WEBSITE,
            RingKind::Command => copy::RING_KIND_COMMAND,
            RingKind::Routine => copy::RING_KIND_ROUTINE,
            RingKind::Launcher => copy::RING_KIND_LAUNCHER,
            RingKind::Hive => copy::RING_KIND_HIVE,
            RingKind::ScreenTool => copy::PAGE_MODULES,
            RingKind::Action => copy::RING_KIND_ACTION,
            RingKind::Second => copy::RING_KIND_SECOND,
            RingKind::Unknown => return None,
        })
    }
}

/// Whether the Hexway action `token` belongs to a module.
fn is_module_action(token: &str) -> bool {
    matches!(token, "snip" | "measure" | "pick_colour" | "clipboard_history") || SNAP_BUILTINS.contains(&token)
}

/// An item of either ring.
#[derive(Clone, Debug, PartialEq)]
pub struct RingLine {
    pub(crate) id: String,
    /// What the ring shows for it.
    pub(crate) face: RingFace,
    pub(crate) kind: RingKind,
    /// The second ring it opens, by slot.
    pub(crate) inner: Vec<Option<RingLine>>,
}

/// Something an item can be made of, and the change that makes it one.
#[derive(Clone, Debug, PartialEq)]
pub struct RingOffer {
    pub(crate) face: RingFace,
    pub(crate) kind: RingKind,
    pub(crate) add: RingEdit,
}

/// The ring as the page shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RingPageModel {
    /// The first ring by slot, as many as it has; none is a free slot.
    pub(crate) lines: Vec<Option<RingLine>>,
    /// What an item can be made of, known only while the sheet is open.
    pub(crate) offers: Vec<RingOffer>,
    pub(in crate::ui) view: RingPageView,
}

/// Where the person is on the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct RingPageView {
    /// The item whose second ring the card shows; none is the first ring.
    pub(super) inside: Option<String>,
    pub(super) sheet: Option<RingSheet>,
    /// The next layout scrolls the line the focus is on into view.
    pub(super) reveal: bool,
    /// The slot the person is on, whose item the strip acts on.
    pub(super) chosen: Option<usize>,
    /// The strip offers each second ring to move the chosen item into.
    pub(super) moving: bool,
}

/// The sheet that adds an item, while it is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct RingSheet {
    /// The filter's chosen option, All first.
    pub(super) filter: usize,
    pub(super) scroll: f32,
    /// How far the list goes, as last drawn.
    pub(super) limit: f32,
    /// How tall the list shows, as last drawn; none before the first frame.
    pub(super) shown: f32,
    /// The list came, and the focus went to its first offer.
    pub(super) filled: bool,
    /// The next frame scrolls the offer the focus is on into view.
    pub(super) reveal: bool,
    /// Where the pick goes; the first free slot unless one was asked for.
    pub(super) spot: RingSpot,
    /// The name typed for a second ring, while its field shows.
    pub(super) naming: Option<String>,
}

impl RingPageModel {
    pub(crate) fn new(lines: Vec<Option<RingLine>>, offers: Vec<RingOffer>) -> RingPageModel {
        RingPageModel { lines, offers, view: RingPageView::default() }
    }

    /// The item whose second ring the card shows, by its place.
    pub(super) fn inside(&self) -> Option<(usize, &RingLine)> {
        let id = self.view.inside.as_ref()?;
        let held = self.lines.iter().enumerate().filter_map(|(at, line)| Some((at, line.as_ref()?)));
        held.into_iter().find(|(_, line)| line.id == *id && line.kind == RingKind::Second)
    }

    /// The lines of the ring the card shows.
    pub(super) fn shown(&self) -> &[Option<RingLine>] {
        self.inside().map_or(&self.lines, |(_, line)| &line.inner)
    }

    /// The item on line `at` of the card.
    pub(super) fn line(&self, at: usize) -> Option<&RingLine> {
        self.shown().get(at)?.as_ref()
    }

    /// How many items the ring shown holds, and how many it can.
    pub(super) fn count(&self) -> (usize, usize) {
        let most = if self.inside().is_some() { INNER_SLOTS } else { RING_SLOTS };
        (self.shown().iter().flatten().count(), usize::from(most))
    }

    pub(super) fn is_full(&self) -> bool {
        let (held, most) = self.count();
        held >= most
    }

    /// The place the next item takes: the first free slot.
    pub(super) fn next_free(&self) -> usize {
        let shown = self.shown();
        shown.iter().position(Option::is_none).unwrap_or(shown.len())
    }

    /// How many slots the card shows: a ring with none shows one to fill.
    pub(super) fn places(&self) -> usize {
        self.shown().len().max(1)
    }

    /// The item on the chosen slot, with that slot.
    pub(super) fn chosen(&self) -> Option<(usize, &RingLine)> {
        let at = self.view.chosen?;
        Some((at, self.line(at)?))
    }

    /// Whether the sheet's pick replaces an item, which a full ring takes.
    fn replaces(&self) -> bool {
        let spot = self.view.sheet.as_ref().map(|sheet| sheet.spot);
        matches!(spot, Some(RingSpot::Slot(slot)) if self.line(usize::from(slot) - 1).is_some())
    }

    /// The second rings of the first ring, by slot.
    pub(super) fn seconds(&self) -> impl Iterator<Item = (usize, &RingLine)> {
        let held = self.lines.iter().enumerate().filter_map(|(at, line)| Some((at, line.as_ref()?)));
        held.filter(|(_, line)| line.kind == RingKind::Second)
    }

    /// The first ring holds nothing, and says how to start.
    pub(super) fn is_first_use(&self) -> bool {
        self.lines.is_empty()
    }

    /// What the sheet lists under its filter, each by its place in `offers`.
    pub(super) fn offered(&self) -> Vec<usize> {
        self.offered_of(&self.offers)
    }

    /// What the filter keeps of `offers`, each by its place in them.
    pub(super) fn offered_of(&self, offers: &[RingOffer]) -> Vec<usize> {
        let filter = self.view.sheet.as_ref().map_or(0, |sheet| sheet.filter);
        let kind = filter.checked_sub(1).and_then(|at| FILTER_KINDS.get(at));
        let kept = |offer: &RingOffer| kind.is_none_or(|kind| offer.kind == *kind);
        (0..offers.len()).filter(|at| kept(&offers[*at])).collect()
    }

    /// Take where the person was over a fresh model: out of a second ring
    /// that is gone, and out of the sheet when the ring filled up.
    pub(in crate::ui) fn keep_view(&mut self, view: RingPageView) {
        let was_inside = view.inside.is_some();
        self.view = view;
        if was_inside && self.inside().is_none() {
            self.view = RingPageView::default();
        }
        if self.is_full() && !self.replaces() {
            self.view.sheet = None;
        }
        self.view.chosen = self.view.chosen.filter(|at| *at < self.places());
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FILTER_KINDS, RingKind};
    use crate::config::{RingTarget, SNAP_BUILTINS, TileTarget};
    use crate::ui::settings::copy;

    #[test]
    fn every_filter_after_all_keeps_one_kind() {
        assert_eq!(FILTER_KINDS.len() + 1, copy::RING_FILTERS.len());
        assert_eq!(copy::RING_FILTERS[3], copy::PAGE_HIVES);
        assert_eq!(FILTER_KINDS[2], RingKind::Hive);
        assert_eq!((copy::RING_FILTERS[4], FILTER_KINDS[3]), (copy::PAGE_MODULES, RingKind::ScreenTool));
    }

    #[test]
    fn the_screen_tools_are_told_from_the_other_actions() {
        let kind = |token: &str| RingKind::of(Some(&RingTarget::Tile(TileTarget::Builtin(token.to_owned()))));
        for token in SNAP_BUILTINS.into_iter().chain(["snip", "measure", "pick_colour", "clipboard_history"]) {
            assert_eq!(kind(token), RingKind::ScreenTool, "{token}");
        }
        assert_eq!(kind("lock"), RingKind::Action);
        assert_eq!(RingKind::of(None).word(), None);
    }
}
