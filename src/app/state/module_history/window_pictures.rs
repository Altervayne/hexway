//! The pictures the history window draws, asked of the thumbnail worker: the
//! rows or the cells on screen, each at the device pixels of its well (a
//! row's, or a grid cell's), and the detail sheet's preview, at its own size,
//! for the entry the sheet is on. They are asked again when the rows on
//! screen, the view of the list, the scale or the sheet's entry change; another
//! view of the list or another scale starts a new epoch, so answers for what
//! was asked before are dropped.

// -- Crate Imports --
use super::super::AppState;
use super::panel_rows::row_thumb;
use crate::config::module_history::EntryId;
use crate::render::DpiScale;
use crate::ui::{RowThumb, ThumbBox, thumb_pixels};

impl AppState {
    /// Ask for what the rows on screen and the sheet need, when they are not
    /// what was last asked for.
    pub(in crate::app::state) fn follow_modules_history(&mut self) {
        let Some(instance) = self.settings_app.modules_window.as_ref() else {
            return;
        };
        let scale = DpiScale::from_dots_per_inch(instance.dpi);
        let pixels = thumb_pixels(instance.view.modules_thumb_box(), scale);
        let view = &instance.view;
        let now = (view.modules_on_screen(), view.modules_generation(), pixels, view.modules_sheet_key());
        let before = &self.module_history.window.shown;
        if before.as_ref() == Some(&now) {
            return;
        }
        // Another view of the list, or another scale, starts a new epoch.
        if before.as_ref().is_some_and(|(_, view, was, _)| *view != now.1 || *was != pixels) {
            self.renew_history_thumbs();
        }
        let (keys, sheet) = (now.0.clone(), now.3);
        self.module_history.window.shown = Some(now);
        let wanted = self.module_history.picture_ids(&keys);
        let ids: Vec<EntryId> = wanted.iter().map(|(_, id)| id.clone()).collect();
        if self.module_history.window.needs_read(&ids) {
            self.read_module_history(ids);
        }
        let mut asks: Vec<(EntryId, (u32, u32))> = wanted.iter().map(|(_, id)| (id.clone(), pixels)).collect();
        // The preview rides in the same ask, last, so one round holds both.
        let preview = sheet.and_then(|key| self.module_history.picture_ids(&[key]).into_iter().next());
        if let Some((_, id)) = &preview {
            asks.push((id.clone(), thumb_pixels(ThumbBox::Preview, scale)));
        }
        let mut shown = self.request_history_thumbs(&asks);
        let preview = preview.map(|(key, _)| (key, shown.pop().map_or(RowThumb::None, row_thumb)));
        let thumbs: Vec<(u64, RowThumb)> = wanted.iter().map(|(key, _)| *key).zip(shown.into_iter().map(row_thumb)).collect();
        if let Some(instance) = self.settings_app.modules_window.as_mut() {
            let changed = instance.view.modules_set_thumbs(thumbs) | instance.view.modules_set_preview(preview);
            if changed {
                instance.handle.invalidate_all();
            }
        }
    }
}
