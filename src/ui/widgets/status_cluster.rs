//! The status cluster: the network, volume and battery glyphs on one plate,
//! one hit target that opens the quick settings panel, and the place the
//! wheel and the middle button change the volume. Which glyphs show is the
//! bar's spec (the battery only on a machine that has one); each keeps its
//! slot whatever it shows, so the cluster's length never moves with a level,
//! a connection or a language. Along a horizontal bar the glyphs sit 6
//! apart inside 10 of padding; a slim bar stacks them 8 apart inside 4; a Wide
//! bar gives each a row with its words, a name trimming, a number never.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use crate::config::StatusIcon;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::{BarSpec, Orientation, WidgetFrame};
use crate::ui::copy::{
    NETWORK_ETHERNET, NETWORK_NOT_CONNECTED, NETWORK_WIFI, ShownText, VOLUME_MUTED_WORD, VOLUME_NO_OUTPUT,
    battery_wide,
};
use crate::ui::glyphs::battery_glyph::draw_battery;
use crate::ui::glyphs::network_glyphs::draw_network;
use crate::ui::glyphs::status_glyphs::draw_volume;
use crate::ui::status::{BatteryShown, LinkShown, NetworkShown, OutputKind, VolumeShown};
use crate::ui::widget::{Widget, WidgetAction};

/// A status glyph's side on the bar, the padding at a horizontal and a slim
/// cluster's ends, and the gaps between glyphs along a horizontal and a slim
/// bar.
const GLYPH: f32 = 20.0;
const PADDING: f32 = 10.0;
const STACKED_PADDING: f32 = 4.0;
const GAP: f32 = 6.0;
const STACKED_GAP: f32 = 8.0;
/// A Wide row's height and the gap between rows.
const ROW: f32 = 28.0;
const ROW_GAP: f32 = 4.0;
/// Where a Wide row's glyph and words start, and where its words end, from
/// the element's start.
const WIDE_GLYPH_LEFT: f32 = 10.0;
pub(in crate::ui) const WIDE_WORDS: (f32, f32) = (40.0, 216.0);

/// What the cluster shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct ClusterState {
    pub(in crate::ui) volume: VolumeShown,
    /// The output's name and kind, on a bar that writes words.
    pub(in crate::ui) device: Option<(ShownText, OutputKind)>,
    pub(in crate::ui) network: NetworkShown,
    /// The volume as the system holds it, which the card says: a bar that
    /// writes no words draws only the glyph's step of it.
    pub(in crate::ui) heard: VolumeShown,
    /// Nothing is connected and no radio is on.
    pub(in crate::ui) airplane: bool,
    pub(in crate::ui) battery: Option<BatteryShown>,
}

pub(in crate::ui) struct StatusCluster {
    state: Rc<RefCell<ClusterState>>,
}

impl StatusCluster {
    pub(in crate::ui) fn new(state: Rc<RefCell<ClusterState>>) -> StatusCluster {
        StatusCluster { state }
    }
}

/// The cluster's length along the bar for `count` glyphs.
pub(in crate::ui) fn cluster_main(spec: &BarSpec, count: usize) -> f32 {
    let count = count.max(1) as f32;
    match spec.orientation() {
        Orientation::Horizontal => PADDING * 2.0 + GLYPH * count + GAP * (count - 1.0),
        Orientation::Vertical if spec.is_wide() => ROW * count + ROW_GAP * (count - 1.0),
        Orientation::Vertical => STACKED_PADDING * 2.0 + GLYPH * count + STACKED_GAP * (count - 1.0),
    }
}

/// Where each shown icon's glyph sits in a cluster element of `bounds`, in
/// Windows' order: along a horizontal bar, down a slim one, at the start of
/// each row on a Wide one.
pub(in crate::ui) fn glyph_rects(bounds: LogicalRect, spec: &BarSpec) -> Vec<(StatusIcon, LogicalRect)> {
    let icons = StatusIcon::ALL.into_iter().filter(|icon| spec.status_icons.contains(*icon));
    let square = |left: f32, top: f32| LogicalRect {
        left,
        top,
        right: left + GLYPH,
        bottom: top + GLYPH,
    };
    let middle_x = (bounds.left + bounds.right - GLYPH) / 2.0;
    let middle_y = (bounds.top + bounds.bottom - GLYPH) / 2.0;
    let count = spec.status_icons.count() as f32;
    let stack = GLYPH * count + STACKED_GAP * (count - 1.0);
    let stack_top = bounds.top + (bounds.height() - stack).max(0.0) / 2.0;
    icons
        .enumerate()
        .map(|(index, icon)| {
            let place = index as f32;
            let rect = match spec.orientation() {
                Orientation::Horizontal => square(bounds.left + PADDING + place * (GLYPH + GAP), middle_y),
                Orientation::Vertical if spec.is_wide() => {
                    square(bounds.left + WIDE_GLYPH_LEFT, bounds.top + place * (ROW + ROW_GAP) + (ROW - GLYPH) / 2.0)
                }
                Orientation::Vertical => square(middle_x, stack_top + place * (GLYPH + STACKED_GAP)),
            };
            (icon, rect)
        })
        .collect()
}

/// Where the volume's glyph sits in a cluster element of `bounds`: the
/// volume's slot, else the cluster's first glyph.
pub(in crate::ui) fn volume_glyph_rect(bounds: LogicalRect, spec: &BarSpec) -> LogicalRect {
    let rects = glyph_rects(bounds, spec);
    rects
        .iter()
        .find(|(icon, _)| *icon == StatusIcon::Volume)
        .or(rects.first())
        .map_or(bounds, |(_, rect)| *rect)
}

impl Widget for StatusCluster {
    fn is_interactive(&self) -> bool {
        true
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenQuickSettings
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let spec = frame.look.spec;
        let palette = frame.look.palette;
        let state = self.state.borrow();
        let finish = if spec.is_console() { GlyphFinish::Square } else { GlyphFinish::Round };
        let ink = palette.text_primary;
        for (icon, glyph) in glyph_rects(frame.bounds, spec) {
            match icon {
                StatusIcon::Network => draw_network(context, glyph, (&state.network, state.airplane), ink, palette, finish)?,
                StatusIcon::Volume => draw_volume(context, glyph, state.volume, ink, palette, finish)?,
                StatusIcon::Battery => {
                    if let Some(battery) = &state.battery {
                        draw_battery(context, glyph, battery, ink, palette, finish)?;
                    }
                }
            }
            if spec.is_wide() {
                let words = LogicalRect {
                    left: frame.bounds.left + WIDE_WORDS.0,
                    top: glyph.top - (ROW - GLYPH) / 2.0,
                    right: frame.bounds.left + WIDE_WORDS.1,
                    bottom: glyph.bottom + (ROW - GLYPH) / 2.0,
                };
                draw_row_words(context, (icon, &state), words, (palette, frame.look.catalog))?;
            }
        }
        Ok(())
    }
}

/// A Wide row's words for `icon`: the network's kind or name, the device
/// and its level, the battery's percent and state.
fn draw_row_words(
    context: &mut RenderContext<'_>,
    (icon, state): (StatusIcon, &ClusterState),
    words: LogicalRect,
    (palette, catalog): (&Palette, &Catalog),
) -> Result<(), RenderError> {
    let plain = |context: &mut RenderContext<'_>, text: &str| {
        context.draw_text(text, TextStyle::Caption, words, palette.text_primary, TextAlignment::Leading)
    };
    match icon {
        StatusIcon::Network => match &state.network {
            NetworkShown::Unknown => Ok(()),
            NetworkShown::NotConnected => plain(context, catalog.text(NETWORK_NOT_CONNECTED)),
            NetworkShown::Connected { name: Some(name), .. } => plain(context, name.as_str()),
            NetworkShown::Connected { link: LinkShown::Wireless, .. } => plain(context, catalog.text(NETWORK_WIFI)),
            NetworkShown::Connected { link: LinkShown::Wired, .. } => plain(context, catalog.text(NETWORK_ETHERNET)),
        },
        StatusIcon::Battery => match &state.battery {
            Some(battery) => plain(context, &battery_wide(battery, catalog)),
            None => Ok(()),
        },
        StatusIcon::Volume => {
            let Some((device, _)) = state.device.as_ref() else {
                return Ok(());
            };
            let value = match state.volume {
                VolumeShown::Level { muted: true, .. } => catalog.text(VOLUME_MUTED_WORD).to_owned(),
                VolumeShown::Level { level, .. } => level.to_string(),
                VolumeShown::NoOutput => {
                    let text = catalog.text(VOLUME_NO_OUTPUT);
                    return context.draw_text(text, TextStyle::Caption, words, palette.text_secondary, TextAlignment::Leading);
                }
                VolumeShown::Unknown => return Ok(()),
            };
            let value_width = context.measure_text(&value, TextStyle::Caption).width.ceil();
            context.draw_text(&value, TextStyle::Caption, words, palette.text_primary, TextAlignment::Trailing)?;
            let name = LogicalRect {
                right: words.right - value_width - 6.0,
                ..words
            };
            context.draw_text(device.as_str(), TextStyle::Caption, name, palette.text_primary, TextAlignment::Leading)
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{cluster_main, glyph_rects, volume_glyph_rect};
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge, StatusIcon, StatusIcons};
    use crate::render::LogicalRect;
    use crate::ui::bar::layout_tests::spec;

    #[test]
    fn the_glyphs_keep_their_slots_and_the_volume_stays_findable() {
        let mut bar = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        let bounds = LogicalRect { left: 100.0, top: 4.0, right: 100.0 + cluster_main(&bar, 3), bottom: 44.0 };
        let lefts: Vec<f32> = glyph_rects(bounds, &bar).iter().map(|(_, rect)| rect.left - bounds.left).collect();
        assert_eq!(lefts, [10.0, 36.0, 62.0]);
        assert_eq!(glyph_rects(bounds, &bar).last().map(|(_, rect)| bounds.right - rect.right), Some(10.0));
        assert_eq!(volume_glyph_rect(bounds, &bar).left, 136.0);
        bar.status_icons = StatusIcons::NONE.with(StatusIcon::Battery).with(StatusIcon::Volume);
        assert_eq!(volume_glyph_rect(bounds, &bar).left, 110.0, "the volume moves up when the network is off");
        bar.status_icons = StatusIcons::NONE.with(StatusIcon::Network);
        assert_eq!(volume_glyph_rect(bounds, &bar).left, 110.0, "no volume: the wheel's popup stands by the first");
        let slim = spec(DockEdge::Left, BarForm::Docked, BarStyle::Console, 48.0, BarWidth::Slim);
        let cell = LogicalRect { left: 8.0, top: 300.0, right: 48.0, bottom: 300.0 + cluster_main(&slim, 3) };
        let tops: Vec<f32> = glyph_rects(cell, &slim).iter().map(|(_, rect)| rect.top - cell.top).collect();
        assert_eq!(tops, [4.0, 32.0, 60.0], "4 inside the cell's ends");
        assert!(glyph_rects(cell, &slim).iter().all(|(_, rect)| rect.left == 18.0), "centred across");
        let wide = spec(DockEdge::Right, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Wide);
        let rows = LogicalRect { left: 8.0, top: 500.0, right: 232.0, bottom: 592.0 };
        let wide_tops: Vec<f32> = glyph_rects(rows, &wide).iter().map(|(_, rect)| rect.top - rows.top).collect();
        assert_eq!(wide_tops, [4.0, 36.0, 68.0]);
    }
}
