//! What one bar is drawn to: its edge, form, aesthetic, band, and details, as
//! the resolved settings give them, plus the axis vocabulary the layout is
//! written in and what a widget receives at draw time. The density class is
//! derived from the thickness here, never stored.

// -- Crate Imports --
use crate::config::{BarForm, BarLineup, BarModule, BarStyle, BarWidth, Detail, Details, DockEdge, StatusIcons};
use crate::locale::Catalog;
use crate::render::LogicalRect;
use crate::render::theme::Palette;
use crate::ui::status::{AttentionShown, IndicatorKind};
use crate::ui::widget::WidgetState;
use super::media_fit::MediaFit;

// ############
// # Bar spec #
// ############

/// One bar's look, straight from the resolved settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarSpec {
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
}

impl BarSpec {
    /// Whether the clock shows seconds.
    pub fn shows_seconds(&self) -> bool {
        self.is_console() || self.clock_seconds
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

    /// Whether the slim class applies: a vertical bar of the narrow width.
    pub fn is_slim(&self) -> bool {
        self.orientation() == Orientation::Vertical && self.vertical_width == BarWidth::Slim
    }

    /// Whether the Wide class applies.
    pub fn is_wide(&self) -> bool {
        self.orientation() == Orientation::Vertical && self.vertical_width == BarWidth::Wide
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
}

// ################
// # Widget frame #
// ################

/// The look every element of one bar draws in.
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
}

/// What a widget receives at draw time: where it sits, its interaction state,
/// and the look.
pub struct WidgetFrame<'frame> {
    pub bounds: LogicalRect,
    pub state: WidgetState,
    /// The element sits at its compact footprint: always on a slim bar, and
    /// on any bar too short for the full one.
    pub compact: bool,
    /// How much of the media controls shows.
    pub media_fit: MediaFit,
    pub look: &'frame BarLook<'frame>,
}
