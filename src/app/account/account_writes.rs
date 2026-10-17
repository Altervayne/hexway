//! What a change to the name or picture Start shows writes, as pure rules:
//! the alias only when it differs from what `settings.ini` holds (so keeping
//! a field unchanged never writes the shown name), empty taking the key out;
//! the picture with its crop, each crop key taken out at its default; and
//! the Windows picture back by taking out the picture and its crop in one
//! step.

// -- Crate Imports --
use crate::config::{AccountPicture, Edit, SettingKey, StoreOperation, normalize_alias, reset_operation};

/// What keeping `typed` writes over `written`: nothing when they match,
/// `Some(None)` to take the alias out, else the alias.
pub(in crate::app) fn alias_write(typed: Option<String>, written: Option<String>) -> Option<Option<String>> {
    let alias = typed.map(|text| normalize_alias(&text)).filter(|text| !text.is_empty());
    (alias != written).then_some(alias)
}

/// The operations that show `picture`, or the Windows picture with `None`.
pub(in crate::app) fn picture_operations(picture: Option<&AccountPicture>) -> Vec<StoreOperation> {
    let crop = |key: SettingKey, edit: Option<Edit>| edit.map_or_else(|| reset_operation(key), |edit| edit.operation());
    match picture {
        Some(own) => vec![
            Edit::AccountPicture(own.icon.clone()).operation(),
            crop(SettingKey::AccountPictureFocus, (own.focus != (50, 50)).then_some(Edit::AccountPictureFocus(own.focus))),
            crop(SettingKey::AccountPictureZoom, (own.zoom != 100).then_some(Edit::AccountPictureZoom(own.zoom))),
        ],
        None => [SettingKey::AccountPicture, SettingKey::AccountPictureFocus, SettingKey::AccountPictureZoom]
            .into_iter()
            .map(reset_operation)
            .collect(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{alias_write, picture_operations};
    use crate::config::{AccountPicture, StoreOperation, TileIcon};

    #[test]
    fn the_alias_is_written_only_when_it_changed() {
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(alias_write(some(" Corridor "), some("Corridor")), None);
        assert_eq!(alias_write(None, None), None, "an empty field over no alias writes nothing");
        assert_eq!(alias_write(some("   "), None), None);
        assert_eq!(alias_write(some("Night  shift"), None), Some(some("Night shift")));
        assert_eq!(alias_write(None, some("Corridor")), Some(None));
    }

    #[test]
    fn the_windows_picture_takes_out_the_picture_and_its_crop_in_one_step() {
        let back = picture_operations(None);
        let keys: Vec<&str> = back
            .iter()
            .map(|operation| match operation {
                StoreOperation::RemoveKey { key, .. } => key.as_str(),
                _ => "not a removal",
            })
            .collect();
        assert_eq!(keys, ["picture", "picture_focus", "picture_zoom"]);
        let glyph = AccountPicture {
            icon: TileIcon::Glyph("bolt".to_owned()),
            focus: (50, 50),
            zoom: 100,
        };
        let set = picture_operations(Some(&glyph));
        assert!(matches!(&set[0], StoreOperation::SetKey { key, value, .. } if key == "picture" && value == "glyph:bolt"));
        assert!(matches!(&set[1], StoreOperation::RemoveKey { key, .. } if key == "picture_focus"));
    }
}
