//! What a bar is built to, and what changing it costs. A bar's spec is its edge,
//! its form, its look, and its band's cross-axis size; comparing two specs says
//! whether the bar re-docks (a new edge or band: one reflow on the same
//! registration), swaps its surface's alpha (a new form: no reflow at all), or
//! re-lays its content. Pure, so every row of that table is tested without a
//! window.

// -- Crate Imports --
use crate::config::{
    BarAlignment, BarForm, BarLineup, BarModule, BarPart, BarStyle, BarWidth, CentredMediaPlace, Details, DockEdge, EffectiveBar,
    EffectiveSettings, MediaPlace, ModuleSet, StartButtonSearch, StatusIcon, StatusIcons, WindowScope,
};
use crate::render::SurfaceOpacity;
use crate::ui::{BarSpec as UiBarSpec, band_thickness};

// ############
// # Bar spec #
// ############

/// One bar's shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BarSpec {
    /// Which bar of its screen it is.
    pub(super) part: BarPart,
    pub(super) edge: DockEdge,
    pub(super) form: BarForm,
    pub(super) style: BarStyle,
    pub(super) details: Details,
    pub(super) thickness_logical_pixels: f32,
    pub(super) width: BarWidth,
    pub(super) clock_seconds: bool,
    /// The band's cross-axis size in DIPs: the thickness of a top or bottom bar,
    /// the width class of a left or right one. The same for both forms.
    pub(super) band_thickness_logical: f32,
    /// What the bar shows, which windows it lists, and whether it is the main
    /// screen's.
    pub(super) lineup: BarLineup,
    pub(super) window_scope: WindowScope,
    pub(super) is_main: bool,
    /// The media controls show the title when there is room.
    pub(super) media_titles: bool,
    /// The icons the status cluster shows.
    pub(super) status_icons: StatusIcons,
    /// Where Start and the windows sit, and where the media controls do.
    pub(super) alignment: BarAlignment,
    pub(super) media_place: MediaPlace,
    pub(super) centred_media_place: CentredMediaPlace,
    /// Whether the Start button widens into a search field where there is
    /// room.
    pub(super) start_search: StartButtonSearch,
    /// Whether the far corner is the Show desktop button.
    pub(super) show_desktop: bool,
}

/// The icons the status cluster shows of the `wanted` ones: the battery only
/// when the machine has one, and the volume when none would be left, so the
/// cluster is never empty.
pub(super) fn shown_icons(wanted: StatusIcons, battery: bool) -> StatusIcons {
    let shown = if battery { wanted } else { wanted.without(StatusIcon::Battery) };
    if shown.is_empty() { StatusIcons::NONE.with(StatusIcon::Volume) } else { shown }
}

impl BarSpec {
    /// A bar's spec from its own keys and what every bar shares, on a
    /// machine with a `battery` or not. On a screen with a dock and a top bar
    /// neither has the search field or the Show desktop button, and the media
    /// controls stand at the top bar's end. The History element is there with
    /// any of the `modules` added that keep one; the settings keep its place.
    pub(super) fn from_effective(bar: &EffectiveBar, settings: &EffectiveSettings, (battery, modules): (bool, ModuleSet)) -> BarSpec {
        let look = &settings.look;
        let history = modules.shares(ModuleSet::WITH_HISTORY);
        let whole = bar.part == BarPart::Whole;
        BarSpec {
            part: bar.part,
            edge: bar.edge,
            form: bar.form,
            style: look.bar_style,
            details: look.details,
            thickness_logical_pixels: bar.thickness_logical_pixels,
            width: bar.width,
            clock_seconds: look.clock_seconds,
            band_thickness_logical: band_thickness(
                bar.edge,
                bar.thickness_logical_pixels,
                bar.width,
            ),
            lineup: bar.lineup.only(|module| history || module != BarModule::History),
            window_scope: bar.window_scope,
            is_main: bar.is_main,
            media_titles: settings.media.titles,
            status_icons: shown_icons(settings.quick_settings.icons, battery),
            alignment: bar.alignment,
            media_place: if whole { settings.media.place } else { MediaPlace::BarEnd },
            centred_media_place: settings.media.place_centred,
            start_search: if whole { look.start_button.search } else { StartButtonSearch::Off },
            show_desktop: whole && look.show_desktop_button,
        }
    }

    /// What the bar's content is laid out and drawn to.
    pub(super) fn ui_spec(self) -> UiBarSpec {
        UiBarSpec {
            part: self.part,
            edge: self.edge,
            form: self.form,
            aesthetic: self.style,
            thickness: self.thickness_logical_pixels,
            vertical_width: self.width,
            details: self.details,
            clock_seconds: self.clock_seconds,
            lineup: self.lineup,
            media_titles: self.media_titles,
            status_icons: self.status_icons,
            alignment: self.alignment,
            media_place: self.media_place,
            centred_media_place: self.centred_media_place,
            start_search: self.start_search,
            show_desktop: self.show_desktop,
            reserved_middle: self.part == BarPart::TopBar && self.is_main,
            language_pair: false,
        }
    }

    /// The surface a form draws on.
    pub(super) fn opacity(self) -> SurfaceOpacity {
        match self.form {
            BarForm::Docked => SurfaceOpacity::Opaque,
            BarForm::Islands | BarForm::Dock => SurfaceOpacity::Translucent,
        }
    }
}

// ##############
// # Bar change #
// ##############

/// What moving a bar from one spec to another takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BarChange {
    /// The reservation moves: a new edge or band, re-asserted on the same
    /// registration.
    pub(super) redock: bool,
    /// The surface swaps to this alpha.
    pub(super) opacity: Option<SurfaceOpacity>,
    /// The content re-lays or redraws for a new edge, form, look, or band.
    pub(super) restyle: bool,
}

impl BarChange {
    /// Whether anything about the bar changes.
    pub(super) fn is_any(self) -> bool {
        self.redock || self.opacity.is_some() || self.restyle
    }
}

/// What moving from `old` to `new` takes.
pub(super) fn classify_bar_change(old: BarSpec, new: BarSpec) -> BarChange {
    BarChange {
        redock: old.edge != new.edge || old.band_thickness_logical != new.band_thickness_logical,
        opacity: (old.opacity() != new.opacity()).then_some(new.opacity()),
        restyle: old.ui_spec() != new.ui_spec(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests;
