//! A surface's two modes: a preview, which never takes the focus and comes
//! only from a hover, and a held surface, which takes it. Every surface is
//! made held except through `WindowFlyout::preview`, `WindowFlyout::tip` and
//! `WindowFlyout::hive_card`, so no path can open a picker that counts as a
//! preview. A preview shows its windows as cards when they are few enough,
//! and holding it turns it into the picker in place.

// -- Crate Imports --
use super::cards::{CardLayout, MOST_CARDS};
use super::flyout::{FlyoutKind, WindowFlyout};
use super::rows::FlyoutRow;
use crate::config::BarStyle;
use crate::locale::Catalog;

/// A tip's narrowest and widest, and its room around the name.
const TIP_NARROWEST: f32 = 48.0;
pub(super) const TIP_WIDEST: f32 = 240.0;
const TIP_PADDING: f32 = 8.0;
/// A generous width for one character of a tip's name.
const TIP_CHARACTER: f32 = 7.0;

/// Whether a surface holds the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutMode {
    /// Up under a hover: never focused.
    Preview,
    /// Opened or held by a click or a key: it has the focus.
    Held,
}

impl WindowFlyout {
    /// A preview of an app's windows, from a hover, its mark on `start_on`;
    /// its windows show as cards laid out so when they are few enough.
    pub fn preview(
        rows: Vec<FlyoutRow>,
        style: BarStyle,
        start_on: Option<usize>,
        layout: CardLayout,
        catalog: &'static Catalog,
    ) -> WindowFlyout {
        let mut flyout = WindowFlyout::new(FlyoutKind::Picker, rows, style, start_on, catalog)
            .with_cards(layout);
        flyout.mode = FlyoutMode::Preview;
        flyout
    }

    /// The name of a pinned app with no window, from a hover.
    pub fn tip(name: &str, style: BarStyle, catalog: &'static Catalog) -> WindowFlyout {
        let rows = vec![FlyoutRow::Tip {
            text: name.to_owned(),
        }];
        let mut flyout = WindowFlyout::new(FlyoutKind::Tip, rows, style, None, catalog);
        flyout.mode = FlyoutMode::Preview;
        flyout
    }

    /// The surface picking the window the member `member` of the hive `hive`
    /// is: held with the focus, as any picker.
    pub fn for_member(mut self, hive: &str, member: &str) -> WindowFlyout {
        self.hive = Some(hive.to_owned());
        self.member = Some(member.to_owned());
        self
    }

    /// The hive and member a pick is for.
    pub fn picking(&self) -> Option<(&str, &str)> {
        Some((self.hive.as_deref()?, self.member.as_deref()?))
    }

    /// A hive's card, from a hover: what it holds and does, never focused.
    pub fn hive_card(
        rows: Vec<FlyoutRow>,
        style: BarStyle,
        id: &str,
        catalog: &'static Catalog,
    ) -> WindowFlyout {
        let mut flyout =
            WindowFlyout::new(FlyoutKind::HiveCard, rows, style, None, catalog).naming(id);
        flyout.mode = FlyoutMode::Preview;
        flyout
    }

    /// Show the windows as cards laid out so, when they are few enough.
    pub fn with_cards(mut self, layout: CardLayout) -> WindowFlyout {
        let windows = self.window_count();
        self.cards = (self.kind == FlyoutKind::Picker && windows <= MOST_CARDS).then_some(layout);
        self
    }

    /// Hold the preview as the picker. Returns whether it was a preview.
    pub fn hold(&mut self) -> bool {
        std::mem::replace(&mut self.mode, FlyoutMode::Held) == FlyoutMode::Preview
    }

    pub fn is_held(&self) -> bool {
        self.mode == FlyoutMode::Held
    }

    pub(super) fn window_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| matches!(row, FlyoutRow::Window { .. }))
            .count()
    }

    /// The panel's width: a tip's follows its name.
    pub(super) fn panel_width(&self) -> f32 {
        match (self.kind, self.rows.first()) {
            (FlyoutKind::Tip, Some(FlyoutRow::Tip { text })) => {
                let name = text.chars().count() as f32 * TIP_CHARACTER;
                (name + TIP_PADDING * 2.0).clamp(TIP_NARROWEST, TIP_WIDEST)
            }
            _ => self.kind.width(),
        }
    }

    /// Past the most cards, the windows show as a list.
    pub(super) fn keep_card_limit(&mut self) {
        if self.window_count() > MOST_CARDS {
            self.cards = None;
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::cards::CardLayout;
    use super::super::flyout::{FlyoutKind, WindowFlyout};
    use super::super::rows::FlyoutRow;
    use crate::config::BarStyle;
    use crate::locale::Catalog;

    fn windows(count: u64) -> Vec<FlyoutRow> {
        (1..=count)
            .map(|id| FlyoutRow::Window {
                id,
                own_icon: None,
                icon: None,
                initial: 'C',
                title: format!("Window {id}"),
                active: false,
                hung: false,
                closable: true,
                badge: Default::default(),
                card: Default::default(),
            })
            .collect()
    }

    #[test]
    fn every_surface_a_click_opens_is_held_and_only_a_preview_is_not() {
        for kind in [FlyoutKind::Picker, FlyoutKind::Menu, FlyoutKind::Overflow] {
            let opened = WindowFlyout::new(
                kind,
                windows(2),
                BarStyle::Premium,
                None,
                Catalog::english(),
            );
            assert!(opened.is_held(), "{kind:?}");
        }
        let mut preview = WindowFlyout::preview(
            windows(2),
            BarStyle::Premium,
            None,
            CardLayout::Row,
            Catalog::english(),
        );
        assert!(!preview.is_held());
        assert!(preview.hold(), "a preview holds once");
        assert!(preview.is_held());
        assert!(!preview.hold());
        assert!(!WindowFlyout::tip("Mail", BarStyle::Console, Catalog::english()).is_held());
    }

    #[test]
    fn a_sixth_window_turns_the_cards_into_a_list() {
        let mut preview = WindowFlyout::preview(
            windows(4),
            BarStyle::Premium,
            None,
            CardLayout::Row,
            Catalog::english(),
        );
        preview.set_rows(windows(5));
        assert!(preview.shows_cards(), "five windows are still cards");
        preview.set_rows(windows(6));
        assert!(!preview.shows_cards());
        assert!(
            !WindowFlyout::preview(
                windows(6),
                BarStyle::Premium,
                None,
                CardLayout::Row,
                Catalog::english()
            )
            .shows_cards()
        );
    }
}
