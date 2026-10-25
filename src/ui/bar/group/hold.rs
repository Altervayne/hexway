//! What holds the window list still: only buttons being dragged, until they
//! have flown home, so a drag's own order logic runs over the buttons it
//! lifted. Nothing else waits, on a left-aligned or a centred bar: a new
//! window's button lands the moment its view arrives, wherever the pointer
//! rests and whatever is open. On a centred bar the buttons that leave are
//! kept for the glide, and a view that adds or takes away a button takes the
//! hover off the window buttons, so none shows hovered where the pointer no
//! longer is; the next pointer event finds what is under it.

// -- Crate Imports --
use crate::ui::bar::Bar;
use crate::ui::bar::window_list::WindowListView;

impl Bar {
    /// Hold the list while buttons are dragged, or let the latest view land.
    /// The media, tray and indicators waiting with it land too. Returns
    /// whether what shows changed.
    pub(in crate::ui::bar) fn follow_list_hold(&mut self) -> bool {
        let held = self.drag.lifted;
        if !held && self.window_list.frozen() && self.spec.is_centred() {
            self.keep_leaving_slots();
        }
        let landed = self.window_list.set_frozen(held);
        landed | self.land_pending_media() | self.land_pending_tray() | self.land_pending_indicators()
    }

    /// Before `view` lands: when it adds, takes away or moves a button, a
    /// centred bar keeps the buttons as they show for the glide, and no
    /// window button stays hovered.
    pub(in crate::ui::bar) fn before_view_lands(&mut self, view: &WindowListView) {
        if self.window_list.frozen() {
            return;
        }
        let shown = &self.window_list.shown().slots;
        let same = view.slots.len() == shown.len()
            && view.slots.iter().zip(shown).all(|(fresh, shown)| fresh.key == shown.key);
        if same {
            return;
        }
        if self.spec.is_centred() {
            self.keep_leaving_slots();
        }
        let on_button = self
            .interaction
            .hovered
            .is_some_and(|path| self.window_elements().any(|element| element.path == path));
        if on_button {
            self.interaction.hovered = None;
        }
    }

    /// Mark whether Start, opened from this bar's Start button, is on screen.
    /// Returns whether the button's look changed.
    pub fn set_start_open(&mut self, open: bool) -> bool {
        std::mem::replace(&mut self.start_open, open) != open
    }
}
