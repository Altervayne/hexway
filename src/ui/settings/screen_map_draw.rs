//! The Screens page's map: the connected screens as Windows arranges them,
//! each with its number, its size and scaling where they fit, a Main tag,
//! and its bar drawn as a plain band on its edge, or a dock's two, never
//! orange. The selected
//! screen wears the accent ring. Near an edge, a click moves that screen's
//! bar there, and the strip it would go to shows under the pointer; anywhere
//! else, a click selects the screen. Identify sits under the map.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::ScreenLine;
use super::row_controls::RowButton;
use super::target::Target;
use crate::config::{BarForm, BarWidth, DockEdge};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::{
    BUTTON_HEIGHT, ButtonKind, button_width, desktop_layout, draw_focus_ring, edge_strip,
};

/// The map's stage height, and the gap before Identify.
pub(in crate::ui) const MAP_HEIGHT: f32 = 240.0;
pub(in crate::ui) const MAP_GAP: f32 = 12.0;
/// The stage's padding around the arranged screens.
const STAGE_PADDING: f32 = 12.0;
/// A bar's band in the map, and a Wide one's.
const BAND: f32 = 6.0;
const WIDE_BAND: f32 = 14.0;
/// A dock's top bar, the thinner of its two, clear of the Main tag.
const TOP_BAND: f32 = 3.0;

impl SettingsView {
    /// The map and Identify in `bounds`.
    pub(in crate::ui) fn draw_screen_map(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let stage = LogicalRect {
            bottom: bounds.top + MAP_HEIGHT,
            ..bounds
        };
        context.fill_shape(&self.plate(stage, 8.0), Fill::Solid(palette.surface_base))?;
        context.outline_shape(&self.plate(stage, 8.0), palette.stroke_subtle)?;
        let boxes: Vec<_> = self.model.screens.iter().map(|line| line.bounds).collect();
        let rects = desktop_layout(&boxes, stage, STAGE_PADDING);
        let selected = self.selected_screen();
        let lines = self.model.screens.clone();
        for (index, (line, rect)) in lines.iter().zip(&rects).enumerate() {
            self.draw_map_screen(context, palette, line, *rect, index)?;
            if index == selected {
                let ring = LogicalRect {
                    left: rect.left - 3.0,
                    top: rect.top - 3.0,
                    right: rect.right + 3.0,
                    bottom: rect.bottom + 3.0,
                };
                context.stroke_shape(&self.plate(ring, 9.0), 2.0, palette.accent)?;
            }
            if self.shows_focus(Target::MapScreen(index)) {
                draw_focus_ring(context, palette, self.style, *rect, 6.0)?;
            }
        }
        let identify = self.catalog.text(copy::IDENTIFY);
        let width = button_width(context, identify, false);
        let button = LogicalRect {
            left: bounds.left,
            top: stage.bottom + MAP_GAP,
            right: bounds.left + width,
            bottom: stage.bottom + MAP_GAP + BUTTON_HEIGHT,
        };
        self.draw_row_button(
            context,
            palette,
            button,
            RowButton {
                label: identify,
                target: Target::Identify,
                kind: ButtonKind::Plain,
                disabled: false,
            },
        )
    }

    /// One screen of the map in `rect`, its edges answering first.
    fn draw_map_screen(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        line: &ScreenLine,
        rect: LogicalRect,
        index: usize,
    ) -> Result<(), RenderError> {
        context.fill_shape(&self.plate(rect, 6.0), Fill::Solid(palette.surface_control))?;
        context.outline_shape(&self.plate(rect, 6.0), palette.stroke_strong)?;
        let bar = line.bar;
        if bar.enabled {
            let edge = bar.shown_edge();
            let band = if !edge.is_horizontal() && bar.width == BarWidth::Wide {
                WIDE_BAND
            } else {
                BAND
            };
            for piece in bar_pieces(rect, edge, band, bar.form) {
                context.fill_shape(&self.plate(piece, 1.0), Fill::Solid(palette.text_secondary))?;
            }
        } else {
            let words = LogicalRect {
                top: rect.bottom - 30.0,
                bottom: rect.bottom - 14.0,
                ..rect
            };
            context.draw_text(
                self.catalog.text(copy::NO_BAR),
                TextStyle::Caption,
                words,
                palette.text_tertiary,
                TextAlignment::Center,
            )?;
        }
        let number = line.number.to_string();
        let room = rect.width() - 24.0;
        if room >= context.measure_text(&number, TextStyle::Heading).width && rect.height() >= 40.0 {
            let number_box = LogicalRect {
                left: rect.left + 12.0,
                top: rect.top + 8.0,
                right: rect.right - 12.0,
                bottom: rect.top + 36.0,
            };
            context.draw_text(
                &number,
                TextStyle::Heading,
                number_box,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
            let meta = self.catalog.fill(
                copy::SCREEN_META,
                [
                    &(line.bounds.right - line.bounds.left).to_string(),
                    &(line.bounds.bottom - line.bounds.top).to_string(),
                    &line.scale_percent.to_string(),
                ],
            );
            let fits = context.measure_text(&meta, TextStyle::Caption).width <= room;
            if fits && rect.height() >= 72.0 {
                let meta_box = LogicalRect {
                    top: rect.top + 36.0,
                    bottom: rect.top + 52.0,
                    ..number_box
                };
                context.draw_text(
                    &meta,
                    TextStyle::Caption,
                    meta_box,
                    palette.text_secondary,
                    TextAlignment::Leading,
                )?;
            }
        }
        if bar.is_main {
            self.draw_main_tag(context, palette, rect)?;
        }
        // A dock's bars keep their edges, so a click there only selects.
        let edges = [DockEdge::Top, DockEdge::Bottom, DockEdge::Left, DockEdge::Right];
        for edge in edges.into_iter().filter(|_| !bar.is_dock_form()) {
            let target = Target::MapEdge(index, edge);
            let strip = edge_strip(rect, edge);
            if self.hover == Some(target) {
                context.fill_rect(strip, palette.accent_wash_strong)?;
            }
            self.hits.push((strip, target));
        }
        self.hits.push((rect, Target::MapScreen(index)));
        Ok(())
    }

    /// The Main tag, 8 in from `rect`'s top right, where it fits.
    fn draw_main_tag(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        rect: LogicalRect,
    ) -> Result<(), RenderError> {
        let word = self.catalog.text(copy::MAIN_TAG);
        let width = (context.measure_text(word, TextStyle::Label).width + 12.0).ceil();
        if width + 16.0 > rect.width() - 40.0 || rect.height() < 40.0 {
            return Ok(());
        }
        let tag = LogicalRect {
            left: rect.right - 8.0 - width,
            top: rect.top + 8.0,
            right: rect.right - 8.0,
            bottom: rect.top + 26.0,
        };
        context.fill_shape(&self.plate(tag, 4.0), Fill::Solid(palette.surface_pressed))?;
        context.draw_text(
            word,
            TextStyle::Label,
            tag,
            palette.text_secondary,
            TextAlignment::Center,
        )
    }
}

/// A bar's band along `edge` of a screen, inset 4: one piece docked, its
/// two islands' worth as islands, and as a
/// dock its two bars, a thin strip along the top and a centred row below.
fn bar_pieces(rect: LogicalRect, edge: DockEdge, band: f32, form: BarForm) -> Vec<LogicalRect> {
    let inner = LogicalRect {
        left: rect.left + 4.0,
        top: rect.top + 4.0,
        right: rect.right - 4.0,
        bottom: rect.bottom - 4.0,
    };
    if form == BarForm::Dock {
        let top = LogicalRect { bottom: inner.top + TOP_BAND, ..inner };
        let inset = (inner.width() * 0.3).round();
        let dock = LogicalRect { left: inner.left + inset, top: inner.bottom - band, right: inner.right - inset, ..inner };
        return vec![top, dock];
    }
    let strip = match edge {
        DockEdge::Bottom => LogicalRect {
            top: inner.bottom - band,
            ..inner
        },
        DockEdge::Top => LogicalRect {
            bottom: inner.top + band,
            ..inner
        },
        DockEdge::Left => LogicalRect {
            right: inner.left + band,
            ..inner
        },
        DockEdge::Right => LogicalRect {
            left: inner.right - band,
            ..inner
        },
    };
    if form == BarForm::Docked {
        return vec![strip];
    }
    // The Start island leads and the status island closes, as on the bar.
    if edge.is_horizontal() {
        let length = strip.width();
        vec![
            LogicalRect {
                right: strip.left + (length * 0.35).round(),
                ..strip
            },
            LogicalRect {
                left: strip.right - (length * 0.25).round(),
                ..strip
            },
        ]
    } else {
        let length = strip.height();
        vec![
            LogicalRect {
                bottom: strip.top + (length * 0.35).round(),
                ..strip
            },
            LogicalRect {
                top: strip.bottom - (length * 0.25).round(),
                ..strip
            },
        ]
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BAND, TOP_BAND, bar_pieces};
    use crate::config::{BarForm, DockEdge};
    use crate::render::LogicalRect;

    #[test]
    fn a_dock_screen_draws_a_thin_top_bar_and_a_centred_dock_below() {
        let screen = LogicalRect { left: 0.0, top: 0.0, right: 208.0, bottom: 120.0 };
        let pieces = bar_pieces(screen, DockEdge::Bottom, BAND, BarForm::Dock);
        let [top, dock] = pieces.as_slice() else {
            panic!("two bars, got {}", pieces.len());
        };
        assert_eq!((top.left, top.top, top.right, top.bottom), (4.0, 4.0, 204.0, 4.0 + TOP_BAND));
        assert_eq!((dock.left, dock.top, dock.right, dock.bottom), (64.0, 116.0 - BAND, 144.0, 116.0));
        assert_eq!(bar_pieces(screen, DockEdge::Bottom, BAND, BarForm::Docked).len(), 1);
    }
}
