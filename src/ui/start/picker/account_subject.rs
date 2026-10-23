//! The picker for the picture Start shows for the person, modelled on the
//! hive's: a glyph, one or two letters of the alias (never of the Windows
//! name), or a picture cropped inside the avatar's own shape, and Recent. Its
//! title names no one. Each pick is one step of Start's history and shows at
//! once on the side panel's avatar. Reset and Remove mean the Windows
//! picture. Done keeps, and the page bar then says what changed; Esc puts back what the
//! account had. The application keeps which steps the picker made, so its
//! Ctrl+Z, Ctrl+Y and Esc walk those alone.

// -- Crate Imports --
use super::{ImagePicker, NOWHERE, PickStatus, PickerSubject, PickerTab};
use crate::config::{AccountPicture, IconMode, TileAppearance, TileIcon};
use crate::ui::start::account::account_words::{BACK_TO_PICTURE, PICTURE_CHANGED};
use crate::ui::start::{AccountPickerEvent, AvatarPicture, Start, StartAction, StartOutcome, Target};

/// The look the picker shows for `picture`.
fn look_of(picture: &AvatarPicture) -> TileAppearance {
    match picture {
        AvatarPicture::Own(own) => TileAppearance {
            mode: match own.icon {
                TileIcon::Image(_) => IconMode::Fill,
                _ => IconMode::Icon,
            },
            icon: Some(own.icon.clone()),
            focus: own.focus,
            zoom: own.zoom,
            ..TileAppearance::default()
        },
        AvatarPicture::Windows { .. } | AvatarPicture::Glyph => TileAppearance::default(),
    }
}

/// The person's own picture `look` makes, or none for the Windows picture.
fn picture_of(look: &TileAppearance) -> Option<AccountPicture> {
    let icon = look.icon.clone()?;
    let image = matches!(icon, TileIcon::Image(_));
    Some(AccountPicture {
        icon,
        focus: if image { look.focus } else { (50, 50) },
        zoom: if image { look.zoom } else { 100 },
    })
}

impl Start {
    /// Open the picker for the person's picture.
    pub(in crate::ui::start) fn open_account_picker(&mut self) -> StartOutcome {
        let look = look_of(&self.account.view.picture);
        let tab = match look.icon {
            Some(TileIcon::Image(_)) => PickerTab::Image,
            _ => PickerTab::Glyphs,
        };
        self.close_menu();
        self.account.tip = None;
        self.picker.open = Some(ImagePicker {
            subject: PickerSubject::Account { look: look.clone() },
            everywhere: false,
            original: look,
            original_app: None,
            tab,
            status: PickStatus::Idle,
            transient: None,
            drag: None,
            stage_fit: NOWHERE,
            zoom_track: NOWHERE,
        });
        self.motion.menu_changed();
        StartOutcome::action(StartAction::AccountPicker(AccountPickerEvent::Opened))
    }

    /// The account changed while its picker is open (an Undo, a change from
    /// elsewhere): the picker shows what the account has now.
    pub(in crate::ui::start) fn follow_account_picture(&mut self) {
        let now = look_of(&self.account.view.picture);
        if let Some(PickerSubject::Account { look, .. }) = self.picker.open.as_mut().map(|picker| &mut picker.subject) {
            *look = now;
        }
    }

    /// Whether the picker open picks the person's picture.
    pub(in crate::ui::start) fn picking_for_account(&self) -> bool {
        matches!(
            self.picker.open.as_ref().map(|picker| &picker.subject),
            Some(PickerSubject::Account { .. })
        )
    }

    /// The step `look` makes on the account's picker, the look kept to show
    /// it at once. A picture always covers the avatar.
    pub(super) fn account_picture_edit(&mut self, look: &TileAppearance) -> Option<StartOutcome> {
        let Some(PickerSubject::Account { look: shown }) = self.picker.open.as_mut().map(|picker| &mut picker.subject)
        else {
            return None;
        };
        let picture = picture_of(look);
        *shown = picture.as_ref().map_or_else(TileAppearance::default, |picture| {
            look_of(&AvatarPicture::Own(picture.clone()))
        });
        Some(StartOutcome::action(StartAction::AccountPicture { picture, picked: true }))
    }

    /// Ctrl+Z or Ctrl+Y on the account's picker, which walk only its own
    /// picks. `None` for any other picker.
    pub(super) fn account_picker_walk(&mut self, undo: bool) -> Option<StartOutcome> {
        if !self.picking_for_account() {
            return None;
        }
        let event = if undo { AccountPickerEvent::Undo } else { AccountPickerEvent::Redo };
        Some(StartOutcome::action(StartAction::AccountPicker(event)))
    }

    /// Done on the account's picker: it closes, the footer says what changed,
    /// and the focus comes back to the account. `None` for any other picker.
    pub(super) fn account_picker_kept(&mut self) -> Option<StartOutcome> {
        let picker = self.picker.open.as_ref()?;
        let PickerSubject::Account { look } = &picker.subject else {
            return None;
        };
        let changed = picture_of(look) != picture_of(&picker.original);
        let words = if look.icon.is_some() { PICTURE_CHANGED } else { BACK_TO_PICTURE };
        self.close_account_picker();
        if changed {
            let line = self.text(words).to_owned();
            self.announce(line, std::time::Instant::now());
        }
        Some(StartOutcome::action(StartAction::AccountPicker(AccountPickerEvent::Kept)))
    }

    /// Esc on the account's picker: it closes and its picks go from the
    /// history. `None` for any other picker.
    pub(super) fn account_picker_cancelled(&mut self) -> Option<StartOutcome> {
        if !self.picking_for_account() {
            return None;
        }
        self.close_account_picker();
        Some(StartOutcome::action(StartAction::AccountPicker(AccountPickerEvent::Cancelled)))
    }

    fn close_account_picker(&mut self) {
        self.picker.open = None;
        self.focus = Some(Target::Account);
        self.motion.menu_changed();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{look_of, picture_of};
    use crate::config::{AccountPicture, TileIcon};
    use crate::ui::start::AvatarPicture;

    #[test]
    fn a_picture_round_trips_and_a_glyph_keeps_no_crop() {
        let image = AccountPicture {
            icon: TileIcon::Image("9f3c0a17e2b4d861.png".to_owned()),
            focus: (35, 47),
            zoom: 140,
        };
        assert_eq!(picture_of(&look_of(&AvatarPicture::Own(image.clone()))), Some(image));
        let glyph = AccountPicture {
            icon: TileIcon::Glyph("bolt".to_owned()),
            focus: (10, 10),
            zoom: 300,
        };
        let kept = picture_of(&look_of(&AvatarPicture::Own(glyph))).expect("a glyph");
        assert_eq!((kept.focus, kept.zoom), ((50, 50), 100));
        assert_eq!(picture_of(&look_of(&AvatarPicture::Windows { generation: 3 })), None);
    }
}
