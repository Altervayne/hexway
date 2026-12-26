//! Files dragged onto the notch from another program: while the drag rests on
//! it, it hangs the place they land in, and a drop puts links to them on the
//! shelf as a paste does. The program they come from keeps the front all
//! along, so the card that then shows them is opened without it: it closes
//! once the pointer has left it, and a press on it makes it a card like any
//! other.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::NotchInstance;
use super::bring::pasted_paths;
use super::content::Notice;
use crate::platform::{FileDrag, MouseButton, MouseEvent, PastedFiles, TimerId, cursor_position, drag_distance, take_dropped_files, take_file_drag};
use crate::render::DpiScale;

/// The end of the wait after the pointer left a card a drop opened: a one-shot
/// timer on the notch.
pub(super) const LEFT_TIMER: TimerId = TimerId(88);
const LEFT_WAIT: Duration = Duration::from_millis(220);

/// What a drop brings: the paths of its files, or why there are none.
pub(super) fn dropped_paths(dropped: PastedFiles) -> Result<Vec<PathBuf>, Notice> {
    pasted_paths(dropped).map_err(|notice| if notice == Notice::NotRead { Notice::NotDropped } else { notice })
}

/// Where programs put files they delete later, as archive and mail programs do
/// with what is dragged out of them: the temp folder by the name programs are
/// given for it, which may be a short one, and by its whole one.
fn temporary_folders() -> Vec<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(|folder| PathBuf::from(folder).join("temp"));
    std::iter::once(std::env::temp_dir()).chain(local).collect()
}

/// Whether one of `paths` lies in one of `folders`, by its name alone.
pub(super) fn any_lies_in(paths: &[PathBuf], folders: &[PathBuf]) -> bool {
    let parts = |path: &Path| path.components().map(|part| part.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    let folders: Vec<_> = folders.iter().map(|folder| parts(folder)).filter(|folder| !folder.is_empty()).collect();
    paths.iter().map(|path| parts(path)).any(|path| folders.iter().any(|folder| path.len() > folder.len() && path.starts_with(folder)))
}

impl NotchInstance {
    /// How far the pointer goes with a button held before that is a drag, in
    /// the notch's own lengths.
    pub(super) fn drag_distance(&self) -> (f32, f32) {
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        let (across, down) = drag_distance(self.dpi);
        (scale.physical_to_logical(across), scale.physical_to_logical(down))
    }
}

impl AppState {
    /// Files dragged from another program moved over the notch, left it or
    /// were dropped on it.
    pub(in crate::app::state) fn follow_drag_on_notch(&mut self) {
        if let Some(dropped) = take_dropped_files() {
            return self.take_drop(dropped);
        }
        if let Some(drag) = take_file_drag() {
            self.show_drag(drag == FileDrag::Over);
        }
    }

    /// Have the notch receive files while they are `over` it.
    fn show_drag(&mut self, over: bool) {
        let catalog = self.catalog();
        let Some(instance) = self.shelf.notch.as_mut() else {
            return;
        };
        let measure = self.render_device.text_core().measure_context();
        if instance.notch.drag(over, (catalog, &measure), Instant::now()) {
            self.draw_notch_now();
        }
    }

    /// Put what was dropped on the shelf, and show it there.
    fn take_drop(&mut self, dropped: PastedFiles) {
        if let Some(instance) = self.shelf.notch.as_mut() {
            instance.notch.end_drag(Instant::now());
        }
        let kept = self.bring_to_shelf(dropped_paths(dropped));
        // Those kept are the first on the shelf.
        if self.shelf.notice.is_none() && any_lies_in(&self.shelf.first_paths(kept), &temporary_folders()) {
            self.shelf.notice = Some(Notice::Temporary);
            self.show_shelf();
        }
        self.open_unfocused_card();
    }

    /// Open the card without giving it the front.
    fn open_unfocused_card(&mut self) {
        if self.render_device_lost {
            return;
        }
        let catalog = self.catalog();
        let content = self.shelf_content();
        let Some(instance) = self.shelf.notch.as_mut().filter(|instance| instance.shown && !instance.notch.is_open()) else {
            return;
        };
        let measure = self.render_device.text_core().measure_context();
        instance.notch.open(&content, (catalog, &measure), Instant::now());
        // No move of the pointer may come to say that it leaves.
        instance.handle.hear_leave();
        self.shelf.unfocused = true;
        self.draw_notch_now();
        self.request_shelf_icons();
        self.look_at_shelf();
        self.read_shelf_again();
    }

    /// The pointer did `event` on the open card: one a drop opened takes the
    /// front when it is pressed, and closes a moment after it is left.
    pub(super) fn follow_unfocused_card(&mut self, event: MouseEvent) {
        let Some(handle) = self.shelf.notch.as_ref().map(|instance| instance.handle).filter(|_| self.shelf.unfocused) else {
            return;
        };
        match event {
            MouseEvent::Exited => {
                if handle.start_interval_timer(LEFT_TIMER, LEFT_WAIT).is_err() {
                    self.close_shelf_card(false);
                }
            }
            MouseEvent::Pressed { button: MouseButton::Left, .. } => {
                handle.stop_timer(LEFT_TIMER);
                self.shelf.unfocused = false;
                let return_to = self.front_at_press();
                if !self.bring_card_to_front(return_to) {
                    // As it was before the press.
                    (self.shelf.unfocused, self.shelf.return_to) = (true, None);
                    handle.set_activatable(false);
                }
            }
            MouseEvent::Moved { .. } => handle.stop_timer(LEFT_TIMER),
            _ => {}
        }
    }

    /// The wait after the pointer left is over: the card closes unless the
    /// pointer is back on it, or drags a file off it.
    pub(super) fn close_left_card(&mut self) {
        let Some(handle) = self.shelf.notch.as_ref().map(|instance| instance.handle).filter(|_| self.shelf.unfocused) else {
            return;
        };
        handle.stop_timer(LEFT_TIMER);
        if self.shelf_drag_runs() {
            return;
        }
        if cursor_position().is_some_and(|point| handle.is_under(point)) {
            return handle.hear_leave();
        }
        self.close_shelf_card(false);
    }
}
