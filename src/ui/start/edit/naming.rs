//! Renaming and addressing: the name field a rename types into, opened on a
//! tile, a folder, a tab or a page with its name all selected, and closed
//! into the edit that keeps a changed name; and the addresses an edit names
//! its item, its tab and its page by.

// -- Crate Imports --
use super::super::{Start, StartAction};
use crate::ui::controls::TextEdit;
use super::{NameField, NameSubject};
use crate::config::{ItemAddress, LayoutEdit, PageAddress, StartItem, TabAddress, TabSpot, TileTarget};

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
            NameSubject::Tab(tab) => self
                .panel_at(tab.panel.index)
                .and_then(|panel| Some(self.tab_label(panel.tabs.get(tab.index)?, tab.index)))
                .unwrap_or_default(),
            NameSubject::Account { .. } => self.account.view.alias.clone().unwrap_or_default(),
            NameSubject::Side { target, .. } => self.runs.commands.find(target).map(|record| record.name.clone()).unwrap_or_default(),
        };
        self.arrange.name = Some(NameField {
            subject,
            text: TextEdit::with_text(&original),
            original,
        });
        self.fields.name = None;
        self.arrange.menu = None;
        self.motion.menu_repaint();
        self.motion.page_changed_in_place();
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
        self.motion.page_changed_in_place();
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
        // A side panel item renames the record it runs, as its tile does.
        if let NameSubject::Side { target, .. } = field.subject {
            return (!name.is_empty()).then_some(StartAction::RenameRecord { target, item: None, name });
        }
        // A routine's or quick command's tile renames the record itself, so
        // the side panel, the run chip and every tile of it say the new name.
        if let Some(target) = self.record_named_by(&field.subject) {
            let NameSubject::Item(item) = field.subject else {
                return None;
            };
            return (!name.is_empty()).then_some(StartAction::RenameRecord { target, item: Some(item), name });
        }
        Some(StartAction::Edit(match field.subject {
            NameSubject::Item(item) => LayoutEdit::RenameItem { item, name },
            NameSubject::Page(page) => LayoutEdit::RenamePage { page, name },
            NameSubject::Tab(tab) => LayoutEdit::RenameTab { tab, name },
            NameSubject::Account { .. } | NameSubject::Side { .. } => return None,
        }))
    }

    /// The routine or quick command a tile's name field names, when the
    /// field is on one's tile.
    fn record_named_by(&self, subject: &NameSubject) -> Option<TileTarget> {
        let NameSubject::Item(item) = subject else {
            return None;
        };
        let tile = self.layout.tiles().find(|tile| item.record.is_some() && tile.record == item.record)?;
        tile.target.clone().filter(|target| matches!(target, TileTarget::Routine(_) | TileTarget::Command(_)))
    }

    /// Enter on a routine's or quick command's tile with its name cleared:
    /// a record keeps a name, so the field stays, its name back and all
    /// selected. Returns whether it refused.
    pub(in crate::ui::start) fn refuse_empty_record_name(&mut self) -> bool {
        let refused = self.arrange.name.as_ref().is_some_and(|field| {
            let record = self.record_named_by(&field.subject).is_some() || matches!(field.subject, NameSubject::Side { .. });
            field.text.text().trim().is_empty() && record
        });
        if let Some(field) = self.arrange.name.as_mut().filter(|_| refused) {
            field.text = TextEdit::with_text(&field.original);
        }
        refused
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
        matches!(self.addressed_item(address), Some(StartItem::Label(_)))
    }

    /// Whether the name field is open on tab `tab` of the panel at `index`.
    pub(in crate::ui::start) fn renaming_tab(&self, index: usize, tab: usize) -> bool {
        matches!(&self.arrange.name, Some(NameField { subject: NameSubject::Tab(named), .. })
            if named.panel.page == self.page && named.panel.index == index && named.index == tab)
    }

    /// Whether the edit that made `made` opens the name field on it: always
    /// in edit mode; outside it a new group opens without one, so typing
    /// searches, and is named only by choosing Rename.
    pub(in crate::ui::start) fn names_on_landing(&self, made: &ItemAddress) -> bool {
        self.arrange.editing || !matches!(self.addressed_item(made), Some(StartItem::Folder { .. }))
    }

    /// The item an address names on its page or in its tab, as shown.
    pub(in crate::ui::start) fn addressed_item(&self, address: &ItemAddress) -> Option<&StartItem> {
        let item = self.layout.pages.get(address.page)?.items.get(address.index)?;
        match address.tab {
            None => Some(item),
            Some(spot) => item.tabs().get(spot.tab)?.items.get(spot.index),
        }
    }

    /// The name an item shows.
    fn item_name(&self, address: &ItemAddress) -> Option<String> {
        let item = self.addressed_item(address)?;
        Some(match (item, address.folder_index) {
            (StartItem::Folder { tiles, .. }, Some(inner)) => tiles.get(inner)?.label.clone(),
            (StartItem::Folder { name, .. }, None) => name.clone(),
            (StartItem::Tile(tile), _) => tile.label.clone(),
            (StartItem::Label(label), _) => label.text.clone(),
            (StartItem::Panel(_), _) => return None,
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
            tab: None,
            folder_index,
            record,
        })
    }

    /// The address of the item `inner` of the tab the panel at `index`
    /// shows, or of a tile in the folder there.
    pub(in crate::ui::start) fn inner_address(
        &self,
        index: usize,
        inner: usize,
        folder_index: Option<usize>,
    ) -> Option<ItemAddress> {
        let tab = self.shown_tab(index)?;
        let item = self.inner_items(index).0.get(inner)?;
        let record = match (item, folder_index) {
            (StartItem::Folder { tiles, .. }, Some(inside)) => tiles.get(inside)?.record.clone(),
            (_, Some(_)) => return None,
            (item, None) => item.record().map(str::to_owned),
        };
        Some(ItemAddress {
            page: self.page,
            index,
            tab: Some(TabSpot { tab, index: inner }),
            folder_index,
            record,
        })
    }

    /// The address of tab `tab` of the panel at `index`.
    pub(in crate::ui::start) fn tab_address(&self, index: usize, tab: usize) -> Option<TabAddress> {
        let record = self.panel_at(index)?.tabs.get(tab)?.record.clone();
        Some(TabAddress {
            panel: self.address_of(index, None)?,
            index: tab,
            record,
        })
    }

    /// Show the tab an edit made, its name field open on it.
    pub(in crate::ui::start) fn land_on_tab(&mut self, made: Option<TabAddress>) {
        let Some(made) = made.filter(|made| made.panel.page == self.page) else {
            return;
        };
        self.arrange.folder = None;
        self.show_tab(made.panel.index, made.index);
        if let Some(written) = self.tab_address(made.panel.index, made.index) {
            self.begin_rename(NameSubject::Tab(written));
        }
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
