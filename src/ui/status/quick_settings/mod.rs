//! The quick settings panel the status cluster opens: Windows' current media
//! session as one row (a click shows the media panel in its place), the
//! volume with its mute, its slider and its number, the volume of each app
//! one level deeper, the output device as a row that opens Windows' sound
//! settings, and the footer's way to Hexway's own settings. While a slider is
//! dragged its thumb follows the pointer, not the readings, so it never jumps
//! back on an echo. While the pointer is over the mixer its rows hold still:
//! a session that ends greys out there and leaves once the pointer does.

// Submodules.
#[cfg(test)]
mod copy_budget_tests;
mod draw;
mod geometry;
mod input;
#[cfg(test)]
mod input_tests;

// -- Crate Imports --
use super::chrome::PanelFrame;
use super::status_view::{MixerFeed, MixerLine, QuickSettingsFeed};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{DpiScale, LogicalSize};
use crate::ui::bar::StatusImage;
use crate::ui::start::{IconRequest, icon_key};
use crate::ui::widgets::art_key;
use geometry::Geometry;

/// What the pointer or the keys can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    MediaRow,
    MediaPlay,
    Mute,
    Volume,
    Mixer,
    SessionMute(u64),
    SessionVolume(u64),
    Output,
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
        };
        panel.focus = panel.targets().first().copied().unwrap_or(Target::Mute);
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

    /// Whether the mixer shows.
    pub fn mixer_open(&self) -> bool {
        matches!(self.feed.mixer, MixerFeed::Open(_))
    }

    /// Where the panel sits against its bar.
    pub fn set_frame(&mut self, frame: PanelFrame) {
        self.frame = frame;
    }

    pub fn frame(&self) -> PanelFrame {
        self.frame
    }

    /// Show as many mixer rows as fit a panel no taller than `most`.
    pub fn fit_height(&mut self, most: f32) {
        let most = most - self.frame.margins_across();
        let wanted = self.mixer_lines().len();
        self.mixer_rows = Geometry::mixer_rows_within(self.feed.media.is_some(), wanted, most);
        self.clamp_scroll();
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

    fn geometry(&self) -> Geometry {
        let mixer = self.mixer_open().then(|| self.mixer_lines().len().min(self.mixer_rows));
        Geometry::new(self.feed.media.is_some(), mixer)
    }

    fn mixer_lines(&self) -> &[MixerLine] {
        match &self.feed.mixer {
            MixerFeed::Open(lines) => lines,
            MixerFeed::Off | MixerFeed::Closed => &[],
        }
    }

    /// Every target in reading order, for Tab.
    fn targets(&self) -> Vec<Target> {
        let mut targets = Vec::new();
        if self.feed.media.is_some() {
            targets.extend([Target::MediaRow, Target::MediaPlay]);
        }
        targets.extend([Target::Mute, Target::Volume]);
        if self.feed.mixer != MixerFeed::Off {
            targets.push(Target::Mixer);
        }
        for line in self.mixer_lines() {
            targets.push(Target::SessionMute(line.key));
            if line.settable {
                targets.push(Target::SessionVolume(line.key));
            }
        }
        targets.extend([Target::Output, Target::Gear]);
        targets
    }

    /// Keep the mixer's scroll inside its rows.
    fn clamp_scroll(&mut self) {
        let hidden = self.mixer_lines().len().saturating_sub(self.mixer_rows);
        self.scroll = self.scroll.clamp(0.0, hidden as f32 * geometry::ROW);
    }
}

fn icon_image(icon: &crate::ui::start::IconOf, pixels: u32) -> StatusImage {
    StatusImage::Icon(IconRequest {
        key: icon_key(icon, pixels),
        of: icon.clone(),
        pixels,
    })
}
