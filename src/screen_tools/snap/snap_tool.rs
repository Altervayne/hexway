//! Hexsnap's tool over one session: the kind (photo or video) and the mode,
//! what is lit or drawn, and what a gesture takes. Region lights the
//! innermost of smart selection's levels and steps out from it
//! (`box_steps`); a click takes what is lit, a drag draws an area whose
//! sides snap (Ctrl held keeps them where the hand puts them, and Space held
//! moves the whole area), and a photo is taken on release. A corner dropped
//! by Space is drawn from exactly, for the arrows to finish (`snap_keys`).
//! Window, Screen and All screens light one window, one screen or every
//! screen. A photo of Text hands its area to recognition; a video holds its
//! area, which its handles and the arrows change (`held_area`) until Record
//! takes it with the pre-record bar's choices (`pre_record`).

// -- Crate Imports --
use super::super::session::frame_set::{VirtualPoint, VirtualRect};
use super::super::session::session_state::Intent;
use super::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer, SnapStage};
use super::box_steps::LitLevel;
use super::held_area::Gripped;
use super::pre_record::PreRecord;
use super::selection::{Selection, Taken, drawn, is_empty, rect_between, union, whole};
use super::smart_area::{FoundElements, Levels};
use super::window_hits::{intersection, window_at};
use super::window_snap::{snap_area, snap_reach};

/// A drag drawing an area: its first corner, moved along while Space is
/// held, and where the pointer last was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Drag {
    from: VirtualPoint,
    last: VirtualPoint,
}

/// Hexsnap's state over one session.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapTool {
    pub(super) kind: SnapKind,
    pub(super) mode: SnapMode,
    offer: SnapOffer,
    /// Which of the levels is lit, and how it came to be.
    pub(super) lit: LitLevel,
    pub(super) levels: Option<Levels>,
    pub(super) shown: Option<Selection>,
    pub(super) drag: Option<Drag>,
    pub(super) anchor: Option<VirtualPoint>,
    /// A video's area is held.
    pub(super) held: bool,
    pub(super) pointer: Option<VirtualPoint>,
    pub(super) delay: u8,
    pub(super) menu: bool,
    /// What UI Automation last found under the pointer.
    pub(super) found: Option<FoundElements>,
    /// A held area being dragged by a handle or whole.
    pub(super) grip: Option<Gripped>,
    pub(super) pre: PreRecord,
    /// The digits typed in the countdown menu's field, while it is open.
    pub(super) countdown_edit: Option<super::pre_record::TypedSeconds>,
}

impl SnapTool {
    /// The tool for a session with `offer`, opening in `kind` and `mode`;
    /// Video with no recorder opens Photo, and a mode the kind lacks, or Text
    /// with no recognition, opens Region. `delay` is what the Delay button
    /// shows.
    pub fn new(kind: SnapKind, mode: SnapMode, offer: SnapOffer, delay: u8) -> SnapTool {
        let kind = if offer.video { kind } else { SnapKind::Photo };
        let mut tool = SnapTool {
            kind,
            mode,
            offer,
            lit: LitLevel::default(),
            levels: None,
            shown: None,
            drag: None,
            anchor: None,
            held: false,
            pointer: None,
            delay,
            menu: false,
            found: None,
            grip: None,
            pre: PreRecord::default(),
            countdown_edit: None,
        };
        if !tool.can_choose(mode) {
            tool.mode = SnapMode::Region;
        }
        tool
    }

    pub fn kind(&self) -> SnapKind {
        self.kind
    }

    pub fn mode(&self) -> SnapMode {
        self.mode
    }

    pub fn shown(&self) -> Option<&Selection> {
        self.shown.as_ref()
    }

    pub fn pointer(&self) -> Option<VirtualPoint> {
        self.pointer
    }

    pub fn anchor(&self) -> Option<VirtualPoint> {
        self.anchor
    }

    /// Whether a video's area is held.
    pub fn held(&self) -> bool {
        self.held
    }

    /// The delay the Delay button shows, in seconds.
    pub fn delay(&self) -> u8 {
        self.delay
    }

    pub fn menu_open(&self) -> bool {
        self.menu
    }

    #[cfg(test)]
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The modes of the kind, in the bar's order: All screens only with two
    /// or more screens, Text only in Photo.
    pub fn modes(&self) -> Vec<SnapMode> {
        let mut modes = vec![SnapMode::Region, SnapMode::Window, SnapMode::Screen];
        if self.kind == SnapKind::Photo {
            modes.extend((self.offer.screens >= 2).then_some(SnapMode::AllScreens));
            modes.push(SnapMode::Text);
        }
        modes
    }

    /// Whether `mode` is in the kind's list and can be taken now.
    pub fn can_choose(&self, mode: SnapMode) -> bool {
        self.modes().contains(&mode) && (mode != SnapMode::Text || self.offer.text)
    }

    /// Whether `kind` can be taken now: Video only with a recorder.
    pub fn can_take(&self, kind: SnapKind) -> bool {
        kind == SnapKind::Photo || self.offer.video
    }

    /// Where the overlay stands, for its hint list.
    pub fn stage(&self) -> SnapStage {
        let element = self.shown.as_ref().is_some_and(|shown| matches!(shown.taken, Taken::Element(_)));
        match self.mode {
            _ if self.held => SnapStage::Held,
            SnapMode::Text => SnapStage::TextMode,
            _ if self.drag.is_some() => SnapStage::Drawing,
            _ if self.anchor.is_some() => SnapStage::Anchored,
            SnapMode::Window => SnapStage::WindowMode,
            SnapMode::Screen => SnapStage::ScreenMode,
            SnapMode::AllScreens => SnapStage::AllScreensMode,
            SnapMode::Region if self.can_step() && element => SnapStage::AimElement,
            SnapMode::Region if self.can_step() => SnapStage::AimWindow,
            SnapMode::Region => SnapStage::AimQuiet,
        }
    }

    /// Fold one of the session's intents in, with the keys held then.
    pub fn on_intent<Pixels: AsRef<[u8]>>(&mut self, intent: Intent, held: Held, desk: Desk<'_, Pixels>) -> SnapAction {
        if let Some(action) = self.on_held(intent, desk) {
            return action;
        }
        let draws = matches!(self.mode, SnapMode::Region | SnapMode::Text) && !self.held;
        match intent {
            Intent::Aim { at } => self.aim(at, desk),
            Intent::Click { at, .. } => {
                if std::mem::take(&mut self.menu) {
                    return SnapAction::Redraw;
                }
                if self.held {
                    return SnapAction::Nothing;
                }
                // A click where the pointer already is takes what is lit,
                // as Enter does.
                if Some(at) != self.pointer {
                    self.aim(at, desk);
                }
                match self.mode {
                    SnapMode::Text if self.anchor.is_none() => SnapAction::Nothing,
                    _ => self.take_shown(),
                }
            }
            Intent::DragStarted { from, to } if draws => {
                (self.menu, self.anchor) = (false, None);
                self.drag = Some(Drag { from, last: from });
                self.follow(to, held, desk)
            }
            Intent::DragMoved { to, .. } if self.drag.is_some() => self.follow(to, held, desk),
            Intent::DragEnded { to, .. } if self.drag.is_some() => {
                self.follow(to, held, desk);
                self.drag = None;
                if self.shown.as_ref().is_some_and(|shown| !is_empty(shown.area)) {
                    return self.take_shown();
                }
                self.shown = None;
                self.aim(to, desk);
                SnapAction::Redraw
            }
            Intent::DragStarted { to, .. } | Intent::DragMoved { to, .. } | Intent::DragEnded { to, .. } => {
                self.aim(to, desk)
            }
            Intent::DragDropped => {
                (self.drag, self.shown) = (None, None);
                if let Some(at) = self.pointer {
                    self.aim(at, desk);
                }
                SnapAction::Redraw
            }
            Intent::Press { .. } | Intent::Nothing | Intent::Close(_) => SnapAction::Nothing,
        }
    }

    /// Take what is lit or drawn: Enter, a click, a drag's release.
    pub fn take_shown(&mut self) -> SnapAction {
        let Some(shown) = self.shown.as_ref().filter(|shown| !is_empty(shown.area) && self.drag.is_none()) else {
            return SnapAction::Nothing;
        };
        let area = shown.area;
        match (self.kind, self.mode, shown.taken) {
            (SnapKind::Video, ..) if self.held => SnapAction::Record(area),
            (SnapKind::Video, ..) => {
                (self.held, self.anchor) = (true, None);
                SnapAction::HoldArea(area)
            }
            (_, SnapMode::Text, _) => SnapAction::Recognize(area),
            (_, _, Taken::AllScreens) => SnapAction::Capture(None),
            _ => SnapAction::Capture(Some(area)),
        }
    }

    /// The pointer is at `at`: what is lit follows it.
    pub(super) fn aim<Pixels: AsRef<[u8]>>(&mut self, at: VirtualPoint, desk: Desk<'_, Pixels>) -> SnapAction {
        let still = self.pointer.replace(at) == Some(at);
        if self.held {
            return SnapAction::Nothing;
        }
        if let Some(anchor) = self.anchor {
            return self.replace(Some(drawn(rect_between(anchor, at), Vec::new())));
        }
        let frames = desk.frames.frames();
        let shown = match self.mode {
            SnapMode::Region => self.aim_region(at, desk, still),
            SnapMode::Window => window_at(desk.windows, at).map(|window| {
                let place = desk.windows.iter().position(|candidate| std::ptr::eq(candidate, window)).unwrap_or(0);
                whole(window.frame(), Taken::Window(place))
            }),
            SnapMode::Screen => {
                let place = frames.iter().position(|frame| frame.bounds().contains(at));
                place.map(|place| whole(frames[place].bounds(), Taken::Screen(place)))
            }
            SnapMode::AllScreens => {
                frames.iter().map(|frame| frame.bounds()).reduce(union).map(|all| whole(all, Taken::AllScreens))
            }
            SnapMode::Text => None,
        };
        self.replace(shown)
    }

    /// The drag went on to `to`: the area follows, snapped unless Ctrl or
    /// Space is held, and kept to the screen it began on.
    fn follow<Pixels: AsRef<[u8]>>(&mut self, to: VirtualPoint, held: Held, desk: Desk<'_, Pixels>) -> SnapAction {
        let Some(drag) = self.drag.as_mut() else {
            return SnapAction::Nothing;
        };
        if held.space {
            drag.from = VirtualPoint { x: drag.from.x + to.x - drag.last.x, y: drag.from.y + to.y - drag.last.y };
        }
        drag.last = to;
        let from = drag.from;
        self.pointer = Some(to);
        let raw = rect_between(from, to);
        let screen = desk.frames.frame_holding(from);
        let snaps = !held.control && !held.space && self.mode == SnapMode::Region;
        let (area, snapped) = match screen {
            Some(frame) if snaps => snap_area(frame, desk.windows, raw, snap_reach(frame.dpi())),
            _ => (raw, Vec::new()),
        };
        let kept = screen.map_or(Some(area), |frame| intersection(area, frame.bounds()));
        let area = kept.unwrap_or(VirtualRect { right: area.left, bottom: area.top, ..area });
        self.replace(Some(drawn(area, snapped)))
    }

    pub(super) fn replace(&mut self, shown: Option<Selection>) -> SnapAction {
        if shown == self.shown {
            return SnapAction::Nothing;
        }
        self.shown = shown;
        SnapAction::Redraw
    }
}
