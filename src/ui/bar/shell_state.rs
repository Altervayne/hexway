//! What a bar's shell elements share with the application: Quiet mode and
//! Focus on the Notifications element, Hexway's indicators, and how much of
//! a call for attention the window list plays. A new set of indicators lays
//! the bar out again, so it waits while the pointer is over the bar's
//! elements or the window list holds still, and lands once it moves away;
//! each setter says whether what the bar shows changed.
//! The bar also names the element under the pointer that carries a hover
//! card, and says what the card of its own elements reads: a pinned app with
//! no window gives its name there where the bar draws no titles, the red
//! dot says its click stops the recording, and the History element and the
//! docked Show desktop sliver give their names.

// -- Crate Imports --
use super::Bar;
use super::layout::BarLayout;
use super::spec::ModuleKind;
use crate::config::{BarModule, StatusIcon};
use crate::locale::TextKey;
use crate::render::LogicalRect;
use crate::ui::copy::{HISTORY, RECORD_CLICK_TO_STOP, chevron_lines, tray_icon_lines};
use crate::ui::hover_card::{CardContent, CardTarget, bell_card, cluster_card, indicator_card};
use crate::ui::status::{AttentionShown, IndicatorsShown, QuietShown};

/// The Show desktop sliver's tip, in the words Start's action uses.
const SHOW_DESKTOP: TextKey = TextKey::new("action.show_desktop");

/// Whether the language shows with its keyboard's country.
fn paired(shown: &IndicatorsShown) -> bool {
    shown.language.as_ref().is_some_and(|language| language.keyboard.is_some())
}

impl Bar {
    /// Quiet mode and Focus, as the Notifications element shows them.
    pub fn set_quiet(&self, quiet: QuietShown) -> bool {
        self.status.quiet.replace(quiet) != quiet && self.spec.shows(BarModule::Bell)
    }

    /// Whether the History element shows its dot; reports a change the bar
    /// draws.
    pub fn set_history_unseen(&self, unseen: bool) -> bool {
        self.status.history_unseen.replace(unseen) != unseen && self.spec.shows(BarModule::History)
    }

    /// Where the History panel opens from: the History element's anchor, when
    /// the bar has laid it out.
    pub fn history_anchor(&self) -> Option<super::StartAnchor> {
        let element = self.layout.elements.iter().find(|element| element.kind == ModuleKind::History)?;
        self.start_anchor(element.path)
    }

    /// The indicators that show; a new set lays the bar out again, once the
    /// pointer is off the bar's elements.
    pub fn set_indicators(&mut self, shown: IndicatorsShown) -> bool {
        let relaid = self.relays(&shown);
        if relaid && self.indicators_frozen() {
            self.status.pending_indicators = Some(shown);
            return false;
        }
        self.status.pending_indicators = None;
        self.put_indicators(shown)
    }

    /// Whether `shown` asks for another layout: other indicators, or a
    /// keyboard's country come or gone.
    fn relays(&self, shown: &IndicatorsShown) -> bool {
        self.status.indicators.borrow().kinds() != shown.kinds() || self.spec.language_pair != paired(shown)
    }

    /// Land a set of indicators that waited for the pointer to leave.
    pub(super) fn land_pending_indicators(&mut self) -> bool {
        match self.status.pending_indicators.take() {
            Some(shown) if !self.indicators_frozen() => self.put_indicators(shown),
            Some(shown) => {
                self.status.pending_indicators = Some(shown);
                false
            }
            None => false,
        }
    }

    /// Whether a new set of indicators waits: the pointer is over one of the
    /// bar's elements, or the window list holds still.
    fn indicators_frozen(&self) -> bool {
        self.window_list.frozen() || self.interaction.hovered.is_some()
    }

    fn put_indicators(&mut self, shown: IndicatorsShown) -> bool {
        if *self.status.indicators.borrow() == shown {
            return false;
        }
        let relaid = self.relays(&shown);
        self.spec.language_pair = paired(&shown);
        self.status.indicators.replace(shown);
        if relaid {
            let spec = self.spec;
            self.rebuild_zones(&spec);
            self.layout = BarLayout::default();
        }
        self.spec.shows(BarModule::QuickSettings)
    }

    /// How much of a call for attention the window list plays.
    pub fn set_attention(&mut self, attention: AttentionShown) -> bool {
        let changed = self.status.attention != attention;
        self.status.attention = attention;
        changed
    }

    /// The element under the pointer that carries a card, and its rect: the
    /// docked bar's Show desktop sliver, while it shows, carries its tip.
    pub fn hovered_card(&self) -> Option<(CardTarget, LogicalRect)> {
        let sliver = self.layout.show_desktop.filter(|_| self.interaction.sliver_hovered && !self.spec.is_islands());
        if let Some(sliver) = sliver {
            return Some((CardTarget::ShowDesktop, sliver));
        }
        let hovered = self.interaction.hovered?;
        let element = self.shown().elements.iter().find(|element| element.path == hovered)?;
        let target = match element.kind {
            ModuleKind::Clock | ModuleKind::WorldClocks(_) => CardTarget::Clock,
            ModuleKind::QuickSettings => CardTarget::QuickSettings,
            ModuleKind::Bell => CardTarget::Bell,
            ModuleKind::History => CardTarget::History,
            ModuleKind::Indicator(kind) => CardTarget::Indicator(kind),
            ModuleKind::TrayChevron => CardTarget::TrayChevron,
            ModuleKind::TrayIcon(slot) => CardTarget::TrayIcon(self.status.tray.borrow().on_bar.get(usize::from(slot))?.id),
            ModuleKind::WindowList if self.pin_named_by_card(element.path.item) => CardTarget::PinnedApp(element.path.item),
            ModuleKind::RecordingDot => CardTarget::RecordingDot,
            ModuleKind::Chip(kind, _) => CardTarget::BarChip(kind),
            ModuleKind::StartButton
            | ModuleKind::AppName(_)
            | ModuleKind::AppEntry(..)
            | ModuleKind::AppRest(_)
            | ModuleKind::WindowList
            | ModuleKind::Media
            | ModuleKind::Telemetry => {
                return None;
            }
        };
        Some((target, self.stood_on(element)))
    }

    /// Whether the window button `key` is a pinned app with no window whose
    /// name only its card says: the bar draws no titles.
    fn pin_named_by_card(&self, key: u64) -> bool {
        let pinned = self.window_list.slot(key).is_some_and(|slot| slot.windows == 0 && slot.hive.is_none() && !slot.label.is_empty());
        pinned && !self.titles_drawn() && !self.window_list.is_placeholder(key)
    }

    /// What the card of `target` reads, for the elements whose state the
    /// bar holds; the clock's comes from the application.
    pub fn card_content(&self, target: CardTarget) -> Option<CardContent> {
        let catalog = self.catalog;
        let content = match target {
            CardTarget::Clock | CardTarget::ThumbButton { .. } | CardTarget::HistoryAction(_) => return None,
            CardTarget::QuickSettings => {
                let cluster = self.status.cluster.borrow();
                let icons = self.spec.status_icons;
                let network = icons.contains(StatusIcon::Network).then_some((&cluster.network, cluster.airplane));
                let device = cluster.device.as_ref().map(|(name, _)| name);
                let volume = icons.contains(StatusIcon::Volume).then_some((cluster.heard, device));
                let battery = cluster.battery.as_ref().filter(|_| icons.contains(StatusIcon::Battery));
                cluster_card(network, volume, battery, catalog)
            }
            CardTarget::Bell => bell_card(self.status.quiet.get(), catalog),
            CardTarget::History => CardContent { title: None, lines: vec![catalog.text(HISTORY).to_owned()] },
            CardTarget::ShowDesktop => CardContent { title: None, lines: vec![catalog.text(SHOW_DESKTOP).to_owned()] },
            CardTarget::Indicator(kind) => indicator_card(kind, &self.status.indicators.borrow(), catalog),
            CardTarget::TrayChevron => {
                let unread = self.status.tray.borrow().hidden.iter().filter(|cell| cell.unread).count();
                CardContent { title: None, lines: chevron_lines(unread, catalog) }
            }
            CardTarget::TrayIcon(id) => {
                let shown = self.status.tray.borrow();
                let cell = shown.on_bar.iter().chain(&shown.hidden).find(|cell| cell.id == id)?;
                CardContent { title: None, lines: tray_icon_lines(&cell.name, &cell.tip, cell.picture.is_none(), cell.refused, catalog) }
            }
            CardTarget::PinnedApp(key) => {
                let name = self.window_list.slot(key).filter(|_| self.pin_named_by_card(key))?.label.clone();
                CardContent { title: None, lines: vec![name] }
            }
            CardTarget::BarChip(kind) => {
                let lines = self.status.chips.borrow().get(kind).map(|chip| chip.tip.clone());
                CardContent { title: None, lines: lines.unwrap_or_default() }
            }
            CardTarget::RecordingDot => {
                let line = self.status.record_dot.shows().then(|| catalog.text(RECORD_CLICK_TO_STOP).to_owned());
                CardContent { title: None, lines: line.into_iter().collect() }
            }
        };
        (!content.lines.is_empty() || content.title.is_some()).then_some(content)
    }
}

#[cfg(test)]
mod language_picture_tests;

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::Bar;
    use super::super::layout::{WidgetPath, Zone};
    use super::super::layout_tests::spec;
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
    use crate::locale::Catalog;
    use crate::ui::status::{InUseShown, IndicatorKind, IndicatorsShown};

    fn microphone(apps: usize) -> IndicatorsShown {
        IndicatorsShown { in_use: vec![InUseShown { kind: IndicatorKind::Microphone, apps, names: Vec::new() }], language: None }
    }

    fn bar() -> Bar {
        Bar::new(spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim), Catalog::english())
    }

    const OVER: Option<WidgetPath> = Some(WidgetPath { zone: Zone::End, index: 0, item: 0 });

    #[test]
    fn the_cluster_card_says_the_volume_the_system_holds_not_the_glyph_s_step() {
        use crate::ui::hover_card::CardTarget;
        use crate::ui::status::VolumeShown;
        let mut bar = bar();
        let card = |bar: &Bar| bar.card_content(CardTarget::QuickSettings).map(|card| card.lines).unwrap_or_default();
        // The glyph of a level of 57 draws the step 34.
        bar.set_sound(VolumeShown::Level { level: 34, muted: false }, None);
        assert!(bar.set_heard_volume(VolumeShown::Level { level: 57, muted: false }));
        assert!(card(&bar).contains(&"Volume: 57%".to_owned()), "{:?}", card(&bar));
        assert!(!bar.set_heard_volume(VolumeShown::Level { level: 57, muted: false }), "nothing changed");
        assert!(bar.set_heard_volume(VolumeShown::Level { level: 58, muted: false }), "within the step");
        assert!(card(&bar).contains(&"Volume: 58%".to_owned()));
        bar.set_heard_volume(VolumeShown::Level { level: 58, muted: true });
        assert!(card(&bar).contains(&"Volume: muted".to_owned()));
        bar.set_heard_volume(VolumeShown::NoOutput);
        assert!(card(&bar).contains(&"No audio output".to_owned()));
        // Every bar is handed it, and a card that is up is drawn again.
        let handed = include_str!("../../app/state/status/status_view.rs");
        assert!(handed.contains("heard |= bar.bar.set_heard_volume(self.status.shown.sound.volume);"));
        assert!(handed.contains("self.refresh_hover_card();"));
    }

    #[test]
    fn a_new_set_of_indicators_waits_while_the_pointer_is_over_the_bar_and_lands_once_it_leaves() {
        let mut bar = bar();
        bar.interaction.hovered = OVER;
        assert!(!bar.set_indicators(microphone(1)), "nothing moves under the pointer");
        assert!(bar.status.indicators.borrow().kinds().is_empty());
        assert!(!bar.land_pending_indicators(), "still over the bar");
        bar.interaction.hovered = None;
        assert!(bar.land_pending_indicators(), "the pointer left: it lands");
        assert_eq!(bar.status.indicators.borrow().kinds(), [IndicatorKind::Microphone]);
        assert!(!bar.land_pending_indicators(), "nothing waits any more");
    }

    #[test]
    fn a_change_within_the_same_set_lands_at_once_and_a_set_that_goes_back_drops_the_wait() {
        let mut bar = bar();
        assert!(bar.set_indicators(microphone(1)), "the pointer is away");
        bar.interaction.hovered = OVER;
        assert!(bar.set_indicators(microphone(2)), "the same indicators, nothing moves");
        assert_eq!(bar.status.indicators.borrow().in_use[0].apps, 2);
        assert!(!bar.set_indicators(IndicatorsShown::default()), "the microphone leaving waits");
        assert!(!bar.set_indicators(microphone(2)), "back to what shows");
        bar.interaction.hovered = None;
        assert!(!bar.land_pending_indicators(), "the wait was dropped");
        assert_eq!(bar.status.indicators.borrow().kinds(), [IndicatorKind::Microphone]);
    }

    #[test]
    fn the_docked_show_desktop_sliver_carries_its_tip_and_an_islands_bar_none() {
        use super::super::pointer::PointerEvent;
        use crate::render::{LogicalPoint, LogicalRect};
        use crate::ui::hover_card::{CardContent, CardTarget};
        let sliver = LogicalRect { left: 1912.0, top: 0.0, right: 1920.0, bottom: 48.0 };
        let on = LogicalPoint { x: 1916.0, y: 24.0 };
        let mut docked = bar();
        docked.layout.show_desktop = Some(sliver);
        docked.on_mouse(PointerEvent::Moved { position: on });
        assert_eq!(docked.hovered_card(), Some((CardTarget::ShowDesktop, sliver)));
        let tip = CardContent { title: None, lines: vec!["Show desktop".to_owned()] };
        assert_eq!(docked.card_content(CardTarget::ShowDesktop), Some(tip));
        docked.on_mouse(PointerEvent::Exited);
        assert_eq!(docked.hovered_card(), None, "the tip goes with the pointer");
        docked.layout.show_desktop = None;
        docked.on_mouse(PointerEvent::Moved { position: on });
        assert_eq!(docked.hovered_card(), None, "the button is off: no sliver, no tip");
        let look = spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Premium, 48.0, BarWidth::Slim);
        let mut islands = Bar::new(look, Catalog::english());
        islands.layout.show_desktop = Some(sliver);
        islands.on_mouse(PointerEvent::Moved { position: on });
        assert_eq!(islands.hovered_card(), None);
    }

    #[test]
    fn a_right_click_finds_the_language_s_indicator_and_not_a_device_s() {
        use super::super::layout::{LayoutModule, TrayFit, lay_out_zones};
        use super::super::spec::ModuleKind;
        use super::super::window_list::WindowListInput;
        use crate::render::LogicalPoint;
        let mut bar = bar();
        let size = super::super::layout_tests::bar_size(&bar.spec, 1920.0, 1080.0);
        let kinds = [IndicatorKind::Microphone, IndicatorKind::Language].map(ModuleKind::Indicator);
        let end = kinds.map(|kind| LayoutModule { kind, interactive: true });
        let tray = TrayFit { icons: 0, hidden: false };
        bar.layout = lay_out_zones(&bar.spec, size, [&[], &[], &end], &WindowListInput::default(), tray);
        let found = |bar: &Bar, kind| {
            let hit = bar.layout.elements.iter().find(|element| element.kind == kind).and_then(|element| element.hit);
            let hit = hit.expect("laid out");
            bar.status_kind_at(LogicalPoint { x: (hit.left + hit.right) / 2.0, y: (hit.top + hit.bottom) / 2.0 })
        };
        assert_eq!(found(&bar, kinds[1]), Some(kinds[1]));
        assert_eq!(found(&bar, kinds[0]), None);
    }
}
