//! A reset of a singleton key: the key is removed, so the next layer applies
//! again.

// -- Crate Imports --
use super::operation::StoreOperation;
use crate::config::look::{KEY_BAND, SECTION_START, SettingKey};

/// The operation that takes `key` out of `settings.ini`, so the next layer
/// (the preset's row, or the default) applies again.
pub fn reset_operation(key: SettingKey) -> StoreOperation {
    StoreOperation::RemoveKey {
        section: key.section().to_owned(),
        key: key.name().to_owned(),
    }
}

/// The operation that takes `key`'s older name out, when it has one.
pub(in crate::config) fn older_name_removal(key: SettingKey) -> Option<StoreOperation> {
    Some(StoreOperation::RemoveKey {
        section: key.section().to_owned(),
        key: key.older_name()?.to_owned(),
    })
}

/// Every operation a reset of `key` takes: its older name goes too, and the
/// side panel's items take the retired `band` with them, or it would come
/// back as the panel.
pub fn reset_operations(key: SettingKey) -> Vec<StoreOperation> {
    let mut operations = vec![reset_operation(key)];
    operations.extend(older_name_removal(key));
    if key == SettingKey::StartSideItems {
        operations.push(StoreOperation::RemoveKey {
            section: SECTION_START.to_owned(),
            key: KEY_BAND.to_owned(),
        });
    }
    operations
}
