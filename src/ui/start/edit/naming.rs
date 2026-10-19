//! Renaming and addressing: the name field a rename types into, opened on a
//! tile, a folder or a page with its name all selected, and closed into the
//! edit that keeps a changed name; and the addresses an edit names its item
//! and its page by.

// -- Crate Imports --
use super::super::{Start, StartAction};
use crate::ui::controls::TextEdit;
use super::{NameField, NameSubject};
use crate::config::{ItemAddress, LayoutEdit, PageAddress, StartItem};

impl Start {
    /// Open the name field on `subject`, its current name all selected.
    pub(in crate::ui::start) fn begin_rename(&mut self, subject: NameSubject) {
        let original = match &subject {
            NameSubject::Page(page) => self
                .layout
                .pages
                .get(page.index)
                .and_then(|page| page.name.clone())
                .unwrap_or_default(),
            NameSubject::Item(address) => self.item_name(address).unwrap_or_default(),
            NameSubject::Account { .. } => self.account.view.alias.clone().unwrap_or_default(),
        };
        self.arrange.name = Some(NameField {
            subject,
            text: TextEdit::with_text(&original),
            original,
        });
        self.fields.name = None;
        self.arrange.menu = None;
        self.motion.menu_repaint();
    }

    /// Close the name field, if one is open. The layers it covered paint
    /// again: an open folder's panel shows its name in the field's place.
    /// The account's gives the focus back to the account.
    pub(in crate::ui::start) fn close_name_field(&mut self) -> Option<NameField> {
        let field = self.arrange.name.take()?;
        if let NameSubject::Account { .. } = field.subject {
            self.focus = Some(super::super::Target::Account);
        }
        self.motion.menu_repaint();
        self.motion.overlay_changed(false);
        Some(field)
    }

    /// Close the name field: what keeps a changed name, if any.
    pub(in crate::ui::start) fn commit_name(&mut self) -> Option<StartAction> {
        let field = self.close_name_field()?;
        if let NameSubject::Account { .. } = field.subject {
            return self.account_name_kept(&field);
        }
        let name = field.text.text().trim().to_owned();
        if name == field.original.trim() {
            return None;
        }
        // An empty label would hold cells unseen: an empty Enter keeps its text.
        if name.is_empty() && self.naming_subject_is_label(&field.subject) {
            return None;
        }
        Some(StartAction::Edit(match field.subject {
            NameSubject::Item(item) => LayoutEdit::RenameItem { item, name },
            NameSubject::Page(page) => LayoutEdit::RenamePage { page, name },
            NameSubject::Account { .. } => return None,
        }))
    }

    /// Whether the name field holds a label's text.
    pub(in crate::ui::start) fn naming_label(&self) -> bool {
        self.arrange
            .name
            .as_ref()
            .is_some_and(|field| self.naming_subject_is_label(&field.subject))
    }

    fn naming_subject_is_label(&self, subject: &NameSubject) -> bool {
        let NameSubject::Item(address) = subject else {
            return false;
        };
        let item = self.layout.pages.get(address.page).and_then(|page| page.items.get(address.index));
        matches!(item, Some(StartItem::Label(_)))
    }

    /// The name an item shows.
    fn item_name(&self, address: &ItemAddress) -> Option<String> {
        let item = self
            .layout
            .pages
            .get(address.page)?
            .items
            .get(address.index)?;
        Some(match (item, address.folder_index) {
            (StartItem::Folder { tiles, .. }, Some(inner)) => tiles.get(inner)?.label.clone(),
            (StartItem::Folder { name, .. }, None) => name.clone(),
            (StartItem::Tile(tile), _) => tile.label.clone(),
            (StartItem::Label(label), _) => label.text.clone(),
        })
    }

    /// The address of the item at `index` on the current page, or of a tile
    /// in the folder there.
    pub(in crate::ui::start) fn address_of(
        &self,
        index: usize,
        folder_index: Option<usize>,
    ) -> Option<ItemAddress> {
        let item = self.current_items().get(index)?;
        let record = match (item, folder_index) {
            (StartItem::Folder { tiles, .. }, Some(inner)) => tiles.get(inner)?.record.clone(),
            (_, Some(_)) => return None,
            (item, None) => item.record().map(str::to_owned),
        };
        Some(ItemAddress {
            page: self.page,
            index,
            folder_index,
            record,
        })
    }

    /// The current page's address.
    pub(in crate::ui::start) fn page_address(&self) -> Option<PageAddress> {
        let page = self.layout.pages.get(self.page)?;
        Some(PageAddress {
            index: self.page,
            record: page.record.clone(),
        })
    }
}
