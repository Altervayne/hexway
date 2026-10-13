//! What a bar's shell elements share with the application: Quiet mode and
//! Focus on the Notifications element, Hexway's indicators, and how much of
//! a call for attention the window list plays. A new set of indicators lays
//! the bar out again; each setter says whether what the bar shows changed.
//! The bar also names the element under the pointer that carries a hover
//! card, and says what the card of its own status elements reads.

// -- Crate Imports --
use super::Bar;
use super::layout::BarLayout;
use super::spec::ModuleKind;
use crate::config::{BarModule, StatusIcon};
use crate::render::LogicalRect;
use crate::ui::copy::{chevron_lines, tray_icon_lines};
use crate::ui::hover_card::{CardContent, CardTarget, bell_card, cluster_card, indicator_card};
use crate::ui::status::{AttentionShown, IndicatorsShown, QuietShown};

impl Bar {
    /// Quiet mode and Focus, as the Notifications element shows them.
    pub fn set_quiet(&self, quiet: QuietShown) -> bool {
        self.status.quiet.replace(quiet) != quiet && self.spec.shows(BarModule::Bell)
    }

    /// The indicators that show; a new set lays the bar out again.
    pub fn set_indicators(&mut self, shown: IndicatorsShown) -> bool {
        if *self.status.indicators.borrow() == shown {
            return false;
        }
        let relaid = self.status.indicators.borrow().kinds() != shown.kinds();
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

    /// The element under the pointer that carries a card, and its rect.
    pub fn hovered_card(&self) -> Option<(CardTarget, LogicalRect)> {
        let hovered = self.interaction.hovered?;
        let element = self.layout.elements.iter().find(|element| element.path == hovered)?;
        let target = match element.kind {
            ModuleKind::Clock | ModuleKind::WorldClocks(_) => CardTarget::Clock,
            ModuleKind::QuickSettings => CardTarget::QuickSettings,
            ModuleKind::Bell => CardTarget::Bell,
            ModuleKind::Indicator(kind) => CardTarget::Indicator(kind),
            ModuleKind::TrayChevron => CardTarget::TrayChevron,
            ModuleKind::TrayIcon(slot) => CardTarget::TrayIcon(self.status.tray.borrow().on_bar.get(usize::from(slot))?.id),
            ModuleKind::StartButton | ModuleKind::WindowList | ModuleKind::Media | ModuleKind::Telemetry => {
                return None;
            }
        };
        Some((target, element.visual))
    }

    /// What the card of `target` reads, for the elements whose state the
    /// bar holds; the clock's comes from the application.
    pub fn card_content(&self, target: CardTarget) -> Option<CardContent> {
        let catalog = self.catalog;
        let content = match target {
            CardTarget::Clock => return None,
            CardTarget::QuickSettings => {
                let cluster = self.status.cluster.borrow();
                let icons = self.spec.status_icons;
                let network = icons.contains(StatusIcon::Network).then_some((&cluster.network, cluster.airplane));
                let device = cluster.device.as_ref().map(|(name, _)| name);
                let volume = icons.contains(StatusIcon::Volume).then_some((cluster.volume, device));
                let battery = cluster.battery.as_ref().filter(|_| icons.contains(StatusIcon::Battery));
                cluster_card(network, volume, battery, catalog)
            }
            CardTarget::Bell => bell_card(self.status.quiet.get(), catalog),
            CardTarget::Indicator(kind) => indicator_card(kind, &self.status.indicators.borrow(), catalog),
            CardTarget::TrayChevron => {
                let unread = self.status.tray.borrow().hidden.iter().filter(|cell| cell.unread).count();
                CardContent { title: None, lines: chevron_lines(unread, catalog) }
            }
            CardTarget::TrayIcon(id) => {
                let shown = self.status.tray.borrow();
                let cell = shown.on_bar.iter().chain(&shown.hidden).find(|cell| cell.id == id)?;
                CardContent { title: None, lines: tray_icon_lines(&cell.tip, cell.picture.is_none(), cell.refused, catalog) }
            }
        };
        (!content.lines.is_empty() || content.title.is_some()).then_some(content)
    }
}
