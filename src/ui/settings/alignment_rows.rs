//! What the alignment and media rows say in place of their help. A side bar
//! keeps Start at the top, so its own Alignment row waits; a centred bar whose
//! end reaches the middle cannot centre even the logo, and its row says so,
//! still settable. Both media rows wait while the media controls are off, and
//! say when no bar uses the alignment they are for, still settable, so a
//! person can prepare the other alignment.

// -- Crate Imports --
use super::copy;
use super::model::SettingsModel;
use super::pages::Page;
use super::row_rule::Reason;
use super::rows::RowId;
use super::status_page::main_shows;
use crate::config::{BarAlignment, BarModule, EffectiveBar};
use crate::locale::Catalog;
use crate::ui::copy::list_text;

/// Whether `bar` shows, on a top or bottom edge, aligned `alignment`.
fn aligned(bar: &EffectiveBar, alignment: BarAlignment) -> bool {
    bar.enabled && !bar.is_dock_form() && bar.shown_edge().is_horizontal() && bar.alignment == alignment
}

/// Why the alignment or media row `id` waits, or what it cannot do here, for
/// the screen at `screen`; `None` for any other row.
pub(in crate::ui) fn alignment_reason(model: &SettingsModel, screen: usize, id: RowId) -> Option<Reason> {
    let said = |text| Some(Reason { text, link: None, holds: false });
    match id {
        RowId::ScreenAlignment => {
            let line = model.screens.get(screen)?;
            if !line.bar.shown_edge().is_horizontal() {
                return Some(Reason { text: copy::SIDE_BAR_START, link: None, holds: true });
            }
            (aligned(&line.bar, BarAlignment::Centred) && line.cannot_centre).then_some(())?;
            said(copy::CRAMPED_HERE)
        }
        RowId::MediaPlace | RowId::CentredMediaPlace if !main_shows(model, BarModule::Media) => {
            Some(Reason { text: copy::MEDIA_OFF, link: Some(Page::QuickSettings), holds: true })
        }
        RowId::MediaPlace => {
            let bars = model.screens.iter().filter(|line| {
                line.bar.enabled && !line.bar.is_dock_form() && line.bar.shown_edge().is_horizontal()
            });
            let mut alignments = bars.map(|line| line.bar.alignment).peekable();
            let every_centred = alignments.peek().is_some() && alignments.all(|alignment| alignment == BarAlignment::Centred);
            every_centred.then_some(())?;
            said(copy::EVERY_BAR_CENTRED)
        }
        RowId::CentredMediaPlace => {
            let any_centred = model.screens.iter().any(|line| aligned(&line.bar, BarAlignment::Centred));
            (!any_centred).then_some(())?;
            said(copy::NO_BAR_CENTRED)
        }
        _ => None,
    }
}

/// The general Alignment row's line while a centred bar cannot centre even
/// the logo: the screens it names, as the Screens page numbers them.
pub(in crate::ui) fn cramped_on(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    if id != RowId::Alignment {
        return None;
    }
    let names: Vec<String> = model
        .screens
        .iter()
        .filter(|line| aligned(&line.bar, BarAlignment::Centred) && line.cannot_centre)
        .map(|line| catalog.fill(copy::DISPLAY, [&line.number.to_string()]))
        .collect();
    (!names.is_empty()).then(|| catalog.fill(copy::CRAMPED_ON, [&list_text(&names, catalog)]))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{alignment_reason, cramped_on};
    use crate::config::{BarAlignment, ConfigFile, DockEdge};
    use crate::locale::Catalog;
    use crate::ui::settings::copy;
    use crate::ui::settings::model::SettingsModel;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::{RowId, page_rows};
    use crate::ui::settings::test_model::model_on_screens;

    fn centred(model: &mut SettingsModel, screen: usize) {
        model.screens[screen].bar.alignment = BarAlignment::Centred;
    }

    #[test]
    fn a_side_bar_s_own_alignment_waits_and_a_cramped_one_says_why_still_settable() {
        let mut model = model_on_screens(&ConfigFile::default(), 2);
        model.screens[1].bar.edge = DockEdge::Left;
        let side = alignment_reason(&model, 1, RowId::ScreenAlignment).expect("a side bar waits");
        assert_eq!((side.text, side.link, side.holds), (copy::SIDE_BAR_START, None, true), "no link to the Edge row");
        assert_eq!(alignment_reason(&model, 0, RowId::ScreenAlignment), None);
        centred(&mut model, 0);
        model.screens[0].cannot_centre = true;
        let cramped = alignment_reason(&model, 0, RowId::ScreenAlignment).expect("too short to centre");
        assert_eq!((cramped.text, cramped.holds), (copy::CRAMPED_HERE, false));
        let english = Catalog::english();
        let line = cramped_on(&model, RowId::Alignment, english).expect("the general row names the screen");
        assert_eq!(line, "Not enough room to center on Display 1: the bar's end reaches the middle.");
        model.screens[0].bar.alignment = BarAlignment::Left;
        assert_eq!(cramped_on(&model, RowId::Alignment, english), None, "a left-aligned bar does not try");
    }

    #[test]
    fn the_media_rows_say_when_no_bar_uses_their_alignment_and_never_wait_for_it() {
        let mut model = model_on_screens(&ConfigFile::default(), 2);
        let none = alignment_reason(&model, 0, RowId::CentredMediaPlace).expect("no bar is centred");
        assert_eq!((none.text, none.holds), (copy::NO_BAR_CENTRED, false));
        assert_eq!(alignment_reason(&model, 0, RowId::MediaPlace), None);
        centred(&mut model, 0);
        assert_eq!(alignment_reason(&model, 0, RowId::MediaPlace), None, "one bar is still left-aligned");
        centred(&mut model, 1);
        let every = alignment_reason(&model, 0, RowId::MediaPlace).expect("every bar is centred");
        assert_eq!((every.text, every.holds), (copy::EVERY_BAR_CENTRED, false));
        assert_eq!(alignment_reason(&model, 0, RowId::CentredMediaPlace), None);
    }

    #[test]
    fn the_alignment_rows_sit_where_the_pages_put_them() {
        let ids = |page| page_rows(page).iter().map(|spec| spec.id).collect::<Vec<_>>();
        let bar = ids(Page::Bar);
        assert_eq!(&bar[..3], [RowId::MediaPlace, RowId::CentredMediaPlace, RowId::OnTheBar], "before On the bar");
        let alignment = bar.iter().position(|id| *id == RowId::Alignment).expect("on Bar");
        assert_eq!(bar[alignment + 1], RowId::WindowButtons, "first in the Window list card");
        let screens = ids(Page::Screens);
        let form = screens.iter().position(|id| *id == RowId::ScreenForm).expect("Form on this screen");
        assert_eq!(screens[form + 1], RowId::ScreenAlignment);
        let started = ids(Page::GetStarted);
        let door = started.iter().position(|id| *id == RowId::OpenScreens).expect("Your screens");
        assert_eq!(started[door + 1], RowId::Alignment, "offered on Get started");
    }
}
