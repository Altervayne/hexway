//! What a bar's status elements share with the application: what the
//! cluster draws, the session the media controls show, and the state the
//! Start button's mark carries. Each setter says whether what the bar shows
//! changed, so the caller repaints only then. The media controls coming onto
//! the bar or leaving it lay the bar out again, but wait while the pointer is
//! over the window list, so a label never shrinks under a click. The bar also
//! says which pictures it wants (the art and the player's icon, at the exact
//! pixel size of its boxes) and when its progress line would move.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

// -- Crate Imports --
use super::Bar;
use super::layout::BarLayout;
use super::spec::ModuleKind;
use crate::render::{DpiScale, MotionScale};
use crate::ui::copy::ShownText;
use crate::ui::start::{IconRequest, icon_key};
use crate::ui::glyphs::LogoState;
use crate::ui::status::{
    AttentionShown, BatteryShown, IndicatorsShown, MediaShown, NetworkShown, OutputKind, QuietShown, VolumeShown,
};
use crate::ui::widgets::{ClusterState, MediaChipState, art_key, chip_parts, fill_length};

/// The status elements' shared state.
#[derive(Default)]
pub(super) struct StatusState {
    pub(super) cluster: Rc<RefCell<ClusterState>>,
    pub(super) media: Rc<RefCell<MediaChipState>>,
    /// A session that came or left while the window list held still.
    pending_media: Option<Option<MediaShown>>,
    /// The element whose panel is open on this bar.
    pub(super) panel_open: Option<ModuleKind>,
    /// The state the Start button's logo carries.
    pub(super) logo: Rc<Cell<LogoState>>,
    /// Quiet mode and Focus, Hexway's indicators, and how much of a call
    /// for attention plays.
    pub(super) quiet: Rc<Cell<QuietShown>>,
    /// Something new is in the history since it was last opened: the
    /// History element's dot.
    pub(super) history_unseen: Rc<Cell<bool>>,
    pub(super) indicators: Rc<RefCell<IndicatorsShown>>,
    /// A new set of indicators that waits for the pointer.
    pub(super) pending_indicators: Option<IndicatorsShown>,
    pub(super) attention: AttentionShown,
    /// The tray, and a change of its cells that waits for the pointer.
    pub(super) tray: Rc<RefCell<super::tray::TrayShown>>,
    pub(super) pending_tray: Option<super::tray::TrayShown>,
    /// The red dot while a recording runs.
    pub(super) record_dot: super::record_dot::RecordDot,
    pub(super) chips: Rc<RefCell<crate::ui::widgets::BarChips>>,
    /// The app a top bar names, the entries of its own menu bar, and which of
    /// them has its menu open on this bar.
    pub(super) app_name: Rc<RefCell<Option<crate::ui::widgets::AppName>>>,
    pub(super) app_entries: Rc<RefCell<crate::ui::widgets::AppEntries>>,
    pub(super) app_menu_open: Option<crate::ui::AppMenuPart>,
}

/// A picture a bar's status element wants, at its exact pixel size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatusImage {
    /// A session's art, by its own key, for a square box of `pixels`; kept
    /// under `key`.
    Art { key: u64, art: u64, pixels: u32 },
    /// The player's icon.
    Icon(IconRequest),
}

impl Bar {
    /// The sound the cluster draws, and the device it names on a Wide bar.
    pub fn set_sound(&mut self, volume: VolumeShown, device: Option<(ShownText, OutputKind)>) -> bool {
        let mut cluster = self.status.cluster.borrow_mut();
        if (cluster.volume, &cluster.device) == (volume, &device) {
            return false;
        }
        (cluster.volume, cluster.device) = (volume, device);
        self.spec.shows(crate::config::BarModule::QuickSettings)
    }

    /// The volume the cluster's card says; whether it changed.
    pub fn set_heard_volume(&mut self, volume: VolumeShown) -> bool {
        std::mem::replace(&mut self.status.cluster.borrow_mut().heard, volume) != volume
    }

    /// The network, whether no radio is on, and the battery, as the cluster
    /// draws them.
    pub fn set_connection(&mut self, network: NetworkShown, airplane: bool, battery: Option<BatteryShown>) -> bool {
        let mut cluster = self.status.cluster.borrow_mut();
        if (&cluster.network, cluster.airplane, cluster.battery) == (&network, airplane, battery) {
            return false;
        }
        (cluster.network, cluster.airplane, cluster.battery) = (network, airplane, battery);
        self.spec.shows(crate::config::BarModule::QuickSettings)
    }

    /// The state the Start button's logo carries.
    pub fn set_logo(&mut self, logo: LogoState) -> bool {
        self.status.logo.replace(logo) != logo && self.spec.shows(crate::config::BarModule::StartButton)
    }

    /// Follow the motion the bars play with: with motion off, the progress
    /// line stands still between what the player reports and an app's
    /// unknown length stands in its lane's middle; the red dot breathes only
    /// at full motion.
    pub fn follow_motion(&self, motion: MotionScale) {
        self.status.media.borrow().still.set(motion == MotionScale::Off);
        self.badges.motion_off.set(motion == MotionScale::Off);
        self.status.record_dot.follow_motion(motion);
        self.follow_glide_motion(motion);
    }

    /// The network's rates the telemetry last took, when it took any.
    pub fn network_rates(&self) -> Option<(u64, u64)> {
        self.telemetry.rates()
    }

    /// The session the media controls show, `None` to take them off the
    /// bar. Coming or leaving waits while the window list holds still.
    pub fn set_media(&mut self, media: Option<MediaShown>) -> bool {
        let present = self.status.media.borrow().shown.is_some();
        if present != media.is_some() && self.window_list.frozen() {
            self.status.pending_media = Some(media);
            return false;
        }
        self.status.pending_media = None;
        self.put_media(media)
    }

    /// Land a session that waited for the window list to move again.
    pub(super) fn land_pending_media(&mut self) -> bool {
        match self.status.pending_media.take() {
            Some(media) if !self.window_list.frozen() => self.put_media(media),
            Some(media) => {
                self.status.pending_media = Some(media);
                false
            }
            None => false,
        }
    }

    fn put_media(&mut self, media: Option<MediaShown>) -> bool {
        let mut state = self.status.media.borrow_mut();
        if state.shown == media {
            return false;
        }
        let relayout = state.shown.is_some() != media.is_some();
        state.shown = media;
        if state.shown.is_none() {
            state.hovered = None;
            state.pressed = None;
        }
        drop(state);
        if relayout {
            self.layout = BarLayout::default();
        }
        self.spec.shows(crate::config::BarModule::Media)
    }

    /// Whether the media controls take room on the bar now.
    pub(super) fn media_present(&self) -> bool {
        self.status.media.borrow().shown.is_some()
    }

    /// The session the media controls show.
    pub fn media_shown(&self) -> Option<MediaShown> {
        self.status.media.borrow().shown.clone()
    }

    /// Whether the progress line would look different at `now` than it did
    /// when last drawn.
    pub fn media_progress_moved(&self, now: Instant) -> bool {
        let state = self.status.media.borrow();
        let Some(length) = self.progress_length().filter(|_| !state.still.get()) else {
            return false;
        };
        let timeline = state.shown.as_ref().and_then(|shown| shown.timeline.as_ref());
        super::super::widgets::fill_moved(state.drawn_fill.get(), fill_length(timeline, now, length))
    }

    /// The progress line's length on this bar, from the last frame.
    pub(super) fn progress_length(&self) -> Option<f32> {
        self.layout.elements.iter().find(|element| element.kind == ModuleKind::Media)?;
        if let Some(line) = self.layout.progress_line {
            return Some(line.width().max(line.height()));
        }
        let full = self.layout.media_fit == super::MediaFit::Full;
        match (self.spec.is_slim(), self.spec.is_wide() && full) {
            (true, _) => Some(32.0),
            (false, true) => Some(208.0),
            _ => None,
        }
    }

    /// The pictures the media controls want at `scale`: the art for its box,
    /// else the player's icon for its plate.
    pub fn wanted_status_images(&self, scale: DpiScale) -> Vec<StatusImage> {
        let state = self.status.media.borrow();
        let (Some(shown), Some(element)) = (
            state.shown.as_ref(),
            self.layout.elements.iter().find(|element| element.kind == ModuleKind::Media),
        ) else {
            return Vec::new();
        };
        let art_box = chip_parts(&self.spec, element.visual, self.layout.media_fit).art;
        let mut wanted = Vec::new();
        if let Some(art) = shown.art {
            let pixels = scale.logical_to_physical(art_box.width()).max(1) as u32;
            wanted.push(StatusImage::Art {
                key: art_key(art, pixels),
                art,
                pixels,
            });
        }
        if let Some(icon) = &shown.icon {
            let side = if art_box.width() <= 32.0 { 16.0 } else { (art_box.width() / 2.0).round() };
            let pixels = scale.logical_to_physical(side).max(1) as u32;
            wanted.push(StatusImage::Icon(IconRequest {
                key: icon_key(icon, pixels),
                of: icon.clone(),
                pixels,
            }));
        }
        wanted
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Bar;
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
    use crate::locale::Catalog;
    use crate::render::MotionScale;
    use crate::ui::bar::layout_tests::spec;
    use crate::ui::copy::ShownText;
    use crate::ui::status::{MediaShown, Playback, TimelineAnchor, Transport};
    use std::time::{Duration, Instant};

    #[test]
    fn with_motion_off_the_progress_line_stands_where_the_player_last_reported() {
        let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        let mut bar = Bar::new(look, Catalog::english());
        let reported = Instant::now() - Duration::from_secs(5);
        let timeline = TimelineAnchor { at: reported, elapsed: Duration::from_secs(30), duration: None, rate: 1.0 };
        let shown = MediaShown {
            token: 1,
            title: ShownText::clean("Song"),
            artist: ShownText::default(),
            app_name: ShownText::default(),
            icon: None,
            art: None,
            playback: Playback::Playing,
            transport: Transport::default(),
            timeline: Some(timeline),
        };
        bar.set_media(Some(shown));
        bar.follow_motion(MotionScale::Off);
        assert_eq!(bar.status.media.borrow().moment(), reported);
        assert!(!bar.media_progress_moved(Instant::now()), "nothing moves between reports");
        bar.follow_motion(MotionScale::Reduced);
        assert!(bar.status.media.borrow().moment() > reported, "reduced motion still moves it");
    }

    #[test]
    fn media_that_comes_while_the_list_holds_still_lands_when_it_moves_again() {
        let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        let mut bar = Bar::new(look, Catalog::english());
        let shown = MediaShown {
            token: 3,
            title: ShownText::clean("Song"),
            artist: ShownText::default(),
            app_name: ShownText::default(),
            icon: None,
            art: None,
            playback: Playback::Playing,
            transport: Transport::default(),
            timeline: None,
        };
        bar.window_list.set_frozen(true);
        assert!(!bar.set_media(Some(shown.clone())), "nothing moves under the pointer");
        assert_eq!(bar.media_shown(), None);
        assert!(!bar.land_pending_media(), "still held");
        bar.window_list.set_frozen(false);
        assert!(bar.land_pending_media());
        assert_eq!(bar.media_shown(), Some(shown));
        assert!(!bar.land_pending_media(), "landed once");
    }
}
