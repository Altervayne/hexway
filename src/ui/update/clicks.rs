//! Where a small surface's buttons were drawn, and the pointer on them: a
//! click is a press and a release on the same act.

// -- Crate Imports --
use super::facts::UpdateAct;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::PointerEvent;
use crate::ui::controls::ButtonState;

#[derive(Debug, Default)]
pub(super) struct Clicks {
    hits: Vec<(LogicalRect, UpdateAct)>,
    hover: Option<UpdateAct>,
    pressed: Option<UpdateAct>,
    /// The pointer is over the window.
    pointer_on: bool,
}

impl Clicks {
    /// Nothing is drawn yet: every place is noted again.
    pub(super) fn clear(&mut self) {
        self.hits.clear();
    }

    /// `act`'s button is at `bounds`: how it looks now.
    pub(super) fn note(&mut self, bounds: LogicalRect, act: UpdateAct) -> ButtonState {
        self.hits.push((bounds, act));
        let hovered = self.hover == Some(act);
        ButtonState { hovered, pressed: hovered && self.pressed == Some(act), ..ButtonState::default() }
    }

    /// A pointer event in the window's DIPs: whether to draw again, and the
    /// act a click chose.
    pub(super) fn on_pointer(&mut self, event: PointerEvent) -> (bool, Option<UpdateAct>) {
        let before = (self.hover, self.pressed);
        let mut chosen = None;
        match event {
            PointerEvent::Moved { position } => (self.hover, self.pointer_on) = (self.hit(position), true),
            PointerEvent::Exited => self.let_go(),
            PointerEvent::Pressed { position } => self.pressed = self.hit(position),
            PointerEvent::Released { position } => {
                chosen = self.hit(position).filter(|act| self.pressed == Some(*act));
                self.pressed = None;
            }
        }
        ((self.hover, self.pressed) != before, chosen)
    }

    pub(super) fn hovered(&self) -> bool {
        self.pointer_on
    }

    pub(super) fn let_go(&mut self) {
        (self.hover, self.pressed, self.pointer_on) = (None, None, false);
    }

    fn hit(&self, position: LogicalPoint) -> Option<UpdateAct> {
        self.hits.iter().find(|(bounds, _)| bounds.contains(position)).map(|(_, act)| *act)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Clicks;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::PointerEvent;
    use crate::ui::update::UpdateAct;

    #[test]
    fn a_click_begins_and_ends_on_the_same_act() {
        let place = LogicalRect { left: 0.0, top: 0.0, right: 20.0, bottom: 20.0 };
        let position = LogicalPoint { x: 10.0, y: 10.0 };
        let mut clicks = Clicks::default();
        clicks.note(place, UpdateAct::Update);
        assert_eq!(clicks.on_pointer(PointerEvent::Moved { position }), (true, None));
        assert!(clicks.hovered());
        clicks.on_pointer(PointerEvent::Pressed { position });
        assert_eq!(clicks.on_pointer(PointerEvent::Released { position }).1, Some(UpdateAct::Update));
        clicks.on_pointer(PointerEvent::Pressed { position });
        clicks.clear();
        clicks.note(place, UpdateAct::Cancel);
        assert_eq!(clicks.on_pointer(PointerEvent::Released { position }).1, None, "the button changed under it");
        clicks.on_pointer(PointerEvent::Exited);
        assert!(!clicks.hovered());
    }
}
