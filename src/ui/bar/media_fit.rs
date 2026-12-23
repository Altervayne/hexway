//! How the bar makes room, step by step, when its modules do not fit: the
//! Start field compacts, the media controls drop their titles, telemetry
//! drops, the media controls go down to the art and play, then the world
//! clocks drop. The Start button, the status cluster and the clock never
//! leave, and the window list always keeps room for one button and its "+N"
//! tile. Each media form has a fixed length per placement, so a title or a
//! language never moves a neighbour.

// -- Crate Imports --
use super::metrics::cross_frame;
use super::spec::{BarSpec, Orientation};

/// How much of the media controls shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaFit {
    /// The art, the title and the three buttons.
    #[default]
    Full,
    /// The art and the three buttons.
    Untitled,
    /// The art and play.
    Minimal,
}

/// One step of the ladder: what has given way so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FitStep {
    pub(super) compact: bool,
    pub(super) media: MediaFit,
    pub(super) drop_telemetry: bool,
    pub(super) drop_world: bool,
    /// How many tray icons fold behind the chevron.
    pub(super) tray_fold: usize,
    /// A top bar's chips show their glyph alone.
    pub(super) compact_chips: bool,
    /// A top bar's clock shows its time alone.
    pub(super) drop_date: bool,
    /// The media controls leave the bar.
    pub(super) drop_media: bool,
}

/// The ladder, from everything at full size to everything that can give way
/// given way.
pub(super) const LADDER: [FitStep; 6] = [
    FitStep { compact: false, media: MediaFit::Full, drop_telemetry: false, drop_world: false, tray_fold: 0, compact_chips: false, drop_date: false, drop_media: false },
    FitStep { compact: true, media: MediaFit::Full, drop_telemetry: false, drop_world: false, tray_fold: 0, compact_chips: false, drop_date: false, drop_media: false },
    FitStep { compact: true, media: MediaFit::Untitled, drop_telemetry: false, drop_world: false, tray_fold: 0, compact_chips: false, drop_date: false, drop_media: false },
    FitStep { compact: true, media: MediaFit::Untitled, drop_telemetry: true, drop_world: false, tray_fold: 0, compact_chips: false, drop_date: false, drop_media: false },
    FitStep { compact: true, media: MediaFit::Minimal, drop_telemetry: true, drop_world: false, tray_fold: 0, compact_chips: false, drop_date: false, drop_media: false },
    FitStep { compact: true, media: MediaFit::Minimal, drop_telemetry: true, drop_world: true, tray_fold: 0, compact_chips: false, drop_date: false, drop_media: false },
];

/// The ladder's steps for `spec`: a slim bar's Start is always compact, and
/// with titles turned off the media controls never show one. After the
/// media controls go minimal, the `tray_icons` on the bar fold one at a
/// time before the world clocks drop, which keep every icon folded.
pub(super) fn ladder(spec: &BarSpec, always_compact: bool, tray_icons: usize) -> impl Iterator<Item = FitStep> + '_ {
    let top_bar = spec.is_top_bar().then(|| super::top_bar::ladder(tray_icons));
    let minimal = LADDER[4];
    let folds = (1..=tray_icons).map(move |tray_fold| FitStep { tray_fold, ..minimal });
    let mut last = LADDER[5];
    last.tray_fold = tray_icons;
    let steps = top_bar.unwrap_or_else(|| LADDER[..5].iter().copied().chain(folds).chain(std::iter::once(last)).collect());
    steps.into_iter().map(move |step| FitStep {
        compact: step.compact || always_compact,
        media: if spec.media_titles { step.media } else { step.media.max(MediaFit::Untitled) },
        ..step
    })
}

/// The media controls' length along the bar at `fit`.
pub(super) fn media_main(spec: &BarSpec, fit: MediaFit) -> f32 {
    match spec.orientation() {
        Orientation::Vertical if spec.is_wide() && fit == MediaFit::Full => 104.0,
        Orientation::Vertical => 40.0,
        Orientation::Horizontal => {
            let element = cross_frame(spec).element_cross;
            let button = media_button(element);
            match fit {
                MediaFit::Full => title_area(spec) + 4.0 + button * 3.0,
                MediaFit::Untitled => element + 4.0 + button * 3.0,
                MediaFit::Minimal => element + 4.0 + button,
            }
        }
    }
}

/// A transport button's side on a horizontal bar whose elements are
/// `element` across.
pub(crate) fn media_button(element: f32) -> f32 {
    if element >= 32.0 { 28.0 } else { 24.0 }
}

/// The title area's length: docked, on islands, or on a top bar, whose sides
/// are half as long.
pub(crate) fn title_area(spec: &BarSpec) -> f32 {
    match () {
        () if spec.is_islands() => 180.0,
        () if spec.is_top_bar() => 168.0,
        () => 212.0,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LADDER, MediaFit, ladder, media_main};
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
    use crate::ui::bar::layout_tests::spec;

    #[test]
    fn the_ladder_gives_way_in_its_order_and_never_takes_a_step_back() {
        let order: Vec<(bool, MediaFit, bool, bool)> = LADDER
            .iter()
            .map(|step| (step.compact, step.media, step.drop_telemetry, step.drop_world))
            .collect();
        assert_eq!(
            order,
            [
                (false, MediaFit::Full, false, false),
                (true, MediaFit::Full, false, false),
                (true, MediaFit::Untitled, false, false),
                (true, MediaFit::Untitled, true, false),
                (true, MediaFit::Minimal, true, false),
                (true, MediaFit::Minimal, true, true),
            ]
        );
        let mut untitled = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        untitled.media_titles = false;
        assert!(ladder(&untitled, false, 0).all(|step| step.media != MediaFit::Full));
        assert!(ladder(&untitled, true, 0).all(|step| step.compact));
        let folds: Vec<(usize, bool)> =
            ladder(&untitled, false, 3).map(|step| (step.tray_fold, step.drop_world)).collect();
        assert_eq!(
            folds,
            [(0, false), (0, false), (0, false), (0, false), (0, false), (1, false), (2, false), (3, false), (3, true)],
            "the tray folds one icon at a time after media goes minimal, before the world clocks drop"
        );
        assert!(ladder(&untitled, false, 3).skip(5).all(|step| step.drop_telemetry && step.media == MediaFit::Minimal));
    }

    #[test]
    fn the_media_lengths_match_each_placement() {
        let length = |form, thickness, fit| {
            media_main(&spec(DockEdge::Bottom, form, BarStyle::Premium, thickness, BarWidth::Slim), fit)
        };
        let docked: Vec<f32> = [48.0, 40.0, 32.0]
            .into_iter()
            .flat_map(|thickness| [MediaFit::Full, MediaFit::Untitled, MediaFit::Minimal].map(|fit| length(BarForm::Docked, thickness, fit)))
            .collect();
        assert_eq!(docked, [300.0, 128.0, 72.0, 300.0, 120.0, 64.0, 288.0, 104.0, 56.0]);
        let islands: Vec<f32> = [48.0, 40.0, 32.0]
            .into_iter()
            .flat_map(|thickness| [MediaFit::Full, MediaFit::Untitled, MediaFit::Minimal].map(|fit| length(BarForm::Islands, thickness, fit)))
            .collect();
        assert_eq!(islands, [268.0, 120.0, 64.0, 256.0, 104.0, 56.0, 256.0, 100.0, 52.0]);
        let slim = spec(DockEdge::Left, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        let wide = spec(DockEdge::Left, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Wide);
        assert_eq!(media_main(&slim, MediaFit::Full), 40.0);
        assert_eq!((media_main(&wide, MediaFit::Full), media_main(&wide, MediaFit::Untitled)), (104.0, 40.0));
    }
}
