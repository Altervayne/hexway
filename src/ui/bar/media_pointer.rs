//! The pointer over the media controls: each part answers on its own. The
//! part under the pointer gets the hover veil; a press and a release on one
//! part make its click: the title area opens the media panel, a button acts
//! on the bar. A button the player reports unavailable takes no hover and
//! no click.

// -- Crate Imports --
use super::Bar;
use super::layout::{PlacedElement, WidgetPath};
use super::spec::ModuleKind;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::widget::WidgetAction;
use crate::ui::widgets::{MediaPart, chip_parts};

impl Bar {
    /// The media element, from the last frame.
    fn media_element(&self) -> Option<&PlacedElement> {
        self.layout.elements.iter().find(|element| element.kind == ModuleKind::Media)
    }

    /// Whether `path` names the media controls.
    pub(super) fn is_media_path(&self, path: Option<WidgetPath>) -> bool {
        path.is_some_and(|path| self.media_element().is_some_and(|element| element.path == path))
    }

    /// The part under `position` that answers it.
    fn media_part_at(&self, position: LogicalPoint) -> Option<MediaPart> {
        let element = self.media_element()?;
        let state = self.status.media.borrow();
        let parts = chip_parts(&self.spec, element.visual, self.layout.media_fit);
        parts.part_at(position, |part| state.allows(part))
    }

    /// Note the part under the pointer, `None` off the media controls.
    /// Returns whether it changed.
    pub(super) fn hover_media_part(&mut self, position: Option<LogicalPoint>) -> bool {
        let part = position.and_then(|position| self.media_part_at(position));
        let mut state = self.status.media.borrow_mut();
        std::mem::replace(&mut state.hovered, part) != part
    }

    /// A left press at `position`: the part it went down on, if any.
    pub(super) fn press_media_part(&mut self, position: LogicalPoint) -> Option<MediaPart> {
        let part = self.media_part_at(position);
        self.status.media.borrow_mut().pressed = part;
        part
    }

    /// A left release at `position`: the click it makes, when it lands on
    /// the part the press went down on.
    pub(super) fn release_media_part(&mut self, position: LogicalPoint) -> Option<WidgetAction> {
        let part = self.media_part_at(position);
        let pressed = self.status.media.borrow_mut().pressed.take();
        match part.filter(|part| pressed == Some(*part))? {
            MediaPart::Title => Some(WidgetAction::OpenMedia),
            button => Some(WidgetAction::Media(button)),
        }
    }

    /// The part under the pointer and its rect, for the hover veil.
    pub(super) fn media_hover_target(&self, element: &PlacedElement) -> Option<(MediaPart, LogicalRect)> {
        let part = self.status.media.borrow().hovered?;
        let parts = chip_parts(&self.spec, element.visual, self.layout.media_fit);
        Some((part, parts.rect_of(part)?))
    }
}
