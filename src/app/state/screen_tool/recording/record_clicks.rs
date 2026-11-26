//! The clicks a recording marks with rings, as its run sees them. The
//! platform's mouse hook stamps each press on the performance counter; the
//! host hands them on stamped on the recording's own clock (`ClickFeed`).
//! The UI thread keeps where the recording's bar stood from each moment it
//! was placed or hidden (`BarSpot`), so a click on the bar as it stood at
//! the press makes no ring. At each tick the run takes the clicks waiting
//! and draws the rings alive at the frame's time; while paused, it drops
//! them. Rings the recorder cannot draw stop the hook.

// -- Std Imports --
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

// -- Crate Imports --
use super::record_run::RecordingHost;
use crate::platform::{ClickSource, RawClick, RingInk, RingMark, performance_time};
use crate::render::Color;
use crate::render::theme::{DIM_ALPHA, InstrumentPalette};
use crate::screen_tools::{Click, ClickButton, Ring, RingSet, VirtualPoint, VirtualRect};

/// Where the clicks come from: the platform's hook, or a stand-in in tests.
pub(super) trait ClickFeed {
    /// Every click pressed since the last take, oldest first, stamped on the
    /// recording's clock in 100-nanosecond units.
    fn drain(&mut self) -> Vec<Click>;
    /// The recording clock's start on the performance counter.
    fn counter_start(&self) -> i64;
}

/// The platform's hook, its stamps moved onto the recording's clock.
pub(super) struct PlatformClicks {
    pub(super) source: ClickSource,
    /// The recording clock's start on the performance counter.
    pub(super) counter_start: i64,
}

impl ClickFeed for PlatformClicks {
    fn drain(&mut self) -> Vec<Click> {
        let counter_start = self.counter_start;
        self.source.drain().into_iter().map(|raw| click_of(raw, counter_start)).collect()
    }

    fn counter_start(&self) -> i64 {
        self.counter_start
    }
}

/// `raw` on the clock that started at `counter_start` on the counter.
fn click_of(raw: RawClick, counter_start: i64) -> Click {
    let button = if raw.right { ClickButton::Right } else { ClickButton::Left };
    Click { stamp: raw.stamp - counter_start, point: VirtualPoint { x: raw.x, y: raw.y }, button }
}

/// How long a place the bar has left is kept, in 100-nanosecond units: far
/// longer than a press waits to be taken.
const SPOT_KEPT: i64 = 20_000_000;

/// Each place the bar took, or `None` where it hid, from the stamp beside it.
type Places = VecDeque<(i64, Option<VirtualRect>)>;

/// Where the recording's bar stood on the virtual desktop, in physical
/// pixels, from each moment the UI thread placed it or hid it, stamped on
/// the performance counter: shared with the recording thread.
#[derive(Clone, Debug, Default)]
pub(super) struct BarSpot(Arc<Mutex<Places>>);

impl BarSpot {
    /// The bar stands at `spot` from now; `None` once it is hidden.
    pub(super) fn set(&self, spot: Option<VirtualRect>) {
        self.set_at(performance_time(), spot);
    }

    /// The bar stands at `spot` from `stamp` on the counter. The places it
    /// left long enough ago are let go.
    pub(super) fn set_at(&self, stamp: i64, spot: Option<VirtualRect>) {
        let Ok(mut places) = self.0.lock() else {
            eprintln!("hexway: the recording bar's place could not be kept; a click on it may show a ring");
            return;
        };
        if places.back().is_some_and(|(_, last)| *last == spot) {
            return;
        }
        while places.get(1).is_some_and(|(since, _)| *since < stamp - SPOT_KEPT) {
            places.pop_front();
        }
        places.push_back((stamp, spot));
    }

    /// Where the bar stood at `stamp` on the counter; none before it was
    /// first placed or while it was hidden.
    pub(super) fn at(&self, stamp: i64) -> Option<VirtualRect> {
        let places = self.0.lock().ok()?;
        places.iter().rev().find(|(since, _)| *since <= stamp).and_then(|(_, spot)| *spot)
    }
}

impl PartialEq for BarSpot {
    /// The same spot, not two that hold the same place.
    fn eq(&self, other: &BarSpot) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What a recording that marks clicks is asked for.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app::state::screen_tool) struct ClickMarks {
    pub(super) ink: RingInk,
    /// The recorded screen's DPI, which sizes the rings.
    pub(super) dpi: u32,
    pub(super) bar: BarSpot,
}

/// The rings' ink in `palette`: the accent over a halo of the base surface,
/// as dark as the dim round a frozen screen.
pub(super) fn ring_ink(palette: &InstrumentPalette) -> RingInk {
    let rgba = |color: Color| [color.red, color.green, color.blue, color.alpha];
    RingInk { ring: rgba(palette.accent), halo: rgba(palette.surface_base.with_alpha(DIM_ALPHA)) }
}

/// The rings of one running recording.
pub(super) struct ClickRun {
    rings: RingSet,
    bar: BarSpot,
}

impl ClickRun {
    /// The rings of a recording of `area`, on the virtual desktop.
    pub(super) fn new(area: VirtualRect, marks: &ClickMarks) -> ClickRun {
        ClickRun { rings: RingSet::new(area, marks.dpi), bar: marks.bar.clone() }
    }

    /// Take what `feed` holds, each click kept when it makes a ring.
    fn take(&mut self, feed: &mut Option<Box<dyn ClickFeed>>) {
        let Some(feed) = feed.as_mut() else {
            return;
        };
        let counter_start = feed.counter_start();
        feed.drain().into_iter().for_each(|click| {
            self.rings.press(click, self.bar.at(click.stamp + counter_start));
        });
    }

    /// Paused at `now` on the recording's clock: the rings end, and what
    /// `feed` holds is dropped.
    pub(super) fn pause(&mut self, now: i64, feed: &mut Option<Box<dyn ClickFeed>>) {
        self.rings.pause(now);
        self.take(feed);
    }

    /// The rings to draw on the frame at `tick` on the recording's clock,
    /// after taking what `feed` holds.
    pub(super) fn marks_at(&mut self, tick: i64, feed: &mut Option<Box<dyn ClickFeed>>) -> Vec<RingMark> {
        self.take(feed);
        self.rings.rings_at(tick).into_iter().map(mark_of).collect()
    }
}

/// The clicks heard from now on, when `wanted`: a hook that does not start is
/// said once, and the recording goes on without rings.
pub(super) fn start_feed<Host: RecordingHost>(host: &mut Host, wanted: bool) -> Option<Box<dyn ClickFeed>> {
    if !wanted {
        return None;
    }
    host.start_clicks()
        .inspect_err(|failure| eprintln!("hexway: the recording marks no clicks: {failure}; it records without them"))
        .ok()
}

/// After a hold: where the recorder no longer `draws` rings, the run's rings
/// and the hook heard into `feed` stop.
pub(super) fn stop_undrawn(draws: bool, rings: &mut Option<ClickRun>, feed: &mut Option<Box<dyn ClickFeed>>) {
    if !draws && rings.take().is_some() {
        *feed = None;
    }
}

/// `ring` as the recorder draws it.
fn mark_of(ring: Ring) -> RingMark {
    let Ring { centre, radius, line, halo, opacity, dash } = ring;
    RingMark { centre, radius, line, halo, opacity, dash }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarSpot, SPOT_KEPT, click_of, ring_ink};
    use crate::platform::RawClick;
    use crate::render::Color;
    use crate::render::theme::{InstrumentPalette, Palette};
    use crate::screen_tools::{ClickButton, VirtualPoint, VirtualRect};

    #[test]
    fn the_rings_are_the_palette_s_accent_over_its_base_surface_at_the_mockup_s_strength() {
        let near = |found: [f32; 4], wanted: [f32; 4]| found.iter().zip(wanted).all(|(found, wanted)| (found - wanted).abs() < 1e-3);
        let ink = ring_ink(&InstrumentPalette::new(Palette::CORRIDOR));
        assert!(near(ink.ring, [242.0 / 255.0, 140.0 / 255.0, 40.0 / 255.0, 1.0]), "{:?}", ink.ring);
        assert!(near(ink.halo, [21.0 / 255.0, 18.0 / 255.0, 14.0 / 255.0, 0.55]), "{:?}", ink.halo);
        let other = Palette { accent: Color::from_rgb8(40, 120, 220), surface_base: Color::from_rgb8(240, 236, 228), ..Palette::CORRIDOR };
        let ink = ring_ink(&InstrumentPalette::new(other));
        assert!(near(ink.ring, [40.0 / 255.0, 120.0 / 255.0, 220.0 / 255.0, 1.0]), "another accent: {:?}", ink.ring);
        assert!(near(ink.halo, [240.0 / 255.0, 236.0 / 255.0, 228.0 / 255.0, 0.55]), "another surface: {:?}", ink.halo);
    }

    #[test]
    fn a_hooked_press_is_stamped_on_the_recording_s_clock() {
        let click = click_of(RawClick { stamp: 9_000_000, x: -40, y: 12, right: true }, 2_500_000);
        assert_eq!((click.stamp, click.point, click.button), (6_500_000, VirtualPoint { x: -40, y: 12 }, ClickButton::Right));
        assert_eq!(click_of(RawClick { stamp: 1, x: 0, y: 0, right: false }, 0).button, ClickButton::Left);
    }

    #[test]
    fn the_bar_s_place_set_on_one_side_is_read_on_the_other_as_it_stood_at_each_moment() {
        let spot = BarSpot::default();
        let shared = spot.clone();
        assert_eq!(shared.at(i64::MAX), None, "no bar placed yet");
        let (first, moved) = (VirtualRect { left: 10, top: 20, right: 300, bottom: 60 }, VirtualRect { left: 400, top: 20, right: 690, bottom: 60 });
        std::thread::spawn(move || {
            spot.set_at(100, Some(first));
            spot.set_at(200, Some(moved));
            spot.set_at(300, None);
        })
        .join()
        .expect("the setting thread");
        assert_eq!([shared.at(99), shared.at(100), shared.at(250), shared.at(300)], [None, Some(first), Some(moved), None], "hidden at 300");
        shared.set_at(400 + SPOT_KEPT, Some(first));
        assert_eq!(shared.at(250), None, "a place left long ago is let go");
        assert_eq!(shared.at(350), None, "the hide before the last place is kept");
        assert!(shared == shared.clone() && shared != BarSpot::default(), "one spot is equal only to itself");
    }
}
