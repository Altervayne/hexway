//! The quick settings panel the status cluster opens: Windows' current media
//! session as one row (a click shows the media panel in its place), the
//! Wi-Fi and Bluetooth tiles that turn their radios on and off (Wi-Fi's end
//! opening Windows' own list), the strip under them while Bluetooth waits to
//! be kept off or Windows refused a change, Hexway's own Quiet mode and Focus
//! tiles, the volume with its mute, its
//! slider and its number, the volume of each app one level deeper, the
//! output device, the network with Windows' verdict and today's rates,
//! energy saver and the power mode, Airplane mode, Do not disturb and Night
//! light as rows that open Windows' own pages and say so, and the footer
//! with the battery and the way to Hexway's own settings. Only real toggles
//! look like toggles. While a slider is dragged its thumb follows the
//! pointer, not the readings, so it never jumps back on an echo. While the
//! pointer is over the mixer its rows hold still: a session that ends greys
//! out there and leaves once the pointer does.

// Submodules.
#[cfg(test)]
mod copy_budget_tests;
#[cfg(test)]
mod connection_budget_tests;
mod draw;
mod draw_calm;
mod draw_connection;
mod draw_links;
mod geometry;
mod input;
#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod radio_input_tests;
mod targets;

// -- Crate Imports --
use super::chrome::PanelFrame;
use super::connection_view::{RadioName, RadioStrip};
use super::status_view::{MixerFeed, MixerLine, QuickSettingsFeed};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{DpiScale, LogicalSize, TextStyle};
use crate::ui::bar::StatusImage;
use crate::ui::copy::{KEEP_OFF, RADIO_REFUSED};
use crate::ui::start::{IconRequest, icon_key};
use crate::ui::widgets::{art_key, format_rate_compact};
use geometry::{Geometry, STRIP_LINE, STRIP_MORE, Sections};

/// What the pointer or the keys can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    MediaRow,
    MediaPlay,
    Tile(RadioName),
    /// Wi-Fi's end: Windows' own list.
    WifiList,
    KeepOff,
    /// Quiet mode's tile and Focus's.
    Quiet,
    Focus,
    Mute,
    Volume,
    Mixer,
    SessionMute(u64),
    SessionVolume(u64),
    Output,
    EnergySaver,
    PowerMode,
    /// Airplane mode, Do not disturb, Night light, by place.
    Link(usize),
    Gear,
}

/// The quick settings panel's state.
pub struct QuickSettingsPanel {
    feed: QuickSettingsFeed,
    catalog: &'static Catalog,
    style: BarStyle,
    frame: PanelFrame,
    hovered: Option<Target>,
    pressed: Option<Target>,
    /// Keys moved the focus last: focus rings show.
    keyboard: bool,
    focus: Target,
    /// A slider being dragged, and the level its thumb shows.
    drag: Option<(Target, u8)>,
    /// The mixer's rows in view, as the screen allows.
    mixer_rows: usize,
    /// The mixer's scroll, in DIPs.
    scroll: f32,
    wheel_rest: i32,
    /// The strip's button as wide as its word, and the lines a refusal
    /// wraps to, as measured.
    keep_off_width: f32,
    refusal_lines: usize,
    /// The tallest the panel may be, and how far its rows above the footer
    /// are scrolled when it is taller.
    most: f32,
    body_scroll: f32,
}

impl QuickSettingsPanel {
    pub fn new(feed: QuickSettingsFeed, catalog: &'static Catalog, style: BarStyle) -> QuickSettingsPanel {
        let mut panel = QuickSettingsPanel {
            feed,
            catalog,
            style,
            frame: PanelFrame::default(),
            hovered: None,
            pressed: None,
            keyboard: false,
            focus: Target::Mute,
            drag: None,
            mixer_rows: geometry::MIXER_ROWS,
            scroll: 0.0,
            wheel_rest: 0,
            keep_off_width: 80.0,
            refusal_lines: 2,
            most: f32::INFINITY,
            body_scroll: 0.0,
        };
        let targets = panel.targets();
        let first_tile = targets.iter().find(|target| matches!(target, Target::Tile(_)));
        panel.focus = first_tile.or(targets.first()).copied().unwrap_or(Target::Mute);
        panel
    }

    /// Take a new feed. While the pointer is over the mixer its rows keep
    /// their places: one that left stays, greyed, and a new one waits.
    pub fn set_feed(&mut self, mut feed: QuickSettingsFeed) {
        let over_mixer = matches!(self.hovered, Some(Target::SessionMute(_) | Target::SessionVolume(_)));
        if let (true, MixerFeed::Open(held), MixerFeed::Open(new)) = (over_mixer, &self.feed.mixer, &mut feed.mixer) {
            let rows: Vec<MixerLine> = held
                .iter()
                .map(|held| {
                    new.iter().find(|line| line.key == held.key).cloned().unwrap_or(MixerLine {
                        ended: true,
                        ..held.clone()
                    })
                })
                .collect();
            *new = rows;
        }
        self.feed = feed;
        self.clamp_scroll();
        if !self.targets().contains(&self.focus) {
            self.focus = Target::Mute;
        }
    }

    /// Whether the network row writes `rates` as it writes the rates it has.
    pub fn shows_rates(&self, rates: Option<(u64, u64)>) -> bool {
        let written = |rates: Option<(u64, u64)>| rates.map(|(down, up)| (format_rate_compact(down), format_rate_compact(up)));
        written(rates) == written(self.feed.rates)
    }

    /// Whether the mixer shows.
    pub fn mixer_open(&self) -> bool {
        matches!(self.feed.mixer, MixerFeed::Open(_))
    }

    /// Where the panel sits against its bar.
    pub fn set_frame(&mut self, frame: PanelFrame) {
        self.frame = frame;
    }

    pub fn frame(&self) -> PanelFrame {
        self.frame.clone()
    }

    /// Show as many mixer rows as fit a panel no taller than `most`; past
    /// them, the rows above the footer scroll.
    pub fn fit_height(&mut self, most: f32) {
        self.most = most - self.frame.margins_across();
        self.fit_rows();
    }

    /// The mixer rows that fit the height the panel has, for the sections
    /// it shows.
    fn fit_rows(&mut self) {
        let wanted = self.mixer_lines().len();
        self.mixer_rows = Geometry::mixer_rows_within(self.sections(), wanted, self.most);
        self.clamp_scroll();
    }

    /// Measure the strip's button and how many lines a refusal takes.
    pub fn fit_text(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        let caption = |text: &str| measure(text, TextStyle::Caption).ceil();
        self.keep_off_width = caption(self.catalog.text(KEEP_OFF)) + 16.0;
        let room = geometry::WIDTH - 32.0 - 24.0;
        self.refusal_lines = if caption(self.catalog.text(RADIO_REFUSED)) <= room { 1 } else { 2 };
        self.fit_rows();
    }

    /// The window's size: the panel and its shadow's margin.
    pub fn size(&self) -> LogicalSize {
        self.frame.window_size(LogicalSize {
            width: geometry::WIDTH,
            height: self.geometry().height,
        })
    }

    /// The pictures the panel wants at `scale`: the media row's art or its
    /// player's icon, and each mixer row's app icon.
    pub fn wanted_images(&self, scale: DpiScale) -> Vec<StatusImage> {
        let pixels = |side: f32| scale.logical_to_physical(side).max(1) as u32;
        let mut wanted = Vec::new();
        if let Some(media) = &self.feed.media {
            if let Some(art) = media.art {
                wanted.push(StatusImage::Art {
                    key: art_key(art, pixels(32.0)),
                    art,
                    pixels: pixels(32.0),
                });
            }
            wanted.extend(media.icon.iter().map(|icon| icon_image(icon, pixels(16.0))));
        }
        let icons = self.mixer_lines().iter().filter_map(|line| line.icon.as_ref());
        wanted.extend(icons.map(|icon| icon_image(icon, pixels(24.0))));
        wanted
    }

    /// Which of the panel's optional sections show.
    fn sections(&self) -> Sections {
        let strip = match self.feed.strip {
            RadioStrip::None => None,
            RadioStrip::KeepOff => Some(STRIP_LINE),
            RadioStrip::Refused => Some(STRIP_LINE + STRIP_MORE * (self.refusal_lines.max(1) - 1) as f32),
        };
        Sections {
            media: self.feed.media.is_some(),
            tiles: self.feed.radios.len().min(2),
            strip,
            battery: self.feed.power.battery.is_some(),
        }
    }

    fn geometry(&self) -> Geometry {
        let mixer = self.mixer_open().then(|| self.mixer_lines().len().min(self.mixer_rows));
        Geometry::new(self.sections(), mixer).within(self.most, self.body_scroll)
    }

    fn mixer_lines(&self) -> &[MixerLine] {
        match &self.feed.mixer {
            MixerFeed::Open(lines) => lines,
            MixerFeed::Off | MixerFeed::Closed => &[],
        }
    }

    /// Keep the mixer's scroll inside its rows, and the body's inside what
    /// overflows.
    fn clamp_scroll(&mut self) {
        let hidden = self.mixer_lines().len().saturating_sub(self.mixer_rows);
        self.scroll = self.scroll.clamp(0.0, hidden as f32 * geometry::ROW);
        let overflow = self.geometry().overflow;
        self.body_scroll = self.body_scroll.clamp(0.0, overflow);
    }
}

fn icon_image(icon: &crate::ui::start::IconOf, pixels: u32) -> StatusImage {
    StatusImage::Icon(IconRequest {
        key: icon_key(icon, pixels),
        of: icon.clone(),
        pixels,
    })
}
