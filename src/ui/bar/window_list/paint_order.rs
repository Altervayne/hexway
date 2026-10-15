//! The order a window button paints in over its pressed or held plate, back
//! to front: the call's plate (attention, an error or a pause) or the
//! console's open ticks, then the face (the app's icon, the title, the hive
//! tab and the running marks or the progress lane, or the overflow's count),
//! then the app's overlay icon in its corner, then the corner mark last, so
//! the attention pip and the watch's mark show whole in their corner over an
//! icon that reaches it. The plate and the pip are apart: the pip is
//! attention's alone, whatever call holds the plate. One order serves every
//! form, edge and style, single and grouped buttons alike.

/// One layer of a window button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ButtonLayer {
    /// The held plate of the call the button makes, with the console's
    /// ticks for attention.
    CallPlate,
    /// The console's ticks on the active window's plate.
    OpenTicks,
    /// The icon or the count, the title and the marks along the plate.
    Face,
    /// The app's overlay icon, or the overflow's disc for one inside it.
    Overlay,
    /// The filled attention pip.
    Pip,
    /// The watch's hollow mark, in the pip's corner.
    WatchMark,
}

/// What a button paints over its plate, back to front: for one holding a
/// call's `plate`, one with the attention `pip`, one `watched`, the active
/// one with `open_ticks`, or one showing an `overlay`.
pub(super) fn button_layers(plate: bool, pip: bool, watched: bool, open_ticks: bool, overlay: bool) -> Vec<ButtonLayer> {
    let mut layers = Vec::with_capacity(4);
    if plate {
        layers.push(ButtonLayer::CallPlate);
    } else if open_ticks {
        layers.push(ButtonLayer::OpenTicks);
    }
    layers.push(ButtonLayer::Face);
    if overlay {
        layers.push(ButtonLayer::Overlay);
    }
    if pip {
        layers.push(ButtonLayer::Pip);
    } else if watched {
        layers.push(ButtonLayer::WatchMark);
    }
    layers
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ButtonLayer, button_layers};
    use crate::config::DockEdge;
    use crate::render::LogicalRect;
    use crate::ui::bar::window_list::marks::{pip_rect, slot_icon_rect};

    const EDGES: [DockEdge; 4] = [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right];

    fn at(layers: &[ButtonLayer], layer: ButtonLayer) -> Option<usize> {
        layers.iter().position(|each| *each == layer)
    }

    /// A plate `cross` across the bar and `length` along it; a labelled
    /// one (a Wide bar's row on a side bar) always runs across the screen.
    fn plate(edge: DockEdge, cross: f32, length: f32, labelled: bool) -> LogicalRect {
        let (width, height) = if edge.is_horizontal() || labelled { (length, cross) } else { (cross, length) };
        LogicalRect { left: 100.0, top: 4.0, right: 100.0 + width, bottom: 4.0 + height }
    }

    fn overlaps(first: LogicalRect, second: LogicalRect) -> bool {
        first.left < second.right && second.left < first.right && first.top < second.bottom && second.top < first.bottom
    }

    fn inside(inner: LogicalRect, outer: LogicalRect) -> bool {
        inner.left >= outer.left && inner.right <= outer.right && inner.top >= outer.top && inner.bottom <= outer.bottom
    }

    #[test]
    fn the_corner_mark_paints_after_the_face_and_the_plates_before_it() {
        for plate in [false, true] {
            for pip in [false, true] {
                for watched in [false, true] {
                    for open_ticks in [false, true] {
                        for overlay in [false, true] {
                            let layers = button_layers(plate, pip, watched, open_ticks, overlay);
                            let face = at(&layers, ButtonLayer::Face).expect("every button has a face");
                            let mark = at(&layers, ButtonLayer::Pip).or(at(&layers, ButtonLayer::WatchMark));
                            assert_eq!(mark.is_some(), pip || watched, "{layers:?}");
                            assert!(mark.is_none_or(|mark| mark == layers.len() - 1 && mark > face), "{layers:?}");
                            for under in [ButtonLayer::CallPlate, ButtonLayer::OpenTicks] {
                                assert!(at(&layers, under).is_none_or(|plate| plate < face), "{layers:?}");
                            }
                            assert_eq!(at(&layers, ButtonLayer::Pip).is_some(), pip, "the pip, filled, wins the corner");
                            assert_eq!(at(&layers, ButtonLayer::CallPlate).is_some(), plate, "the plate whatever the pip");
                            let corner = at(&layers, ButtonLayer::Overlay);
                            assert_eq!(corner.is_some(), overlay);
                            assert!(corner.is_none_or(|corner| corner > face && mark.is_none_or(|mark| mark > corner)), "{layers:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn each_layer_paints_exactly_when_its_button_has_it() {
        use ButtonLayer::{CallPlate, Face, OpenTicks, Overlay, Pip, WatchMark};
        assert_eq!(button_layers(false, false, false, false, false), [Face]);
        assert_eq!(button_layers(false, false, false, false, true), [Face, Overlay]);
        assert_eq!(button_layers(false, false, false, true, false), [OpenTicks, Face]);
        assert_eq!(button_layers(false, false, true, false, false), [Face, WatchMark]);
        assert_eq!(button_layers(true, true, false, false, false), [CallPlate, Face, Pip], "attention");
        assert_eq!(button_layers(true, false, false, false, false), [CallPlate, Face], "an error or a pause alone");
        assert_eq!(button_layers(false, true, false, false, false), [Face, Pip], "Focus keeps the pip alone");
        assert_eq!(button_layers(false, false, true, true, true), [OpenTicks, Face, Overlay, WatchMark]);
        assert_eq!(button_layers(true, true, true, true, true), [CallPlate, Face, Overlay, Pip], "a call wins both corners");
        assert_eq!(button_layers(true, false, true, true, false), [CallPlate, Face, WatchMark], "a call's plate keeps the watch");
    }

    #[test]
    fn wherever_the_pip_meets_the_icon_it_shows_whole_in_its_corner_in_front() {
        let layers = button_layers(true, true, false, false, true);
        let in_front = at(&layers, ButtonLayer::Pip) > at(&layers, ButtonLayer::Face);
        let mut met = 0;
        for edge in EDGES {
            for cross in [40.0, 32.0, 28.0, 24.0] {
                for (length, labelled) in [(cross, false), (44.0, false), (96.0, true), (168.0, true)] {
                    let plate = plate(edge, cross, length, labelled);
                    let pip = pip_rect(plate, edge);
                    assert!(inside(pip, plate), "{edge:?} {cross} {length}");
                    if overlaps(pip, slot_icon_rect(plate, edge, labelled)) {
                        met += 1;
                        assert!(in_front, "{edge:?} {cross} {length}");
                    }
                }
            }
        }
        assert!(met > 0, "the icon reaches the pip's corner on some plates, so the order matters");
    }
}
