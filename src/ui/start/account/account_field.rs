//! The name field in the side panel's head, Start's rename field in the
//! name's place. It opens holding the alias, all selected, or empty with its placeholder,
//! never holding the Windows name, so a shared screen shows nothing of it.
//! A paste keeps its first line, and typing stops at 64 characters. It writes only
//! when the text changed, through the one normalization the reader uses;
//! empty means the Windows name. Enter, Tab or a click elsewhere keeps, Esc
//! puts back. The focus comes back to the account after a key, or after a
//! click elsewhere when the keyboard opened the field.

// -- Crate Imports --
use crate::config::{ALIAS_CAP, AccountLayout, LABEL_TEXT_CAP, TAB_NAME_CAP, normalize_alias};
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::{first_line, pasted_line};
use crate::ui::start::edit::{NameField, NameSubject};
use crate::ui::start::{Start, StartAction, StartOutcome, Target};

impl Start {
    /// Turn the head's name into the field.
    pub(in crate::ui::start) fn begin_account_name(&mut self, by_keyboard: bool) {
        self.account.tip = None;
        self.begin_rename(NameSubject::Account { by_keyboard });
    }

    /// The field's place: over the name, as the layout drawn puts it.
    pub(in crate::ui::start) fn account_field_rect(&self) -> LogicalRect {
        self.account_head().field
    }

    /// The style the open field's text takes: the account's, in a head
    /// roomier than the compact one, is set larger.
    pub(in crate::ui::start) fn field_text_style(&self) -> TextStyle {
        match self.editing_account_name() && self.account_head().layout != AccountLayout::Compact {
            true => TextStyle::Search,
            false => TextStyle::Body,
        }
    }

    /// Whether the name field open is the account's.
    pub(in crate::ui::start) fn editing_account_name(&self) -> bool {
        matches!(
            self.arrange.name.as_ref().map(|field| &field.subject),
            Some(NameSubject::Account { .. })
        )
    }

    /// Whether the name field open is the account's, typed in the search
    /// row: the query and its results wait.
    pub(in crate::ui::start) fn renaming_in_search(&self) -> bool {
        self.account.layout == AccountLayout::InSearch && self.editing_account_name()
    }

    /// The field closed: what keeps its text, if it changed. A click
    /// elsewhere leaves the focus where it lands unless the keyboard opened
    /// the field.
    pub(in crate::ui::start) fn account_name_kept(&mut self, field: &NameField) -> Option<StartAction> {
        let NameSubject::Account { by_keyboard } = field.subject else {
            return None;
        };
        if !by_keyboard && !self.enter_down && !self.account.kept_by_key {
            self.focus = None;
        }
        account_name_change(&field.original, field.text.text()).map(StartAction::AccountName)
    }

    /// Type `text` into the open name field: the account's, a label's and a
    /// tab's stop at their caps. Reports whether the text changed.
    pub(in crate::ui::start) fn type_into_name(&mut self, text: &str) -> bool {
        let naming_tab = matches!(&self.arrange.name, Some(field) if matches!(field.subject, NameSubject::Tab(_)));
        let cap = match self.editing_account_name() {
            true => Some(ALIAS_CAP),
            false if naming_tab => Some(TAB_NAME_CAP),
            false => self.naming_label().then_some(LABEL_TEXT_CAP),
        };
        let Some(field) = self.arrange.name.as_mut() else {
            return false;
        };
        let changed = match cap {
            Some(cap) => field.text.insert_within(text, cap),
            None => field.text.insert(text),
        };
        self.motion.menu_repaint();
        changed
    }

    /// Paste into the name field, or the query: one line, the account's
    /// first, any other's lines joined by spaces.
    pub fn paste(&mut self, text: &str) -> StartOutcome {
        if self.arrange.name.is_some() {
            let line = match self.editing_account_name() {
                true => first_line(text).to_owned(),
                false => pasted_line(text),
            };
            let changed = self.type_into_name(&line);
            return StartOutcome::redraw(changed);
        }
        self.close_transients();
        let changed = self.query.insert(&pasted_line(text));
        self.after_query_edit(changed)
    }

    /// Tab in the account's field keeps it, as a click elsewhere does.
    pub(in crate::ui::start) fn tab_out_of_account_name(&mut self) -> StartOutcome {
        self.account.kept_by_key = true;
        let kept = self.commit_name();
        self.account.kept_by_key = false;
        self.focus = Some(Target::Account);
        self.motion.page_changed_in_place();
        match kept {
            Some(action) => StartOutcome::action(action),
            None => StartOutcome::redraw(true),
        }
    }
}

/// What keeping `typed` in a field that opened holding `original` writes:
/// nothing when it did not change, the Windows name back (`Some(None)`) when
/// it is empty, else the alias. Both go through the one normalization.
pub(in crate::ui::start) fn account_name_change(original: &str, typed: &str) -> Option<Option<String>> {
    let (typed, original) = (normalize_alias(typed), normalize_alias(original));
    if typed == original {
        None
    } else if typed.is_empty() {
        Some(None)
    } else {
        Some(Some(typed))
    }
}
