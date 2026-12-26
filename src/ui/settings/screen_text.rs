//! The words a Screens row says for the selected screen: the `config.ini`
//! line that locks it there (a monitor section's, with the reminder that
//! such sections follow Windows' numbering, or a singleton's), and the help
//! that replaces its own while it is held back, its edge touches another
//! screen, or it keeps a value of its own over the general one. A change is
//! held back when Hexway cannot tell the screen apart, when it would leave no
//! bar or no Start button, and when it would pop a bar out on an edge the
//! Windows taskbar holds. An inheriting row's first option names the general
//! value it gives.

// -- Crate Imports --
use super::copy;
use super::dock_rows::waits_on_dock;
use super::model::{ScreenLine, SettingsModel};
use super::rows::RowId;
use super::screen_rows::{bar_key_of, inherits, is_screen_row};
use super::values::chosen_option;
use crate::config::touching_screen as touching;
use crate::config::{BarModule, BarModules, BarProfile, BarVisibility, profile_lineup};
use crate::locale::{Catalog, TemplateKey, TextKey};

/// What a screen row says.
#[derive(Default)]
pub(in crate::ui) struct ScreenWords {
    pub(in crate::ui) lock: Option<String>,
    pub(in crate::ui) help: Option<String>,
    /// Its control answers nothing, though nothing locks it.
    pub(in crate::ui) held: bool,
    /// Why the bar shows however its settings say: Start stays reachable.
    /// None while a hold or a refusal says why the row answers as it does.
    pub(in crate::ui) net: Option<String>,
    /// The screen keeps a value of its own, which the reset glyph takes out.
    pub(in crate::ui) resettable: bool,
}

/// What row `id` says for screen `screen`.
pub(in crate::ui) fn screen_words(
    model: &SettingsModel,
    screen: usize,
    id: RowId,
    catalog: &Catalog,
) -> ScreenWords {
    let (Some(line), Some(key)) = (model.screens.get(screen), bar_key_of(id)) else {
        return ScreenWords::default();
    };
    let net = (line.net_shown
        && matches!(
            id,
            RowId::ScreenBar
                | RowId::ScreenEdge
                | RowId::ScreenVisibility
                | RowId::ScreenContent
                | RowId::ScreenModule(_)
        ))
    .then(|| catalog.text(copy::NET_HERE).to_owned());
    let settings = &model.settings;
    let lock = match settings.screen_lock(key, &line.device_name) {
        Some(lock) => Some(catalog.fill(
            copy::THEN,
            [
                &catalog.fill(copy::SET_IN_CONFIG_BY_LINE, [&lock.text()]),
                catalog.text(copy::SCREEN_NUMBERS),
            ],
        )),
        None => key
            .singleton()
            .filter(|singleton| settings.is_locked(*singleton))
            .map(|singleton| match settings.lock(singleton) {
                Some(lock) => catalog.fill(copy::SET_IN_CONFIG_BY_LINE, [&lock.text()]),
                None => catalog.text(copy::SET_IN_CONFIG).to_owned(),
            }),
    };
    if lock.is_some() {
        return ScreenWords {
            lock,
            net,
            ..ScreenWords::default()
        };
    }
    // A hold or a refusal says why this row answers as it does; the net's
    // reason never stands in for it.
    if let Some(reason) = screen_hold(model, screen, id) {
        return ScreenWords {
            help: Some(catalog.text(reason).to_owned()),
            held: true,
            ..ScreenWords::default()
        };
    }
    let boxes: Vec<_> = model.screens.iter().map(|line| line.bounds).collect();
    let inner = touching(&boxes, screen, line.bar.edge).and_then(|other| model.screens.get(other));
    let popped = line.bar.pop_out.visibility == BarVisibility::PopOut;
    let own = inherits(id) && line.written.sets(key);
    let help = match id {
        RowId::ScreenEdge => {
            inner.map(|other| catalog.fill(copy::INNER_EDGE, [&other.number.to_string()]))
        }
        RowId::ScreenVisibility if popped && line.pop_out_refused => {
            Some(catalog.text(copy::POP_OUT_REFUSED).to_owned())
        }
        RowId::ScreenVisibility if popped && inner.is_some() => {
            Some(catalog.text(copy::POP_OUT_INNER).to_owned())
        }
        _ if own => {
            general_value(model, id, catalog).map(|value| catalog.fill(own_help(id), [&value]))
        }
        _ => None,
    };
    let refused = help.is_some() && !own;
    ScreenWords {
        help,
        net: net.filter(|_| !refused),
        resettable: own,
        ..ScreenWords::default()
    }
}

/// An inheriting row's help while the screen keeps a value of its own.
fn own_help(id: RowId) -> TemplateKey<1> {
    match id {
        RowId::ScreenForm => copy::HELP_OWN_FORM,
        RowId::ScreenAlignment => copy::HELP_OWN_ALIGNMENT,
        RowId::ScreenWindows => copy::HELP_OWN_WINDOWS,
        _ => copy::HELP_OWN_SIZE,
    }
}

/// The general value inheriting row `id` gives, as the general row names
/// it: what every bar without a value of its own takes, a `config.ini`
/// lock included.
pub(in crate::ui) fn general_value(
    model: &SettingsModel,
    id: RowId,
    catalog: &Catalog,
) -> Option<String> {
    let named = |labels: &[TextKey], general: RowId| {
        let label = labels.get(chosen_option(model, general)?)?;
        Some(catalog.text(*label).to_owned())
    };
    match id {
        RowId::ScreenThickness => {
            let thickness = model.settings.look.thickness_logical_pixels.round() as u32;
            Some(thickness.to_string())
        }
        RowId::ScreenWidth => named(copy::WIDTH_CHOICES, RowId::Width),
        RowId::ScreenForm => named(copy::FORM_CHOICES, RowId::Form),
        RowId::ScreenAlignment => named(copy::ALIGNMENT_CHOICES, RowId::Alignment),
        RowId::ScreenWindows => named(copy::WINDOW_SCOPE_CHOICES, RowId::WindowScope),
        _ => None,
    }
}

/// The words of `id`'s options, `labels`: an inheriting row's first names
/// the general value it gives.
pub(in crate::ui) fn option_names(
    model: &SettingsModel,
    id: RowId,
    labels: &[TextKey],
    catalog: &Catalog,
) -> Vec<String> {
    if let Some(styles) = super::style_rows::names(model, id, catalog) {
        return styles;
    }
    let general = inherits(id)
        .then(|| general_value(model, id, catalog))
        .flatten()
        .map(|value| catalog.fill(copy::GENERAL_VALUE, [&value]));
    // The countdown's last choice names the value of the person's own.
    let own = (id == RowId::Countdown).then(|| super::snap_rows::own_countdown_name(model, catalog)).flatten();
    labels
        .iter()
        .enumerate()
        .map(|(index, label)| match (index, &general) {
            (0, Some(general)) => general.clone(),
            _ if index + 1 == labels.len() && own.is_some() => own.clone().unwrap_or_default(),
            _ => catalog.text(*label).to_owned(),
        })
        .collect()
}

/// Whether a shown bar other than `screen`'s has a Start button.
pub(super) fn others_show_start(model: &SettingsModel, screen: usize) -> bool {
    model.screens.iter().enumerate().any(|(index, line)| {
        index != screen && line.bar.enabled && line.bar.lineup.contains(BarModule::StartButton)
    })
}

/// What `screen`'s bar would show as `profile`.
pub(super) fn modules_as(
    model: &SettingsModel,
    line: &ScreenLine,
    profile: BarProfile,
) -> BarModules {
    match profile {
        BarProfile::SameAsMain => model
            .screens
            .iter()
            .find(|other| other.bar.is_main)
            .map_or(line.bar.lineup, |main| main.bar.lineup)
            .modules(),
        BarProfile::Custom => line.bar.lineup.modules(),
        named => profile_lineup(named).unwrap_or_default().modules(),
    }
}

/// Why `id` cannot change on `screen` now, if it cannot: a screen Hexway
/// cannot tell apart keeps no setup of its own, a dock keeps the rows its form
/// decides, the last bar stays on, and Start stays on at least one bar.
pub(in crate::ui) fn screen_hold(
    model: &SettingsModel,
    screen: usize,
    id: RowId,
) -> Option<TextKey> {
    let line = model.screens.get(screen)?;
    if !line.identifiable && is_screen_row(id) {
        return Some(copy::UNIDENTIFIABLE);
    }
    if waits_on_dock(model, screen, id) {
        return Some(copy::NOT_USED_IN_DOCK);
    }
    let only_bar = line.bar.enabled
        && model
            .screens
            .iter()
            .enumerate()
            .all(|(index, other)| index == screen || !other.bar.enabled);
    match id {
        RowId::ScreenBar if only_bar => Some(copy::LAST_BAR),
        RowId::ScreenVisibility if line.taskbar_edges.contains(&line.bar.shown_edge()) => {
            Some(if line.pop_out_kept_by_taskbar { copy::POP_OUT_TASKBAR_SLOT } else { copy::TASKBAR_EDGE })
        }
        RowId::ScreenModule(BarModule::StartButton)
            if line.bar.lineup.contains(BarModule::StartButton)
                && !others_show_start(model, screen) =>
        {
            Some(copy::START_STAYS)
        }
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    // -- Std Imports --
    use std::time::Instant;

    // -- Crate Imports --
    use super::{general_value, option_names, screen_hold, screen_words};
    use crate::config::{
        BarEdit, BarForm, BarModule, BarModules, BarProfile, BarStyle, BarWidth, ConfigFile,
        DockEdge, LookLayer, ScreenBox, ScreenFacts, WindowScope, reload_config_file, resolve,
    };
    use crate::locale::Catalog;
    use crate::ui::settings::copy;
    use crate::ui::settings::model::{ScreenLine, SettingsModel};
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::target::Target;
    use crate::ui::settings::test_model::{model, model_on_screens};
    use crate::ui::settings::{SettingsAction, SettingsView};

    /// Two screens' lines, each bar as `adjust` leaves it.
    fn two_screens(adjust: impl Fn(usize, &mut ScreenLine)) -> SettingsModel {
        let facts = [r"\\.\DISPLAY1", r"\\.\DISPLAY2"].map(|device_name| ScreenFacts {
            device_name,
            is_main: device_name.ends_with('1'),
            is_primary: device_name.ends_with('1'),
            bar: None,
        });
        let bars = resolve(
            &LookLayer::default(),
            &ConfigFile::default(),
            &facts,
            crate::config::ThemeRules::UNCHECKED,
        )
        .settings
        .screen_bars;
        let mut model = model();
        model.screens = bars
            .into_iter()
            .enumerate()
            .map(|(index, bar)| {
                let mut line = ScreenLine {
                    number: index + 1,
                    device_name: format!(r"\\.\DISPLAY{}", index + 1),
                    name: None,
                    bounds: ScreenBox {
                        left: index as i32 * 1920,
                        top: 0,
                        right: (index as i32 + 1) * 1920,
                        bottom: 1080,
                    },
                    scale_percent: 100,
                    bar,
                    written: Default::default(),
                    identifiable: true,
                    taskbar_edges: Vec::new(),
                    pop_out_refused: false,
                    pop_out_kept_by_taskbar: false,
                    net_shown: false,
                    cannot_centre: false,
                };
                adjust(index, &mut line);
                line
            })
            .collect();
        model
    }

    #[test]
    fn the_last_bar_shown_stays_on() {
        let both = two_screens(|_, _| {});
        assert_eq!(screen_hold(&both, 0, RowId::ScreenBar), None);
        let one = two_screens(|index, line| line.bar.enabled = index == 0);
        assert_eq!(screen_hold(&one, 0, RowId::ScreenBar), Some(copy::LAST_BAR));
    }

    #[test]
    fn a_start_button_on_a_hidden_bar_does_not_count() {
        let shown = two_screens(|_, _| {});
        let start = RowId::ScreenModule(BarModule::StartButton);
        assert_eq!(screen_hold(&shown, 0, start), None);
        let hidden = two_screens(|index, line| line.bar.enabled = index == 0);
        assert_eq!(screen_hold(&hidden, 0, start), Some(copy::START_STAYS));
    }

    #[test]
    fn no_bar_pops_out_on_the_windows_taskbars_edge() {
        let taskbar = two_screens(|_, line| line.taskbar_edges = vec![DockEdge::Bottom]);
        assert_eq!(
            screen_hold(&taskbar, 0, RowId::ScreenVisibility),
            Some(copy::TASKBAR_EDGE)
        );
        let free = two_screens(|_, line| line.taskbar_edges = vec![DockEdge::Top]);
        assert_eq!(screen_hold(&free, 0, RowId::ScreenVisibility), None);
        let hidden = two_screens(|_, line| {
            line.taskbar_edges = vec![DockEdge::Bottom];
            line.pop_out_kept_by_taskbar = true;
        });
        assert_eq!(
            screen_hold(&hidden, 0, RowId::ScreenVisibility),
            Some(copy::POP_OUT_TASKBAR_SLOT),
            "the taskbar Hexway hides still keeps its edge"
        );
    }

    #[test]
    fn a_content_without_start_is_refused_when_no_other_bar_shows_it() {
        let alone = two_screens(|index, line| {
            if index == 1 {
                line.bar.lineup = crate::config::BarLineup::home(BarModules::of(&[BarModule::Clock]));
                line.bar.profile = BarProfile::Custom;
            }
        });
        let view = SettingsView::new(alone, crate::config::BarStyle::Premium, Catalog::english());
        let minimal = 3;
        assert!(matches!(
            view.screen_option(RowId::ScreenContent, minimal),
            Some(Err(_))
        ));
        let shared = two_screens(|_, _| {});
        let view = SettingsView::new(shared, crate::config::BarStyle::Premium, Catalog::english());
        assert!(matches!(
            view.screen_option(RowId::ScreenContent, minimal),
            Some(Ok(_))
        ));
    }

    #[test]
    fn a_bar_the_net_shows_says_why_on_its_rows() {
        let model = two_screens(|index, line| line.net_shown = index == 0);
        let words = screen_words(&model, 0, RowId::ScreenEdge, Catalog::english());
        assert_eq!(
            words.net.as_deref(),
            Some(Catalog::english().text(copy::NET_HERE))
        );
        assert!(
            screen_words(&model, 1, RowId::ScreenEdge, Catalog::english())
                .net
                .is_none()
        );
    }

    #[test]
    fn an_inheriting_row_names_the_general_value_and_a_screens_own_offers_its_reset() {
        let english = Catalog::english();
        let mut model = model_on_screens(&ConfigFile::default(), 2);
        model.screens[1].written.thickness_logical_pixels = Some(48.0);
        let general = model
            .settings
            .look
            .thickness_logical_pixels
            .round()
            .to_string();
        let choices = copy::SCREEN_THICKNESS_CHOICES;
        let names = option_names(&model, RowId::ScreenThickness, choices, english);
        assert_eq!(names[0], english.fill(copy::GENERAL_VALUE, [&general]));
        assert_eq!(names[1], english.text(choices[1]));
        let inherited = screen_words(&model, 0, RowId::ScreenThickness, english);
        assert!(!inherited.resettable && inherited.help.is_none());
        let own = screen_words(&model, 1, RowId::ScreenThickness, english);
        assert!(own.resettable);
        assert_eq!(
            own.help,
            Some(english.fill(copy::HELP_OWN_SIZE, [&general]))
        );
    }

    #[test]
    fn a_locked_inheriting_row_offers_no_reset_and_still_names_the_general_value() {
        let config = reload_config_file(Some(b"[look]\nthickness = 48\n")).expect("the file reads");
        let mut model = model_on_screens(&config, 1);
        model.screens[0].written.thickness_logical_pixels = Some(32.0);
        let english = Catalog::english();
        let words = screen_words(&model, 0, RowId::ScreenThickness, english);
        assert!(words.lock.is_some() && !words.resettable);
        let choices = copy::SCREEN_THICKNESS_CHOICES;
        let names = option_names(&model, RowId::ScreenThickness, choices, english);
        assert_eq!(names[0], english.fill(copy::GENERAL_VALUE, ["48"]));
    }

    #[test]
    fn each_inheriting_row_names_the_general_value_as_its_general_row_does() {
        let english = Catalog::english();
        let mut model = model_on_screens(&ConfigFile::default(), 1);
        model.settings.look.width = BarWidth::Wide;
        model.settings.look.form = BarForm::Islands;
        model.settings.window_list.scope = WindowScope::MainAndThis;
        let named = [
            (RowId::ScreenWidth, copy::WIDTH_CHOICES[1]),
            (RowId::ScreenForm, copy::FORM_CHOICES[1]),
            (RowId::ScreenWindows, copy::WINDOW_SCOPE_CHOICES[2]),
        ];
        for (id, label) in named {
            let value = general_value(&model, id, english);
            assert_eq!(value.as_deref(), Some(english.text(label)), "{id:?}");
        }
        assert_eq!(general_value(&model, RowId::ScreenContent, english), None);
        let content = option_names(&model, RowId::ScreenContent, copy::CONTENT_CHOICES, english);
        assert_eq!(content[0], english.text(copy::CONTENT_CHOICES[0]));
    }

    #[test]
    fn the_reset_glyph_takes_the_screens_own_value_out_as_one_named_step() {
        let mut model = model_on_screens(&ConfigFile::default(), 2);
        model.screens[1].written.form = Some(BarForm::Islands);
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        view.show_screen(r"\\.\DISPLAY2");
        let outcome = view.activate(Target::Reset(RowId::ScreenForm), Instant::now());
        let SettingsAction::ScreenEdit {
            device_name,
            edit,
            label,
            ..
        } = outcome.action
        else {
            panic!("the reset makes a screen's change");
        };
        assert_eq!(device_name, r"\\.\DISPLAY2");
        assert_eq!(edit, BarEdit::Form(None));
        let english = Catalog::english();
        let step = english.text(copy::SCREEN_FORM.step.expect("a step"));
        assert_eq!(
            label.render(english),
            english.fill(copy::STEP_SCREEN_GENERAL, [step, "2"])
        );
    }

    #[test]
    fn the_note_and_the_band_lead_back_to_the_screen_they_name() {
        let mut model = model_on_screens(&ConfigFile::default(), 2);
        model.screens[1].written.form = Some(BarForm::Islands);
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        view.activate(Target::GoToScreens(RowId::Form), Instant::now());
        assert_eq!(view.page, Page::Screens);
        assert_eq!(view.selected_screen(), 1);
        assert_eq!(view.pending_row, Some(RowId::ScreenForm));
        view.activate(Target::ScopeChange, Instant::now());
        assert_eq!(view.focus, Some(Target::MapScreen(1)));
        assert!(view.focus_visible);
    }

    #[test]
    fn a_hold_says_why_before_the_net_does_and_the_net_before_the_help() {
        let english = Catalog::english();
        let help = |model: &SettingsModel, row| {
            let spec = crate::ui::settings::rows::spec_of(row).expect("a row");
            crate::ui::settings::content::row_text(model, spec, None, (false, Page::Screens, 0), english).help
        };
        let held = two_screens(|index, line| {
            line.net_shown = index == 0;
            if index == 0 {
                line.taskbar_edges = vec![line.bar.edge];
            }
        });
        assert_eq!(help(&held, RowId::ScreenVisibility), english.text(copy::TASKBAR_EDGE));
        let unknown = two_screens(|index, line| {
            line.net_shown = index == 0;
            line.identifiable = index != 0;
        });
        assert_eq!(help(&unknown, RowId::ScreenEdge), english.text(copy::UNIDENTIFIABLE));
        let shown = two_screens(|index, line| line.net_shown = index == 0);
        assert_eq!(help(&shown, RowId::ScreenVisibility), english.text(copy::NET_HERE));
    }
}
