//! The wheel and the middle button on a bar. Only a status element takes
//! them (the quick settings group, the media chip); anywhere else they do
//! nothing, and they never move hover or press, so a turn of the wheel over
//! the window list changes nothing on screen. A part notch from a smooth
//! wheel or a touchpad waits for the rest of its notch while the pointer
//! stays over the same element; a middle click is a press and a release on
//! the same element. Each whole notch and each click is handed up with the
//! place the volume popup stands by: the volume's glyph in the cluster, the
//! media controls themselves.

// -- Crate Imports --
use super::Bar;
use super::layout::WidgetPath;
use super::spec::ModuleKind;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::status::IndicatorKind;
use crate::ui::widgets::volume_glyph_rect;

/// One wheel notch, as Windows counts the wheel.
const NOTCH: i32 = 120;

/// The wheel or the middle button, in bar-local logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StatusPointer {
    /// The wheel turned; `delta` is positive away from the person.
    Wheel { position: LogicalPoint, delta: i32 },
    MiddlePressed { position: LogicalPoint },
    MiddleReleased { position: LogicalPoint },
}

/// What a status element was asked to do with the volume, and the rect, in
/// bar DIPs, the volume popup stands by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StatusGesture {
    /// Whole notches, positive away from the person.
    Notches { notches: i32, anchor: LogicalRect },
    MiddleClick { anchor: LogicalRect },
}

/// What the wheel and the middle button left on a status element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct StatusHold {
    /// The element the wheel last turned over, and the part of a notch it
    /// has not used.
    pub(super) wheel: Option<(WidgetPath, i32)>,
    /// The element a middle press went down on, until its release.
    pub(super) middle: Option<WidgetPath>,
}

impl Bar {
    /// Fold the wheel or the middle button into the status element under it,
    /// and hand up what it makes: whole notches, or a middle click.
    pub fn on_status_pointer(&mut self, event: StatusPointer) -> Option<StatusGesture> {
        match event {
            StatusPointer::Wheel { position, delta } => {
                let mut notches = 0;
                self.status_hold.wheel = self.status_at(position).map(|path| {
                    let rest = match self.status_hold.wheel {
                        Some((last, rest)) if last == path => rest,
                        _ => 0,
                    };
                    let total = rest.saturating_add(delta);
                    notches = total / NOTCH;
                    (path, total % NOTCH)
                });
                let path = self.status_hold.wheel.map(|(path, _)| path)?;
                (notches != 0).then(|| StatusGesture::Notches {
                    notches,
                    anchor: self.volume_anchor(path),
                })
            }
            StatusPointer::MiddlePressed { position } => {
                self.status_hold.middle = self.status_at(position);
                None
            }
            StatusPointer::MiddleReleased { position } => {
                let pressed = self.status_hold.middle.take()?;
                (self.status_at(position) == Some(pressed)).then(|| StatusGesture::MiddleClick {
                    anchor: self.volume_anchor(pressed),
                })
            }
        }
    }

    /// The rect the volume popup stands by for the element at `path`.
    fn volume_anchor(&self, path: WidgetPath) -> LogicalRect {
        let element = self.layout.elements.iter().find(|element| element.path == path);
        match element {
            Some(element) if element.kind == ModuleKind::QuickSettings => {
                volume_glyph_rect(element.visual, &self.spec)
            }
            Some(element) => element.visual,
            None => LogicalRect::default(),
        }
    }

    /// Which status element is under `position`, from the last frame.
    pub fn status_kind_at(&self, position: LogicalPoint) -> Option<ModuleKind> {
        self.layout
            .elements
            .iter()
            .filter(|element| {
                matches!(
                    element.kind,
                    ModuleKind::QuickSettings
                        | ModuleKind::Media
                        | ModuleKind::Bell
                        | ModuleKind::History
                        | ModuleKind::Indicator(IndicatorKind::Language)
                )
            })
            .find(|element| element.hit.is_some_and(|hit| hit.contains(position)))
            .map(|element| element.kind)
    }

    /// The status element whose hit area holds `position`, from the last
    /// frame.
    fn status_at(&self, position: LogicalPoint) -> Option<WidgetPath> {
        self.layout
            .elements
            .iter()
            .filter(|element| matches!(element.kind, ModuleKind::QuickSettings | ModuleKind::Media))
            .find(|element| element.hit.is_some_and(|hit| hit.contains(position)))
            .map(|element| element.path)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::StatusPointer;
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::bar::layout::{PlacedElement, WidgetPath, Zone};
    use crate::ui::bar::layout_tests::spec;
    use crate::ui::bar::{Bar, ModuleKind};

    fn bar_with(kind: ModuleKind) -> Bar {
        let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        let mut bar = Bar::new(look, crate::locale::Catalog::english());
        let rect = LogicalRect {
            left: 100.0,
            top: 0.0,
            right: 192.0,
            bottom: 48.0,
        };
        bar.layout.elements.push(PlacedElement {
            path: WidgetPath {
                zone: Zone::End,
                index: 1,
                item: 0,
            },
            kind,
            visual: rect,
            hit: Some(rect),
            container: 0,
            compact: false,
        });
        bar
    }

    fn at(x: f32) -> LogicalPoint {
        LogicalPoint { x, y: 20.0 }
    }

    #[test]
    fn a_status_element_keeps_part_notches_and_its_middle_press_alone() {
        let mut bar = bar_with(ModuleKind::QuickSettings);
        bar.on_status_pointer(StatusPointer::Wheel {
            position: at(120.0),
            delta: 90,
        });
        assert_eq!(bar.status_hold.wheel.map(|(_, rest)| rest), Some(90));
        bar.on_status_pointer(StatusPointer::Wheel {
            position: at(130.0),
            delta: 90,
        });
        assert_eq!(bar.status_hold.wheel.map(|(_, rest)| rest), Some(60), "a notch used");
        bar.on_status_pointer(StatusPointer::Wheel {
            position: at(20.0),
            delta: 90,
        });
        assert_eq!(bar.status_hold.wheel, None, "off the element nothing is kept");
        let wheel = bar.on_status_pointer(StatusPointer::Wheel {
            position: at(130.0),
            delta: 300,
        });
        assert!(matches!(wheel, Some(super::StatusGesture::Notches { notches: 2, .. })));
        assert_eq!(bar.status_hold.wheel.map(|(_, rest)| rest), Some(60));
        bar.on_status_pointer(StatusPointer::MiddlePressed { position: at(150.0) });
        assert!(bar.status_hold.middle.is_some());
        let click = bar.on_status_pointer(StatusPointer::MiddleReleased { position: at(150.0) });
        assert!(matches!(click, Some(super::StatusGesture::MiddleClick { .. })));
        assert!(bar.status_hold.middle.is_none());
        bar.on_status_pointer(StatusPointer::MiddlePressed { position: at(150.0) });
        let elsewhere = bar.on_status_pointer(StatusPointer::MiddleReleased { position: at(20.0) });
        assert_eq!(elsewhere, None, "a release off the element is no click");
    }

    #[test]
    fn other_elements_take_neither_the_wheel_nor_the_middle_button() {
        let mut bar = bar_with(ModuleKind::Clock);
        bar.on_status_pointer(StatusPointer::Wheel {
            position: at(120.0),
            delta: 240,
        });
        bar.on_status_pointer(StatusPointer::MiddlePressed { position: at(120.0) });
        assert_eq!(bar.status_hold, super::StatusHold::default());
    }
}
