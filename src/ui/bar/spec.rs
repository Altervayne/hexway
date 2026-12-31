//! What one bar is drawn to: its edge, form, aesthetic, band, and details, as
//! the resolved settings give them, plus the axis vocabulary the layout is
//! written in and what a widget receives at draw time. The density class is
//! derived from the thickness here, never stored.

// -- Crate Imports --
use crate::config::{
    BarAlignment, BarForm, BarLineup, BarModule, BarPart, BarStyle, BarWidth, CentredMediaPlace, Detail, Details, DockEdge,
    MediaPlace, StartButtonSearch, StatusIcons,
};
use crate::locale::Catalog;
use crate::render::LogicalRect;
use crate::render::theme::{GlassBar, Palette};
use crate::ui::status::{AttentionShown, IndicatorKind};
use crate::ui::widget::WidgetState;
use super::dock::{DOCK_HEADROOM, DOCK_WINDOW};
use super::media_fit::MediaFit;

// ############
// # Bar spec #
// ############

/// One bar's look, straight from the resolved settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarSpec {
    /// Which bar of its screen it is.
    pub part: BarPart,
    pub edge: DockEdge,
    pub form: BarForm,
    pub aesthetic: BarStyle,
    /// The cross-axis size of a top or bottom bar, in DIPs.
    pub thickness: f32,
    /// The size class of a left or right bar.
    pub vertical_width: BarWidth,
    pub details: Details,
    /// Whether the clock shows seconds on premium too; console always does.
    pub clock_seconds: bool,
    /// What the bar shows, zone by zone, in order.
    pub lineup: BarLineup,
    /// The media controls show the title when there is room.
    pub media_titles: bool,
    /// The icons the status cluster shows, never none.
    pub status_icons: StatusIcons,
    /// Where Start and the windows sit on a top or bottom bar.
    pub alignment: BarAlignment,
    /// Where the media controls sit on a left-aligned and on a centred bar.
    pub media_place: MediaPlace,
    pub centred_media_place: CentredMediaPlace,
    /// Whether the Start button widens into a search field where there is
    /// room.
    pub start_search: StartButtonSearch,
    /// Whether the far corner is the Show desktop button.
    pub show_desktop: bool,
    /// Whether the middle of a top bar stays empty: the main screen's.
    pub reserved_middle: bool,
    /// Whether the language is shown with its keyboard's country, which the
    /// bar sets from what it is told to show.
    pub language_pair: bool,
}

/// Where the media controls sit along this bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MediaSpot {
    /// Centred, sliding toward the bar's end as the windows need room.
    Middle,
    /// Against the bar's end; always so on a side bar.
    BarEnd,
    /// At the bar's start, on a centred bar.
    Left,
}

impl BarSpec {
    /// Whether Start and the windows centre as one group: only a top or
    /// bottom bar does.
    pub fn is_centred(&self) -> bool {
        self.alignment == BarAlignment::Centred && self.orientation() == Orientation::Horizontal
    }

    /// Where the media controls sit along this bar.
    pub(super) fn media_spot(&self) -> MediaSpot {
        match (self.orientation(), self.is_centred()) {
            (Orientation::Vertical, _) => MediaSpot::BarEnd,
            (Orientation::Horizontal, true) => match self.centred_media_place {
                CentredMediaPlace::Left => MediaSpot::Left,
                CentredMediaPlace::BarEnd => MediaSpot::BarEnd,
            },
            (Orientation::Horizontal, false) => match self.media_place {
                MediaPlace::Middle => MediaSpot::Middle,
                MediaPlace::BarEnd => MediaSpot::BarEnd,
            },
        }
    }

    /// Whether the clock shows seconds.
    pub fn shows_seconds(&self) -> bool {
        self.aesthetic.shows_seconds(self.clock_seconds)
    }

    /// Whether the bar shows `module`.
    pub fn shows(&self, module: BarModule) -> bool {
        self.lineup.contains(module)
    }

    pub fn orientation(&self) -> Orientation {
        Orientation::from(self.edge)
    }

    /// The density class a horizontal bar's thickness falls in.
    pub fn density(&self) -> Density {
        if self.thickness >= 48.0 {
            Density::Comfortable
        } else if self.thickness >= 40.0 {
            Density::Compact
        } else {
            Density::Thin
        }
    }

    pub fn is_console(&self) -> bool {
        self.aesthetic == BarStyle::Console
    }

    pub fn is_islands(&self) -> bool {
        self.form == BarForm::Islands
    }

    /// Whether the bar is a screen's dock: its own layout and drawing, on an
    /// islands bar's transparent surface.
    pub fn is_dock(&self) -> bool {
        self.part == BarPart::Dock
    }

    /// How far the bar's window reaches past its band toward the work area, in
    /// DIPs: the room a dock's icons have to rise into; none on any other bar.
    pub fn overhang(&self) -> f32 {
        if self.is_dock() { DOCK_WINDOW - self.thickness } else { 0.0 }
    }

    /// The part of the overhang nothing at rest stands in, in DIPs: a floating
    /// dock's plate may stand higher than its band.
    pub fn headroom(&self) -> f32 {
        if self.is_dock() { DOCK_HEADROOM } else { 0.0 }
    }

    /// Whether the slim class applies: a vertical bar of the narrow width.
    pub fn is_slim(&self) -> bool {
        self.orientation() == Orientation::Vertical && self.vertical_width == BarWidth::Slim
    }

    /// Whether the Wide class applies.
    pub fn is_wide(&self) -> bool {
        self.orientation() == Orientation::Vertical && self.vertical_width == BarWidth::Wide
    }

    /// Whether the tray's cells lay out as a grid of rows: on a Wide bar.
    pub fn has_tray_grid(&self) -> bool {
        self.is_wide()
    }

    /// Labels in capitals: always on console, a detail on premium.
    pub fn caps_labels(&self) -> bool {
        self.is_console() || self.details.contains(Detail::CapsLabels)
    }

    /// The Start island is a hexagon: always on console, a detail on premium.
    pub fn hexagon_start(&self) -> bool {
        self.is_console() || self.details.contains(Detail::HexagonIsland)
    }
}

/// How tightly a horizontal bar is packed, from its thickness: 48 and above,
/// 40 to 47, under 40.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Density {
    Comfortable,
    Compact,
    Thin,
}

// ###############
// # Orientation #
// ###############

/// Which way a bar runs. The main axis is the bar's length, the cross axis its
/// thickness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    /// Top/bottom edges: main = x, cross = y.
    Horizontal,
    /// Left/right edges: main = y, cross = x.
    Vertical,
}

impl From<DockEdge> for Orientation {
    fn from(edge: DockEdge) -> Self {
        match edge {
            DockEdge::Top | DockEdge::Bottom => Orientation::Horizontal,
            DockEdge::Left | DockEdge::Right => Orientation::Vertical,
        }
    }
}

// ###############
// # Module kind #
// ###############

/// Every element kind a bar lays out. A kind with no widget yet is skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleKind {
    StartButton,
    WindowList,
    Media,
    Telemetry,
    QuickSettings,
    /// The world clocks before the clock, by how many show.
    WorldClocks(u8),
    Clock,
    /// The tray's "Show hidden icons" chevron, while an icon is hidden or
    /// folded.
    TrayChevron,
    /// A tray icon on the bar, by its place in the bar's order.
    TrayIcon(u8),
    /// One of Hexway's own indicators, closing the tray group.
    Indicator(IndicatorKind),
    /// The Notifications element, beside the clock.
    Bell,
    /// The History element, just before the bell by default.
    History,
    /// The red dot opening the status side while a recording runs; a click
    /// stops it.
    RecordingDot,
    /// A top bar's cell for the run under way, or for the watched windows.
    Chip(crate::ui::widgets::BarChipKind, crate::ui::widgets::ChipSize),
    /// A top bar's name of the app in front on its screen, by the whole
    /// name's room.
    AppName(u16),
    /// An entry of that app's own menu bar after the name, by its place, and the
    /// double arrow for the ones that do not fit, each by its room.
    AppEntry(u8, u16),
    AppRest(u16),
}

// ################
// # Widget frame #
// ################

/// The look every element of one bar draws in.
#[derive(Clone, Copy)]
pub struct BarLook<'look> {
    pub palette: &'look Palette,
    pub spec: &'look BarSpec,
    /// The language the bar's words are in.
    pub catalog: &'look Catalog,
    /// Whether the bar floats over windows, popped out, rather than
    /// reserving its band.
    pub floating: bool,
    /// How much of a call for attention plays.
    pub attention: AttentionShown,
    /// What the apps' badges draw with.
    pub badges: super::window_list::BadgeLook,
    /// What the bar's glass is drawn with, while it has some; `palette` is
    /// then one of its own.
    pub glass: Option<&'look GlassBar>,
    /// Whether another window draws the ground under the bar.
    pub ground_lent: bool,
}

/// What a widget receives at draw time: where it sits, its interaction state,
/// and the look.
pub struct WidgetFrame<'frame> {
    pub bounds: LogicalRect,
    /// How much larger than at rest the bounds are, for what is drawn at a size
    /// of its own in them.
    pub grown: f32,
    pub state: WidgetState,
    /// The element sits at its compact footprint: always on a slim bar, and
    /// on any bar too short for the full one.
    pub compact: bool,
    /// How much of the media controls shows.
    pub media_fit: MediaFit,
    pub look: &'frame BarLook<'frame>,
}
