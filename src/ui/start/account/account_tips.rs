//! Start's tips, in the bar's hover card look and drawn in Start's own
//! layer, so no window of its own ever shows or takes the focus: the whole
//! name under a name the side panel's head trims, an icon's name, a trimmed
//! item's whole name, a quick command's line, the reason an item is off, the
//! module a tile waits for,
//! and what Gear and Power are. A tip shows after the hover card's rest
//! while the pointer stays, at once while a side panel control has the
//! keyboard's focus, and goes with any press, menu or field.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::locale::TextKey;
use crate::render::LogicalRect;
use crate::ui::copy::HEXWAY_SETTINGS;
use crate::ui::hover_card::{CARD_MARGIN, CardContent, HoverCardLayout};
use crate::ui::start::{Start, Target};

/// How long the pointer rests before a tip shows: the bar's card's rest.
const TIP_REST: Duration = Duration::from_millis(400);
/// The gap between a tip and what it is about.
const TIP_GAP: f32 = 8.0;
/// What Power's tip calls it: Windows' own word for its power button.
const POWER_TIP: TextKey = TextKey::new("start.side.power");

/// A tip on its way, or showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) struct Tip {
    pub(in crate::ui::start) target: Target,
    pub(in crate::ui::start) shows_at: Instant,
}

impl Start {
    /// What the pointer rests on wants a tip: start its rest, or drop one it
    /// left.
    pub(in crate::ui::start) fn follow_tip(&mut self, now: Instant) {
        let wanted = self.hover.filter(|target| self.tip_lines(*target).is_some());
        let kept = self.account.tip.filter(|tip| Some(tip.target) == wanted);
        self.account.tip = kept.or_else(|| {
            wanted.map(|target| Tip {
                target,
                shows_at: now + TIP_REST,
            })
        });
    }

    /// The target whose tip shows at `now`: one the pointer rested on long
    /// enough, or an off chip with the keyboard's focus.
    pub(in crate::ui::start) fn tip_shown(&self, now: Instant) -> Option<Target> {
        let menu = self.arrange.menu.is_some() || self.power_menu_open;
        if menu || self.arrange.name.is_some() || self.picker.open.is_some() || self.pressed.is_some() {
            return None;
        }
        let rested = self.account.tip.filter(|tip| now >= tip.shows_at).map(|tip| tip.target);
        let focused = self.focus.filter(|target| {
            matches!(target, Target::SideItem(_) | Target::SideIcon(..) | Target::Gear | Target::Power)
        });
        rested.or(focused).filter(|target| self.tip_lines(*target).is_some())
    }

    /// When the tip on its way shows, while it has not.
    pub(in crate::ui::start) fn tip_deadline(&self) -> Option<Instant> {
        self.account.tip.map(|tip| tip.shows_at).filter(|at| Instant::now() < *at)
    }

    /// What a tip over `target` says, when it has one.
    fn tip_lines(&self, target: Target) -> Option<Vec<String>> {
        match target {
            Target::Account if self.account.name_trimmed => {
                let name = self.account.view.name.clone()?;
                Some(vec![name])
            }
            Target::SideItem(_) | Target::SideIcon(..) => self.side_tip_lines(target),
            Target::Tile(_) | Target::Inner(..) | Target::FolderItem(_) => self.tile_tip(target),
            Target::Visiting(index) => Some(vec![self.visiting_tip(index)?]),
            Target::Gear => Some(vec![self.text(HEXWAY_SETTINGS).to_owned()]),
            Target::Power => Some(vec![self.text(POWER_TIP).to_owned()]),
            Target::MoreTabs(_) => Some(vec![self.text(crate::ui::start::start_copy::MORE_TABS).to_owned()]),
            _ => None,
        }
    }

    /// The tip showing now, laid out with `measure`, and where its panel
    /// sits: over the foot line's controls, under anything else.
    pub(in crate::ui::start) fn tip_layout(
        &self,
        measure: &dyn Fn(&str, crate::render::TextStyle) -> f32,
    ) -> Option<(HoverCardLayout, LogicalRect)> {
        let target = self.tip_shown(Instant::now())?;
        let lines = self.tip_lines(target)?;
        let layout = CardContent { title: None, lines }.layout(measure, 0.0);
        let under = self.hits.iter().find(|(_, hit)| *hit == target)?.0;
        let size = layout.size;
        let top = match target {
            Target::Gear | Target::Power => under.top - TIP_GAP - size.height,
            Target::Account if self.foot_account() => under.top - TIP_GAP - size.height,
            _ => under.bottom + TIP_GAP,
        };
        let left = under.left.min(self.size.width - CARD_MARGIN - size.width).max(CARD_MARGIN);
        let panel = LogicalRect {
            left,
            top: top.max(CARD_MARGIN),
            right: left + size.width,
            bottom: top.max(CARD_MARGIN) + size.height,
        };
        Some((layout, panel))
    }
}
