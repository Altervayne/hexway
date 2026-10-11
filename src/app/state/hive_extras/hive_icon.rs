//! A hive's own icon, from the naming popover's "Icon...": the popover saves
//! what it shows first, as the hive's creation or edit step, then Start opens
//! with its picker set to the hive. Each pick is one later step of the bar's
//! history on the hive's record, said on the chip with Undo; Reset brings the
//! monogram back. A picture always sits in the icon box.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_words::{SUGGESTED_NAME, hive_phrase};
use super::super::start_lifecycle::StartSource;
use crate::config::{IconShape, StoreOperation, TileAppearance, TileIcon};
use crate::locale::{TemplateKey, TextKey};
use crate::ui::copy::Phrase;

const HISTORY_ICON: TextKey = TextKey::new("hive.history.icon");
const ICON_CHANGED: TemplateKey<1> = TemplateKey::new("hive.line.icon_changed", ["hive"]);
const ICON_RESET: TemplateKey<1> = TemplateKey::new("hive.line.icon_reset", ["hive"]);

impl AppState {
    /// Open Start with its picker set to the hive `id`.
    pub(in crate::app::state) fn pick_hive_icon(&mut self, id: &str) {
        let Some(hive) = self.hive_named(id) else {
            return;
        };
        let name = hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned();
        let look = TileAppearance {
            icon: hive.appearance.icon.clone(),
            shape: hive.appearance.shape,
            ..TileAppearance::default()
        };
        self.open_start(StartSource::Hotkey);
        if self.start.visible {
            let outcome = self.start.start.open_hive_picker(hive.id.clone(), name, look);
            self.act_on_start_outcome(outcome);
        }
    }

    /// Show `icon` on the hive `id`, or its monogram again, as one step.
    pub(in crate::app::state) fn set_hive_icon(&mut self, id: &str, icon: Option<(TileIcon, IconShape)>) {
        let Some(hive) = self.hive_named(id) else {
            return;
        };
        let section = hive.record_name();
        let set = |key: &str, value: String| StoreOperation::SetKey {
            section: section.clone(),
            key: key.to_owned(),
            value,
        };
        let remove = |key: &str| StoreOperation::RemoveKey {
            section: section.clone(),
            key: key.to_owned(),
        };
        let (operations, line) = match icon {
            Some((icon, shape)) => {
                let look = TileAppearance {
                    icon: Some(icon),
                    shape,
                    ..TileAppearance::default()
                };
                let mut operations: Vec<StoreOperation> = look
                    .entries()
                    .into_iter()
                    .map(|(key, value)| set(key, value))
                    .collect();
                if shape == IconShape::AsIs && hive.appearance.shape != IconShape::AsIs {
                    operations.push(remove("icon_shape"));
                }
                (operations, ICON_CHANGED)
            }
            None if hive.appearance.icon.is_some() => {
                let mut operations = vec![remove("icon")];
                if hive.appearance.shape != IconShape::AsIs {
                    operations.push(remove("icon_shape"));
                }
                (operations, ICON_RESET)
            }
            None => return,
        };
        let line = Phrase::new(line).with_phrase("hive", hive_phrase(hive.name.as_deref()));
        self.commit_hive_edit(HISTORY_ICON, &operations, line);
    }
}
